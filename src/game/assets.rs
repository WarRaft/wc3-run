//! A map's assets (`assets.bni`, wc3-build `assets`: models and textures
//! of warraft.org's store, the game's models in other textures): as the
//! game opens a map's archive (Storm's SFileOpenArchive), what its
//! `assets.bni` makes is written as an archive of its own and opened right
//! under the map's, over the game's: so every way the game reads a file
//! finds them, and a file in the map is still the map's. Closed with the
//! map's.
//!
//! The store's files are in the user's `assets` folder (`Kept`). What a
//! map [`lacks`] there is downloaded before the game by who starts it (the
//! launcher's lobby, `wc3 test`), else by the host ([`fetch_by`]; we ask
//! no network): begun in the background as the menus open the map, waited
//! for as it loads ([`loading`]). One still not there is said in the log,
//! what needs it missing. The archive is kept in the system's temporary
//! folder by what it's made of: made once, gone two weeks after its last
//! game.

use super::Replacement;
use crate::cpu::Call;
use crate::mem;
use crate::win::{fs, heap, msvcr80::bytes, new_cstr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::Duration;
pub use wc3_build::assets::Kept;
use wc3_build::assets::{Asset, Catalog, FILE, parse};

/// How long an archive not used is kept.
const KEPT_FOR: Duration = Duration::from_secs(14 * 24 * 3600);

/// The map's archives open and ours under each: Storm's handles.
static OPEN: Mutex<Vec<(u32, u32)>> = Mutex::new(Vec::new());

/// Downloads the store's files of these keys into [`Kept::user`], as many
/// as it can; on a thread of ours.
pub type Fetch = fn(Vec<String>);
static FETCH: OnceLock<Fetch> = OnceLock::new();
/// What's being downloaded, if anything is.
static FETCHING: Mutex<Option<(Vec<String>, JoinHandle<()>)>> = Mutex::new(None);
/// A map loads: the next one opened is it.
static LOADING: AtomicBool = AtomicBool::new(false);

/// The host downloads what a map lacks, by `f`.
pub fn fetch_by(f: Fetch) {
    let _ = FETCH.set(f);
}

/// The loading screen begins (`loading`).
pub fn loading() {
    LOADING.store(true, Ordering::Relaxed);
}

/// The assets of the map at `map`, and what's wrong in their file.
fn assets(map: &Path) -> Option<(Vec<Asset>, Vec<(usize, String)>)> {
    let text = storm_rs::MpqArchive::open(map).ok()?.read_file(FILE).ok()?;
    Some(parse(String::from_utf8_lossy(&text).trim_start_matches('\u{FEFF}')))
}

/// The store's files the map at `map` is played with that aren't on this
/// computer.
pub fn lacks(map: &Path) -> Vec<String> {
    assets(map).map(|(list, _)| Catalog::new(&list, Kept::user()).lacks()).unwrap_or_default()
}

/// What's lacking asked of the host; waited for when the map loads (what
/// was asked as the menus opened it, then what's still lacking, once).
/// Whether it's being downloaded yet (the archive made when it's done).
fn fetch(catalog: &Catalog, loads: bool) -> bool {
    let Some(f) = FETCH.get() else { return false };
    let mut fetching = FETCHING.lock().unwrap();
    if loads && let Some((_, h)) = fetching.take() {
        let _ = h.join();
    }
    let lacks = catalog.lacks();
    if lacks.is_empty() || fetching.as_ref().is_some_and(|(l, h)| *l == lacks && h.is_finished()) {
        return false;
    }
    if fetching.as_ref().is_some_and(|(_, h)| !h.is_finished()) {
        return true;
    }
    log::info!("{FILE}: {} files to download", lacks.len());
    let of = lacks.clone();
    let h = std::thread::spawn(move || f(of));
    if loads {
        let _ = h.join();
        false
    } else {
        *fetching = Some((lacks, h));
        true
    }
}

/// The archive of what the map `map` asks for; none: nothing.
fn made(map: &Path) -> Option<PathBuf> {
    let loads = LOADING.swap(false, Ordering::Relaxed);
    let (list, issues) = assets(map)?;
    for (line, why) in issues {
        log::error!("{FILE}:{line}: {why}");
    }
    let catalog = Catalog::new(&list, Kept::user());
    if fetch(&catalog, loads) {
        return None;
    }
    let t = std::time::Instant::now();
    let lacks = catalog.lacks();
    for k in &lacks {
        log::error!("{FILE}: {k} isn't downloaded");
    }
    let names = catalog.names();
    if names.is_empty() {
        return None;
    }
    // (One made while some were lacking isn't the one made with them.)
    let key = wc3_build::assets::sha_hex(format!("{}\n{}\n{}\n{}", fs::game().display(), names.join("\n"), list.iter().map(|a| a.text()).collect::<String>(), lacks.join("\n")).as_bytes());
    let dir = std::env::temp_dir().join("wc3-assets");
    let to = dir.join(format!("{key}.mpq"));
    let now = std::time::SystemTime::now();
    if std::fs::File::options().append(true).open(&to).is_ok_and(|f| f.set_modified(now).is_ok() || to.is_file()) {
        return Some(to);
    }
    old_gone(&dir);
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

/// The archives in our temporary folder of games long gone removed.
pub fn old_gone(dir: &Path) {
    let now = std::time::SystemTime::now();
    for old in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if old.metadata().and_then(|m| m.modified()).is_ok_and(|m| now.duration_since(m).is_ok_and(|d| d > KEPT_FOR)) {
            let _ = std::fs::remove_file(old.path());
        }
    }
}

/// `SFileOpenArchive(name, priority, flags, HANDLE*)` (Storm's steps in
/// Rust, `sfile::open_archive`), with a map's assets under it.
fn open(c: &mut Call) -> u64 {
    let args: Vec<u32> = (0..4).map(|i| c.arg(i)).collect();
    let ok = super::sfile::open_archive(c.cpu, args[0], args[1], args[2], args[3]);
    if ok == 0 || args[0] == 0 || args[3] == 0 {
        return ok as u64;
    }
    let name = String::from_utf8_lossy(&bytes(args[0])).into_owned();
    if ![".w3x", ".w3m"].iter().any(|e| name.to_ascii_lowercase().ends_with(e)) {
        return ok as u64;
    }
    let map = unsafe { mem::read_u32(args[3]) };
    if let Some(ours) = made(&fs::host(&name))
        && beside(c, map, &ours, args[1].saturating_sub(1))
    {
        log::info!("{name}: its {FILE} over the game's files (priority {} under the map's {})", args[1].saturating_sub(1), args[1]);
    }
    // The tables with Reforged's bags and equipment, over the map's own.
    if let Some(ours) = super::equipment_data::archive(&fs::host(&name)) {
        beside(c, map, &ours, args[1] + 1);
    }
    ok as u64
}

/// An archive of ours opened with a map's, closed with it.
fn beside(c: &mut Call, map: u32, ours: &Path, priority: u32) -> bool {
    let (path, out) = (new_cstr(&fs::guest(ours)), heap::alloc(4));
    let opened = super::sfile::open_archive(c.cpu, path, priority, 0, out);
    let handle = unsafe { mem::read_u32(out) };
    heap::free(path);
    heap::free(out);
    if opened == 0 || handle == 0 {
        log::error!("Storm can't open {}", ours.display());
        return false;
    }
    OPEN.lock().unwrap().push((map, handle));
    true
}

/// `SFileCloseArchive(HANDLE)` (Storm's steps in Rust, `sfile`; a null
/// handle as Storm's: its list's own link out): ours with the map's; what storm-rs keeps of
/// each forgotten (`mpq::forget`).
fn close(c: &mut Call) -> u64 {
    let h = c.arg(0);
    if h == 0 {
        return super::sfile::close_archive(c.cpu, 0) as u64;
    }
    let ours = {
        let mut open = OPEN.lock().unwrap();
        let ours: Vec<u32> = open.iter().filter(|(m, _)| *m == h).map(|(_, o)| *o).collect();
        open.retain(|(m, _)| *m != h);
        ours
    };
    for o in ours {
        super::mpq::forget(o);
        super::sfile::close_archive(c.cpu, o);
    }
    // The map's too: Storm gives its address to the next one opened (the
    // menus' previews: one map's files were read as another's, and the
    // game fell as it started).
    super::mpq::forget(h);
    super::sfile::close_archive(c.cpu, h) as u64
}

pub const OPEN_ARCHIVE: Replacement = Replacement {
    eax: false,
    name: "SFileOpenArchive",
    at: 0x1501_D3B0,
    starts: &[0x81, 0xEC, 0x0C, 0x01, 0x00, 0x00],
    pop: 0x10,
    handler: open,
    check: Some(super::sfile::check_open_archive),
};

pub const CLOSE_ARCHIVE: Replacement = Replacement {
    eax: false,
    name: "SFileCloseArchive",
    at: super::sfile::CLOSE_ARCHIVE_AT,
    starts: &[0x56, 0x57, 0x68, 0x20, 0xC4, 0x04, 0x15],
    pop: 4,
    handler: close,
    check: Some(super::sfile::check),
};
