//! The emulator against the processor, form by form (`cpu::forms`): every
//! form of instruction Game.dll's and Storm.dll's code has (the game's
//! folder `WC3_GAME`, else the usual one; without it nothing is checked).
//! Run on an Intel Mac (compat32 natively; under Rosetta 2 it's checked
//! against Rosetta's x87). `WC3_FORMS_CASES`: the cases an instruction
//! (64).

#![cfg(target_os = "macos")]

use wc3_run::cpu::{self, forms};
use wc3_run::win;

/// The executable sections of a DLL: their addresses (at its preferred
/// base) and bytes.
fn code(dll: &[u8]) -> Vec<(u32, Vec<u8>)> {
    let r16 = |o: usize| u16::from_le_bytes([dll[o], dll[o + 1]]) as usize;
    let r32 = |o: usize| u32::from_le_bytes(dll[o..o + 4].try_into().unwrap());
    let pe = r32(0x3c) as usize;
    let base = r32(pe + 52);
    let (sections, opt) = (r16(pe + 6), r16(pe + 20));
    (0..sections)
        .map(|k| pe + 24 + opt + 40 * k)
        .filter(|&h| r32(h + 36) & 0x2000_0000 != 0)
        .map(|h| {
            let (va, size, raw) = (r32(h + 12), r32(h + 16) as usize, r32(h + 20) as usize);
            (base + va, dll[raw..(raw + size).min(dll.len())].to_vec())
        })
        .collect()
}

#[test]
fn forms_as_the_processor() {
    let game = std::env::var("WC3_GAME").unwrap_or_else(|_| "/Volumes/TrascendSSD/Warcraft III (Vanilla)/Warcraft III 1.26a Full (EN)".into());
    let mut pieces = Vec::new();
    for name in ["game.dll", "Storm.dll"] {
        match std::fs::read(std::path::Path::new(&game).join(name)) {
            Ok(dll) => pieces.extend(code(&dll)),
            Err(e) => {
                eprintln!("forms: no {name} in {game} ({e}): not checked");
                return;
            }
        }
    }
    let cases = std::env::var("WC3_FORMS_CASES").ok().and_then(|v| v.parse().ok()).unwrap_or(64);
    // The processor's side natively (compat32): the default backend is the
    // emulator, which would be checked against itself. Its own process: no
    // thread reads the environment yet.
    unsafe { std::env::set_var("WC3RUN_CPU", "compat32") };
    let mut cpu = cpu::new().unwrap();
    assert!(!cpu::emulated());
    win::thread::main_thread(&mut cpu).unwrap();
    let code: Vec<(u32, &[u8])> = pieces.iter().map(|(a, b)| (*a, b.as_slice())).collect();
    let result = forms::check(&mut cpu, &code, cases, 0x9E37_79B9_7F4A_7C15);
    let (mut run, mut unknown, mut differing) = (0u32, Vec::new(), Vec::new());
    for f in &result {
        run += f.run;
        if f.panicked {
            unknown.push(format!("{:?} ({})", f.code, f.count));
        } else if f.differing > 0 {
            differing.push(format!("{:?} ({} in the code): {} of {} differ\n  {}", f.code, f.count, f.differing, f.run, f.first.as_deref().unwrap_or("")));
        }
    }
    eprintln!("forms: {} forms, {run} cases", result.len());
    if !unknown.is_empty() {
        eprintln!("forms the emulator doesn't know ({}): {}", unknown.len(), unknown.join(", "));
    }
    for d in &differing {
        eprintln!("{d}");
    }
    assert!(differing.is_empty(), "{} forms differ", differing.len());
}
