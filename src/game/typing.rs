//! Typed text in any language. The game's window is ANSI: a typed
//! character comes as a byte of the system's code page (`WM_CHAR`), and its
//! window procedure (+0x6c6aa0) makes it a character (Unicode) itself:
//! below 0x80 as it is, above by `GetACP` and its own tables of 874, 1250,
//! 1251, 1252 (0x80 to 0x9F; the rest as it is) and 1254, then hands it on
//! (+0x6c6040, 1 a character). Ours tells the game 1252, so a Cyrillic
//! letter had no byte to come as.
//!
//! So the host sends a character itself (`WM_CHAR` with its code, above
//! 0xFF where it's not Latin-1), and the procedure hands that on as it is:
//! probed where it takes the byte (the character kept) and where it hands
//! on what its tables made (the character put back). A character below
//! 0x100 goes as before. Nothing of the game's state: what's typed reaches
//! others as the text it makes (a message, a name).

use crate::cpu::Cpu;
use crate::{hook, mem};
use std::sync::atomic::{AtomicU32, Ordering};

/// Game.dll's: `WM_CHAR`'s case, `mov esi, ebx; and esi, 0xff` (EBX the
/// message's WPARAM, 0x20 or more).
const TAKEN: u32 = 0x6F6C_6B7E;
const TAKEN_BYTES: [u8; 8] = [0x8B, 0xF3, 0x81, 0xE6, 0xFF, 0x00, 0x00, 0x00];
/// Game.dll's: the character made, in EAX, about to be handed on
/// (`movsx ecx, word ptr [esp+0x20]`: the repeat count).
const MADE: u32 = 0x6F6C_6BEE;
const MADE_BYTES: [u8; 5] = [0x0F, 0xBF, 0x4C, 0x24, 0x20];

/// The character of the `WM_CHAR` being handled, when above 0xFF; 0 none.
static WIDE: AtomicU32 = AtomicU32::new(0);

/// The `WM_CHAR` the host sends for `c`: its code, whole (a byte of 1252
/// for Latin-1 and the control characters, the same; past 16 bits too,
/// an emoji: the game makes UTF-8 of any code).
pub fn wparam(c: char) -> u32 {
    c as u32
}

pub fn install(cpu: &mut dyn Cpu) {
    if unsafe { mem::slice(TAKEN, 8) } != TAKEN_BYTES || unsafe { mem::slice(MADE, 5) } != MADE_BYTES {
        log::error!("typing: Game.dll's WM_CHAR isn't what's expected");
        return;
    }
    let taken = hook::probe(cpu, TAKEN, 8, |r| WIDE.store(if r.ebx > 0xFF { r.ebx } else { 0 }, Ordering::Relaxed));
    let made = hook::probe_mut(cpu, MADE, 5, |r| {
        let w = WIDE.swap(0, Ordering::Relaxed);
        if w != 0 {
            r.eax = w;
        }
    });
    for e in [taken, made].into_iter().filter_map(Result::err) {
        log::error!("typing: {e}");
    }
}
