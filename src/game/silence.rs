//! The wait for silence as one session ends and another begins: a map's
//! loading from the menu, back to it.
//!
//! Game.dll (`Sound_WaitSilent`, +0x331d00) takes 5 of 127 off the sounds'
//! and the music's volumes, sleeps 25 ms, and so on until none is heard (at
//! most 2.5 s), then goes on: 0.7 s a map's loading stands still. Ours: the
//! mixer takes what's playing over and fades it by itself in the same time
//! (`mss32::take_over`), the game's steps done one after another with no
//! sleep between them. What still plays after them is the game's again.
//!
//! `WC3RUN_SILENCE=0` (or the real Miles, `WC3RUN_MILES=1`): the game's.

use crate::cpu::{Call, Cpu};
use crate::win::mss32;
use crate::{hook, loader};
use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

const WAIT: u32 = 0x6F33_1D00;
/// Sleeps left out at most: something may wait for the time itself.
const STEPS: u32 = 64;

thread_local! {
    static LEFT: Cell<u32> = const { Cell::new(0) };
}

/// `Sleep`'s: this one is left out.
pub fn hurry() -> bool {
    let n = LEFT.get();
    if n != 0 {
        LEFT.set(n - 1);
    }
    n != 0
}

pub fn install(cpu: &mut dyn Cpu) {
    if std::env::var("WC3RUN_SILENCE").is_ok_and(|v| v == "0") || std::env::var_os("WC3RUN_MILES").is_some() {
        return;
    }
    let original = Arc::new(AtomicU32::new(0));
    let o = original.clone();
    let handler = Arc::new(move |c: &mut Call| {
        mss32::take_over();
        LEFT.set(STEPS);
        let r = hook::call_fast(c.cpu, o.load(Ordering::Relaxed), c.ecx, c.edx, &[]) as u64;
        LEFT.set(0);
        mss32::give_back();
        r
    });
    match hook::switchable(cpu, WAIT, 0, handler, true) {
        Ok(sw) => original.store(sw.original, Ordering::Relaxed),
        Err(e) => log::error!("silence: the wait at {}: {e}", loader::describe(WAIT)),
    }
}
