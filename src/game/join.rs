//! Joining a game hosted elsewhere with no menu shown (`WC3RUN_JOIN=<name>`,
//! the player's name): as `-loadfile` starts a map from the main menu's
//! code (game.dll 1.26a: the main menu, as it shows, finds the path the
//! command line left, 0x6faccd70, and starts the game itself, 0x6f5a3ef0),
//! the main menu, once shown, turns the LAN provider on as its button would
//! (0x6f54f1b0 with 'TCPN'), gives its list of games a size and starts its
//! search as the LAN screen does, and when a game is in the provider's list (the
//! GAMEINFO the launcher sends to UDP 6112), joins it as the LAN screen's
//! Join Game button does (0x6f5c5130). The game's own handler of the
//! answer (registered by that call) goes on to the chat room, and the host
//! (the launcher's lobby done) starts the countdown at once.
//!
//! The main menu isn't shown at all (its check answers as `-loadfile`'s
//! does, see `install_once`), and till the loading screen nothing is drawn
//! (black) or heard (`hiding`): the menu's scene would be, the join taking
//! a while; the game then loads and plays as if it had come from the chat
//! room. Its score screen left, the game closes (`score_left`).

use crate::cpu::Cpu;
use crate::{hook, mem};
use std::sync::atomic::{AtomicU32, Ordering};

/// The main menu as it shows (ECX the menu).
const MENU_SHOWN: u32 = 0x6F5A_3EF0;
/// fastcall (ECX: the provider's name, 'TCPN' LAN; EDX 0).
const SELECT_PROVIDER: u32 = 0x6F54_F1B0;
/// fastcall (ECX: 0xE): the net provider in use, 0 if none.
const NET_PROVIDER: u32 = 0x6F4C_34D0;
/// The LAN provider: its list of games found (a node: +4 the next, +8 the
/// game's id, +0x4c its name), the first at +0x610.
const GAMES: u32 = 0x610;
/// fastcall (ECX: the game's id) with the password, the player's name and
/// a byte of the settings (0x6f5bd1b0's +0x404) on the stack.
const JOIN: u32 = 0x6F5C_5130;
const SETTINGS: u32 = 0x6F5B_D1B0;

/// The provider's method that starts a search (its +0x6a8 set: GAMEINFO
/// is taken in only then; the LAN screen's, as it shows).
const START_SEARCH: u32 = 0x10;

/// The provider's method that sets how many games its list takes and a
/// filter (0x30 bytes, copied: +0x20, +0x24 the players from, to; +0x28 the
/// flags wanted of +0x2c's) (0 till the LAN screen sets it: no game kept).
const LIST_SIZE: u32 = 0x18;

/// The loading screen made (its frames found: LoadingBackground,
/// LoadingBar ...; ECX the screen).
const LOADING_SCREEN: u32 = 0x6F5A_38F0;

/// The score screen's constructor and destructor (ECX the screen, a CFrame).
pub(super) const SCORE_MADE: u32 = 0x6F57_E750;
const SCORE_GONE: u32 = 0x6F57_E790;

/// The score screen (0: none: not yet, or gone).
static SCORE: AtomicU32 = AtomicU32::new(0);

/// The score screen left (OK, Esc): the game played is over, and what
/// comes after is the main menu, never shown (black, the cursor alone:
/// its +0x5d0 still set; nothing of the menu's is called). So when, the
/// score screen made, the frames have drawn nothing but the cursor for a
/// while, the game leaves, as its window closed there: the launcher, which
/// started it for this one game, comes back.
fn score_left() -> bool {
    static SINCE: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
    let mut since = SINCE.lock().unwrap();
    if SCORE.load(Ordering::Relaxed) == 0 || crate::win::d3d8::LAST_DRAWS.load(Ordering::Relaxed) > 1 {
        *since = None;
        return false;
    }
    let t = since.get_or_insert_with(std::time::Instant::now);
    if t.elapsed() < std::time::Duration::from_millis(1500) {
        return false;
    }
    SCORE.store(0, Ordering::Relaxed);
    *since = None;
    true
}

/// The frame the loading screen was made at (0: not yet).
static LOADING_AT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Whether the loading screen is on the screen (made, two frames shown
/// since): a host hiding the game till then.
pub fn loading_shown() -> bool {
    let at = LOADING_AT.load(Ordering::Relaxed);
    at != 0 && crate::win::host::frames() >= at + 2
}

/// 0 before the menu, 1 the menu shown, 2 the provider on, 3 joined.
static STATE: AtomicU32 = AtomicU32::new(0);

fn name() -> Option<String> {
    static NAME: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    NAME.get_or_init(|| std::env::var("WC3RUN_JOIN").ok().filter(|n| !n.is_empty())).clone()
}

/// Joining and the loading screen not shown yet: nothing drawn (black)
/// and nothing heard, as with `-loadfile`, which starts its map from the
/// menu's check at once, its scene never shown. Joining takes a while (the
/// search, the host's countdown): its scene would be.
pub fn hiding() -> bool {
    name().is_some() && !loading_shown()
}

/// While hidden: the words on the black, and the seconds since the game
/// started (the launcher's words, `WC3RUN_WAITING`, its lines by `\n`;
/// else English). The game is joining, then waiting in the host's game
/// till everyone's in: a minute when a player's game is slow to start.
pub fn waiting() -> Option<(String, u64)> {
    static SINCE: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let since = *SINCE.get_or_init(std::time::Instant::now);
    if !hiding() {
        return None;
    }
    let text = std::env::var("WC3RUN_WAITING").ok().filter(|t| !t.is_empty()).unwrap_or_else(|| "Waiting for the other players' games…".into());
    Some((text.replace("\\n", "\n"), since.elapsed().as_secs()))
}

/// A page of the guest's for what's passed to the game.
fn page() -> u32 {
    static PAGE: AtomicU32 = AtomicU32::new(0);
    if PAGE.load(Ordering::Relaxed) == 0 {
        PAGE.store(mem::map(0, 0x1000, true).expect("a page"), Ordering::Relaxed);
    }
    PAGE.load(Ordering::Relaxed)
}

/// Hooks the main menu (once game.dll is loaded).
pub fn install_once(cpu: &mut dyn Cpu) {
    static DONE: AtomicU32 = AtomicU32::new(0);
    if name().is_none() || crate::loader::describe(MENU_SHOWN).starts_with("0x") || DONE.swap(1, Ordering::Relaxed) == 1 {
        return;
    }
    // As `-loadfile` does: the menu's check says the command line was
    // handled (1), and the menu, its +0x5d0 set, never shows (0x6f5a76d0
    // and 0x6f5a09f0 skip its showing: no menu drawn, no music). Once: the
    // main menu made again later (after the game) is the game's own.
    static SWITCH: std::sync::OnceLock<hook::Switch> = std::sync::OnceLock::new();
    let handler: crate::cpu::Handler = std::sync::Arc::new(|_| {
        let _ = STATE.compare_exchange(0, 1, Ordering::Relaxed, Ordering::Relaxed);
        if let Some(s) = SWITCH.get() {
            hook::set_switch(s, false);
        }
        log::info!("join: the main menu not shown");
        1
    });
    if let Err(e) = hook::probe(cpu, LOADING_SCREEN, 5, |_| {
        let _ = LOADING_AT.compare_exchange(0, crate::win::host::frames().max(1), Ordering::Relaxed, Ordering::Relaxed);
    }) {
        log::error!("WC3RUN_JOIN: {e}");
    }
    // `mov eax, [esp+4]; push esi; push 0`; `mov [ecx], its vtable`.
    let made = hook::probe(cpu, SCORE_MADE, 7, |r| {
        SCORE.store(r.ecx, Ordering::Relaxed);
        super::screen::forget();
    });
    let gone = hook::probe(cpu, SCORE_GONE, 6, |r| {
        let _ = SCORE.compare_exchange(r.ecx, 0, Ordering::Relaxed, Ordering::Relaxed);
    });
    for e in [made, gone].into_iter().filter_map(Result::err) {
        log::error!("WC3RUN_JOIN: {e}");
    }
    match hook::switchable(cpu, MENU_SHOWN, 0, handler, true) {
        Ok(s) => {
            let _ = SWITCH.set(s);
        }
        Err(e) => log::error!("WC3RUN_JOIN: {e}"),
    }
}

/// Each frame (the game's thread).
pub fn frame(cpu: &mut dyn Cpu) {
    // Silent till the loading screen (then the game's own sound).
    static HEARD: AtomicU32 = AtomicU32::new(0);
    if name().is_some() && HEARD.load(Ordering::Relaxed) < 2 {
        let shown = loading_shown();
        if HEARD.swap(if shown { 2 } else { 1 }, Ordering::Relaxed) != if shown { 2 } else { 1 } {
            crate::win::host::set_muted(!shown);
        }
    }
    if score_left() {
        log::info!("join: the score screen left, the game over: closing");
        crate::win::host::ask_close();
    }
    match STATE.load(Ordering::Relaxed) {
        1 => {
            let r = hook::call_fast(cpu, SELECT_PROVIDER, u32::from_be_bytes(*b"TCPN"), 0, &[]);
            let p = hook::call_fast(cpu, NET_PROVIDER, 0xE, 0, &[]);
            if p != 0 {
                let vt = unsafe { mem::read_u32(p) };
                let filter = page();
                let mut any = [0u8; 0x30];
                any[0x24..0x28].copy_from_slice(&u32::MAX.to_le_bytes());
                unsafe { mem::write(filter, &any) };
                hook::call_fast(cpu, unsafe { mem::read_u32(vt + LIST_SIZE) }, p, 0, &[64, filter]);
                hook::call_this(cpu, unsafe { mem::read_u32(vt + START_SEARCH) }, p);
            }
            log::info!("join: LAN provider on ({r}), searching");
            STATE.store(2, Ordering::Relaxed);
        }
        2 => {
            let p = hook::call_fast(cpu, NET_PROVIDER, 0xE, 0, &[]);
            if p == 0 {
                return;
            }
            let mut node = unsafe { mem::read_u32(p + GAMES) };
            let mut found = None;
            while (node as i32) > 0 && mem::readable(node, 0x60) {
                let id = unsafe { mem::read_u32(node + 8) };
                let b = unsafe { mem::slice(node + 0x4c, 32) };
                let game = String::from_utf8_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(32)]).into_owned();
                found = Some((id, game));
                node = unsafe { mem::read_u32(node + 4) };
            }
            let Some((id, game)) = found else { return };
            let page = page() + 0x40;
            let mut n = name().unwrap_or_default().into_bytes();
            n.truncate(15);
            n.push(0);
            unsafe {
                mem::write(page, &[0]);
                mem::write(page + 0x10, &n);
            }
            let s = hook::call_fast(cpu, SETTINGS, 0, 0, &[]);
            let flag = if s != 0 { unsafe { *((s + 0x404) as usize as *const u8) } } else { 0 } as u32;
            log::info!("join: game {id} {game:?}");
            hook::call_fast(cpu, JOIN, id, 0, &[page, page + 0x10, flag]);
            STATE.store(3, Ordering::Relaxed);
        }
        _ => {}
    }
}
