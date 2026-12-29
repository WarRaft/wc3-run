//! Runs the original Warcraft III 1.26 (`Game.dll`, 32-bit x86) in a Rust
//! host, replacing it a function at a time. See the README.

// The emulator's state is tuples of the game's own (statistics, a hook's
// address, bytes and function): named once each, they read best as they are.
#![allow(clippy::type_complexity)]

pub mod contract;
pub mod cpu;
pub mod crash;
pub mod fonts;
pub mod game;
pub mod gl;
pub mod hook;
pub mod inventory;
pub mod jass;
pub mod loader;
pub mod mem;
pub mod mods;
pub mod os;
pub mod pe;
pub mod storm;
pub mod symbols;
mod ujapi_fixes;
pub mod user;
pub mod win;

use std::path::{Path, PathBuf};

/// The game run on this thread, the process's main one (macOS wants its
/// events there): `game` its folder (or a file in it: `War3.exe`, there or
/// not), `args` its arguments; `cpu` made first of all ([`cpu::new`],
/// before AppKit maps into the low 4 GB). It ends as the game's own exit
/// does: the process, unless the host says otherwise ([`win::on_exit`]). A
/// host that shows the game in a view of its own says which first
/// ([`win::host::embed`], macOS).
///
/// Of the game's programs only `Game.dll` runs (`Storm.dll` where
/// its file is asked for: `game::sstart`). War3.exe
/// (1.26a, +0x11e0) only writes its folder to the registry (nothing of the
/// game's reads it), registers the movies' codec (blizzard.ax) and calls
/// `Game.dll`'s `GameMain` with its handle: done here, so it isn't needed.
/// `-loadfile` of a map outside the game's folder (a host's path: the
/// game starts only maps it finds in its own folder, and a path with
/// spaces is no one argument on its command line): the game given
/// `Maps\wc3run-loadfile.<ext>`, which is that file (`win::fs::alias`;
/// nothing written in the game's folder).
fn map_outside(game: &Path, args: &[String]) -> Vec<String> {
    let mut args = args.to_vec();
    let Some(i) = args.iter().position(|a| a.eq_ignore_ascii_case("-loadfile")) else { return args };
    let Some(p) = args.get(i + 1).map(PathBuf::from) else { return args };
    let ext = p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let inside = std::fs::canonicalize(&p).ok().zip(std::fs::canonicalize(game).ok()).is_some_and(|(p, g)| p.starts_with(g));
    if !p.is_absolute() || !p.is_file() || inside || !matches!(ext.as_str(), "w3x" | "w3m") {
        return args;
    }
    let name = format!("Maps\\wc3run-loadfile.{ext}");
    win::fs::alias(&name, p.clone());
    log::info!("-loadfile {}: given to the game as {name}", p.display());
    args[i + 1] = name;
    args
}

pub fn play(cpu: &mut cpu::Backend, game: &Path, args: &[String]) -> Result<(), String> {
    use cpu::Cpu;
    let args = &win::host::window_args(args)?;
    // As the game: `-window` a window, else the whole screen.
    win::host::set_fullscreen(!args.iter().any(|a| a.eq_ignore_ascii_case("-window")));
    win::host::init()?;
    win::thread::main_thread(cpu).map_err(|e| e.to_string())?;
    // A bare `War3.exe`: its parent is "", the current folder.
    let dir = if game.is_dir() { game } else { game.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new(".")) };
    win::fs::set_game(dir);
    let args = map_outside(dir, &mods::take(args));
    win::set_command_line(&args);
    loader::add_dir(dir);
    win::thread::set_image_base(loader::program(dir)?);
    let none = |name: &str| format!("no {name} in {}", dir.display());
    // As War3.exe's imports first, then Game.dll by LoadLibrary: what
    // their `DllMain`s are told differs.
    let storm = loader::load(cpu, "storm.dll", true)?.ok_or_else(|| none("Storm.dll"))?;
    if let Some(start) = loader::export(storm, "#463") {
        cpu.call(start, &[]);
    }
    let base = loader::load(cpu, "game.dll", false)?.ok_or_else(|| none("Game.dll"))?;
    // Ours in place of the game's functions are written for its addresses.
    for (name, at, is) in [("Storm.dll", 0x1500_0000, storm), ("Game.dll", 0x6F00_0000, base)] {
        if is != at {
            let e = format!("{name} must be at {at:#x}, which something else in this process has taken (an overlay, an antivirus?): it's at {is:#x}");
            log::error!("{e}");
            return Err(e);
        }
    }
    mods::load(cpu)?;
    let main = loader::export(base, "GameMain").ok_or("Game.dll has no GameMain")?;
    log::info!("running GameMain from {}", loader::describe(main));
    let code = cpu.call(main, &[base]);
    log::info!("GameMain returned {code:#x}");
    win::exit(code as i32)
}
