//! Storm's PKWARE DCL implode (1.26a: 0x150390e0, called by SComp's
//! method 8 at 0x1500d4c0) in Rust, Storm's steps on Storm's own state:
//! its work buffer and the table of pair hashes' places after it are one
//! piece of memory, read past the data as Storm reads it (two bytes past
//! the end in the hashing, up to 0x204 in comparing), so they're given
//! the bytes Storm's SMemAlloc'd state holds (`implode`'s `state`): what
//! Storm's packing makes of the same data and memory, byte for byte.

include!("implode_tables.rs");

/// Most a repetition is long.
const MAX_REP: usize = 0x204;
/// The work buffer's size; the table of places (u16 each) right after it.
const WORK: usize = 0x2204;

struct Implode<'a> {
    distance: u32,
    out_bytes: usize,
    out_bits: u32,
    dsize_bits: u32,
    dsize_mask: u32,
    dsize: usize,
    dist_bits: [u8; 0x40],
    dist_codes: [u8; 0x40],
    ch_bits: [u8; 0x306],
    ch_codes: [u16; 0x306],
    next: [u16; 0x204],
    to_index: [u16; 0x901],
    out_buff: [u8; 0x802],
    /// The work buffer and the places' table, as in Storm's state.
    m: Vec<u8>,
    input: &'a [u8],
    read: usize,
    out: Vec<u8>,
    room: usize,
}

impl Implode<'_> {
    fn pair(&self, p: usize) -> usize {
        self.m[p] as usize * 4 + self.m[p + 1] as usize * 5
    }

    fn offs(&self, i: usize) -> usize {
        u16::from_le_bytes([self.m[WORK + 2 * i], self.m[WORK + 2 * i + 1]]) as usize
    }

    fn set_offs(&mut self, i: usize, v: u16) {
        self.m[WORK + 2 * i..WORK + 2 * i + 2].copy_from_slice(&v.to_le_bytes());
    }

    /// Storm's write callback: as much as there's room for.
    fn write(&mut self, n: usize) {
        let n = n.min(self.room - self.out.len());
        self.out.extend_from_slice(&self.out_buff[..n]);
    }

    /// Storm's read callback into the work buffer at `at`.
    fn read_into(&mut self, at: usize, want: usize) -> usize {
        let n = want.min(self.input.len() - self.read);
        self.m[at..at + n].copy_from_slice(&self.input[self.read..self.read + n]);
        self.read += n;
        n
    }

    fn sort(&mut self, begin: usize, end: usize) {
        self.to_index[..0x900].fill(0);
        for p in begin..end {
            let h = self.pair(p);
            self.to_index[h] = self.to_index[h].wrapping_add(1);
        }
        let mut total = 0u16;
        for i in 0..0x900 {
            total = total.wrapping_add(self.to_index[i]);
            self.to_index[i] = total;
        }
        let mut p = end;
        while p > begin {
            p -= 1;
            let h = self.pair(p);
            self.to_index[h] = self.to_index[h].wrapping_sub(1);
            let i = self.to_index[h] as usize;
            self.set_offs(i, p as u16);
        }
    }

    fn flush(&mut self) {
        self.write(0x800);
        let save1 = self.out_buff[0x800];
        let save2 = self.out_buff[self.out_bytes];
        self.out_bytes -= 0x800;
        self.out_buff.fill(0);
        if self.out_bytes != 0 {
            self.out_buff[0] = save1;
        }
        if self.out_bits != 0 {
            self.out_buff[self.out_bytes] = save2;
        }
    }

    fn bits(&mut self, mut n: u32, mut v: u32) {
        if n > 8 {
            self.bits(8, v);
            v >>= 8;
            n -= 8;
        }
        let was = self.out_bits;
        self.out_buff[self.out_bytes] |= (v << was) as u8;
        self.out_bits += n;
        if self.out_bits > 8 {
            self.out_bytes += 1;
            v >>= 8 - was;
            self.out_buff[self.out_bytes] = v as u8;
            self.out_bits &= 7;
        } else {
            self.out_bits &= 7;
            if self.out_bits == 0 {
                self.out_bytes += 1;
            }
        }
        if self.out_bytes >= 0x800 {
            self.flush();
        }
    }

    fn literal(&mut self, i: usize) {
        self.bits(self.ch_bits[i] as u32, self.ch_codes[i] as u32);
    }

    #[allow(unused_assignments)]
    fn find_rep(&mut self, input: usize) -> usize {
        let h = self.pair(input);
        let min = (input as u32).wrapping_sub(self.dsize as u32).wrapping_add(1) as u16 as usize;
        let mut idx = self.to_index[h] as usize;
        if self.offs(idx) < min {
            while self.offs(idx) < min {
                idx += 1;
            }
            self.to_index[h] = idx as u16;
        }
        let mut prev = self.offs(idx);
        let limit = input - 1;
        if prev >= limit {
            return 0;
        }
        let mut rep = 1usize;
        let mut equal = 0usize;
        loop {
            if self.m[input] == self.m[prev] && self.m[input + rep - 1] == self.m[prev + rep - 1] {
                let (mut a, mut b) = (prev + 1, input + 1);
                equal = 2;
                while equal < MAX_REP {
                    a += 1;
                    b += 1;
                    if self.m[a] != self.m[b] {
                        break;
                    }
                    equal += 1;
                }
                if equal >= rep {
                    self.distance = (input as u32).wrapping_sub(a as u32).wrapping_add(equal as u32).wrapping_sub(1);
                    rep = equal;
                    if rep > 10 {
                        break;
                    }
                }
            }
            idx += 1;
            prev = self.offs(idx);
            if prev >= limit {
                return if rep >= 2 { rep } else { 0 };
            }
        }
        if equal == MAX_REP {
            self.distance = self.distance.wrapping_sub(1);
            return equal;
        }
        if self.offs(idx + 1) >= limit {
            return rep;
        }
        let mut di = 0u16;
        let mut at = 1usize;
        self.next[0] = 0xFFFF;
        self.next[1] = 0;
        while at < rep {
            if self.m[input + at] != self.m[input + di as usize] {
                di = self.next[di as usize];
                if di != 0xFFFF {
                    continue;
                }
            }
            at += 1;
            di = di.wrapping_add(1);
            self.next[at] = di;
        }
        let mut prev_end = self.offs(idx) + rep;
        let mut rep2 = rep;
        loop {
            rep2 = self.next[rep2] as usize;
            if rep2 == 0xFFFF {
                rep2 = 0;
            }
            let mut prev;
            loop {
                idx += 1;
                prev = self.offs(idx);
                if prev >= limit {
                    return rep;
                }
                if prev + rep2 >= prev_end {
                    break;
                }
            }
            let pre_last = self.m[input + rep - 2];
            if pre_last == self.m[prev + rep - 2] {
                if prev + rep2 != prev_end {
                    prev_end = prev;
                    rep2 = 0;
                }
            } else {
                loop {
                    idx += 1;
                    prev = self.offs(idx);
                    if prev >= limit {
                        return rep;
                    }
                    if self.m[prev + rep - 2] == pre_last && self.m[prev] == self.m[input] {
                        break;
                    }
                }
                prev_end = prev + 2;
                rep2 = 2;
            }
            while self.m[prev_end] == self.m[input + rep2] {
                rep2 += 1;
                if rep2 >= MAX_REP {
                    break;
                }
                prev_end += 1;
            }
            if rep2 >= rep {
                self.distance = (input as u32).wrapping_sub(prev as u32).wrapping_sub(1);
                rep = rep2;
                if rep == MAX_REP {
                    break;
                }
                while at < rep {
                    if self.m[input + at] != self.m[input + di as usize] {
                        di = self.next[di as usize];
                        if di != 0xFFFF {
                            continue;
                        }
                    }
                    at += 1;
                    di = di.wrapping_add(1);
                    self.next[at] = di;
                }
            }
        }
        rep
    }

    fn run(&mut self, ctype: u8) {
        let mut input = self.dsize + MAX_REP;
        let mut ended = false;
        let mut phase = 0;
        self.out_buff[0] = ctype;
        self.out_buff[1] = self.dsize_bits as u8;
        self.out_bytes = 2;
        self.out_buff[2..].fill(0);
        self.out_bits = 0;
        'outer: while !ended {
            let mut to_load = 0x1000usize;
            let mut total = 0usize;
            while to_load != 0 {
                let got = self.read_into(self.dsize + MAX_REP + total, to_load);
                if got == 0 {
                    if total == 0 && phase == 0 {
                        break 'outer;
                    }
                    ended = true;
                    break;
                }
                to_load -= got;
                total += got;
            }
            let mut end = self.dsize + total;
            if ended {
                end += MAX_REP;
            }
            match phase {
                0 => {
                    self.sort(input, end + 1);
                    phase += 1;
                    if self.dsize != 0x1000 {
                        phase += 1;
                    }
                }
                1 => {
                    self.sort(input - self.dsize + MAX_REP, end + 1);
                    phase += 1;
                }
                _ => self.sort(input - self.dsize, end + 1),
            }
            while input < end {
                let mut rep = self.find_rep(input);
                let mut flushed = false;
                while rep != 0 {
                    if rep == 2 && self.distance >= 0x100 {
                        break;
                    }
                    if ended && input + rep > end {
                        rep = end - input;
                        if rep < 2 {
                            break;
                        }
                        if rep == 2 && self.distance >= 0x100 {
                            break;
                        }
                    } else if rep < 8 && input + 1 < end {
                        let (save_rep, save_dist) = (rep, self.distance);
                        rep = self.find_rep(input + 1);
                        if rep > save_rep && (rep > save_rep + 1 || save_dist > 0x80) {
                            self.literal(self.m[input] as usize);
                            input += 1;
                            continue;
                        }
                        rep = save_rep;
                        self.distance = save_dist;
                    }
                    self.literal(rep + 0xFE);
                    if rep == 2 {
                        let d = self.distance;
                        self.bits(self.dist_bits[(d >> 2) as usize] as u32, self.dist_codes[(d >> 2) as usize] as u32);
                        self.bits(2, d & 3);
                    } else {
                        let d = self.distance;
                        let i = (d >> self.dsize_bits) as usize;
                        self.bits(self.dist_bits[i] as u32, self.dist_codes[i] as u32);
                        self.bits(self.dsize_bits, self.dsize_mask & d);
                    }
                    input += rep;
                    flushed = true;
                    break;
                }
                if !flushed {
                    self.literal(self.m[input] as usize);
                    input += 1;
                }
            }
            if !ended {
                input -= 0x1000;
                self.m.copy_within(0x1000..0x1000 + self.dsize + MAX_REP, 0);
            }
        }
        self.literal(0x305);
        if self.out_bits != 0 {
            self.out_bytes += 1;
        }
        self.write(self.out_bytes);
    }
}

/// Storm's implode of `input` (binary or ASCII, a dictionary of 0x400,
/// 0x800 or 0x1000) into at most `room` bytes: what's written. `state`:
/// Storm's work buffer and places' table as its memory holds them (0x660c
/// bytes from its state's +0x27cc).
pub fn implode(input: &[u8], ascii: bool, dsize: usize, room: usize, state: &[u8]) -> Vec<u8> {
    let (dsize_bits, dsize_mask) = match dsize {
        0x1000 => (6, 0x3F),
        0x800 => (5, 0x1F),
        _ => (4, 0x0F),
    };
    let mut w = Implode {
        distance: 0,
        out_bytes: 0,
        out_bits: 0,
        dsize_bits,
        dsize_mask,
        dsize,
        dist_bits: DIST_BITS,
        dist_codes: DIST_CODES,
        ch_bits: [0; 0x306],
        ch_codes: [0; 0x306],
        next: [0; 0x204],
        to_index: [0; 0x901],
        out_buff: [0; 0x802],
        m: state.to_vec(),
        input,
        read: 0,
        out: Vec::new(),
        room,
    };
    for i in 0..0x100 {
        if ascii {
            w.ch_bits[i] = ASCII_BITS[i] + 1;
            w.ch_codes[i] = ASCII_CODES[i].wrapping_mul(2);
        } else {
            w.ch_bits[i] = 9;
            w.ch_codes[i] = 2 * i as u16;
        }
    }
    let mut n = 0x100;
    for i in 0..0x10 {
        for c in 0..1u32 << EX_LEN_BITS[i] {
            w.ch_bits[n] = EX_LEN_BITS[i] + LEN_BITS[i] + 1;
            w.ch_codes[n] = ((c << (LEN_BITS[i] + 1)) | (LEN_CODES[i] as u32 * 2) | 1) as u16;
            n += 1;
        }
    }
    w.run(ascii as u8);
    w.out
}
