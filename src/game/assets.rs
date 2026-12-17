//! A map's assets (`assets.bni`, wc3-build `assets`: models and textures
//! of warraft.org's store, the game's models in other textures): as the
//! game opens a map's archive (Storm's SFileOpenArchive), what its
//! `assets.bni` makes is written as an archive of its own and opened right
//! under the map's, over the game's: so every way the game reads a file
//! finds them, and a file in the map is still the map's. Closed with the
//! map's.
//!
//! The store's files are in the user's `assets` folder (`Kept`),
//! downloaded by whoever starts the game (the launcher, `wc3 test`): one
//! not there is said in the log, what needs it the game's own or missing.
//! The archive is kept in the system's temporary folder by what it's made
//! of: made once.

use super::Replacement;
use crate::cpu::Call;
use crate::mem;
use crate::win::{fs, heap, msvcr80::bytes, new_cstr};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use wc3_build::assets::{Catalog, FILE, Kept, parse};

/// The map's archives open and ours under each: Storm's handles.
static OPEN: Mutex<Vec<(u32, u32)>> = Mutex::new(Vec::new());

/// The archive of what the map `map` asks for; none: nothing.
fn made(map: &Path) -> Option<PathBuf> {
    let text = storm_rs::MpqArchive::open(map).ok()?.read_file(FILE).ok()?;
    let t = std::time::Instant::now();
    let (list, issues) = parse(String::from_utf8_lossy(&text).trim_start_matches('\u{FEFF}'));
    for (line, why) in issues {
        log::error!("{FILE}:{line}: {why}");
    }
    let catalog = Catalog::new(&list, Kept::user());
    for k in catalog.lacks() {
        log::error!("{FILE}: {k} isn't downloaded");
    }
    let names = catalog.names();
    if names.is_empty() {
        return None;
    }
    let key = wc3_build::assets::sha_hex(format!("{}\n{}\n{}", fs::game().display(), names.join("\n"), list.iter().map(|a| a.text()).collect::<String>()).as_bytes());
    let dir = std::env::temp_dir().join("wc3-assets");
    let to = dir.join(format!("{key}.mpq"));
    if to.is_file() {
        return Some(to);
    }
    let (game, errors) = storm_rs::archive::Layers::open(&[fs::game()], &storm_rs::archive::WAR3_ARCHIVES);
    for e in errors {
        log::warn!("{FILE}: {e}");
    }
    let part = dir.join(format!("{key}.{}.part", std::process::id()));
    std::fs::create_dir_all(&dir).ok()?;
    let mut b = storm_rs::archive::MpqArchiveBuilder::new(&part).options(storm_rs::archive::create::MpqCreateOptions::v1().max_files((names.len() * 2).max(64) as u32));
    let mut n = 0;
    for name in &names {
        match catalog.make(name, |p| game.read(p).map(|(b, _)| b)) {
            Some(Ok(bytes)) => {
                b = b.add_file_with_flags(name.clone(), bytes, storm_rs::MPQ_FILE_EXISTS);
                n += 1;
            }
            Some(Err(e)) => log::error!("{FILE}: {name}: {e}"),
            None => {}
        }
    }
    if let Err(e) = b.build().map_err(|e| e.to_string()).and_then(|_| std::fs::rename(&part, &to).map_err(|e| e.to_string())) {
        log::error!("{FILE}: {}: {e}", to.display());
        return None;
    }
    log::info!("{}: {n} files of its {FILE} made in {:?}", map.display(), t.elapsed());
    Some(to)
}

/// `SFileOpenArchive(name, priority, flags, HANDLE*)`.
fn open(c: &mut Call) -> u64 {
    let args: Vec<u32> = (0..4).map(|i| c.arg(i)).collect();
    let original = super::original_of(OPEN_ARCHIVE.name).expect("the original's way");
    let ok = c.cpu.call(original, &args);
    if ok == 0 || args[0] == 0 || args[3] == 0 {
        return ok as u64;
    }
    let name = String::from_utf8_lossy(&bytes(args[0])).into_owned();
    if ![".w3x", ".w3m"].iter().any(|e| name.to_ascii_lowercase().ends_with(e)) {
        return ok as u64;
    }
    let map = unsafe { mem::read_u32(args[3]) };
    if let Some(ours) = made(&fs::host(&name)) {
        let (path, out) = (new_cstr(&fs::guest(&ours)), heap::alloc(4));
        let opened = c.cpu.call(original, &[path, args[1].saturating_sub(1), 0, out]);
        let handle = unsafe { mem::read_u32(out) };
        heap::free(path);
        heap::free(out);
        if opened == 0 || handle == 0 {
            log::error!("{FILE}: Storm can't open {}", ours.display());
        } else {
            log::info!("{name}: its {FILE} over the game's files (priority {} under the map's {})", args[1].saturating_sub(1), args[1]);
            OPEN.lock().unwrap().push((map, handle));
        }
    }
    ok as u64
}

/// `SFileCloseArchive(HANDLE)`.
fn close(c: &mut Call) -> u64 {
    let h = c.arg(0);
    let original = super::original_of(CLOSE_ARCHIVE.name).expect("the original's way");
    let ours = {
        let mut open = OPEN.lock().unwrap();
        open.iter().position(|(m, _)| *m == h).map(|i| open.remove(i).1)
    };
    if let Some(o) = ours {
        super::mpq::forget(o);
        c.cpu.call(original, &[o]);
    }
    c.cpu.call(original, &[h]) as u64
}

pub const OPEN_ARCHIVE: Replacement = Replacement {
    eax: false,
    name: "SFileOpenArchive",
    at: 0x1501_D3B0,
    starts: &[0x81, 0xEC, 0x0C, 0x01, 0x00, 0x00],
    pop: 0x10,
    handler: open,
    check: None,
};

pub const CLOSE_ARCHIVE: Replacement = Replacement {
    eax: false,
    name: "SFileCloseArchive",
    at: 0x1501_A230,
    starts: &[0x56, 0x57, 0x68, 0x20, 0xC4, 0x04, 0x15],
    pop: 4,
    handler: close,
    check: None,
};
