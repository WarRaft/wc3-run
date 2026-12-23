//! A mod's DLLs loaded into the game (UjAPI's): what its launcher would put
//! in War3.exe's process from outside, loaded here as the game's own
//! modules are, before `GameMain`.
//!
//! `WC3RUN_MODS`: their paths, between them what PATH has between its
//! folders (`:`, on Windows `;`), loaded in that order; or `-mod <path>` in
//! the arguments, each its own (not given to the game). They hook the
//! game's functions at their addresses, as we do: so with them the game's
//! code is its own (as by `WC3RUN_ORIGINAL=1`), its script run by its own VM,
//! our natives not there.

use crate::{cpu::Cpu, loader};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// UjAPI.dll's pipe: a thread of its DllMain's opens it and does what its
/// launcher tells it to there.
const UJAPI_PIPE: &str = r"\\.\pipe\UjAPI_Warcraft_Server";

/// AngelScript.dll's pipe: it makes it itself and waits for its launcher.
const ANGELSCRIPT_PIPE: &str = r"\\.\pipe\UjAPI_AngelScript_Client";

/// A mod's launcher at the other end of its pipe: what's told is there from
/// the start.
#[derive(Default)]
pub struct Pipe {
    /// The bytes not read yet; whether the reader came back for more once
    /// all were read (what it was told is done).
    state: Mutex<(VecDeque<u8>, bool)>,
    done: Condvar,
}

impl Pipe {
    pub fn read(&self, to: &mut [u8]) -> usize {
        let mut s = self.state.lock().unwrap();
        let n = to.len().min(s.0.len());
        for (t, b) in to.iter_mut().zip(s.0.drain(..n)) {
            *t = b;
        }
        n
    }

    /// Whether nothing's left to read (its launcher has nothing to say).
    pub fn is_empty(&self) -> bool {
        self.state.lock().unwrap().0.is_empty()
    }

    /// The bytes there are to read.
    pub fn waiting(&self) -> usize {
        let mut s = self.state.lock().unwrap();
        if s.0.is_empty() {
            s.1 = true;
            self.done.notify_all();
        }
        s.0.len()
    }
}

/// UjAPI.dll's message: its whole length (u32), its kind (u16), two bytes
/// it doesn't look at, what it says.
///
/// Kind 1, the start: flags (bit 0: UjAPI itself, its natives; the others,
/// the launcher's settings: the window's, the `UjAPI` folder's files) and
/// a word, its length first (u16): `startnatives` opens `UjAPI.mpq` (the
/// natives' common.j).
fn start_natives() -> Vec<u8> {
    let word = b"startnatives";
    let mut m = Vec::new();
    m.extend((4 + 4 + 4 + 2 + word.len() as u32).to_le_bytes());
    m.extend([1, 0, 0, 0]);
    m.extend(1u32.to_le_bytes());
    m.extend((word.len() as u16).to_le_bytes());
    m.extend(word);
    m
}

/// AngelScript.dll's: as UjAPI.dll's, kind 1 with four settings (a byte
/// each, all off: a console and what it shows) and its word. It then waits
/// for the game's window, sets its natives up there by a timer, and runs a
/// map's `Scripts\war3map.as` (its `config` and `main`).
fn start_angelscript() -> Vec<u8> {
    let word = b"UjAPIstartAngelScript";
    let mut m = Vec::new();
    m.extend((4 + 4 + 4 + 2 + word.len() as u32).to_le_bytes());
    m.extend([1, 0, 0, 0]);
    m.extend([0; 4]);
    m.extend((word.len() as u16).to_le_bytes());
    m.extend(word);
    m
}

/// The loaded mods' pipes by name.
static PIPES: Mutex<Vec<(&str, Arc<Pipe>)>> = Mutex::new(Vec::new());

/// The pipe of this name, if it's a loaded mod's launcher's.
pub fn pipe(name: &str) -> Option<Arc<Pipe>> {
    PIPES.lock().unwrap().iter().find(|(n, _)| name.eq_ignore_ascii_case(n)).map(|(_, p)| p.clone())
}

/// A pipe with `message` waiting in it.
fn told(name: &'static str, message: Vec<u8>) -> Arc<Pipe> {
    let p = Arc::new(Pipe { state: Mutex::new((message.into(), false)), ..Default::default() });
    PIPES.lock().unwrap().push((name, p.clone()));
    p
}

/// The arguments' (`-mod <path>`).
static ARGS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// Takes each `-mod <path>` out of the game's arguments.
pub fn take(args: &[String]) -> Vec<String> {
    let mut rest = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a.eq_ignore_ascii_case("-mod") {
            ARGS.lock().unwrap().extend(it.next().map(PathBuf::from));
        } else {
            rest.push(a.clone());
        }
    }
    rest
}

/// The DLLs asked for; none: no mod, all as ever.
pub fn asked() -> Vec<PathBuf> {
    let env = std::env::var_os("WC3RUN_MODS").map(|v| std::env::split_paths(&v).filter(|p| !p.as_os_str().is_empty()).collect::<Vec<_>>());
    env.unwrap_or_default().into_iter().chain(ARGS.lock().unwrap().iter().cloned()).collect()
}

/// Whether the game runs with a mod's DLLs.
pub fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| !asked().is_empty())
}

/// Loads them, their `DllMain`s run. One that isn't there or refuses is an
/// error: the player asked for it.
pub fn load(cpu: &mut dyn Cpu) -> Result<(), String> {
    for path in asked() {
        let dir = path.parent().filter(|d| !d.as_os_str().is_empty()).ok_or_else(|| format!("WC3RUN_MODS: {}: a whole path is needed", path.display()))?;
        loader::add_dir(dir);
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let ujapi = name.eq_ignore_ascii_case("ujapi.dll").then(|| told(UJAPI_PIPE, start_natives()));
        if name.eq_ignore_ascii_case("angelscript.dll") {
            told(ANGELSCRIPT_PIPE, start_angelscript());
        }
        let base = loader::load(cpu, &name, false)?.ok_or_else(|| format!("no {}", path.display()))?;
        log::info!("mod: {name} at {base:#x}");
        if name.eq_ignore_ascii_case("angelscript.dll") {
            crate::ujapi_fixes::angelscript(cpu, base)?;
        }
        // Done before the game starts, as with its launcher (the game's
        // process waits suspended).
        if let Some(p) = ujapi {
            let s = p.state.lock().unwrap();
            let (s, late) = p.done.wait_timeout_while(s, Duration::from_secs(10), |s| !s.1).unwrap();
            if late.timed_out() {
                log::warn!("mod: {name} hasn't started its natives in 10 s ({} bytes it hasn't read)", s.0.len());
            }
        }
    }
    Ok(())
}
