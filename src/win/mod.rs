//! The Windows API the game calls (`inventory/imports.tsv`), in Rust.
//!
//! Each system function the game imports is a thunk: ours when it's
//! written (each DLL's `get`), else one that says it was called and stops.
//! `WC3RUN_TRACE=1` logs every call to ours.

pub(crate) mod advapi32;
mod clipboard;
mod files;
pub(crate) mod crypt;
pub(crate) mod resource;
pub mod seh;
pub mod d3d8;
mod gdi32;
pub mod host;
mod imm32;
mod nls;
mod process;
mod slim;
pub mod tls;
mod version;
pub mod virtual_mem;
pub mod window;
pub mod fs;
pub mod heap;
mod kernel32;
mod midi;
mod net;
pub mod mss32;
pub mod msvcr80;
pub mod opengl32;
pub mod sync;
pub mod sound;
pub mod thread;
pub mod user32;
mod winmm;
mod wsock32;
pub mod x87;

pub use kernel32::is_system;
use crate::cpu::{Call, Cpu, Handler};
use crate::{loader, mem};
use std::collections::HashMap;
use std::io;
use std::sync::{Arc, Mutex, OnceLock};

/// A function of ours: the bytes of arguments it pops (`stdcall`; 0 for
/// `cdecl`) and its handler.
pub type Imp = Option<(u16, Handler)>;

/// A `stdcall` function of `n` arguments.
pub fn stdcall(n: u16, f: impl Fn(&mut Call) -> u64 + Send + Sync + 'static) -> Imp {
    Some((4 * n, Arc::new(f)))
}

/// A `cdecl` function.
pub fn cdecl(f: impl Fn(&mut Call) -> u64 + Send + Sync + 'static) -> Imp {
    Some((0, Arc::new(f)))
}

/// The host's own functions, asked before ours: `dll` without `.dll`.
static PROVIDED: OnceLock<fn(&str, &str) -> Imp> = OnceLock::new();

/// Functions of the host's, before ours (a program that isn't the game:
/// wc3-we's editor with no window). Said before anything is loaded.
pub fn provide(get: fn(&str, &str) -> Imp) {
    let _ = PROVIDED.set(get);
}

/// Thunks made: `kernel32.dll!GetVersion` → its address.
static IMPORTS: Mutex<Option<HashMap<String, u32>>> = Mutex::new(None);

/// The import whose thunk is at `a` (`dll!name`), if one is.
pub fn import_at(a: u32) -> Option<String> {
    IMPORTS.lock().unwrap().as_ref()?.iter().find(|e| *e.1 == a).map(|e| e.0.clone())
}

/// The guest address the game calls for `dll!name` (`name` may be
/// `#ordinal`).
pub fn import(cpu: &mut dyn Cpu, dll: &str, name: &str) -> io::Result<u32> {
    import_or(cpu, dll, name, true).map(|a| a.unwrap_or(0))
}

/// The same, `None` for one we have none of (`GetProcAddress`).
pub fn import_if_any(cpu: &mut dyn Cpu, dll: &str, name: &str) -> Option<u32> {
    import_or(cpu, dll, name, false).ok().flatten()
}

/// One we have none of: with `stop` a thunk that says so and ends the game
/// when it's called.
fn import_or(cpu: &mut dyn Cpu, dll: &str, name: &str, stop: bool) -> io::Result<Option<u32>> {
    let dll = dll.to_ascii_lowercase();
    let key = format!("{dll}!{name}");
    if let Some(&a) = IMPORTS.lock().unwrap().get_or_insert_default().get(&key) {
        return Ok(Some(a));
    }
    if dll.trim_end_matches(".dll") == "msvcr80"
        && let Some(a) = msvcr80::variable(name)
    {
        IMPORTS.lock().unwrap().get_or_insert_default().insert(key, a);
        return Ok(Some(a));
    }
    let provided = PROVIDED.get().and_then(|get| get(dll.trim_end_matches(".dll"), name));
    let found = match dll.trim_end_matches(".dll") {
        _ if provided.is_some() => provided,
        "kernel32" | "ntdll" => [kernel32::get, seh::get, resource::get, files::get, process::get, nls::get, slim::get, tls::get, virtual_mem::get].iter().find_map(|get| get(name)),
        "version" => version::get(name),
        "msvcr80" => msvcr80::get(name),
        "advapi32" => advapi32::get(name).or_else(|| crypt::get(name)),
        "winmm" => winmm::get(name),
        "user32" => user32::get(name).or_else(|| clipboard::get(name)),
        "gdi32" => gdi32::get(name),
        "opengl32" => opengl32::get(name),
        "wsock32" | "ws2_32" | "mswsock" => wsock32::get(name),
        "imm32" => imm32::get(name),
        "mss32" => mss32::get(name),
        "ijl15" => crate::game::jpeg::get_import(name),
        "d3d8" => d3d8::get(name),
        // No sound yet: DSERR_NODRIVER.
        "dsound" if name == "DirectSoundCreate" => stdcall(3, |_| 0x8878_0078),
        _ => None,
    };
    if found.is_none() && !stop {
        return Ok(None);
    }
    let (pop, handler) = found.unwrap_or_else(|| (0, missing(key.clone())));
    // WC3RUN_TRACE=1: every import's calls; =CreateFile,GetFull: those whose name has one of these.
    let trace = std::env::var("WC3RUN_TRACE").ok().is_some_and(|t| t == "1" || t.split(',').any(|p| !p.is_empty() && key.contains(p)));
    let handler = if trace { traced(key.clone(), handler) } else { handler };
    let a = cpu.thunk(pop, handler)?;
    IMPORTS.lock().unwrap().get_or_insert_default().insert(key, a);
    Ok(Some(a))
}

fn caller(c: &Call) -> String {
    loader::describe(unsafe { mem::read_u32(c.esp) })
}

fn missing(key: String) -> Handler {
    Arc::new(move |c| {
        let args: Vec<String> = (0..4).map(|i| format!("{:#x}", c.arg(i))).collect();
        eprintln!("missing: {key}({}, ...) called from {}", args.join(", "), caller(c));
        std::process::exit(3)
    })
}

fn traced(key: String, h: Handler) -> Handler {
    Arc::new(move |c| {
        let from = caller(c);
        let args: Vec<String> = (0..4).map(|i| format!("{:#x}", c.arg(i))).collect();
        let r = h(c);
        eprintln!("{key}({}, ...) = {r:#x} from {from}", args.join(", "));
        if std::env::var_os("WC3RUN_STRINGS").is_some() {
            for s in stack_strings(c.esp, 48) {
                eprintln!("    {s:?}");
            }
        }
        r
    })
}

/// What on the guest's stack looks like return addresses into the game's
/// modules (debugging): a call's chain, roughly.
pub fn guest_stack(esp: u32, words: u32) -> Vec<String> {
    (0..words)
        .filter_map(|i| {
            let v = unsafe { mem::read_u32(esp + 4 * i) };
            let d = loader::describe(v);
            // Just past a call (E8 rel32 five bytes back).
            (!d.starts_with("0x") && mem::readable(v.wrapping_sub(5), 5) && unsafe { *((v - 5) as usize as *const u8) } == 0xE8).then_some(d)
        })
        .collect()
}

/// The strings the guest's stack points to (debugging).
fn stack_strings(esp: u32, words: u32) -> Vec<String> {
    let mut out = Vec::new();
    for i in 0..words {
        let p = unsafe { mem::read_u32(esp + 4 * i) };
        if !mem::readable(p, 64) {
            continue;
        }
        let b = unsafe { mem::slice(p, 64) };
        let n = b.iter().position(|&x| x == 0).unwrap_or(64);
        if n >= 2 && b[..n].iter().all(|&x| (0x20..0x7F).contains(&x)) {
            let s = String::from_utf8_lossy(&b[..n]).to_string();
            if !out.contains(&s) {
                out.push(s);
            }
        }
    }
    out
}

/// A guest C string (Latin-1); "" for NULL.
pub fn cstr(at: u32) -> String {
    if at == 0 { String::new() } else { unsafe { mem::read_cstr(at) } }
}

/// Writes `s` and a NUL to a guest buffer of `size` bytes, cut to fit;
/// the length written without the NUL.
pub fn put_cstr(at: u32, size: u32, s: &str) -> u32 {
    if at == 0 || size == 0 {
        return 0;
    }
    let b: Vec<u8> = s.chars().map(|c| if (c as u32) < 256 { c as u8 } else { b'?' }).collect();
    let n = b.len().min(size as usize - 1);
    unsafe {
        mem::write(at, &b[..n]);
        mem::write(at + n as u32, &[0]);
    }
    n as u32
}

/// Copies a host string into guest memory of its own (the heap); where.
pub fn new_cstr(s: &str) -> u32 {
    let at = heap::alloc(s.len() as u32 + 1);
    put_cstr(at, s.len() as u32 + 1, s);
    at
}

/// What leaving the game does instead of ending the process (a host that
/// runs the game in its own process: the launcher), set once.
static ON_EXIT: OnceLock<fn(i32)> = OnceLock::new();

pub fn on_exit(f: fn(i32)) {
    let _ = ON_EXIT.set(f);
}

/// The game leaves (`ExitProcess`, `exit`): the host's way, else the
/// process ends.
pub fn exit(code: i32) -> ! {
    d3d8::settle();
    if let Some(f) = ON_EXIT.get() {
        f(code);
    }
    std::process::exit(code)
}

pub fn set_last_error(e: u32) {
    let teb = thread::teb();
    if teb != 0 {
        unsafe { mem::write_u32(teb + 0x34, e) }
    }
}

pub fn last_error() -> u32 {
    unsafe { mem::read_u32(thread::teb() + 0x34) }
}

pub use kernel32::set_command_line;

pub const ERROR_FILE_NOT_FOUND: u32 = 2;
pub const ERROR_PATH_NOT_FOUND: u32 = 3;
pub const ERROR_INVALID_HANDLE: u32 = 6;
pub const ERROR_NO_MORE_FILES: u32 = 18;
pub const ERROR_ALREADY_EXISTS: u32 = 183;
pub const INVALID: u64 = 0xFFFF_FFFF;
