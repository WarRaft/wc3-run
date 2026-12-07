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
pub mod os;
pub mod pe;
pub mod storm;
pub mod symbols;
pub mod win;

use std::path::Path;

/// The game (`War3.exe`, its arguments) run on this thread, the process's
/// main one (macOS wants its events there): `cpu` made first of all
/// ([`cpu::new`], before AppKit maps into the low 4 GB). Returns when the
/// game's entry does; the game's own exit ends the process unless the
/// host says otherwise ([`win::on_exit`]). A host that shows the game in a
/// view of its own says which first ([`win::host::embed`], macOS).
pub fn play(cpu: &mut cpu::Backend, exe: &Path, args: &[String]) -> Result<(), String> {
    use cpu::Cpu;
    win::host::init()?;
    win::thread::main_thread(cpu).map_err(|e| e.to_string())?;
    // A bare `War3.exe`: its parent is "", the current folder.
    let dir = exe.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    win::fs::set_game(dir);
    win::set_command_line(args);
    loader::add_dir(dir);
    let name = exe.file_name().ok_or("no file name")?.to_string_lossy();
    let base = loader::load(cpu, &name, true)?.ok_or(format!("{} not found", exe.display()))?;
    win::thread::set_image_base(base);
    let entry = loader::entry(base).filter(|&e| e != 0).ok_or("no entry point")?;
    log::info!("running {name} from {}", loader::describe(entry));
    let code = cpu.call(entry, &[]);
    log::info!("{name} returned {code:#x}");
    Ok(())
}
