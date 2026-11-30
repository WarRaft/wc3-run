//! `wc3-run <War3.exe>`: the game run in the host.

use wc3_run::cpu::{self, Cpu};
use wc3_run::{loader, win};

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let Some(exe) = std::env::args().nth(1) else {
        eprintln!("usage: wc3-run <path to War3.exe>");
        std::process::exit(2);
    };
    let exe = std::path::Path::new(&exe);
    if let Err(e) = run(exe) {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn run(exe: &std::path::Path) -> Result<(), String> {
    let mut cpu = cpu::new().map_err(|e| e.to_string())?;
    let teb = win::main_thread(&mut cpu).map_err(|e| e.to_string())?;
    loader::add_dir(exe.parent().unwrap_or(std::path::Path::new(".")));
    let name = exe.file_name().ok_or("no file name")?.to_string_lossy();
    let base = loader::load(&mut cpu, &name)?.ok_or(format!("{} not found", exe.display()))?;
    win::set_image_base(teb, base);
    let entry = loader::entry(base).filter(|&e| e != 0).ok_or("no entry point")?;
    log::info!("running {name} from {}", loader::describe(entry));
    let code = cpu.call(entry, &[]);
    log::info!("{name} returned {code:#x}");
    Ok(())
}
