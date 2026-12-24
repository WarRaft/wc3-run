//! Storm's undoing of its methods (1.26a) in Rust, on good input and bad
//! alike: PKWARE DCL's explode (0x15039bc0), zlib 1.1.4's inflate
//! (0x1503ba50), IMA ADPCM (0x1500d240); Huffman's in `huff`. What's made
//! before the input is found bad stays made, as Storm's.

include!("implode_tables.rs");

use crate::mem;

/// Where Storm would read what isn't there: the address.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Fault(pub u32);

/// A method's input and output. Read as Storm reads: from memory as it is
/// at that moment (what's put out already seen where the two overlap), and
/// by Huffman and ADPCM past the input's end, which neither looks at.
pub struct Io {
    pub src: u32,
    dst: u32,
    pub room: usize,
    pub out: Vec<u8>,
    /// How much of `out` Storm has written by now (inflate's stays in its
    /// window for a while).
    seen: usize,
    /// Up to where the input's known to be there.
    there: u32,
}

impl Io {
    pub fn new(src: u32, n: u32, dst: u32, room: usize) -> Io {
        Io { src, dst, room, out: Vec::with_capacity(room.min(0x10_0000)), seen: 0, there: src.wrapping_add(n) }
    }

    fn byte(&self, at: u32) -> u8 {
        let i = at.wrapping_sub(self.dst) as usize;
        if i < self.seen {
            return self.out[i];
        }
        unsafe { *(at as usize as *const u8) }
    }

    /// `n` bytes at `at` as a number, the first lowest: the input's, or
    /// past it, if there's memory there.
    pub fn read(&mut self, at: u32, n: u32) -> Result<u32, Fault> {
        while at.wrapping_add(n) > self.there {
            let from = self.there.max(at);
            let page = (from & !0xFFF).wrapping_add(0x1000);
            if page == 0 || !mem::readable(from, page - from) {
                return Err(Fault(from));
            }
            self.there = page;
        }
        Ok((0..n).fold(0, |v, i| v | (self.byte(at + i) as u32) << (8 * i)))
    }

    /// Written at once, as much as there's room for.
    pub fn put(&mut self, bytes: &[u8]) {
        let n = bytes.len().min(self.room - self.out.len());
        self.out.extend_from_slice(&bytes[..n]);
        self.seen = self.out.len();
    }
}

/// Storm's IMA ADPCM undoing (0x1500d240): from the input's third byte the
/// first sample of each channel (whether they're in the input or not, as
/// the shift, its second byte), then a byte a sample, the channels taking
/// turns: 0x80 the sample again and a step down, 0x81 and 0x82 the step 8
/// up and 8 down (0x82 none of Storm's own packing's; the channel's turn
/// kept), above them nothing (the turn lost), else the sample's change.
/// Till the input's end or no room for a sample.
pub fn adpcm(io: &mut Io, n: u32, channels: u32) -> Result<(), Fault> {
    use super::scomp::{STEPS, STEP_CHANGES};
    let end = io.src.wrapping_add(n);
    let mut at = io.src.wrapping_add(2);
    let (mut step, mut sample) = ([0x2Ci32; 2], [0i32; 2]);
    for s in sample.iter_mut().take(channels as usize) {
        *s = io.read(at, 2)? as u16 as i16 as i32;
        at = at.wrapping_add(2);
        if io.room - io.out.len() < 2 {
            return Ok(());
        }
        io.put(&(*s as i16).to_le_bytes());
    }
    let mut ch = channels as usize - 1;
    while at < end {
        if channels == 2 {
            ch ^= 1;
        }
        let b = io.byte(at);
        at += 1;
        match b {
            0x80 => {
                step[ch] = (step[ch] - 1).max(0);
                if io.room - io.out.len() < 2 {
                    break;
                }
                io.put(&(sample[ch] as i16).to_le_bytes());
            }
            0x81 | 0x82 => {
                step[ch] = if b == 0x81 { (step[ch] + 8).min(0x58) } else { (step[ch] - 8).max(0) };
                if channels == 2 {
                    ch ^= 1;
                }
            }
            0x83.. => {}
            _ => {
                let size = STEPS[step[ch] as usize];
                let shift = io.byte(io.src.wrapping_add(1)) & 0x1F;
                let mut d = size >> shift;
                for bit in 0..6 {
                    if b >> bit & 1 != 0 {
                        d += size >> bit;
                    }
                }
                sample[ch] = if b & 0x40 != 0 { (sample[ch] - d).max(-0x8000) } else { (sample[ch] + d).min(0x7FFF) };
                if io.room - io.out.len() < 2 {
                    break;
                }
                io.put(&(sample[ch] as i16).to_le_bytes());
                step[ch] = (step[ch] + STEP_CHANGES[(b & 0x1F) as usize]).clamp(0, 0x58);
            }
        }
    }
    Ok(())
}

/// Explode's state is this big, SMemAlloc'd and not zeroed.
pub const EXPLODE_STATE: u32 = 0x3134;

struct Explode<'a> {
    io: &'a mut Io,
    /// Where the input's next piece is, and its end.
    next: u32,
    end: u32,
    piece: Vec<u8>,
    at: usize,
    bits: u32,
    /// How many of `bits` are there past the first 8.
    extra: u32,
    /// Storm's state, its places kept.
    m: Vec<u8>,
}

/// In Storm's state: what's made (0x1000 kept, then up to 0x1206 more),
/// the codes by the next 8 bits (distances, lengths, ASCII's four), and
/// ASCII's codes' lengths.
const MADE: usize = 0x30;
const DISTS: usize = 0x2A34;
const LENS: usize = 0x2B34;
const ASC: usize = 0x2C34;
const ASC_4: usize = 0x2D34;
const ASC_6: usize = 0x2E34;
const ASC_8: usize = 0x2EB4;
const ASC_BITS: usize = 0x2FB4;

/// A code's length's base.
const LEN_BASE: [u32; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 0xA, 0xE, 0x16, 0x26, 0x46, 0x86, 0x106];

impl Explode<'_> {
    /// The next piece of the input (0x800 at most) by Storm's callback.
    fn refill(&mut self) {
        let n = (self.end - self.next).min(0x800);
        self.piece = (0..n).map(|i| self.io.byte(self.next + i)).collect();
        self.next += n;
    }

    /// 0x1503a070: `n` bits gone; None: no more input (what was left of
    /// `bits` gone all the same).
    fn waste(&mut self, n: u32) -> Option<()> {
        if self.extra >= n {
            self.extra -= n;
            self.bits >>= n;
            return Some(());
        }
        self.bits >>= self.extra;
        if self.at == self.piece.len() {
            self.refill();
            self.at = 0;
            if self.piece.is_empty() {
                return None;
            }
        }
        self.bits |= (self.piece[self.at] as u32) << 8;
        self.at += 1;
        self.bits >>= n - self.extra;
        self.extra = self.extra + 8 - n;
        Some(())
    }

    fn low(&self) -> usize {
        (self.bits & 0xFF) as usize
    }

    fn codes(&mut self, at: usize, codes: &[u8], lens: &[u8]) {
        for (i, (&c, &l)) in codes.iter().zip(lens).enumerate().rev() {
            for k in (c as usize..0x100).step_by(1 << l) {
                self.m[at + k] = i as u8;
            }
        }
    }

    /// 0x1503a140.
    fn ascii_codes(&mut self) {
        self.m[ASC_BITS..ASC_BITS + 0x100].copy_from_slice(&ASCII_BITS);
        for i in (0..0x100).rev() {
            let (code, len) = (ASCII_CODES[i] as usize, ASCII_BITS[i]);
            let (table, top, skip) = if len <= 8 {
                (ASC, 0x100, 0)
            } else if code & 0xFF == 0 {
                (ASC_8, 0x100, 8)
            } else {
                self.m[ASC + (code & 0xFF)] = 0xFF;
                if code & 0x3F != 0 { (ASC_4, 0x100, 4) } else { (ASC_6, 0x80, 6) }
            };
            self.m[ASC_BITS + i] = len - skip;
            for k in (code >> skip..top).step_by(1 << (len - skip)) {
                self.m[table + k] = i as u8;
            }
        }
    }

    /// 0x15039e40: a byte, or 0x100 and a repetition's length less 2, the
    /// last (0x305) the end; None: no more input.
    fn literal(&mut self, ascii: bool) -> Option<u32> {
        let repeats = self.bits & 1 != 0;
        self.waste(1)?;
        if repeats {
            let i = self.m[LENS + self.low()] as usize;
            self.waste(LEN_BITS[i] as u32)?;
            let more = EX_LEN_BITS[i] as u32;
            if more == 0 {
                return Some(0x100 + i as u32);
            }
            let v = self.bits & ((1 << more) - 1);
            // (Storm lets the end's own be cut short: it ends there anyway.)
            self.waste(more)?;
            return Some(0x100 + LEN_BASE[i] + v);
        }
        if !ascii {
            let v = self.bits & 0xFF;
            self.waste(8)?;
            return Some(v);
        }
        let v = if self.low() == 0 {
            self.waste(8)?;
            self.m[ASC_8 + self.low()]
        } else {
            match self.m[ASC + self.low()] {
                0xFF if self.bits & 0x3F != 0 => {
                    self.waste(4)?;
                    self.m[ASC_4 + self.low()]
                }
                0xFF => {
                    self.waste(6)?;
                    self.m[ASC_6 + (self.bits & 0x7F) as usize]
                }
                v => v,
            }
        };
        self.waste(self.m[ASC_BITS + v as usize] as u32)?;
        Some(v as u32)
    }

    /// 0x15039ff0: how far back a repetition is.
    fn distance(&mut self, len: usize, dict_bits: u32) -> Option<usize> {
        let i = self.m[DISTS + self.low()] as u32;
        self.waste(DIST_BITS[i as usize] as u32)?;
        let low = if len == 2 { 2 } else { dict_bits };
        let v = i << low | self.bits & ((1 << low) - 1);
        self.waste(low)?;
        Some(v as usize + 1)
    }
}

/// Storm's explode: less than 5 bytes, a dictionary not of 4 to 6 bits or
/// a type past 1: nothing. Else till the end's code or the input's end.
/// `state`: what Storm's SMemAlloc'd state holds: a repetition from before
/// the start is of what's there.
pub fn explode(io: &mut Io, n: u32, state: Vec<u8>) {
    let (src, end) = (io.src, io.src.wrapping_add(n));
    let mut w = Explode { io, next: src, end, piece: Vec::new(), at: 3, bits: 0, extra: 0, m: state };
    w.refill();
    if w.piece.len() <= 4 {
        return;
    }
    let (kind, dict_bits) = (w.piece[0], w.piece[1] as u32);
    w.bits = w.piece[2] as u32;
    if !(4..=6).contains(&dict_bits) || kind > 1 {
        return;
    }
    if kind == 1 {
        w.ascii_codes();
    }
    w.codes(LENS, &LEN_CODES, &LEN_BITS);
    w.codes(DISTS, &DIST_CODES, &DIST_BITS);
    let mut to = MADE + 0x1000;
    while let Some(v) = w.literal(kind == 1) {
        if v >= 0x305 {
            break;
        }
        if v < 0x100 {
            w.m[to] = v as u8;
            to += 1;
        } else {
            let len = v as usize - 0xFE;
            let Some(back) = w.distance(len, dict_bits) else { break };
            for _ in 0..len {
                w.m[to] = w.m[to - back];
                to += 1;
            }
        }
        if to >= MADE + 0x2000 {
            w.io.put(&w.m[MADE + 0x1000..MADE + 0x2000]);
            w.m.copy_within(MADE + 0x1000..to, MADE);
            to -= 0x1000;
        }
    }
    w.io.put(&w.m[MADE + 0x1000..to]);
}

/// An entry of inflate's tables (inftrees.h's inflate_huft): the bits it
/// takes; what it is: 0 a byte, 16 and more a length or distance (the low
/// 4 its extra bits), 32 the end, 64 no code, else the bits of the table
/// at `base` it goes on in.
#[derive(Clone, Copy, Default)]
struct Entry {
    what: u8,
    bits: u8,
    base: u32,
}

/// The most entries all tables of a block may have.
const MANY: usize = 1440;

#[rustfmt::skip]
const LENGTHS: [(u32, u8); 31] = [
    (3, 0), (4, 0), (5, 0), (6, 0), (7, 0), (8, 0), (9, 0), (10, 0), (11, 1), (13, 1), (15, 1), (17, 1), (19, 2), (23, 2), (27, 2), (31, 2),
    (35, 3), (43, 3), (51, 3), (59, 3), (67, 4), (83, 4), (99, 4), (115, 4), (131, 5), (163, 5), (195, 5), (227, 5), (258, 0), (0, 112), (0, 112),
];
#[rustfmt::skip]
const DISTANCES: [(u32, u8); 30] = [
    (1, 0), (2, 0), (3, 0), (4, 0), (5, 1), (7, 1), (9, 2), (13, 2), (17, 3), (25, 3), (33, 4), (49, 4), (65, 5), (97, 5), (129, 6), (193, 6),
    (257, 7), (385, 7), (513, 8), (769, 8), (1025, 9), (1537, 9), (2049, 10), (3073, 10), (4097, 11), (6145, 11), (8193, 12), (12289, 12),
    (16385, 13), (24577, 13),
];

/// inftrees.c's huft_build: the codes of `lens` into tables of `root` bits
/// and fewer, after those in `all`: the first's bits (0: no codes at all).
/// None: too many codes of a length, too many entries, or codes missing
/// (one of 1 bit alone may).
fn table(lens: &[u8], simple: usize, extra: &[(u32, u8)], root: usize, all: &mut Vec<Entry>) -> Option<usize> {
    let mut c = [0i32; 17];
    for &l in lens {
        c[l as usize] += 1;
    }
    if c[0] as usize == lens.len() {
        return Some(0);
    }
    let least = (1..=15).find(|&i| c[i] != 0)?;
    let most = (1..=15).rev().find(|&i| c[i] != 0)?;
    let l = root.max(least).min(most);
    // The codes missing are the longest ones, no codes.
    let mut y = 1i32 << least;
    for n in &c[least..most] {
        y -= n;
        if y < 0 {
            return None;
        }
        y <<= 1;
    }
    y -= c[most];
    if y < 0 {
        return None;
    }
    c[most] += y;
    let mut v: Vec<usize> = (0..lens.len()).filter(|&i| lens[i] != 0).collect();
    v.sort_by_key(|&i| lens[i]);
    let mut v = v.into_iter();
    // The depth's tables: where each is, the code it began at.
    let (mut tables, mut began) = ([0usize; 16], [0usize; 16]);
    let (mut depth, mut w, mut size, mut i) = (-1isize, -(l as isize), 0usize, 0usize);
    let mut r = Entry::default();
    for k in least..=most {
        for a in (0..c[k]).rev() {
            while k as isize > w + l as isize {
                depth += 1;
                w += l as isize;
                let widest = (most - w as usize).min(l);
                let mut j = k - w as usize;
                let mut f = 1i32 << j;
                if f > a + 1 {
                    f -= a + 1;
                    let mut n = k;
                    while j < widest {
                        j += 1;
                        if j == widest {
                            break;
                        }
                        f <<= 1;
                        n += 1;
                        if f <= c[n] {
                            break;
                        }
                        f -= c[n];
                    }
                }
                size = 1 << j;
                let at = all.len();
                if at + size > MANY {
                    return None;
                }
                all.resize(at + size, Entry::default());
                tables[depth as usize] = at;
                if depth > 0 {
                    began[depth as usize] = i;
                    r = Entry { what: j as u8, bits: l as u8, base: at as u32 };
                    all[tables[depth as usize - 1] + (i >> (w as usize - l))] = r;
                }
            }
            let under = w as usize;
            r.bits = (k - under) as u8;
            match v.next() {
                None => r.what = 128 + 64,
                Some(s) if s < simple => r = Entry { what: if s < 256 { 0 } else { 32 + 64 }, base: s as u32, ..r },
                Some(s) => r = Entry { what: extra[s - simple].1.wrapping_add(16 + 64), base: extra[s - simple].0, ..r },
            }
            let at = tables[depth as usize];
            for e in all[at..at + size].iter_mut().skip(i >> under).step_by(1 << (k - under)) {
                *e = r;
            }
            let mut j = 1 << (k - 1);
            while i & j != 0 {
                i ^= j;
                j >>= 1;
            }
            i ^= j;
            while i & ((1 << w) - 1) != began[depth as usize] {
                depth -= 1;
                w -= l as isize;
            }
        }
    }
    (y == 0 || most == 1).then_some(l)
}

struct Inflate<'a> {
    io: &'a mut Io,
    at: u32,
    end: u32,
    bits: u32,
    k: u32,
    /// The first byte made of what's before the start: what Storm's window
    /// holds there (its stack's memory) isn't known.
    before: Option<usize>,
}

/// Why inflate stops with no whole stream: none of it matters to Storm.
struct Stop;

impl Inflate<'_> {
    /// zlib's NEEDBITS: whole bytes till there are `n` bits. The input's
    /// end: stopped, though a shorter code may be whole in what's there.
    fn need(&mut self, n: u32) -> Result<(), Stop> {
        while self.k < n {
            if self.at == self.end {
                return Err(Stop);
            }
            self.bits |= (self.io.byte(self.at) as u32) << self.k;
            self.at += 1;
            self.k += 8;
        }
        Ok(())
    }

    fn drop(&mut self, n: u32) {
        self.bits = self.bits.checked_shr(n).unwrap_or(0);
        self.k -= n;
    }

    fn take(&mut self, n: u32) -> Result<u32, Stop> {
        self.need(n)?;
        let v = self.bits & ((1 << n) - 1);
        self.drop(n);
        Ok(v)
    }

    /// A byte into the window: written out when the window (0x8000) is
    /// full and one more comes (and at the end of a block's codes). More than the room: it can't end well, and
    /// all there's room for is made.
    fn put(&mut self, b: u8) -> Result<(), Stop> {
        let n = self.io.out.len();
        if n == self.io.room {
            return Err(Stop);
        }
        if n & 0x7FFF == 0 {
            self.io.seen = n;
        }
        self.io.out.push(b);
        Ok(())
    }

    /// A code by the tables from `at`, its first of `root` bits: as
    /// Storm, a table's whole width of bits there first.
    fn code(&mut self, all: &[Entry], mut at: usize, mut root: u32) -> Result<Entry, Stop> {
        loop {
            self.need(root)?;
            let e = all[at + (self.bits & ((1 << root) - 1)) as usize];
            self.drop(e.bits as u32);
            if e.what == 0 || e.what & (16 | 64) != 0 {
                return Ok(e);
            }
            at = e.base as usize;
            root = e.what as u32;
        }
    }

    /// The window's place till its end (none: full, not written yet).
    fn space(&self) -> usize {
        let n = self.io.out.len();
        if n & 0x7FFF == 0 && self.io.seen < n { 0 } else { 0x8000 - (n & 0x7FFF) }
    }

    /// inffast.c's UNGRAB: the whole bytes in `bits` back, as many as came
    /// since `from` (what they gave stays in `bits` above `k`, and what's
    /// read there again is or'ed over it, as in Storm).
    fn ungrab(&mut self, from: u32) {
        let n = (self.at - from).min(self.k >> 3);
        self.at -= n;
        self.k -= n * 8;
    }

    /// infcodes.c: till the end's code; with 258 bytes of the window and 10
    /// of the input there, as inffast.c: more bits read ahead, back when
    /// there aren't (only seen where the output goes over the input).
    fn codes(&mut self, all: &[Entry], lit: (usize, u32), dist: (usize, u32)) -> Result<(), Stop> {
        let mut fast = None;
        loop {
            if self.space() >= 258 && self.end - self.at >= 10 {
                fast.get_or_insert(self.at);
                self.need(20)?;
            } else if let Some(from) = fast.take() {
                self.ungrab(from);
            }
            let e = self.code(all, lit.0, lit.1)?;
            if e.what == 0 {
                self.put(e.base as u8)?;
                continue;
            }
            if e.what & 16 == 0 {
                if e.what & 32 == 0 {
                    return Err(Stop);
                }
                if let Some(from) = fast {
                    self.ungrab(from);
                }
                // A byte too many taken goes back.
                if self.k > 7 {
                    self.k -= 8;
                    self.at -= 1;
                }
                // What's in the window written out.
                self.io.seen = self.io.out.len();
                return Ok(());
            }
            let len = e.base + self.take(e.what as u32 & 15)?;
            if fast.is_some() {
                self.need(15)?;
            }
            let e = self.code(all, dist.0, dist.1)?;
            if e.what & 16 == 0 {
                return Err(Stop);
            }
            let back = (e.base + self.take(e.what as u32 & 15)?) as usize;
            for _ in 0..len {
                let n = self.io.out.len();
                let b = if back <= n { self.io.out[n - back] } else { 0 };
                if back > n && n < self.io.room {
                    self.before.get_or_insert(n);
                }
                self.put(b)?;
            }
        }
    }

    fn stored(&mut self) -> Result<(), Stop> {
        self.drop(self.k & 7);
        self.need(32)?;
        let len = self.bits & 0xFFFF;
        if !self.bits >> 16 != len {
            return Err(Stop);
        }
        (self.bits, self.k) = (0, 0);
        for _ in 0..len {
            if self.at == self.end {
                return Err(Stop);
            }
            let b = self.io.byte(self.at);
            self.put(b)?;
            self.at += 1;
        }
        Ok(())
    }

    /// The codes a block brings (infblock.c's TABLE, BTREE, DTREE).
    fn dynamic(&mut self) -> Result<(), Stop> {
        let t = self.take(14)?;
        let (lits, dists, lens) = (257 + (t & 0x1F) as usize, 1 + (t >> 5 & 0x1F) as usize, 4 + (t >> 10) as usize);
        if lits > 286 || dists > 30 {
            return Err(Stop);
        }
        let mut c = [0u8; 19];
        for &i in &[16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15][..lens] {
            c[i] = self.take(3)? as u8;
        }
        let mut all = Vec::with_capacity(MANY);
        let root = table(&c, 19, &[], 7, &mut all).filter(|&l| l != 0).ok_or(Stop)? as u32;
        let mut c = Vec::with_capacity(lits + dists);
        while c.len() < lits + dists {
            self.need(root)?;
            let e = all[(self.bits & ((1 << root) - 1)) as usize];
            // Whether it's a code isn't asked: a lone code's other half is
            // the same one.
            if e.base < 16 {
                self.drop(e.bits as u32);
                c.push(e.base as u8);
                continue;
            }
            let (more, least) = match e.base {
                16 => (2, 3),
                17 => (3, 3),
                _ => (7, 11),
            };
            self.need(e.bits as u32 + more)?;
            self.drop(e.bits as u32);
            let n = least + self.take(more)? as usize;
            let l = match c.last() {
                _ if c.len() + n > lits + dists => return Err(Stop),
                _ if e.base != 16 => 0,
                Some(&l) => l,
                None => return Err(Stop),
            };
            c.resize(c.len() + n, l);
        }
        all.clear();
        let l = table(&c[..lits], 257, &LENGTHS, 9, &mut all).filter(|&l| l != 0).ok_or(Stop)?;
        let at = all.len();
        let d = table(&c[lits..], 0, &DISTANCES, 6, &mut all).ok_or(Stop)?;
        if d == 0 && lits > 257 {
            return Err(Stop);
        }
        self.codes(&all, (0, l as u32), (at, d as u32))
    }

    fn fixed(&mut self) -> Result<(), Stop> {
        static FIXED: std::sync::OnceLock<(Vec<Entry>, usize)> = std::sync::OnceLock::new();
        let (all, at) = FIXED.get_or_init(|| {
            let lens: Vec<u8> = (0..288).map(|i| if i < 144 { 8 } else if i < 256 { 9 } else if i < 280 { 7 } else { 8 }).collect();
            let mut all = Vec::new();
            table(&lens, 257, &LENGTHS, 9, &mut all);
            let at = all.len();
            // 30 codes of 32: "incomplete", and fine here.
            table(&[5; 30], 0, &DISTANCES, 5, &mut all);
            (all, at)
        });
        self.codes(all, (0, 9), (*at, 5))
    }

    fn stream(&mut self) -> Result<(), Stop> {
        let head = self.take(8)? << 8;
        // (The method and window looked at before the second byte's there:
        // nothing's made either way.)
        let head = head | self.take(8)?;
        if head >> 8 & 0xF != 8 || head >> 12 > 7 || head % 31 != 0 || head & 0x20 != 0 {
            return Err(Stop);
        }
        loop {
            let last = self.take(1)? != 0;
            // (Both at once in Storm: 3 bits, the byte the same.)
            match self.take(2)? {
                0 => self.stored()?,
                1 => self.fixed()?,
                2 => self.dynamic()?,
                _ => return Err(Stop),
            }
            if last {
                break;
            }
        }
        (self.bits, self.k) = (0, 0);
        self.io.seen = self.io.out.len();
        let mut sum = 0;
        for _ in 0..4 {
            sum = sum << 8 | self.take(8)?;
        }
        if sum != super::deflate::adler32(&self.io.out) {
            return Err(Stop);
        }
        Ok(())
    }
}

/// Storm's zlib undoing (0x1500d7f0: uncompress): whether the stream was
/// whole and right (`*size` left as it was otherwise; what was made before
/// it went wrong written all the same), and the first byte made of a distance
/// from before the start, if any: zlib 1.1.4 takes what its window's memory
/// held before it (Storm's stack; here 0).
pub fn inflate(io: &mut Io, n: u32) -> (bool, Option<usize>) {
    let (at, end) = (io.src, io.src.wrapping_add(n));
    let mut w = Inflate { io, at, end, bits: 0, k: 0, before: None };
    let whole = w.stream().is_ok();
    (whole, w.before)
}
