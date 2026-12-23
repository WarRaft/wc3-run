//! What UjAPI's DLLs (a mod's, `../UjAPI`: MSVC's, their C runtime in
//! them) import of Windows: every function there (nothing checked without
//! them). `WC3_UJAPI`: their folder, else the usual one.

use std::collections::BTreeSet;
use std::path::Path;
use wc3_run::cpu::{self, Cpu};
use wc3_run::{pe, win};

/// Another part's: exceptions.
const EXCEPTIONS: [&str; 3] = ["RaiseException", "RtlUnwind", "SetUnhandledExceptionFilter"];

/// A file's imports: DLL, function (`#ordinal`).
fn imports(file: &[u8]) -> Vec<(String, String)> {
    let pe = pe::parse(file).unwrap();
    let at = |rva: u32| {
        let s = pe.sections.iter().find(|s| rva >= s.va && rva - s.va < s.raw_size).expect("an address in a section");
        (s.raw + rva - s.va) as usize
    };
    let u32_at = |o: usize| u32::from_le_bytes(file[o..o + 4].try_into().unwrap());
    let text = |o: usize| String::from_utf8_lossy(&file[o..o + file[o..].iter().position(|&b| b == 0).unwrap()]).to_string();
    let mut out = Vec::new();
    let mut d = at(pe.dirs[pe::DIR_IMPORT].0);
    while u32_at(d + 12) != 0 {
        let dll = text(at(u32_at(d + 12))).to_ascii_lowercase();
        let mut t = at(if u32_at(d) != 0 { u32_at(d) } else { u32_at(d + 16) });
        while u32_at(t) != 0 {
            let e = u32_at(t);
            out.push((dll.clone(), if e & 0x8000_0000 != 0 { format!("#{}", e & 0xFFFF) } else { text(at(e) + 2) }));
            t += 4;
        }
        d += 20;
    }
    out
}

#[test]
fn every_import_is_there() {
    let dir = std::env::var("WC3_UJAPI").unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../UjAPI/UjAPIFiles").into());
    if !Path::new(&dir).join("UjAPI.dll").is_file() {
        eprintln!("no UjAPI.dll in {dir}: nothing checked");
        return;
    }
    let mut cpu = cpu::new().unwrap();
    win::thread::main_thread(&mut cpu).unwrap();
    let cpu: &mut dyn Cpu = &mut cpu;
    let (mut all, mut missing) = (BTreeSet::new(), BTreeSet::new());
    for f in ["UjAPI.dll", "Modules/AngelScript.dll", "Modules/UnlockMapSize.dll", "Modules/MultiWindow.dll", "Modules/FastMenu.dll"] {
        let Ok(b) = std::fs::read(Path::new(&dir).join(f)) else {
            eprintln!("no {f}: not checked");
            continue;
        };
        for (dll, name) in imports(&b) {
            assert!(win::is_system(&dll), "{f} imports {dll}, which isn't a system one we have");
            if win::import_if_any(cpu, &dll, &name).is_none() && !EXCEPTIONS.contains(&name.as_str()) {
                missing.insert(format!("{dll}!{name} ({f})"));
            }
            all.insert(format!("{dll}!{name}"));
        }
    }
    eprintln!("{} functions", all.len());
    assert!(all.len() > 100);
    assert!(missing.is_empty(), "not there: {missing:#?}");
}
