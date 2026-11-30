//! `wc3-run <War3.exe> [args]`: the game run in the host.

use wc3_run::cpu;
use wc3_run::{loader, win};

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(exe) = args.first() else {
        eprintln!("usage: wc3-run <path to War3.exe> [the game's arguments]");
        std::process::exit(2);
    };
    if let Err(e) = run(std::path::Path::new(exe), &args[1..]) {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn run(exe: &std::path::Path, args: &[String]) -> Result<(), String> {
    // The guest's memory first: AppKit (winit) maps into the low 4 GB.
    let mut cpu = cpu::new().map_err(|e| e.to_string())?;
    win::host::init()?;
    win::thread::main_thread(&mut cpu).map_err(|e| e.to_string())?;
    let dir = exe.parent().unwrap_or(std::path::Path::new("."));
    win::fs::set_game(dir);
    win::set_command_line(args);
    loader::add_dir(dir);
    let name = exe.file_name().ok_or("no file name")?.to_string_lossy();
    let base = loader::load(&mut cpu, &name, true)?.ok_or(format!("{} not found", exe.display()))?;
    win::thread::set_image_base(base);
    let entry = loader::entry(base).filter(|&e| e != 0).ok_or("no entry point")?;
    log::info!("running {name} from {}", loader::describe(entry));
    let code = wc3_run::cpu::Cpu::call(&mut cpu, entry, &[]);
    log::info!("{name} returned {code:#x}");
    Ok(())
}
