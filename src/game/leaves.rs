//! Single functions of Game.dll with no calls (`wc3-run inventory`'s
//! `pure-leaf` ones, the most called first): a four-character code's hash,
//! a code from its text, a free list's push, getters, an id taken out of
//! a list. Each step the original's:
//! memory read and written in its order, EAX and EDX as it leaves them.

use super::Replacement;
use super::stpl::{check_with, Rng};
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
    wr(base + 0x80, v);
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
        wb(base + 0x80 + i, if rng.next() % 4 == 0 { 0 } else { rng.next() });
    }
    [0x80, 0, 0]
}, |_, a| fourcc_of(a[0], 0).0);

leaf!(check_indirect_if, 0x6F60_EDE0, 0x5EED_2009, Conv::This, 0, |rng, base| {
    wr(base + 0x174, rng.next() % 2);
    wr(base + 0x178, base + 4 * (rng.next() % 0x40));
    [0, 0, 0]
}, |b, _| indirect_if(b));

/// Not put in (their code kept above, checked the same): Flags_Test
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
        r("IndirectIf", 0x6F60_EDE0, &[0x83, 0xB9, 0x74, 0x01, 0x00, 0x00, 0x74], 0, indirect_if_h, check_indirect_if),
    ]
}
