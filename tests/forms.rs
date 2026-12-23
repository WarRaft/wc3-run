//! The emulator against the processor, form by form (`cpu::forms`): every
//! form of instruction Game.dll's and Storm.dll's code has (the game's
//! folder `WC3_GAME`, else the usual one; without it nothing is checked),
//! UjAPI.dll's and its AngelScript.dll's (a mod's built with SSE2; the
//! folder `UJAPI`, else the usual one), and every form of MMX, SSE and SSE2.
//! Run on an Intel Mac (compat32 natively; under Rosetta 2 it's checked
//! against Rosetta's x87). `WC3_FORMS_CASES`: the cases an instruction
//! (64).

#![cfg(target_os = "macos")]

use iced_x86::Code;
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

/// `pieces` checked: the forms differing none (but `known`, only said),
/// those the emulator doesn't know said (and given).
fn check(name: &str, pieces: &[(u32, Vec<u8>)], known: &[Code]) -> Vec<Code> {
    // One at a time: they share the process's guest.
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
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
    let (mut run, mut unknown, mut differing, mut unrun) = (0u32, Vec::new(), Vec::new(), Vec::new());
    for f in &result {
        run += f.run;
        if f.panicked {
            unknown.push((f.code, f.count));
        } else if f.differing > 0 {
            let said = format!("{:?} ({} in the code): {} of {} differ\n  {}", f.code, f.count, f.differing, f.run, f.first.as_deref().unwrap_or(""));
            if known.contains(&f.code) {
                eprintln!("{name}: known to: {said}");
            } else {
                differing.push(said);
            }
        } else if f.run == 0 {
            unrun.push(f.code);
        }
    }
    eprintln!("{name}: {} forms, {run} cases", result.len());
    if !unknown.is_empty() {
        eprintln!("{name}: forms the emulator doesn't know ({}): {unknown:?}", unknown.len());
    }
    if !unrun.is_empty() {
        eprintln!("{name}: forms no case of which could be run ({}): {unrun:?}", unrun.len());
    }
    for d in &differing {
        eprintln!("{d}");
    }
    assert!(differing.is_empty(), "{name}: {} forms differ", differing.len());
    unknown.into_iter().map(|u| u.0).collect()
}

/// The code of a folder's modules (none: one isn't there).
fn modules(folder: &str, names: &[&str]) -> Option<Vec<(u32, Vec<u8>)>> {
    let mut pieces = Vec::new();
    for name in names {
        match std::fs::read(std::path::Path::new(folder).join(name)) {
            Ok(dll) => pieces.extend(code(&dll)),
            Err(e) => {
                eprintln!("forms: no {name} in {folder} ({e}): not checked");
                return None;
            }
        }
    }
    Some(pieces)
}

#[test]
fn forms_as_the_processor() {
    let game = std::env::var("WC3_GAME").unwrap_or_else(|_| "/Volumes/TrascendSSD/Warcraft III (Vanilla)/Warcraft III 1.26a Full (EN)".into());
    let Some(pieces) = modules(&game, &["game.dll", "Storm.dll"]) else { return };
    check("the game", &pieces, &[]);
}

#[test]
fn ujapi_forms_as_the_processor() {
    let folder = std::env::var("UJAPI").unwrap_or_else(|_| "/Volumes/TrascendSSD/Work/UjAPI/UjAPIFiles".into());
    let Some(pieces) = modules(&folder, &["UjAPI.dll", "Modules/AngelScript.dll"]) else { return };
    // The x87's functions of the C runtime's math (where it isn't SSE2's),
    // by the host's libm on doubles (`emu/fpu.rs`): last bits, arguments
    // out of their range and the stack's faults aren't the processor's.
    let x87 = [Code::F2xm1, Code::Fyl2x, Code::Fyl2xp1, Code::Fptan, Code::Fpatan, Code::Fsin, Code::Fcos, Code::Fsincos, Code::Fprem, Code::Fprem1, Code::Fscale];
    check("UjAPI", &pieces, &x87);
}

#[test]
fn simd_forms_as_the_processor() {
    let unknown = check("MMX, SSE and SSE2", &[(0x1000_0000, forms::simd())], &[]);
    assert!(unknown.is_empty(), "{unknown:?}");
}
