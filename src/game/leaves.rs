//! Single functions of Game.dll with no calls (`wc3-run inventory`'s
//! `pure-leaf` ones, the most called first): a four-character code's hash,
//! a code from its text, a free list's push, getters, an id taken out of
//! a list. Each step the original's:
//! memory read and written in its order, EAX and EDX as it leaves them.

use super::Replacement;
use super::stpl::{away, check_with, Rng};
use crate::cpu::{Call, Cpu};
use crate::hook;
use crate::mem;
use std::cell::Cell;

fn rd(p: u32) -> u32 {
    unsafe { mem::read_u32(p) }
}

fn wr(p: u32, v: u32) {
    unsafe { mem::write_u32(p, v) };
}

fn rb(p: u32) -> u32 {
    unsafe { mem::slice(p, 1)[0] as u32 }
}

fn wb(p: u32, v: u32) {
    unsafe { mem::write(p, &[v as u8]) };
}

fn pair(eax: u32, edx: u32) -> u64 {
    eax as u64 | (edx as u64) << 32
}

/// Storm's table of 16 the hashes mix (Game.dll's copy).
const HASH_TABLE: u32 = 0x6F95_48D0;

/// (ECX &code): the code's hash, its bytes from the lowest while any are
/// left (`shr 8` till 0), each mixed through the table of 16. Left: EAX
/// the hash, EDX the second state.
pub fn fourcc_hash(p: u32) -> (u32, u32) {
    let mut b = rd(p);
    let (mut eax, mut edx) = (0x7FED_7FEDu32, 0xEEEE_EEEEu32);
    while b != 0 {
        let c = b & 0xFF;
        let t = rd(HASH_TABLE + 4 * (c >> 4)).wrapping_sub(rd(HASH_TABLE + 4 * (c & 0xF)));
        eax = eax.wrapping_add(edx) ^ t;
        let esi = (edx << 5).wrapping_add(c).wrapping_add(edx);
        b >>= 8;
        edx = esi.wrapping_add(eax).wrapping_add(3);
    }
    (eax, edx)
}

fn fourcc_hash_h(c: &mut Call) -> u64 {
    let (a, d) = fourcc_hash(c.ecx);
    pair(a, d)
}

/// (this, p, _, _): p pushed on this's free list (+0x10 the head, +8 a
/// count one less). Left: EAX p, EDX the old head.
pub fn free_push(this: u32, p: u32) -> (u32, u32) {
    let head = rd(this + 0x10);
    wr(p, head);
    wr(this + 8, rd(this + 8).wrapping_sub(1));
    wr(this + 0x10, p);
    (p, head)
}

fn free_push_h(c: &mut Call) -> u64 {
    let (a, d) = free_push(c.ecx, c.arg(0));
    pair(a, d)
}

/// (this, &a, &b, &c): those not null get +4, +0x10, +0xc. Left: EAX &c,
/// EDX the last of the first two written (none: the caller's).
pub fn get3(this: u32, a: u32, b: u32, c: u32, edx_in: u32) -> (u32, u32) {
    let mut edx = edx_in;
    if a != 0 {
        edx = rd(this + 4);
        wr(a, edx);
    }
    if b != 0 {
        edx = rd(this + 0x10);
        wr(b, edx);
    }
    if c != 0 {
        wr(c, rd(this + 0xC));
    }
    (c, edx)
}

fn get3_h(c: &mut Call) -> u64 {
    let a = c.args();
    let (x, d) = get3(c.ecx, a[0], a[1], a[2], c.edx);
    pair(x, d)
}

/// (this, id): the id looked for among this's list (+0x2d8 a count, the
/// entries from +0x2e0, from the second); found: the last put in its place,
/// the count one less, 1. Left: EDX the last entry (found), else where the
/// search ended (none: the caller's).
pub fn list_take(this: u32, id: u32, edx_in: u32) -> (u32, u32) {
    let n = rd(this + 0x2D8);
    if n <= 1 {
        return (0, edx_in);
    }
    let mut i = 1;
    let mut p = this + 0x2E4;
    loop {
        if rd(p) == id {
            let last = n - 1;
            wr(this + 0x2D8, last);
            let e = rd(this + 0x2E0 + 4 * last);
            wr(this + 0x2E0 + 4 * i, e);
            return (1, e);
        }
        i += 1;
        p += 4;
        if i >= n {
            return (0, p);
        }
    }
}

fn list_take_h(c: &mut Call) -> u64 {
    let (a, d) = list_take(c.ecx, c.arg(0), c.edx);
    pair(a, d)
}

/// (this): +0x14 and +0x10 the same. EDX the same.
pub fn ends_equal(this: u32) -> u32 {
    (rd(this + 0x14) == rd(this + 0x10)) as u32
}

fn ends_equal_h(c: &mut Call) -> u64 {
    let r = ends_equal(c.ecx);
    pair(r, r)
}

/// (ECX text): its first four characters (up to a 0) as a code, the first
/// the highest (none: 0). Left: EDX how many (no text: the caller's).
pub fn fourcc_of(s: u32, edx_in: u32) -> (u32, u32) {
    if s == 0 {
        return (0, edx_in);
    }
    let (mut eax, mut i) = (0u32, 0u32);
    while i < 4 {
        let b = rb(s + i);
        if b == 0 {
            break;
        }
        eax = eax << 8 | b;
        i += 1;
    }
    (eax, i)
}

fn fourcc_of_h(c: &mut Call) -> u64 {
    let (a, d) = fourcc_of(c.ecx, c.edx);
    pair(a, d)
}

/// (this): +0x174 not 0: the word +0x178 points to; else 0.
pub fn indirect_if(this: u32) -> u32 {
    if rd(this + 0x174) != 0 { rd(rd(this + 0x178)) } else { 0 }
}

fn indirect_if_h(c: &mut Call) -> u64 {
    pair(indirect_if(c.ecx), c.edx)
}

/// (this, id): the id added to this's list (+0x2d8 a count, at most 6, the
/// entries from +0x2e0) unless there or full: 1 if added. Left: EDX where
/// the search ended (an empty list: the caller's).
pub fn list_add(this: u32, id: u32, edx_in: u32) -> (u32, u32) {
    let n = rd(this + 0x2D8);
    let mut edx = edx_in;
    if n > 0 {
        edx = this + 0x2E0;
        for _ in 0..n {
            if rd(edx) == id {
                return (0, edx);
            }
            edx += 4;
        }
    }
    if n >= 6 {
        return (0, edx);
    }
    wr(this + 0x2D8, n + 1);
    wr(this + 0x2E0 + 4 * n, id);
    (1, edx)
}

fn list_add_h(c: &mut Call) -> u64 {
    let (a, d) = list_add(c.ecx, c.arg(0), c.edx);
    pair(a, d)
}

/// A constructor of a vtable and two words 0 (+4, and `zero`). EAX this.
pub fn init_vt(this: u32, vt: u32, zero: u32) -> u32 {
    wr(this + 4, 0);
    wr(this, vt);
    wr(this + zero, 0);
    this
}

fn init_vt_a_h(c: &mut Call) -> u64 {
    pair(init_vt(c.ecx, 0x6F97_0780, 8), c.edx)
}

fn init_vt_b_h(c: &mut Call) -> u64 {
    pair(init_vt(c.ecx, 0x6F97_07AC, 0x14), c.edx)
}

/// (this, &v): v at `at` if not so already, then `dirty` set to 1.
/// EAX v.
pub fn set_mark(this: u32, v: u32, at: u32, dirty: u32, always: bool) -> u32 {
    if always || rd(this + at) != v {
        wr(this + at, v);
        wr(this + dirty, 1);
    }
    v
}

fn set_1f4_h(c: &mut Call) -> u64 {
    pair(set_mark(c.ecx, rd(c.arg(0)), 0x1F4, 0x23C, false), c.edx)
}

fn set_28c_h(c: &mut Call) -> u64 {
    pair(set_mark(c.ecx, c.arg(0), 0x28C, 0x168, false), c.edx)
}

fn set_170_h(c: &mut Call) -> u64 {
    pair(set_mark(c.ecx, c.arg(0), 0x170, 0x168, false), c.edx)
}

fn set_21c_h(c: &mut Call) -> u64 {
    pair(set_mark(c.ecx, c.arg(0), 0x21C, 0x224, true), c.edx)
}

/// (this, bits): +0x284 |= bits, +0x26c 1. EAX bits.
fn or_284_h(c: &mut Call) -> u64 {
    let (t, b) = (c.ecx, c.arg(0));
    wr(t + 0x284, rd(t + 0x284) | b);
    wr(t + 0x26C, 1);
    pair(b, c.edx)
}

/// (ECX code, EDX out, _): the code's characters, the highest first, the
/// leading zero ones left out (once one is written all are), then a 0.
/// EAX how many.
pub fn fourcc_text_trim(v: u32, out: u32) -> u32 {
    let mut n = 0;
    for sh in [24, 16, 8, 0] {
        let b = (v >> sh) & 0xFF;
        if b != 0 || n != 0 {
            wb(out + n, b);
            n += 1;
        }
    }
    wb(out + n, 0);
    n
}

fn fourcc_text_trim_h(c: &mut Call) -> u64 {
    pair(fourcc_text_trim(c.ecx, c.edx), c.edx)
}

/// (this): the array's (+8, +4 its count) element at the index +0x10, or 0
/// past the end.
pub fn current(this: u32) -> u32 {
    let i = rd(this + 0x10);
    if i < rd(this + 4) { rd(rd(this + 8).wrapping_add(i.wrapping_mul(4))) } else { 0 }
}

fn current_h(c: &mut Call) -> u64 {
    pair(current(c.ecx), c.edx)
}

/// (this): an empty list (offset 0) at this. Left: EAX this, EDX its
/// terminator's next (`~terminator`).
pub fn list_init(this: u32) -> (u32, u32) {
    let t = this + 4;
    wr(t, 0);
    wr(t + 4, 0);
    wr(t, t);
    wr(this, 0);
    wr(this + 8, !t);
    (this, !t)
}

fn list_init_h(c: &mut Call) -> u64 {
    let (a, d) = list_init(c.ecx);
    pair(a, d)
}

/// (this, a, b, c): four words a, b, c, 0 appended to this's array of 16
/// bytes (+0x400 its count, read again for each). Left: EAX the last
/// element's offset, EDX c.
pub fn push4(this: u32, a: u32, b: u32, c: u32) -> (u32, u32) {
    let at = |k: u32| (rd(this + 0x400) << 4).wrapping_add(this).wrapping_add(k);
    wr(at(0), a);
    wr(at(4), b);
    wr(at(8), c);
    let e = rd(this + 0x400) << 4;
    wr(e.wrapping_add(this) + 0xC, 0);
    wr(this + 0x400, rd(this + 0x400).wrapping_add(1));
    (e, c)
}

fn push4_h(c: &mut Call) -> u64 {
    let a = c.args();
    let (x, d) = push4(c.ecx, a[0], a[1], a[2]);
    pair(x, d)
}

/// (this): six words 0 (0, 4, 0xc, 8, 0x10, 0x14 in that order). Left:
/// EAX this, EDX this + 0x14.
pub fn zero6(this: u32) -> (u32, u32) {
    for o in [0, 4, 0xC, 8, 0x10, 0x14] {
        wr(this + o, 0);
    }
    (this, this + 0x14)
}

fn zero6_h(c: &mut Call) -> u64 {
    let (a, d) = zero6(c.ecx);
    pair(a, d)
}

/// (this): its id's first character (+0x33) a capital and not flagged
/// (+0x5c 0x40000000): a hero's.
pub fn is_hero_id(this: u32) -> u32 {
    (rb(this + 0x33).wrapping_sub(0x41) <= 0x19 && rd(this + 0x5C) & 0x4000_0000 == 0) as u32
}

fn is_hero_id_h(c: &mut Call) -> u64 {
    pair(is_hero_id(c.ecx), c.edx)
}

/// (this): +0x28 unless the flag +0x20 bit 0 is set (0).
pub fn unless_flag(this: u32) -> u32 {
    if rb(this + 0x20) & 1 != 0 { 0 } else { rd(this + 0x28) }
}

fn unless_flag_h(c: &mut Call) -> u64 {
    pair(unless_flag(c.ecx), c.edx)
}

/// (this, i): the array at +0x2b4's i-th word.
fn at_2b4_h(c: &mut Call) -> u64 {
    pair(rd(rd(c.ecx + 0x2B4).wrapping_add(c.arg(0).wrapping_mul(4))), c.edx)
}

/// (this, i): this's i-th stack (16 bytes from +0x94: +4 its count, +8 its
/// words) top, or 0. Left: EDX its words (empty: the caller's).
pub fn stack_top(this: u32, i: u32, edx_in: u32) -> (u32, u32) {
    let e = (i << 4).wrapping_add(this).wrapping_add(0x94);
    let n = rd(e + 4);
    if n == 0 {
        return (0, edx_in);
    }
    let w = rd(e + 8);
    (rd(w.wrapping_add(n.wrapping_mul(4)).wrapping_sub(4)), w)
}

fn stack_top_h(c: &mut Call) -> u64 {
    let (a, d) = stack_top(c.ecx, c.arg(0), c.edx);
    pair(a, d)
}

/// (ECX text): its four bytes sign-extended and or-ed, the last the
/// highest (a negative byte fills what's above it). EDX the second's.
pub fn fourcc_signed(p: u32) -> (u32, u32) {
    let sx = |k: u32| rb(p + k) as u8 as i8 as i32 as u32;
    let mut eax = sx(3);
    eax = eax << 8 | sx(2);
    let edx = sx(1);
    eax = eax << 8 | edx;
    eax = eax << 8 | sx(0);
    (eax, edx)
}

fn fourcc_signed_h(c: &mut Call) -> u64 {
    let (a, d) = fourcc_signed(c.ecx);
    pair(a, d)
}

/// (ECX this, DX bits, on): this's +0x28 with the bits set (EAX them) or
/// cleared (EDX their complement; EAX 0, the original's the caller's).
pub fn bits16(this: u32, dx: u32, on: u32) -> (u32, u32) {
    let b = dx & 0xFFFF;
    if on != 0 {
        wr(this + 0x28, rd(this + 0x28) | b);
        (b, dx)
    } else {
        wr(this + 0x28, rd(this + 0x28) & !b);
        (0, !b)
    }
}

fn bits16_h(c: &mut Call) -> u64 {
    let (a, d) = bits16(c.ecx, c.edx, c.arg(0));
    pair(a, d)
}

// Checks: two copies of a page of random words, this at its start (its
// pointers into it set by each), the original and ours compared after
// (memory and EAX). The arguments: values, or (their bit in `ptrs`)
// offsets in the page (0: a null pointer).

#[derive(Clone, Copy, PartialEq)]
enum Conv {
    /// ECX this, the arguments on the stack.
    This,
    /// ECX, EDX the first two arguments.
    Fast,
}

fn check(
    cpu: &mut dyn Cpu,
    at: u32,
    seed: u64,
    conv: Conv,
    ptrs: u8,
    mut setup: impl FnMut(&mut Rng, u32) -> [u32; 3],
    ours: impl Fn(u32, [u32; 3]) -> u32,
) -> Result<usize, String> {
    let args = Cell::new([0u32; 3]);
    let abs = move |base: u32, a: [u32; 3]| -> [u32; 3] { std::array::from_fn(|i| if ptrs >> i & 1 != 0 && a[i] != 0 { base + a[i] } else { a[i] }) };
    check_with(
        cpu,
        seed,
        100_000,
        |rng, base| {
            args.set(setup(rng, base));
            vec![base]
        },
        |cpu, base, _| {
            let a = abs(base, args.get());
            match conv {
                Conv::This => hook::call_fast(cpu, at, base, 0, &a),
                Conv::Fast => hook::call_fast(cpu, at, a[0], a[1], &a[2..]),
            }
        },
        |base, _| ours(base, abs(base, args.get())),
    )
}

macro_rules! leaf {
    ($c:ident, $at:expr, $seed:expr, $conv:expr, $ptrs:expr, $setup:expr, $ours:expr) => {
        fn $c(cpu: &mut dyn Cpu) -> Result<usize, String> {
            check(cpu, $at, $seed, $conv, $ptrs, $setup, $ours)
        }
    };
}

leaf!(check_fourcc_hash, 0x6F4C_8520, 0x5EED_2001, Conv::Fast, 1, |rng, base| {
    let v = match rng.next() % 4 {
        0 => rng.next(),
        1 => rng.next() & 0xFF_FFFF,
        2 => 0x4100_0041 * (rng.next() % 2),
        _ => 0,
    };
    // Not a pointer into the page (ours's copy would be moved).
    wr(base + 0x80, super::stpl::away(v, base));
    [0x80, 0, 0]
}, |_, a| fourcc_hash(a[0]).0);

leaf!(check_free_push, 0x6F4C_1B50, 0x5EED_2002, Conv::This, 1, |rng, _| [0x80 + 4 * (rng.next() % 0x20), 0, 0], |b, a| free_push(b, a[0]).0);

leaf!(check_get3, 0x6F4C_1BB0, 0x5EED_2003, Conv::This, 7, |rng, _| {
    // Each out somewhere (over this's words too) or none.
    std::array::from_fn(|_| if rng.next() % 3 == 0 { 0 } else { 4 * (rng.next() % 0x40) })
}, |b, a| get3(b, a[0], a[1], a[2], 0).0);

leaf!(check_list_take, 0x6F27_B4F0, 0x5EED_2006, Conv::This, 0, |rng, base| {
    // Up to 0x40 entries (the page's end), ids small: found often.
    wr(base + 0x2D8, rng.next() % 0x40);
    for i in 0..0x40 {
        wr(base + 0x2E0 + 4 * i, rng.next() % 0x30);
    }
    [rng.next() % 0x30, 0, 0]
}, |b, a| list_take(b, a[0], 0).0);

leaf!(check_ends_equal, 0x6F2C_8400, 0x5EED_2007, Conv::This, 0, |rng, base| {
    wr(base + 0x10, rng.next() % 3);
    wr(base + 0x14, rng.next() % 3);
    [0, 0, 0]
}, |b, _| ends_equal(b));

leaf!(check_fourcc_of, 0x6F4C_3F50, 0x5EED_2008, Conv::Fast, 1, |rng, base| {
    for i in 0..6 {
        // Text's bytes (a random byte's id could look like a pointer into
        // the check's pages, moved back when compared).
        wb(base + 0x80 + i, if rng.next() % 4 == 0 { 0 } else { 0x20 + rng.next() % 0x5F });
    }
    [0x80, 0, 0]
}, |_, a| fourcc_of(a[0], 0).0);

leaf!(check_indirect_if, 0x6F60_EDE0, 0x5EED_2009, Conv::This, 0, |rng, base| {
    wr(base + 0x174, rng.next() % 2);
    wr(base + 0x178, base + 4 * (rng.next() % 0x40));
    [0, 0, 0]
}, |b, _| indirect_if(b));

leaf!(check_list_add, 0x6F27_B460, 0x5EED_2010, Conv::This, 0, |rng, base| {
    wr(base + 0x2D8, rng.next() % 8);
    for i in 0..8 {
        wr(base + 0x2E0 + 4 * i, rng.next() % 12);
    }
    [rng.next() % 12, 0, 0]
}, |b, a| list_add(b, a[0], 0).0);

leaf!(check_init_vt_a, 0x6F62_9A70, 0x5EED_2011, Conv::This, 0, |_, _| [0, 0, 0], |b, _| init_vt(b, 0x6F97_0780, 8));
leaf!(check_init_vt_b, 0x6F62_BBD0, 0x5EED_2012, Conv::This, 0, |_, _| [0, 0, 0], |b, _| init_vt(b, 0x6F97_07AC, 0x14));

fn same_or(rng: &mut Rng, base: u32, at: u32) -> u32 {
    if rng.next() % 2 == 0 { rd(base + at) } else { rng.next() % 4 }
}

leaf!(check_set_1f4, 0x6F61_1590, 0x5EED_2013, Conv::This, 1, |rng, base| {
    let v = same_or(rng, base, 0x1F4);
    wr(base + 0x80, v);
    [0x80, 0, 0]
}, |b, a| set_mark(b, rd(a[0]), 0x1F4, 0x23C, false));
leaf!(check_set_28c, 0x6F62_43B0, 0x5EED_2014, Conv::This, 0, |rng, base| [same_or(rng, base, 0x28C), 0, 0], |b, a| set_mark(b, a[0], 0x28C, 0x168, false));
leaf!(check_set_170, 0x6F62_3F60, 0x5EED_2015, Conv::This, 0, |rng, base| [same_or(rng, base, 0x170), 0, 0], |b, a| set_mark(b, a[0], 0x170, 0x168, false));
// Not a pointer into the page (the copies' words would be moved).
leaf!(check_set_21c, 0x6F61_1390, 0x5EED_2016, Conv::This, 0, |rng, base| [away(rng.next(), base), 0, 0], |b, a| set_mark(b, a[0], 0x21C, 0x224, true));
// The bits below 0x1000000: or-ed into a random word, never its
// complement a pointer into the copies.
leaf!(check_or_284, 0x6F2F_3220, 0x5EED_2017, Conv::This, 0, |rng, _| [rng.next() & 0xFFFF, 0, 0], |b, a| {
    wr(b + 0x284, rd(b + 0x284) | a[0]);
    wr(b + 0x26C, 1);
    a[0]
});
leaf!(check_fourcc_text_trim, 0x6F4C_3F80, 0x5EED_2018, Conv::Fast, 2, |rng, base| {
    // The text's words not a pointer into the check's pages (moved back
    // when compared): drawn again till none is.
    loop {
        let v: u32 = (0..4).fold(0, |v, _| v << 8 | if rng.next() % 3 == 0 { 0 } else { rng.next() & 0xFF });
        let o = rng.next() % 8;
        let mut text = [0u8; 16];
        let mut n = 0;
        for sh in [24, 16, 8, 0] {
            let b = (v >> sh) as u8;
            if b != 0 || n != 0 {
                text[o as usize + n] = b;
                n += 1;
            }
        }
        // Each word as it will be: the text's bytes (its 0 too) over the
        // page's own.
        let written = |i: usize| i >= o as usize && i <= o as usize + n;
        if (0..4).all(|k| {
            let page = rd(base + 0x80 + 4 * k as u32).to_le_bytes();
            let w = u32::from_le_bytes(std::array::from_fn(|j| if written(4 * k + j) { text[4 * k + j] } else { page[j] }));
            super::stpl::away(w, base) == w
        }) {
            break [v, 0x80 + o, 0];
        }
    }
}, |_, a| fourcc_text_trim(a[0], a[1]));
leaf!(check_current, 0x6F3D_F380, 0x5EED_2019, Conv::This, 0, |rng, base| {
    wr(base + 4, rng.next() % 0x20);
    wr(base + 8, base + 0x100);
    // Words that aren't pointers into the check's pages (moved back when
    // compared: where those are differs run to run).
    for i in 0..0x24 {
        let v = rng.next();
        wr(base + 0x100 + 4 * i, super::stpl::away(v, base));
    }
    let v = if rng.next() % 8 == 0 { rng.next() } else { rng.next() % 0x24 };
    wr(base + 0x10, super::stpl::away(v, base));
    [0, 0, 0]
}, |b, _| current(b));
leaf!(check_list_init, 0x6F61_7300, 0x5EED_201A, Conv::This, 0, |_, _| [0, 0, 0], |b, _| list_init(b).0);
/// The array at this (0x40 elements in the page compared), its count at
/// +0x400 (past it: written in each copy, its new value in EAX).
fn check_push4(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let (count, args) = (Cell::new(0), Cell::new([0u32; 3]));
    check_with(
        cpu,
        0x5EED_201B,
        100_000,
        |rng, base| {
            count.set(rng.next() % 0x40);
            args.set([away(rng.next(), base), away(rng.next(), base), away(rng.next(), base)]);
            vec![base]
        },
        |cpu, base, _| {
            wr(base + 0x400, count.get());
            hook::call_fast(cpu, 0x6F7A_D6A0, base, 0, &args.get());
            rd(base + 0x400)
        },
        |base, _| {
            wr(base + 0x400, count.get());
            let a = args.get();
            push4(base, a[0], a[1], a[2]);
            rd(base + 0x400)
        },
    )
}
leaf!(check_zero6, 0x6F52_6F70, 0x5EED_201C, Conv::This, 0, |_, _| [0, 0, 0], |b, _| zero6(b).0);
leaf!(check_is_hero_id, 0x6F03_FDC0, 0x5EED_201D, Conv::This, 0, |rng, base| {
    wb(base + 0x33, 0x38 + rng.next() % 0x30);
    wr(base + 0x5C, rng.next() & 0x4000_0001);
    [0, 0, 0]
}, |b, _| is_hero_id(b));
leaf!(check_unless_flag, 0x6F26_BA80, 0x5EED_201E, Conv::This, 0, |_, _| [0, 0, 0], |b, _| unless_flag(b));
leaf!(check_at_2b4, 0x6F40_FA40, 0x5EED_201F, Conv::This, 0, |rng, base| {
    wr(base + 0x2B4, base + 0x100);
    [rng.next() % 0x40, 0, 0]
}, |b, a| rd(rd(b + 0x2B4).wrapping_add(a[0].wrapping_mul(4))));
leaf!(check_stack_top, 0x6F42_80B0, 0x5EED_2020, Conv::This, 0, |rng, base| {
    for i in 0..8 {
        let e = base + 0x94 + 16 * i;
        wr(e + 4, if rng.next() % 3 == 0 { 0 } else { 1 + rng.next() % 8 });
        wr(e + 8, base + 0x200 + 0x20 * (rng.next() % 8));
    }
    [rng.next() % 8, 0, 0]
}, |b, a| stack_top(b, a[0], 0).0);
leaf!(check_fourcc_signed, 0x6F6F_19E0, 0x5EED_2021, Conv::Fast, 1, |_, _| [0x80, 0, 0], |_, a| fourcc_signed(a[0]).0);
/// ECX this (at 0x40), EDX the bits, on the stack: EAX compared only on
/// (off, the original leaves the caller's).
fn check_bits16(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let a = Cell::new((0u32, 0u32));
    check_with(
        cpu,
        0x5EED_2022,
        100_000,
        |rng, base| {
            a.set((rng.next(), rng.next() % 2));
            vec![base]
        },
        |cpu, base, _| {
            let (dx, on) = a.get();
            let r = hook::call_fast(cpu, 0x6F4D_3200, base + 0x40, dx, &[on]);
            if on != 0 { r } else { 0 }
        },
        |base, _| {
            let (dx, on) = a.get();
            bits16(base + 0x40, dx, on).0
        },
    )
}

/// Two 64-bit numbers on the stack, the low words first.
fn two64(c: &Call) -> (u64, u64) {
    let a = c.args();
    (pair(a[0], a[1]), pair(a[2], a[3]))
}

/// Signed, toward 0; the least by -1 stays the least (it wraps).
fn alldiv(a: u64, b: u64) -> u64 {
    (a as i64).wrapping_div(b as i64) as u64
}

/// Signed: the rest has the dividend's sign.
fn allrem(a: u64, b: u64) -> u64 {
    (a as i64).wrapping_rem(b as i64) as u64
}

fn aulldiv(a: u64, b: u64) -> u64 {
    a / b
}

/// MSVC's 64-bit divisions (by 0: a panic, the original's `div` a fault).
fn alldiv_h(c: &mut Call) -> u64 {
    let (a, b) = two64(c);
    alldiv(a, b)
}

fn allrem_h(c: &mut Call) -> u64 {
    let (a, b) = two64(c);
    allrem(a, b)
}

fn aulldiv_h(c: &mut Call) -> u64 {
    let (a, b) = two64(c);
    aulldiv(a, b)
}

/// EAX and EDX of a 64-bit division: numbers of every length and sign, 1,
/// -1, the least, and two next to each other among them.
fn check_div(cpu: &mut dyn Cpu, at: u32, seed: u64, ours: fn(u64, u64) -> u64) -> Result<usize, String> {
    let ab = Cell::new((0u64, 1u64));
    check_with(
        cpu,
        seed,
        100_000,
        |rng, base| {
            let mut one = || {
                let v = pair(rng.next(), rng.next());
                let v = match rng.next() % 8 {
                    0 => 1,
                    1 => u64::MAX,
                    2 => 1 << 63,
                    _ => v >> (rng.next() % 64),
                };
                if rng.next() % 2 == 0 { v.wrapping_neg() } else { v }
            };
            let (a, mut b) = (one(), one());
            if rng.next() % 8 == 0 {
                b = a.wrapping_add(rng.next() as u64 % 3).wrapping_sub(1);
            }
            ab.set((a, b.max(1)));
            vec![base]
        },
        |cpu, base, _| {
            let (a, b) = ab.get();
            let (eax, edx) = hook::call_regs_edx(cpu, at, hook::Regs32::default(), &[a as u32, (a >> 32) as u32, b as u32, (b >> 32) as u32]);
            wr(base, eax);
            edx
        },
        |base, _| {
            let (a, b) = ab.get();
            let r = ours(a, b);
            wr(base, r as u32);
            (r >> 32) as u32
        },
    )
}

fn check_alldiv(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_div(cpu, 0x6F7E_1A10, 0x5EED_2023, alldiv)
}

fn check_allrem(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_div(cpu, 0x6F7E_1950, 0x5EED_2024, allrem)
}

fn check_aulldiv(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_div(cpu, 0x6F7E_17F0, 0x5EED_2025, aulldiv)
}

/// Not put in: `__aullshr` (0x6F7E17A0, EDX:EAX >> CL): a switch that
/// passes EAX takes ECX for its return address (`pop ecx; push eax; push
/// ecx`), so CL is lost (a replay differed at its second turn). And
/// (their code kept above, checked the same): Flags_Test
/// (0x6F26DE50), Flags_HasAll (0x6F601E40), FourCC_ToText (0x6F6F19C0),
/// Handle_Object (0x6F428050): callers read ECX or EDX after them, which the
/// original leaves as it came (`wc3-run contract`); a thunk keeps ECX on
/// the emulator but not on compat32.
pub fn all() -> Vec<Replacement> {
    let r = |name, at, starts, pop, handler, check| Replacement { name, at, starts, pop, handler, check: Some(check), eax: false };
    vec![
        r("FourCC_Hash", 0x6F4C_8520, &[0x53, 0x8B, 0x19, 0x85, 0xDB, 0xB8, 0xED, 0x7F], 0, fourcc_hash_h as fn(&mut Call) -> u64, check_fourcc_hash as fn(&mut dyn Cpu) -> Result<usize, String>),
        r("FreeList_Push", 0x6F4C_1B50, &[0x8B, 0x51, 0x10, 0x8B, 0x44, 0x24, 0x04, 0x89], 0xC, free_push_h, check_free_push),
        r("Get3", 0x6F4C_1BB0, &[0x8B, 0x44, 0x24, 0x04, 0x85, 0xC0, 0x74, 0x05], 0xC, get3_h, check_get3),
        r("IdList_Take", 0x6F27_B4F0, &[0x56, 0x8B, 0xB1, 0xD8, 0x02, 0x00, 0x00, 0xB8], 4, list_take_h, check_list_take),
        r("Ends_Equal", 0x6F2C_8400, &[0x8B, 0x41, 0x14, 0x33, 0xD2, 0x3B, 0x41, 0x10], 0, ends_equal_h, check_ends_equal),
        r("FourCC_FromText", 0x6F4C_3F50, &[0x33, 0xC0, 0x85, 0xC9, 0x74, 0x23, 0x53, 0x33], 0, fourcc_of_h, check_fourcc_of),
        r("IndirectIf", 0x6F60_EDE0, &[0x83, 0xB9, 0x74, 0x01, 0x00, 0x00, 0x00, 0x74], 0, indirect_if_h, check_indirect_if),
        r("IdList_Add", 0x6F27_B460, &[0x56, 0x8B, 0xB1, 0xD8, 0x02, 0x00, 0x00, 0x33], 4, list_add_h, check_list_add),
        r("Object_InitA", 0x6F62_9A70, &[0x8B, 0xC1, 0x33, 0xC9, 0x89, 0x48, 0x04, 0xC7, 0x00, 0x80, 0x07, 0x97, 0x6F], 0, init_vt_a_h, check_init_vt_a),
        r("Object_InitB", 0x6F62_BBD0, &[0x8B, 0xC1, 0x33, 0xC9, 0x89, 0x48, 0x04, 0xC7, 0x00, 0xAC, 0x07, 0x97, 0x6F], 0, init_vt_b_h, check_init_vt_b),
        r("Set1F4", 0x6F61_1590, &[0x8B, 0x44, 0x24, 0x04, 0x8B, 0x00, 0x39, 0x81], 4, set_1f4_h, check_set_1f4),
        r("Set28C", 0x6F62_43B0, &[0x8B, 0x44, 0x24, 0x04, 0x39, 0x81, 0x8C, 0x02], 4, set_28c_h, check_set_28c),
        r("Set170", 0x6F62_3F60, &[0x8B, 0x44, 0x24, 0x04, 0x39, 0x81, 0x70, 0x01], 4, set_170_h, check_set_170),
        r("Set21C", 0x6F61_1390, &[0x8B, 0x44, 0x24, 0x04, 0x89, 0x81, 0x1C, 0x02], 4, set_21c_h, check_set_21c),
        r("Or284", 0x6F2F_3220, &[0x8B, 0x44, 0x24, 0x04, 0x09, 0x81, 0x84, 0x02], 4, or_284_h, check_or_284),
        r("FourCC_ToTextTrim", 0x6F4C_3F80, &[0x53, 0x8B, 0xD9, 0xC1, 0xEB, 0x18, 0x33, 0xC0], 4, fourcc_text_trim_h, check_fourcc_text_trim),
        r("Array_Current", 0x6F3D_F380, &[0x8B, 0x41, 0x10, 0x3B, 0x41, 0x04, 0x73, 0x07], 0, current_h, check_current),
        r("TSList_Init", 0x6F61_7300, &[0x8B, 0xC1, 0x8D, 0x50, 0x04, 0xC7, 0x02, 0x00], 0, list_init_h, check_list_init),
        r("Push4", 0x6F7A_D6A0, &[0x8B, 0x81, 0x00, 0x04, 0x00, 0x00, 0x8B, 0x54], 0xC, push4_h, check_push4),
        r("Zero6", 0x6F52_6F70, &[0x8B, 0xC1, 0x33, 0xC9, 0x56, 0x89, 0x08, 0x8D], 0, zero6_h, check_zero6),
        r("IsHeroId", 0x6F03_FDC0, &[0x0F, 0xB6, 0x41, 0x33, 0x83, 0xC0, 0xBF, 0x83], 0, is_hero_id_h, check_is_hero_id),
        r("UnlessFlag", 0x6F26_BA80, &[0xF6, 0x41, 0x20, 0x01, 0x75, 0x04, 0x8B, 0x41], 0, unless_flag_h, check_unless_flag),
        r("At2B4", 0x6F40_FA40, &[0x8B, 0x81, 0xB4, 0x02, 0x00, 0x00, 0x8B, 0x4C], 4, at_2b4_h, check_at_2b4),
        r("Stack_Top", 0x6F42_80B0, &[0x8B, 0x44, 0x24, 0x04, 0xC1, 0xE0, 0x04, 0x8D], 4, stack_top_h, check_stack_top),
        r("FourCC_Signed", 0x6F6F_19E0, &[0x0F, 0xBE, 0x41, 0x03, 0x0F, 0xBE, 0x51, 0x02], 0, fourcc_signed_h, check_fourcc_signed),
        r("Bits16", 0x6F4D_3200, &[0x83, 0x7C, 0x24, 0x04, 0x00, 0x74, 0x09, 0x0F], 4, bits16_h, check_bits16),
        r("__alldiv", 0x6F7E_1A10, &[0x57, 0x56, 0x53, 0x33, 0xFF, 0x8B, 0x44, 0x24], 0x10, alldiv_h, check_alldiv),
        r("__allrem", 0x6F7E_1950, &[0x53, 0x57, 0x33, 0xFF, 0x8B, 0x44, 0x24, 0x10], 0x10, allrem_h, check_allrem),
        r("__aulldiv", 0x6F7E_17F0, &[0x53, 0x56, 0x8B, 0x44, 0x24, 0x18, 0x0B, 0xC0], 0x10, aulldiv_h, check_aulldiv),
    ]
}
