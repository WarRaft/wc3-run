//! `-loadfile` of a save (`.w3z`): the game itself starts only maps
//! (`.w3m`, `.w3x`) and replays (`.w3g`) from it; a save given so is taken
//! for a map and doesn't load. Here it loads as from the menu (Single
//! Player, Load Saved Game, its Load Game button), nothing clicked.
//!
//! game.dll 1.26a: the main menu, as it shows (0x6f5a3ef0), finds the path
//! the command line left (0x6faccd70) and starts it: `.w3g` a replay,
//! the rest a map. For a save the menu's check is answered here (1, the
//! menu never shown, as for a map), and on the next frames:
//!
//! - the menu's screens switched to Load Saved Game (0x6f5934f0 with its
//!   row in the screens' table, 0xe), as its button does;
//! - that screen's Load Game asked as its button asks it (0x6f58ad05):
//!   its request (at the screen's +0x1bc, 0x6f580d00) of a saved game
//!   (0x200) by the path as its list gives it, `Save\Profile1\X.w3z`. The
//!   request waits for the local provider (`LOOP`); its answer starts a
//!   local game of the save (0x6f59da60, 0x6f5c5040 "Local Game"), and the
//!   screen, told the game is made, goes on to the loading as for a click.
//!
//! The game's description of a game (what its host announces) holds 53
//! characters of the path: a longer one, as a map's own saves have
//! (`Save\Profile1\CustomSaves\<map>\X.w3z`), is cut and not found
//! (the menu lists only `Save\Profile1\X.w3z`). Such a save is given the
//! game by a short name, `Save\wc3run-loadfile.w3z`, that our files
//! (`win::fs::alias`) take for it.

use crate::cpu::Cpu;
use crate::{hook, mem};
use std::sync::atomic::{AtomicU32, Ordering};

/// The main menu as it shows (ECX the menu).
const MENU_SHOWN: u32 = 0x6F5A_3EF0;
/// The path `-loadfile` gave (0x104 bytes), cleared once taken.
const COMMAND_PATH: u32 = 0x6FAC_CD70;
/// fastcall (ECX: a screen's row in the table at 0x6fa8b108, its name and
/// maker; EDX 0): the menu's screens switched to that one.
const SET_SCREEN: u32 = 0x6F59_34F0;
/// Load Saved Game's row.
const LOAD_SAVED_GAME: u32 = 0xE;
/// The menu's screens (a pointer): +0x184 the screen shown.
const SCREENS: u32 = 0x6FAC_CC44;
/// The Load Saved Game screen's vtable (it, not another, shown).
const LOAD_SCREEN_VTABLE: u32 = 0x6F96_4E24;
/// The screen's request of a game to start (thiscall: ECX the screen's
/// +0x1bc; the screen, the path, the kind, 0, 1, 0, 0, the screen's
/// +0x168, the player's name or 0; pops 0x24).
const REQUEST_START: u32 = 0x6F58_0D00;
const REQUEST: u32 = 0x1BC;
/// A request's kind: a saved game.
const SAVED_GAME: u32 = 0x200;
/// The characters of a game's path its description holds.
const MAX_PATH_HELD: usize = 53;
/// The name a save with a longer path is given (`win::fs::alias`).
const SHORT_NAME: &str = "Save\\wc3run-loadfile.w3z";

/// The save's path, if `-loadfile` gives one (the game's own command line).
fn save() -> Option<&'static str> {
    static SAVE: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    SAVE.get_or_init(|| {
        let args: Vec<String> = std::env::args().collect();
        let i = args.iter().position(|a| a.eq_ignore_ascii_case("-loadfile"))?;
        args.get(i + 1).filter(|p| p.to_ascii_lowercase().ends_with(".w3z")).cloned()
    })
    .as_deref()
}

/// 0 waiting for the menu, 1 the menu answered, 2 the screen asked for,
/// 3 the save asked for.
static STATE: AtomicU32 = AtomicU32::new(0);

/// Hooks the main menu (once game.dll is loaded), only for a save.
pub fn install_once(cpu: &mut dyn Cpu) {
    static DONE: AtomicU32 = AtomicU32::new(0);
    if save().is_none() || crate::loader::describe(MENU_SHOWN).starts_with("0x") || DONE.swap(1, Ordering::Relaxed) == 1 {
        return;
    }
    // Answered as for a map (1: the menu, its +0x5d0 set, never shows),
    // the path cleared as the game clears it. Once: the menu made again
    // after the game is the game's own.
    static SWITCH: std::sync::OnceLock<hook::Switch> = std::sync::OnceLock::new();
    let handler: crate::cpu::Handler = std::sync::Arc::new(|_| {
        unsafe { mem::write(COMMAND_PATH, &[0]) };
        let _ = STATE.compare_exchange(0, 1, Ordering::Relaxed, Ordering::Relaxed);
        if let Some(s) = SWITCH.get() {
            hook::set_switch(s, false);
        }
        log::info!("load save: the main menu not shown");
        1
    });
    match hook::switchable(cpu, MENU_SHOWN, 0, handler, true) {
        Ok(s) => {
            let _ = SWITCH.set(s);
        }
        Err(e) => log::error!("-loadfile of a save: {e}"),
    }
}

/// Each frame (the game's thread): the Load Saved Game screen, then its
/// Load Game for the save.
pub fn frame(cpu: &mut dyn Cpu) {
    match STATE.load(Ordering::Relaxed) {
        1 => {
            hook::call_fast(cpu, SET_SCREEN, LOAD_SAVED_GAME, 0, &[]);
            STATE.store(2, Ordering::Relaxed);
        }
        2 => {
            let screens = unsafe { mem::read_u32(SCREENS) };
            let screen = if screens != 0 { unsafe { mem::read_u32(screens + 0x184) } } else { 0 };
            if screen == 0 || unsafe { mem::read_u32(screen) } != LOAD_SCREEN_VTABLE {
                return;
            }
            STATE.store(3, Ordering::Relaxed);
            load(cpu, screen);
        }
        _ => {}
    }
}

/// The screen's Load Game, its save `save()`.
fn load(cpu: &mut dyn Cpu, screen: u32) {
    let Some(path) = save() else { return };
    // The game's description of a game holds 53 characters of its path
    // (0x36 bytes): a longer one (a map's `CustomSaves\<map>\X.w3z`) would
    // be cut there and not found. It's given a short name instead.
    let given = path.replace('/', "\\");
    let path = if given.len() > MAX_PATH_HELD {
        crate::win::fs::alias(SHORT_NAME, crate::win::fs::host(&given));
        log::info!("load save: {given} as {SHORT_NAME}");
        SHORT_NAME.to_string()
    } else {
        given
    };
    let page = match mem::map(0, 0x1000, true) {
        Ok(p) => p,
        Err(e) => return log::error!("-loadfile of a save: {e}"),
    };
    let mut p = path.as_bytes().to_vec();
    p.truncate(0x103);
    p.push(0);
    unsafe { mem::write(page, &p) };
    log::info!("load save: {path}");
    let ok = hook::call_fast(cpu, REQUEST_START, screen + REQUEST, 0, &[screen, page, SAVED_GAME, 0, 1, 0, 0, screen + 0x168, 0]);
    if ok == 0 {
        log::error!("-loadfile of a save: {path} isn't there");
    }
}
