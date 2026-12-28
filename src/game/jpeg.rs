//! ijl15.dll (Intel's JPEG library) in Rust: the game's JPEG textures
//! (BLP1's mips: a shared header and each mip's data, four channels stored
//! as they are, B, G, R, A) decoded natively by blp-rs's `ijl` (the
//! library's way, to the byte). The file itself isn't loaded, nor needed.
//!
//! Game.dll calls three of its functions: `ijlInit` (#2), `ijlRead` (#4),
//! `ijlFree` (#3), and asks one thing (1.26a): `IJL_JBUFF_READWHOLEIMAGE`
//! from bytes, four channels, `IJL_OTHER` both sides (no color
//! conversion), no padding.
//!
//! `WC3RUN_IJL=1` loads the library from the game's folder, its `ijlRead`
//! replaced by the same code (`WC3RUN_ORIGINAL=1`: not); with
//! `WC3RUN_SHADOW=1` the library decodes (the game gets its pixels), ours
//! too, the two compared. `examples/ijl.rs`: the two on any JPEGs.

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
/// What the library answers for a JPEG it can't read (any but 0 is an error
/// to the game).
const BAD_DATA: u64 = -5i32 as u32 as u64;

fn get(props: u32, f: u32) -> u32 {
    unsafe { mem::read_u32(props + 4 * f) }
}

/// What's asked is what the game asks.
fn known(props: u32, io: u32) -> bool {
    use field::*;
    io == JBUFF_READWHOLEIMAGE
        && get(props, USE_JPEG_PROPERTIES) == 0
        && get(props, JPG_FILE) == 0
        && get(props, DIB_CHANNELS) == 4
        && get(props, DIB_COLOR) == IJL_OTHER
        && get(props, DIB_PAD_BYTES) == 0
        && get(props, JPG_COLOR) == IJL_OTHER
}

fn decode(props: u32) -> Option<blp::ijl::Image> {
    use field::*;
    blp::ijl::image(unsafe { mem::slice(get(props, JPG_BYTES), get(props, JPG_SIZE_BYTES)) })
}

/// The image put in a bitmap of `w` x `h` as the library puts it: its
/// blocks as far as the bitmap goes, the channels it has.
pub(super) fn put(i: &blp::ijl::Image, out: &mut [u8], w: u32, h: u32) {
    let (row, from) = (w as usize * 4, i.full.0 as usize * 4);
    if row == 0 {
        return;
    }
    let n = row.min(from);
    for (out, line) in out.chunks_exact_mut(row).zip(i.pixels.chunks_exact(from)).take(h as usize) {
        if i.channels == 4 {
            out[..n].copy_from_slice(&line[..n]);
            continue;
        }
        for (o, p) in out[..n].chunks_exact_mut(4).zip(line.chunks_exact(4)) {
            o[..i.channels].copy_from_slice(&p[..i.channels]);
        }
    }
}

/// `ijlRead(props, io)`.
fn read(props: u32, io: u32) -> u64 {
    use field::*;
    if !known(props, io) {
        log::error!("ijlRead: io {io}, not as Game.dll 1.26a asks: not done");
        return BAD_DATA;
    }
    let jpeg = unsafe { mem::slice(get(props, JPG_BYTES), get(props, JPG_SIZE_BYTES)) };
    if super::pictures::later(jpeg, get(props, DIB_WIDTH), get(props, DIB_HEIGHT), get(props, DIB_BYTES)) {
        return 0;
    }
    // Broken, or with no end: the library refuses it, the game has no such
    // texture.
    let Some(i) = decode(props) else {
        log::warn!("ijlRead: a broken JPEG ({}x{}, {} bytes)", get(props, DIB_WIDTH), get(props, DIB_HEIGHT), get(props, JPG_SIZE_BYTES));
        return BAD_DATA;
    };
    let (w, h) = (get(props, DIB_WIDTH), get(props, DIB_HEIGHT));
    let (out, size) = (get(props, DIB_BYTES), w * h * 4);
    unsafe {
        if i.channels == 4 && i.full.0 == w && i.full.1 >= h {
            mem::write(out, &i.pixels[..size as usize]);
        } else {
            let mut pixels = mem::slice(out, size).to_vec();
            put(&i, &mut pixels, w, h);
            mem::write(out, &pixels);
        }
        mem::write_u32(props + 4 * JPG_WIDTH, i.width);
        mem::write_u32(props + 4 * JPG_HEIGHT, i.height);
        mem::write_u32(props + 4 * JPG_CHANNELS, i.channels as u32);
    }
    0
}

/// The library's functions for Game.dll's imports (by ordinal).
pub fn get_import(name: &str) -> crate::win::Imp {
    use crate::win::stdcall;
    match name {
        // ijlInit: JPEG_CORE_PROPERTIES' first words as it leaves them
        // (the rest is the library's own state).
        "#2" => stdcall(1, |c| {
            const START: [u32; 21] = [0, 0, 0, 0, 0, 3, 2, 0, 0, 0, 0, 0, 0, 3, 3, 1, 0, 0, 1, 1, 75];
            for (i, v) in START.into_iter().enumerate() {
                unsafe { mem::write_u32(c.arg(0) + 4 * i as u32, v) };
            }
            0
        }),
        // ijlFree: nothing kept.
        "#3" => stdcall(1, |_| 0),
        "#4" => stdcall(2, |c| read(c.arg(0), c.arg(1))),
        _ => None,
    }
}

/// The library's own, replaced (`WC3RUN_IJL=1`).
fn read_h(c: &mut Call) -> u64 {
    use field::*;
    let (props, io) = (c.arg(0), c.arg(1));
    if std::env::var_os("WC3RUN_SHADOW").is_none() {
        return read(props, io);
    }
    let Some(o) = super::original_of("ijlRead") else { return BAD_DATA };
    let (w, h) = (get(props, DIB_WIDTH), get(props, DIB_HEIGHT));
    // What the library leaves alone is in ours too.
    let out = || unsafe { mem::slice(get(props, DIB_BYTES), w * h * 4) };
    let mut ours = out().to_vec();
    let r = hook::call_regs(c.cpu, o, Regs32::default(), &[props, io]);
    match decode(props).filter(|_| known(props, io)) {
        Some(i) => put(&i, &mut ours, w, h),
        None if r != 0 => return r as u64,
        None => log::warn!("ijlRead: io {io}, {w}x{h}: the library's, not ours"),
    }
    if r != 0 {
        log::warn!("ijlRead: io {io}, {w}x{h}: ours, not the library's ({})", r as i32);
    } else {
        compare(w, h, out(), &ours);
    }
    r as u64
}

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
        log::info!("ijlRead: {n} images, {} differing", DIFFERING.load(Ordering::Relaxed));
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
