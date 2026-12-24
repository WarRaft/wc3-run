//! Storm.dll without its code: its .text int3 all over but for the jumps
//! into what's ours, its DllMain ours too. What's still of the file: its
//! headers and exports (the imports of it bound to its addresses), its
//! .rdata and .data (its strings, its state, where ours read and write
//! them), its import table.
//!
//! Its code stays where something needs it (`needed`): `WC3RUN_STORM=1`,
//! the checks against it (WC3RUN_SELFTEST, WC3RUN_SHADOW), its functions
//! asked for (WC3RUN_ORIGINAL, one of its names in WC3RUN_SKIP), a mod's
//! DLLs (they hook and import what they like of it), Storm run alone as
//! the reference reader (`crate::storm`), a build other than 1.26a's.
//!
//! Something of Storm not ours that's called (an export neither Game.dll,
//! War3.exe nor worldedit.exe imports): its int3 stops the game, the crash
//! report naming the place and who called.

use super::{Replacement, sreg};
use crate::cpu::{Call, Cpu};
use crate::{hook, mem};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

const BASE: u32 = 0x1500_0000;
const DATA: u32 = 0x1504_9000;
const DATA_END: u32 = 0x1505_91C8;

/// Kept whatever the environment says (`keep`).
static KEPT: AtomicBool = AtomicBool::new(false);
static GONE: AtomicBool = AtomicBool::new(false);

/// Storm's code left in: Storm itself is what's run (`crate::storm`).
pub fn keep() {
    KEPT.store(true, Ordering::Relaxed);
}

/// Whether Storm runs without its code (once it's loaded).
pub fn gone() -> bool {
    GONE.load(Ordering::Relaxed)
}

fn set(name: &str) -> bool {
    std::env::var(name).is_ok_and(|v| !v.is_empty() && v != "0")
}

/// Why Storm's code is needed, if it is.
fn needed(ours: &[Replacement]) -> Option<String> {
    if KEPT.load(Ordering::Relaxed) {
        return Some("Storm itself is run".into());
    }
    if let Some(v) = ["WC3RUN_STORM", "WC3RUN_SELFTEST", "WC3RUN_SHADOW", "WC3RUN_ORIGINAL"].into_iter().find(|v| set(v)) {
        return Some(format!("{v} is set"));
    }
    if let Ok(skip) = std::env::var("WC3RUN_SKIP")
        && let Some(r) = ours.iter().find(|r| skip.split(',').any(|n| n.trim() == r.name))
    {
        return Some(format!("WC3RUN_SKIP has {}", r.name));
    }
    if crate::mods::on() {
        return Some("a mod's DLLs".into());
    }
    ours.iter().find(|r| unsafe { mem::slice(r.at, r.starts.len() as u32) } != r.starts).map(|r| format!("another build: not the bytes known at {}", r.name))
}

/// Storm just mapped and bound, its DllMain not run: its code taken out
/// and ours put in, its DllMain done. False: its code needed, all left as
/// it is.
pub fn start(cpu: &mut dyn Cpu, base: u32, at_start: bool) -> Result<bool, String> {
    let pe = base + unsafe { mem::read_u32(base + 0x3c) };
    let first = pe + 0x18 + unsafe { mem::read_u16(pe + 0x14) } as u32;
    let (va, len) = unsafe { (mem::read_u32(first + 12), mem::read_u32(first + 8)) };
    let (from, to) = (base + va, base + va + len);
    if base != BASE {
        log::info!("Storm's code left in: not at its place ({base:#x})");
        return Ok(false);
    }
    let ours: Vec<Replacement> = super::all().into_iter().filter(|r| (from..to).contains(&r.at)).collect();
    let why = needed(&ours).or_else(|| (!at_start).then(|| "loaded later than the start".into()));
    if let Some(why) = why {
        log::info!("Storm's code left in: {why}");
        if set("WC3RUN_SELFTEST") && at_start {
            check(cpu, base)?;
        }
        return Ok(false);
    }
    unsafe { mem::write(from, &vec![0xCCu8; len as usize]) };
    for r in &ours {
        assert!(!r.eax, "{}: takes EAX", r.name);
        hook::replace(cpu, r.at, r.pop, super::noted(r)).map_err(|e| format!("{}: {e}", r.name))?;
    }
    attach(cpu, base);
    GONE.store(true, Ordering::Relaxed);
    log::info!("Storm.dll without its code: {} functions ours", ours.len());
    Ok(true)
}

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

fn import(cpu: &mut dyn Cpu, slot: u32, args: &[u32]) -> u32 {
    cpu.call(rd(slot), args)
}

const INIT_LOCK: u32 = 0x1504_10FC;
const CREATE_EVENT: u32 = 0x1504_11E0;
const SET_FILTER: u32 = 0x1504_11BC;

/// Storm's locks: SLog's four lists' and folder's (0x15023800), then its
/// objects' (its constructors, 0x1504142c on, in their order).
const LOCKS: [u32; 14] = [
    0x1505_52A8, 0x1505_52C0, 0x1505_52D8, 0x1505_52F0, 0x1505_527C, 0x1504_BACC, 0x1504_BB08, 0x1504_BB2C, 0x1504_C2BC, 0x1504_C420, 0x1504_C438, 0x1504_C8A0, 0x1505_75BC,
    0x1505_7770,
];

/// Its lists with nothing in them (`TSList`'s end mark: the complement of
/// the link's address, 4 before it).
const LISTS: [u32; 21] = [
    0x1504_9474, 0x1504_9480, 0x1504_9544, 0x1504_9560, 0x1504_956C, 0x1504_95B8, 0x1504_95F4, 0x1504_960C, 0x1504_9618, 0x1504_9624, 0x1504_9630, 0x1504_963C, 0x1504_9774, 0x1504_9790,
    0x1504_9818, 0x1504_993C, 0x1504_9948, 0x1504_9954, 0x1504_9960, 0x1504_9BD4, 0x1504_9CEC,
];

/// SMem's (0x15025030): its lists' locks, its flags read from the registry
/// ("Internal"), its words made 1, the last one that it's set up.
const HEAP_LOCKS: u32 = 0x1505_5780;
const HEAP_FLAGS: [(u32, u32); 3] = [(0x1504_35EC, 0x1505_577C), (0x1504_3C0C, 0x1505_5774), (0x1504_3BFC, 0x1505_5770)];
const HEAP_ONES: [u32; 3] = [0x1505_76FC, 0x1505_7714, 0x1505_536C];
const INTERNAL: u32 = 0x1504_2DE8;

const LOGS_READY: u32 = 0x1505_5170;
/// SFile's event, and a word of its thread's.
const FILE_EVENT: u32 = 0x1504_C89C;
const FILE_THREAD: u32 = 0x1504_C8B8;
/// The tables (`TSHashTable`): each with its vtable.
const TABLES: [(u32, u32); 3] = [(0x1504_C874, 0x1504_38F8), (0x1505_7720, 0x1504_3E6C), (0x1505_8E4C, 0x1504_4758)];
/// SRgn's: its free records' list, and the number its handles start from.
const REGIONS: u32 = 0x1505_7720;
const REGION_KEY: u32 = 0x1505_7768;
const FRACTIONS: u32 = 0x1505_77D0;
const NO_MINIDUMPS: u32 = 0x1504_C194;
const ERRORS_ON: u32 = 0x1505_7700;
const ENDING: u32 = 0x1504_C004;
const INSTANCE: u32 = 0x1505_8E34;
const FILTER_BEFORE: u32 = 0x1505_8E38;

/// A list of a linked record's (`offset` its link's), nothing in it.
fn list(at: u32, offset: u32) {
    wr(at, offset);
    wr(at + 4, at + 4);
    wr(at + 8, !(at + 4));
}

/// Storm's DllMain (0x15033610) as the process starts: SLog's locks,
/// SMem set up, its objects' constructors, then its own (0x15035910): the module, its
/// filter of exceptions nothing handles (ours), whether crash reports
/// have minidumps ("Internal", "No Minidumps" in the registry), the
/// numbers SStrToFloat reads a fraction by. Not done, as nothing of ours
/// reads it: the C runtime's words (its state, the stack cookie, atexit's
/// table: Storm is never unloaded).
fn attach(cpu: &mut dyn Cpu, base: u32) {
    for at in LOCKS.into_iter().chain((0..0x100).map(|i| HEAP_LOCKS + 0x18 * i)) {
        import(cpu, INIT_LOCK, &[at]);
    }
    wr(LOGS_READY, 1);
    for (name, at) in HEAP_FLAGS {
        cpu.call(sreg::LOAD_VALUE.at, &[INTERNAL, name, 0, at]);
    }
    for at in HEAP_ONES {
        wr(at, 1);
    }
    for at in LISTS {
        wr(at + 4, !at);
    }
    for (at, vtable) in TABLES {
        wr(at, vtable);
        list(at + 4, 0xC);
        for o in [0x10, 0x14, 0x18, 0x1C, 0x20] {
            wr(at + o, 0);
        }
        wr(at + 0x24, u32::MAX);
    }
    let e = import(cpu, CREATE_EVENT, &[0, 0, 0, 0]);
    wr(FILE_EVENT, e);
    wr(FILE_THREAD, 0);
    list(REGIONS + 0x28, 4);
    wr(REGIONS + 0x34, 0x10);
    wr(REGIONS + 0x38, 0x10);
    wr(REGIONS + 0x3C, REGIONS + 0x3C);
    wr(REGIONS + 0x40, !(REGIONS + 0x3C));
    wr(REGION_KEY, !REGIONS & 0x0FFF_FFFF);
    wr(REGION_KEY + 4, 0);
    wr(INSTANCE, base);
    let f = first_filter_at(cpu);
    let before = import(cpu, SET_FILTER, &[f]);
    wr(FILTER_BEFORE, before);
    for (i, v) in fractions().into_iter().enumerate() {
        unsafe { mem::write(FRACTIONS + 8 * i as u32, &v.to_le_bytes()) };
    }
    wr(ERRORS_ON, 1);
    cpu.call(sreg::LOAD_VALUE.at, &[INTERNAL, 0x1504_3338, 0, NO_MINIDUMPS]);
}

/// SStrToFloat's (0x15034f80): 0 to 9 times ten to -1, then to -2, ... -20,
/// as Storm's x87 made them (53 bits, as the process starts): ten's power
/// by squarings, one over it, times the digit.
fn fractions() -> Vec<f64> {
    (1..=20u32)
        .flat_map(|e| {
            let (mut p, mut base, mut k) = (1f64, 10f64, e);
            loop {
                if k & 1 != 0 {
                    p *= base;
                }
                k >>= 1;
                if k == 0 {
                    break;
                }
                base *= base;
            }
            (0..10).map(move |digit| 1.0 / p * digit as f64)
        })
        .collect()
}

/// The filter DllMain sets (0x15035880), till SErrCatchUnhandledExceptions
/// sets the other: SErr told the process is ending (0x15015800), every
/// log flushed, the filter before it called; 0.
fn first_filter(c: &mut Call) -> u64 {
    wr(ENDING, 1);
    super::slog::flush_all(c.cpu);
    let before = rd(FILTER_BEFORE);
    if before != 0 {
        c.cpu.call(before, &[c.arg(0)]);
    }
    0
}

fn first_filter_at(cpu: &mut dyn Cpu) -> u32 {
    static AT: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *AT.get_or_init(|| cpu.thunk(4, Arc::new(first_filter)).expect("Storm's first filter"))
}

/// Our DllMain against Storm's (WC3RUN_SELFTEST), before the game's: ours
/// on the data as mapped, the data put back; Storm's own left to run after
/// it (`check_after`).
fn check(cpu: &mut dyn Cpu, base: u32) -> Result<(), String> {
    let mapped = unsafe { mem::slice(DATA, DATA_END - DATA) }.to_vec();
    attach(cpu, base);
    import(cpu, SET_FILTER, &[rd(FILTER_BEFORE)]);
    let ours = unsafe { mem::slice(DATA, DATA_END - DATA) }.to_vec();
    unsafe { mem::write(DATA, &mapped) };
    *OURS.lock().unwrap() = ours;
    Ok(())
}

static OURS: std::sync::Mutex<Vec<u8>> = std::sync::Mutex::new(Vec::new());

/// After Storm's own DllMain: its data as ours left it, but for what ours
/// leaves (`attach`), handles, the filter and what's inside a lock.
pub fn check_after() {
    let ours = std::mem::take(&mut *OURS.lock().unwrap());
    if ours.is_empty() {
        return;
    }
    let left = |at: u32| {
        LOCKS.iter().any(|l| (*l..l + 0x18).contains(&at))
            || (HEAP_LOCKS..HEAP_LOCKS + 0x1800).contains(&at)
            || [FILE_EVENT, FILTER_BEFORE].contains(&at)
            // The cookie and its complement, DllMain's reason; the C
            // runtime's.
            || [0x1504_9CF8, 0x1504_9CFC, 0x1504_9D20, 0x1505_8E74].contains(&at)
            || (0x1505_91A8..DATA_END).contains(&at)
    };
    let theirs = unsafe { mem::slice(DATA, DATA_END - DATA) };
    let word = |b: &[u8], i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
    let (mut same, mut differ) = (0, Vec::new());
    for i in (0..ours.len()).step_by(4) {
        let at = DATA + i as u32;
        let (t, o) = (word(theirs, i), word(&ours, i));
        if t == o {
            same += 1;
        } else if !left(at) {
            differ.push(format!("[{at:#x}] Storm's {t:#x}, ours {o:#x}"));
        }
    }
    if differ.is_empty() {
        log::info!("Storm's DllMain: the same as the original on {same} words");
    } else {
        log::error!("Storm's DllMain: differs from the original: {} words: {}", differ.len(), differ[..differ.len().min(20)].join("; "));
    }
}
