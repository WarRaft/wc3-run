//! Storm's SMem.cpp in Rust: Storm406 (#406), how many bytes its heaps
//! have given out.
//!
//! SMem keeps one word of it (0x1505535c): SMemAlloc adds a block's
//! size (0x15025de6, 0x15025e80), SMemFree takes it away (0x150242a8).

use crate::cpu::{Call, Cpu};
use crate::mem;

/// SMem's bytes given out.
const USED: u32 = 0x1505_535C;

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

/// `Storm406(a*, b*, c*)` (0x150249e0): SMem's bytes given out into each
/// one given (none: not written), and returned.
fn used(c: &mut Call) -> u64 {
    used_into([c.arg(0), c.arg(1), c.arg(2)]) as u64
}

fn used_into(out: [u32; 3]) -> u32 {
    let v = rd(USED);
    for p in out {
        if p != 0 {
            wr(p, v);
        }
    }
    v
}

/// Storm406's: what's returned and what's written to each of three
/// words, given or not, with the word made up (put back after, with what
/// other threads' SMemAlloc and SMemFree did to it meanwhile).
fn check_used(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(USED_R.name).ok_or("no original")?;
    let real = std::cell::Cell::new(rd(USED));
    let last = std::cell::Cell::new(real.get());
    let set = |v: u32| {
        real.set(real.get().wrapping_add(rd(USED).wrapping_sub(last.get())));
        wr(USED, v);
        last.set(v);
    };
    let slots = crate::win::heap::alloc(12);
    let mut fl = super::softfloat::Floats(0x5EED_0406_0000_0001);
    let n = 1000;
    let run = |cpu: &mut dyn Cpu, ours: bool, v: u32, given: u32| -> (u32, [u32; 3]) {
        set(v);
        let mut args = [0u32; 3];
        for (i, a) in args.iter_mut().enumerate() {
            wr(slots + 4 * i as u32, 0xAAAA_0000 + i as u32);
            if given >> i & 1 != 0 {
                *a = slots + 4 * i as u32;
            }
        }
        let r = if ours {
            used_into(args)
        } else {
            cpu.call(original, &args)
        };
        (r, [rd(slots), rd(slots + 4), rd(slots + 8)])
    };
    let mut r = Ok(n);
    for t in 0..n {
        let v = if fl.bits() % 4 == 0 { fl.bits() % 0x1000 } else { fl.bits() };
        let given = fl.bits() % 8;
        let theirs = run(cpu, false, v, given);
        let ours = run(cpu, true, v, given);
        if theirs != ours {
            r = Err(format!("Storm406 case {t} ({v:#x}, given {given:03b}): Storm's {theirs:x?}, ours {ours:x?}"));
            break;
        }
    }
    set(0);
    wr(USED, real.get());
    crate::win::heap::free(slots);
    r
}

pub const USED_R: super::Replacement = super::Replacement {
    eax: false,
    name: "Storm406",
    at: 0x1502_49E0,
    starts: &[0x8B, 0x4C, 0x24, 0x04, 0x85, 0xC9, 0xA1, 0x5C, 0x53, 0x05, 0x15],
    pop: 12,
    handler: used,
    check: Some(check_used),
};
