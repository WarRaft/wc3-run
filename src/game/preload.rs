//! The files a map writes: `PreloadGenEnd(name)`.
//!
//! Game.dll's (+0x3f9060, thiscall: ECX the lines, the name; pops 4) writes
//! the lines (`Preload`'s, a line's end in them too) to a file of any name.
//! With the libraries Miles loads from the game's folder by their
//! extension alone (`.mix`, `.asi`, `.m3d`, `.flt`), or a `.bat` where the
//! system starts it, that's a map running programs of its own.
//!
//! Ours writes nothing, unless the game is started with `WC3RUN_PRELOAD=1`
//! (our tests' maps say so what they found): what a map keeps between games
//! is to be on the server, the same way for all. The map goes on as if it
//! were written, so one map is for the original game and for ours.
//!
//! With the key: a name with none of the extensions a map keeps its own in
//! ([`KEEPS`]; none at all is one) isn't written, and the log says so.
//! Where it goes is `fs::to_write`'s, as every file's. Our Miles
//! (`win/mss32.rs`) loads no libraries.

use crate::cpu::{Call, Cpu};
use crate::win::fs;
use crate::{hook, loader, mem};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

const WRITE: u32 = 0x6F3F_9060;
const KEEPS: &[&str] = &["", "txt", "pld", "ini", "log", "sav", "dat", "csv", "json"];

fn writes() -> bool {
    static ON: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var("WC3RUN_PRELOAD").is_ok_and(|v| v != "0"));
    *ON
}

pub fn install(cpu: &mut dyn Cpu) {
    let original = Arc::new(AtomicU32::new(0));
    let o = original.clone();
    let handler = Arc::new(move |c: &mut Call| {
        let at = c.arg(0);
        let name = unsafe { mem::read_cstr(at) };
        if !writes() {
            log::info!("PreloadGenEnd({name:?}): not written: only with WC3RUN_PRELOAD=1");
            return 0;
        }
        if !KEEPS.contains(&fs::extension(&name).as_str()) || fs::to_write(&name).is_none() {
            log::warn!("PreloadGenEnd({name:?}): not written: a map's own files are texts ({}) in the game's folder", KEEPS[1..].join(", "));
            return 0;
        }
        hook::call_fast(c.cpu, o.load(Ordering::Relaxed), c.ecx, c.edx, &[at]) as u64
    });
    match hook::switchable(cpu, WRITE, 4, handler, true) {
        Ok(sw) => original.store(sw.original, Ordering::Relaxed),
        Err(e) => log::error!("preload: a map's file written at {}: {e}", loader::describe(WRITE)),
    }
}
