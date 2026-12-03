//! ijl15.dll's `ijlRead` (Intel's JPEG library, ordinal 4) in Rust: the
//! game's JPEG textures (BLP1's mips: a shared header and each mip's data,
//! four channels stored as they are, B, G, R, A) decoded natively by
//! blp-rs's `ijl` (the library's way, to the byte), not by the library's
//! code emulated (most of a map's loading).
//!
//! What the game asks (game.dll 1.26a, every call): `IJL_JBUFF_READWHOLEIMAGE`
//! from bytes, four channels, `IJL_OTHER` both sides (no color
//! conversion), no padding. Anything else goes to the original.
//! `WC3RUN_SHADOW=1`: the original decodes (the game gets its pixels),
//! ours too, the two compared.

use super::Replacement;
use crate::cpu::Call;
use crate::hook::{self, Regs32};
use crate::mem;

/// `JPEG_CORE_PROPERTIES`' fields, by their place (32-bit words).
mod field {
    pub const USE_JPEG_PROPERTIES: u32 = 0;
    pub const DIB_BYTES: u32 = 1;
    pub const DIB_WIDTH: u32 = 2;
    pub const DIB_HEIGHT: u32 = 3;
    pub const DIB_PAD_BYTES: u32 = 4;
    pub const DIB_CHANNELS: u32 = 5;
    pub const DIB_COLOR: u32 = 6;
    pub const JPG_FILE: u32 = 8;
    pub const JPG_BYTES: u32 = 9;
    pub const JPG_SIZE_BYTES: u32 = 10;
    pub const JPG_WIDTH: u32 = 11;
    pub const JPG_HEIGHT: u32 = 12;
    pub const JPG_CHANNELS: u32 = 13;
    pub const JPG_COLOR: u32 = 14;
}

const JBUFF_READWHOLEIMAGE: u32 = 3;
const IJL_OTHER: u32 = 0xFF;

fn get(props: u32, f: u32) -> u32 {
    unsafe { mem::read_u32(props + 4 * f) }
}

/// The image's pixels as the library gives them (rows from the top, four
/// bytes each), if ours decodes what was asked.
fn decode(props: u32, io: u32) -> Option<(u32, u32, Vec<u8>)> {
    use field::*;
    let asked = io == JBUFF_READWHOLEIMAGE
        && get(props, USE_JPEG_PROPERTIES) == 0
        && get(props, JPG_FILE) == 0
        && get(props, DIB_CHANNELS) == 4
        && get(props, DIB_COLOR) == IJL_OTHER
        && get(props, DIB_PAD_BYTES) == 0
        && get(props, JPG_COLOR) == IJL_OTHER;
    if !asked {
        return None;
    }
    let data = unsafe { mem::slice(get(props, JPG_BYTES), get(props, JPG_SIZE_BYTES)) };
    let (w, h, pixels) = blp::ijl::decode(data)?;
    (get(props, DIB_WIDTH) == w && get(props, DIB_HEIGHT) == h).then_some((w, h, pixels))
}

fn read_h(c: &mut Call) -> u64 {
    use field::*;
    let (props, io) = (c.arg(0), c.arg(1));
    let original = || super::original_of("ijlRead");
    if std::env::var_os("WC3RUN_SHADOW").is_some() {
        let Some(o) = original() else { return 0 };
        let r = hook::call_regs(c.cpu, o, Regs32::default(), &[props, io]);
        if r == 0 {
            let theirs = |w: u32, h: u32| unsafe { mem::slice(get(props, DIB_BYTES), w * h * 4) };
            match decode(props, io) {
                Some((w, h, ours)) => compare(w, h, theirs(w, h), &ours),
                None => {
                    let n = LEFT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                    if n <= 20 {
                        log::warn!("ijlRead: io {io}, {}x{}: not ours (the library's)", get(props, DIB_WIDTH), get(props, DIB_HEIGHT));
                    }
                }
            }
        }
        return r as u64;
    }
    let Some((w, h, pixels)) = decode(props, io) else {
        let Some(o) = original() else { return 0 };
        return hook::call_regs(c.cpu, o, Regs32::default(), &[props, io]) as u64;
    };
    unsafe {
        mem::write(get(props, DIB_BYTES), &pixels);
        mem::write_u32(props + 4 * JPG_WIDTH, w);
        mem::write_u32(props + 4 * JPG_HEIGHT, h);
        mem::write_u32(props + 4 * JPG_CHANNELS, 4);
    }
    // IJL_OK.
    0
}

/// Images ours doesn't decode, shadowed.
static LEFT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The two decodings compared: counted, the first differences logged.
fn compare(w: u32, h: u32, theirs: &[u8], ours: &[u8]) {
    use std::sync::atomic::{AtomicU64, Ordering};
    static IMAGES: AtomicU64 = AtomicU64::new(0);
    static DIFFERING: AtomicU64 = AtomicU64::new(0);
    let n = IMAGES.fetch_add(1, Ordering::Relaxed) + 1;
    let off: Vec<i32> = theirs.iter().zip(ours).map(|(&a, &b)| b as i32 - a as i32).filter(|&d| d != 0).collect();
    if !off.is_empty() {
        let d = DIFFERING.fetch_add(1, Ordering::Relaxed) + 1;
        if d <= 20 {
            let most = off.iter().map(|d| d.abs()).max().unwrap_or(0);
            log::warn!("ijlRead: {w}x{h}: {} of {} bytes differ (at most by {most})", off.len(), theirs.len());
        }
    }
    if n.is_power_of_two() || n.is_multiple_of(1000) {
        log::info!("ijlRead: {n} images, {} differing; {} not ours", DIFFERING.load(Ordering::Relaxed), LEFT.load(Ordering::Relaxed));
    }
}

pub const READ: Replacement = Replacement {
    name: "ijlRead",
    at: 0x6003_33D0,
    starts: &[0x55, 0x8B, 0xEC, 0x6A, 0xFF, 0x68, 0x9C, 0x77, 0x05, 0x60],
    pop: 8,
    handler: read_h,
    check: None,
    eax: false,
};
