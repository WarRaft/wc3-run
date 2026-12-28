//! The game without Storm.dll: its file isn't read, a module of ours is at
//! its place (`image`). Its exports are at Storm's addresses, a jump into
//! ours at each function that's ours and int3 all over else; its strings,
//! tables and data as they start are `storm_image`'s, at Storm's addresses
//! too (ours keep its state there); its DllMain is ours (`attach`).
//!
//! The file itself is loaded where something needs its code (`needed`):
//! `WC3RUN_STORM=1`, the checks against it (WC3RUN_SELFTEST,
//! WC3RUN_SHADOW), its functions asked for (WC3RUN_ORIGINAL, one of its
//! names in WC3RUN_SKIP), a mod's DLLs (they hook and import what they
//! like of it), Storm run alone as the reference reader (`crate::storm`),
//! a Game.dll other than 1.26a's.
//!
//! Something of Storm not ours that's called (an export neither Game.dll,
//! War3.exe nor worldedit.exe imports): its int3 stops the game, the crash
//! report naming the place and who called. What `storm_image` hasn't of its
//! .rdata is 0xCC too.

use super::{Replacement, sreg, storm_image};
use crate::cpu::{Call, Cpu};
use crate::{hook, mem, win};
use std::collections::HashMap;
use std::io::Read;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

const BASE: u32 = 0x1500_0000;
const SIZE: u32 = 0x6_1000;
const CODE: std::ops::Range<u32> = 0x1500_1000..0x1504_1000;
/// Its resources (one: the weak signature's key).
const RESOURCES: u32 = 0x1505_A000;
const DATA: u32 = 0x1504_9000;
const DATA_END: u32 = 0x1505_91C8;

/// Kept whatever the environment says (`keep`).
static KEPT: AtomicBool = AtomicBool::new(false);
static GONE: AtomicBool = AtomicBool::new(false);

/// Storm's code left in: Storm itself is what's run (`crate::storm`).
pub fn keep() {
    KEPT.store(true, Ordering::Relaxed);
}

/// Whether the game runs without Storm.dll (once it would be loaded).
pub fn gone() -> bool {
    GONE.load(Ordering::Relaxed)
}

fn set(name: &str) -> bool {
    std::env::var(name).is_ok_and(|v| !v.is_empty() && v != "0")
}

/// Why Storm's file is needed, if it is; the game's folders `dirs`.
fn needed(ours: &[Replacement], dirs: &[PathBuf]) -> Option<String> {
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
    (game_built(dirs) != Some(GAME_1_26A)).then(|| "Game.dll isn't 1.26a's".into())
}

/// When 1.26a's Game.dll was built (its PE header's TimeDateStamp).
const GAME_1_26A: u32 = 0x4D83_BB00;

/// The TimeDateStamp of the Game.dll in the game's folders.
fn game_built(dirs: &[PathBuf]) -> Option<u32> {
    let path = crate::loader::file_in(dirs, "game.dll")?;
    let mut head = Vec::new();
    std::fs::File::open(path).ok()?.take(0x1000).read_to_end(&mut head).ok()?;
    let word = |at: usize| head.get(at..at + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    word(word(0x3C)? as usize + 8)
}

/// Storm's functions that are ours.
fn ours() -> Vec<Replacement> {
    super::all(false).into_iter().filter(|r| CODE.contains(&r.at)).collect()
}

/// What the loader keeps of a module.
pub struct Image {
    pub base: u32,
    pub size: u32,
    pub ordinals: HashMap<u32, u32>,
}

/// The module in Storm.dll's place, its DllMain not run (`start`). None:
/// the file is needed.
pub fn image(cpu: &mut dyn Cpu, dirs: &[PathBuf]) -> Result<Option<Image>, String> {
    let ours = ours();
    if let Some(why) = needed(&ours, dirs) {
        log::info!("Storm.dll's file is used: {why}");
        return Ok(None);
    }
    if let Err(e) = mem::map_at(BASE, SIZE, true) {
        log::info!("Storm.dll's file is used: its place ({BASE:#x}) is taken: {e}");
        return Ok(None);
    }
    headers();
    unsafe { mem::write(CODE.start, &vec![0xCCu8; (DATA - CODE.start) as usize]) };
    for (at, bytes) in storm_image::PARTS {
        unsafe { mem::write(*at, bytes) };
    }
    for (slot, dll, name) in storm_image::IMPORTS {
        wr(*slot, win::import(cpu, dll, name).map_err(|e| format!("storm.dll: {dll}!{name}: {e}"))?);
    }
    resources();
    for r in &ours {
        assert!(!r.eax, "{}: takes EAX", r.name);
        hook::replace(cpu, r.at, r.pop, super::noted(r)).map_err(|e| format!("{}: {e}", r.name))?;
    }
    GONE.store(true, Ordering::Relaxed);
    log::info!("no Storm.dll: ours at {BASE:#x}, {} functions", ours.len());
    Ok(Some(Image { base: BASE, size: SIZE, ordinals: storm_image::EXPORTS.iter().map(|&(o, at)| (o as u32, at)).collect() }))
}

/// The module's headers: a DLL's, its sections, its resources.
fn headers() {
    const PE: u32 = BASE + 0x80;
    let sections = storm_image::SECTIONS;
    unsafe {
        mem::write(BASE, b"MZ");
        mem::write(PE, b"PE\0\0\x4C\x01");
        mem::write(PE + 6, &(sections.len() as u16).to_le_bytes());
    }
    wr(BASE + 0x3C, 0x80);
    // The optional header's size; a DLL, an executable image, 32 bits.
    wr(PE + 0x14, 0x2102_00E0);
    // PE32, its base, alignments, sizes, a window's program's, directories.
    for (at, v) in [(0x18, 0x10B), (0x34, BASE), (0x38, 0x1000), (0x3C, 0x1000), (0x50, SIZE), (0x54, 0x1000), (0x5C, 2), (0x74, 16)] {
        wr(PE + at, v);
    }
    wr(PE + 0x88, RESOURCES - BASE);
    wr(PE + 0x8C, 0x100);
    for (i, (name, at, size)) in sections.iter().enumerate() {
        let s = PE + 0xF8 + 0x28 * i as u32;
        unsafe { mem::write(s, name.as_bytes()) };
        wr(s + 8, *size);
        wr(s + 12, at - BASE);
        let kind = match *name {
            ".text" => 0x6000_0020,
            ".data" => 0xC000_0040,
            _ => 0x4000_0040,
        };
        wr(s + 0x24, kind);
    }
}

/// The resources' directory: the type 256, in it the key's name, in it the
/// language 0x409, its data.
fn resources() {
    const SUB: u32 = 0x8000_0000;
    let (kind, name, language, entry, text, key) = (0, 0x18, 0x30, 0x48, 0x58, 0x80);
    let dir = |at: u32, named: u32, id: u32, to: u32| {
        // How many by name, how many by number: one of them.
        wr(RESOURCES + at + 12, if named != 0 { 1 } else { 1 << 16 });
        wr(RESOURCES + at + 16, id);
        wr(RESOURCES + at + 20, to);
    };
    dir(kind, 0, 256, name | SUB);
    dir(name, 1, text | SUB, language | SUB);
    dir(language, 0, 0x409, entry);
    wr(RESOURCES + entry, RESOURCES - BASE + key);
    wr(RESOURCES + entry + 4, storm_image::KEY.len() as u32);
    let mut t = vec![storm_image::KEY_NAME.len() as u16];
    t.extend(storm_image::KEY_NAME.encode_utf16());
    let t: Vec<u8> = t.iter().flat_map(|c| c.to_le_bytes()).collect();
    unsafe {
        mem::write(RESOURCES + text, &t);
        mem::write(RESOURCES + key, storm_image::KEY);
    }
}

/// Storm's DllMain, if ours is to be done: true. False: its file is what's
/// loaded, its own DllMain to be called (ours checked against it with
/// WC3RUN_SELFTEST).
pub fn start(cpu: &mut dyn Cpu, base: u32, at_start: bool) -> Result<bool, String> {
    if gone() {
        attach(cpu, base);
        return Ok(true);
    }
    if set("WC3RUN_SELFTEST") && at_start && base == BASE {
        check_image(cpu);
        check(cpu, base)?;
    }
    Ok(false)
}

/// `storm_image` against the file as it's mapped: its parts, its exports,
/// the imports' slots, the key.
fn check_image(cpu: &mut dyn Cpu) {
    let mut differ = Vec::new();
    for (at, bytes) in storm_image::PARTS {
        if unsafe { mem::slice(*at, bytes.len() as u32) } != *bytes {
            differ.push(format!("{at:#x}"));
        }
    }
    for (o, at) in storm_image::EXPORTS {
        if crate::loader::export(BASE, &format!("#{o}")) != Some(*at) {
            differ.push(format!("#{o}"));
        }
    }
    for (slot, dll, name) in storm_image::IMPORTS {
        if win::import(cpu, dll, name).ok() != Some(rd(*slot)) {
            differ.push(format!("{dll}!{name}"));
        }
    }
    if win::resource::bytes(BASE, 256, storm_image::KEY_NAME) != Some(storm_image::KEY.to_vec()) {
        differ.push(storm_image::KEY_NAME.into());
    }
    if differ.is_empty() {
        log::info!("Storm's image: the same as the file in {} parts, {} exports, {} imports", storm_image::PARTS.len(), storm_image::EXPORTS.len(), storm_image::IMPORTS.len());
    } else {
        log::error!("Storm's image: differs from the file: {}", differ.join(", "));
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Every address of Storm's .rdata in src/game is in `storm_image`
    /// (else tools/storm_image.py is to be run again).
    #[test]
    fn storm_image_has_what_is_used() {
        let has = |a: u32| {
            storm_image::IMPORTS.iter().any(|(s, ..)| *s == a) || storm_image::PARTS.iter().any(|(at, b)| (*at..at + b.len() as u32).contains(&a))
        };
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/game");
        let mut missing = Vec::new();
        for f in std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()) {
            if f.extension().is_none_or(|e| e != "rs") || f.ends_with("storm_image.rs") {
                continue;
            }
            let text = std::fs::read_to_string(&f).unwrap();
            for line in text.lines().filter_map(|l| l.split("//").next()) {
                for (i, _) in line.match_indices("0x1504") {
                    let hex: String = line[i + 2..].chars().filter(|c| *c != '_').take_while(char::is_ascii_hexdigit).collect();
                    let Ok(a) = u32::from_str_radix(&hex, 16) else { continue };
                    // The Huffman weights past the nine types (bad data).
                    if (CODE.end..DATA).contains(&a) && a != 0x1504_2140 && !has(a) {
                        missing.push(format!("{}: {a:#x}", f.file_name().unwrap().to_string_lossy()));
                    }
                }
            }
        }
        assert!(missing.is_empty(), "{missing:?}");
    }
}
