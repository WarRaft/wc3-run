//! ijl15.dll's `ijlRead` (Intel's JPEG library, ordinal 4) in Rust: the
//! game's JPEG textures (BLP1's mips: a shared header and each mip's data,
//! four channels stored as they are, B, G, R, A) decoded natively, not by
//! the library's code emulated (most of a map's loading).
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
    let (w, h, pixels) = Jpeg::decode(data)?;
    (get(props, DIB_WIDTH) == w && get(props, DIB_HEIGHT) == h).then_some((w, h, pixels))
}

/// A baseline JPEG of four channels, each 8x8 blocks one by one (no
/// subsampling, no restarts), decoded as the library does: its
/// dequantization (16-bit products), its integer IDCT ([`idct`]), its
/// channels stored as they are. Anything else: `None` (the library's).
struct Jpeg<'a> {
    data: &'a [u8],
    at: usize,
    quant: [[i16; 64]; 4],
    /// Huffman tables: DC 0..4, AC 4..8.
    tables: [Option<Huffman>; 8],
}

/// A frame: width, height, each channel's (id, quantization table).
type Frame = (u32, u32, Vec<(u8, usize)>);

/// A Huffman table as JPEG's F.2.2.3 decodes it.
#[derive(Clone)]
struct Huffman {
    max: [i32; 18],
    offset: [i32; 17],
    values: Vec<u8>,
}

impl Huffman {
    fn new(counts: &[u8], values: &[u8]) -> Huffman {
        let (mut max, mut offset) = ([-1i32; 18], [0i32; 17]);
        let (mut code, mut k) = (0i32, 0i32);
        for l in 1..=16 {
            let n = counts[l - 1] as i32;
            offset[l] = k - code;
            if n > 0 {
                code += n;
                max[l] = code - 1;
            }
            k += n;
            code <<= 1;
        }
        max[17] = i32::MAX;
        Huffman { max, offset, values: values.to_vec() }
    }
}

/// Natural order of the zigzag's places.
const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43,
    36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

/// The entropy-coded bits: a marker (or the end) gives zeros.
struct Bits<'a> {
    data: &'a [u8],
    at: usize,
    acc: u32,
    n: u32,
}

impl Bits<'_> {
    fn bit(&mut self) -> u32 {
        if self.n == 0 {
            let mut b = 0;
            if self.at < self.data.len() {
                b = self.data[self.at];
                if b == 0xFF {
                    match self.data.get(self.at + 1) {
                        Some(0) => self.at += 2,
                        _ => b = 0,
                    }
                } else {
                    self.at += 1;
                }
            }
            self.acc = b as u32;
            self.n = 8;
        }
        self.n -= 1;
        self.acc >> self.n & 1
    }

    fn bits(&mut self, n: u32) -> u32 {
        (0..n).fold(0, |v, _| v << 1 | self.bit())
    }

    fn decode(&mut self, t: &Huffman) -> Option<u8> {
        let mut code = 0i32;
        for l in 1..=16 {
            code = code << 1 | self.bit() as i32;
            if code <= t.max[l] {
                return t.values.get((code + t.offset[l]) as usize).copied();
            }
        }
        None
    }

    /// `s` bits as JPEG's EXTEND makes them a value.
    fn value(&mut self, s: u8) -> i32 {
        if s == 0 {
            return 0;
        }
        let v = self.bits(s as u32) as i32;
        if v < 1 << (s - 1) { v - (1 << s) + 1 } else { v }
    }
}

impl<'a> Jpeg<'a> {
    fn u8(&mut self) -> Option<u8> {
        let b = *self.data.get(self.at)?;
        self.at += 1;
        Some(b)
    }

    fn u16(&mut self) -> Option<usize> {
        Some((self.u8()? as usize) << 8 | self.u8()? as usize)
    }

    fn decode(data: &'a [u8]) -> Option<(u32, u32, Vec<u8>)> {
        let mut j = Jpeg { data, at: 0, quant: [[0; 64]; 4], tables: Default::default() };
        if j.u16()? != 0xFFD8 {
            return None;
        }
        let mut frame: Option<Frame> = None;
        loop {
            if j.u8()? != 0xFF {
                return None;
            }
            let mut marker = j.u8()?;
            while marker == 0xFF {
                marker = j.u8()?;
            }
            let len = j.u16()?.checked_sub(2)?;
            let end = j.at + len;
            if end > data.len() {
                return None;
            }
            match marker {
                // DQT
                0xDB => {
                    while j.at < end {
                        let pq = j.u8()?;
                        let (precision, t) = (pq >> 4, (pq & 15) as usize);
                        if t > 3 {
                            return None;
                        }
                        for &k in &ZIGZAG {
                            let q = if precision == 0 { j.u8()? as i16 } else { j.u16()? as i16 };
                            j.quant[t][k] = q;
                        }
                    }
                }
                // DHT
                0xC4 => {
                    while j.at < end {
                        let tc = j.u8()?;
                        let (class, t) = ((tc >> 4) as usize, (tc & 15) as usize);
                        if class > 1 || t > 3 {
                            return None;
                        }
                        let counts = data.get(j.at..j.at + 16)?.to_vec();
                        j.at += 16;
                        let n: usize = counts.iter().map(|&c| c as usize).sum();
                        let values = data.get(j.at..j.at + n)?;
                        j.at += n;
                        j.tables[class * 4 + t] = Some(Huffman::new(&counts, values));
                    }
                }
                // SOF0, baseline: 8 bits, four channels of 1x1.
                0xC0 => {
                    if j.u8()? != 8 {
                        return None;
                    }
                    let (h, w) = (j.u16()? as u32, j.u16()? as u32);
                    let n = j.u8()?;
                    if n != 4 || w == 0 || h == 0 {
                        return None;
                    }
                    let mut channels = Vec::new();
                    for _ in 0..n {
                        let (id, hv, t) = (j.u8()?, j.u8()?, j.u8()?);
                        if hv != 0x11 || t > 3 {
                            return None;
                        }
                        channels.push((id, t as usize));
                    }
                    frame = Some((w, h, channels));
                }
                // SOS: one scan of every channel.
                0xDA => {
                    let (w, h, channels) = frame?;
                    if j.u8()? as usize != channels.len() {
                        return None;
                    }
                    let mut tables = Vec::new();
                    for &(id, q) in &channels {
                        let (sid, td) = (j.u8()?, j.u8()?);
                        if sid != id {
                            return None;
                        }
                        let dc = j.tables[(td >> 4) as usize].clone()?;
                        let ac = j.tables[4 + (td & 15) as usize].clone()?;
                        tables.push((dc, ac, q));
                    }
                    if (j.u8()?, j.u8()?, j.u8()?) != (0, 63, 0) {
                        return None;
                    }
                    return j.scan(w, h, &tables);
                }
                // Other markers (APPn, COM) skipped; the rest not ours.
                0xE0..=0xEF | 0xFE => {}
                _ => return None,
            }
            j.at = end;
        }
    }

    fn scan(&self, w: u32, h: u32, tables: &[(Huffman, Huffman, usize)]) -> Option<(u32, u32, Vec<u8>)> {
        let mut bits = Bits { data: self.data, at: self.at, acc: 0, n: 0 };
        let (bw, bh) = (w.div_ceil(8) as usize, h.div_ceil(8) as usize);
        let mut out = vec![0u8; (w * h * 4) as usize];
        let mut pred = [0i32; 4];
        for by in 0..bh {
            for bx in 0..bw {
                for (c, (dc, ac, q)) in tables.iter().enumerate() {
                    let mut block = [0i16; 64];
                    let s = bits.decode(dc)?;
                    if s > 11 {
                        return None;
                    }
                    pred[c] += bits.value(s);
                    block[0] = pred[c] as i16;
                    let mut k = 1;
                    while k < 64 {
                        let rs = bits.decode(ac)?;
                        let (r, s) = (rs >> 4, rs & 15);
                        if s == 0 {
                            if r != 15 {
                                break;
                            }
                            k += 16;
                            continue;
                        }
                        k += r as usize;
                        if k > 63 {
                            return None;
                        }
                        block[ZIGZAG[k]] = bits.value(s) as i16;
                        k += 1;
                    }
                    // The library's dequantization: 16-bit products.
                    for (b, &q) in block.iter_mut().zip(&self.quant[*q]) {
                        *b = (*b as i32).wrapping_mul(q as i32) as i16;
                    }
                    let samples = idct(&block);
                    for y in 0..8 {
                        let py = by * 8 + y;
                        if py >= h as usize {
                            break;
                        }
                        for x in 0..8 {
                            let px = bx * 8 + x;
                            if px >= w as usize {
                                break;
                            }
                            out[(py * w as usize + px) * 4 + c] = samples[y * 8 + x];
                        }
                    }
                }
            }
        }
        Some((w, h, out))
    }
}

/// ijl15.dll's integer IDCT (+0x27900, the one it uses on every processor:
/// rows to 32-bit sums at 12 bits, columns to samples at 21, plus 128,
/// held to 0..255), as its code does it.
fn idct(c: &[i16; 64]) -> [u8; 64] {
    let m = |a: i32, k: i32| a.wrapping_mul(k);
    let mut t = [0i32; 64];
    for r in 0..8 {
        let x = |i: usize| c[r * 8 + i] as i32;
        let a = m(x(1), 0x7D8A).wrapping_add(m(x(7), 0x18F9));
        let b = m(x(1), 0x18F9).wrapping_add(m(x(7), -0x7D8A));
        let cc = m(x(5), 0x471D).wrapping_add(m(x(3), 0x6A6E));
        let d = m(x(5), 0x6A6E).wrapping_add(m(x(3), -0x471D));
        let e = m(a.wrapping_add(cc).wrapping_add(0x800) >> 12, 0x16A1);
        let a_c = a.wrapping_sub(cc);
        let even1 = m(x(2), 0xA73D).wrapping_add(m(x(6), 0x4546));
        let even2 = m(x(2), 0x4546).wrapping_add(m(x(6), -0xA73D));
        let s0 = x(0).wrapping_add(x(4)) << 15;
        let d0 = x(0).wrapping_sub(x(4)) << 15;
        let p = s0.wrapping_add(even1);
        let n = s0.wrapping_sub(even1);
        let o = &mut t[r * 8..r * 8 + 8];
        o[7] = p.wrapping_sub(e).wrapping_add(0x800) >> 12;
        o[0] = e.wrapping_add(p).wrapping_add(0x800) >> 12;
        let f = m(b.wrapping_add(d).wrapping_add(0x800) >> 12, 0x16A1);
        let b_d = b.wrapping_sub(d);
        o[3] = f.wrapping_add(n).wrapping_add(0x800) >> 12;
        o[4] = n.wrapping_sub(f).wrapping_add(0x800) >> 12;
        let (u, v) = (a_c.wrapping_add(b_d), a_c.wrapping_sub(b_d));
        let q = d0.wrapping_add(even2);
        let z = d0.wrapping_sub(even2);
        o[1] = u.wrapping_add(q).wrapping_add(0x800) >> 12;
        o[6] = q.wrapping_sub(u).wrapping_add(0x800) >> 12;
        o[2] = v.wrapping_add(z).wrapping_add(0x800) >> 12;
        o[5] = z.wrapping_sub(v).wrapping_add(0x800) >> 12;
    }
    let mut out = [0u8; 64];
    for col in 0..8 {
        let x = |i: usize| t[i * 8 + col];
        let a = m(x(1), 0x7D8A).wrapping_add(m(x(7), 0x18F9));
        let b = m(x(1), 0x18F9).wrapping_add(m(x(7), -0x7D8A));
        let cc = m(x(5), 0x471D).wrapping_add(m(x(3), 0x6A6E));
        let d = m(x(5), 0x6A6E).wrapping_add(m(x(3), -0x471D));
        let e = m(a.wrapping_add(cc).wrapping_add(0x800) >> 12, 0x16A1);
        let a_c = a.wrapping_sub(cc);
        let even1 = m(x(2), 0xA73D).wrapping_add(m(x(6), 0x4546));
        let even2 = m(x(2), 0x4546).wrapping_add(m(x(6), -0xA73D));
        let s0 = x(0).wrapping_add(x(4)) << 15;
        let d0 = x(0).wrapping_sub(x(4)) << 15;
        let p = s0.wrapping_add(even1);
        let n = s0.wrapping_sub(even1);
        let f = m(b.wrapping_add(d).wrapping_add(0x800) >> 12, 0x16A1);
        let b_d = b.wrapping_sub(d);
        let (u, v) = (a_c.wrapping_add(b_d), a_c.wrapping_sub(b_d));
        let q = d0.wrapping_add(even2);
        let z = d0.wrapping_sub(even2);
        let s = |v: i32| ((v.wrapping_add(0x10_0000) >> 21) + 0x80).clamp(0, 255) as u8;
        let rows = [
            s(e.wrapping_add(p)),
            s(u.wrapping_add(q)),
            s(v.wrapping_add(z)),
            s(f.wrapping_add(n)),
            s(n.wrapping_sub(f)),
            s(z.wrapping_sub(v)),
            s(q.wrapping_sub(u)),
            s(p.wrapping_sub(e)),
        ];
        for (y, v) in rows.into_iter().enumerate() {
            out[y * 8 + col] = v;
        }
    }
    out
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
