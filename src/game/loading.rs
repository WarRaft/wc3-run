//! The loading screen's wait for a key: in a single-player game, loaded,
//! the game shows `LOADING_PRESS_A_KEY` and starts on a key or a click. A
//! map whose `war3map.bni` says `[loading] press_key=0` (wc3-rs's
//! `[build] press_key=0`) starts at once: as the key does it. The map's
//! script says it too, in `main` (`EnableLoadingPressAKey`, jvm's native):
//! its word over the file's.
//!
//! Game.dll's: the loading screen's state set (+0x58a410, thiscall, ECX
//! the screen, its state at +0x168; its text by the state, a jump table
//! at +0x58a5c4): 0 `LOADING_LOADING`, 1 `LOADING_PRESS_A_KEY` (loaded,
//! a key waited for: set by +0x58a5e0), 2 `LOADING_WAITING_FOR_PLAYERS`
//! (a game of more players: +0x53e670), 3 nothing, 4 gone (+0x593b10:
//! a save not loaded, back to the menus). A key, a click (its handlers,
//! +0x58a910 a mouse's 0x201, +0x58a940, +0x58a960) in state 1 call
//! +0x58a640 (thiscall: the game begun; a game of more players waits for
//! them, state 2). Ours: in the frame after the state 1 (the game's
//! +0x58a5e0 done with the screen), +0x58a640 called as a key calls it.

//!
//! The screen itself is kept at 0x6faccd6c from its making (+0x5a38f0) to
//! its end (+0x57bf10), in the frame that draws the game's first picture,
//! that drawn already: `picture` sees it before it's shown (`screen::begun`).

use crate::cpu::{Call, Cpu};
use crate::game::features::Native;
use crate::{hook, loader, mem};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// The loading screen's state set.
const SET_STATE: u32 = 0x6F58_A410;
/// The screen's state.
const STATE: u32 = 0x168;
/// The state a map starts to load in: right before the game opens it for
/// that (its every opening before was the menu's).
const LOADING: u32 = 0;
/// The state a key is waited in.
const PRESS_A_KEY: u32 = 1;
/// The state of a load given up, back to the menus.
const GIVEN_UP: u32 = 4;
/// The loading screen, 0 when there's none.
const SCREEN: u32 = 0x6FAC_CD6C;
/// What a key does to the loaded screen: the game begun.
const GO_ON: u32 = 0x6F58_A640;

/// Whether the map being played waits for a key (unless its
/// `war3map.bni` says `[loading] press_key=0`).
static PRESS_KEY: AtomicBool = AtomicBool::new(true);
/// The screen waiting for a key, to go on from in the next frame (0: none).
static WAITING: AtomicU32 = AtomicU32::new(0);

/// The loading screen as the last picture was made (0: none).
static SEEN: AtomicU32 = AtomicU32::new(0);

/// Whether a map's loading screen is there.
pub fn shown() -> bool {
    unsafe { mem::read_u32(SCREEN) != 0 }
}

/// A picture is made (the game's Present), not handed on yet.
pub fn picture() {
    let now = unsafe { mem::read_u32(SCREEN) };
    if SEEN.swap(now, Ordering::Relaxed) != 0 && now == 0 {
        super::screen::begun();
    }
}

/// No one there to press a key (a test's script): never waited for,
/// whatever the map says.
static NO_ONE: AtomicBool = AtomicBool::new(false);

/// The map being played asks (`features::map_opened`); `no_one` is there.
pub fn set_press_key(press: bool, no_one: bool) {
    NO_ONE.store(no_one, Ordering::Relaxed);
    PRESS_KEY.store(press, Ordering::Relaxed);
}

fn enable_press_key(c: &mut Call) -> u64 {
    PRESS_KEY.store(c.arg(0) != 0, Ordering::Relaxed);
    0
}

/// In a save: its loading runs no `main`.
pub fn save(w: &mut Vec<u8>) {
    jass_vm::vm::saved::u32(w, PRESS_KEY.load(Ordering::Relaxed) as u32);
}

pub fn load(r: &mut jass_vm::vm::saved::Reader) -> Result<(), String> {
    PRESS_KEY.store(r.u32()? != 0, Ordering::Relaxed);
    Ok(())
}

pub const NATIVES: &[Native] = &[Native { name: "EnableLoadingPressAKey", signature: "(B)V", handler: enable_press_key }];

fn on_set_state(c: &mut Call, original: u32) -> u64 {
    let state = c.arg(0);
    if state == LOADING {
        super::assets::loading();
    }
    if state == GIVEN_UP {
        super::screen::forget();
    }
    let r = hook::call_regs(c.cpu, original, hook::Regs32 { ecx: c.ecx, edx: c.edx, ebx: c.ebx, esi: c.esi, edi: c.edi }, &[state]);
    if state == PRESS_A_KEY && (!PRESS_KEY.load(Ordering::Relaxed) || NO_ONE.load(Ordering::Relaxed)) {
        WAITING.store(c.ecx, Ordering::Relaxed);
    }
    r as u64
}

/// Each frame (the game's thread): a screen waiting for a key the map
/// doesn't want goes on.
pub fn frame(cpu: &mut dyn Cpu) {
    let screen = WAITING.swap(0, Ordering::Relaxed);
    if screen != 0 && unsafe { mem::read_u32(screen + STATE) } == PRESS_A_KEY {
        log::info!("loading: the game begun without a key, as asked");
        hook::call_fast(cpu, GO_ON, screen, 0, &[]);
    }
}

pub fn install(cpu: &mut dyn Cpu) {
    let original = std::sync::Arc::new(AtomicU32::new(0));
    let o = original.clone();
    let handler = std::sync::Arc::new(move |c: &mut Call| on_set_state(c, o.load(Ordering::Relaxed)));
    match hook::switchable(cpu, SET_STATE, 4, handler, true) {
        Ok(sw) => original.store(sw.original, Ordering::Relaxed),
        Err(e) => log::error!("loading: the loading screen's state at {}: {e}", loader::describe(SET_STATE)),
    }
}
