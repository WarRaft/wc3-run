//! A JASS thread's registers (Game.dll 1.26a). Each run of a script's code
//! (a trigger's condition or action, a timer's, a group's enumeration)
//! makes a thread (+0x4549e0), its 256 registers one by one (0x28 bytes
//! each, +0x44cb20: all but their first word 0), and ends them one by one
//! (+0x45a040: a value let go, two lists left), by the C runtime's
//! `eh vector` loops. Our VM (`jass`) never uses them, so they end as they
//! were made; still they were 10% of a fight's frame in Diablo III beta.
//!
//! So the two loops are ours for this type: made in one go, and ended with
//! the game's code only for a register something was put in. Any other
//! type's vector is the game's loop's.

use crate::cpu::{Call, Cpu};
use crate::{hook, mem};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

/// `eh vector constructor iterator` (stdcall: the array, an element's
/// size, how many, its constructor, its destructor).
const MAKE: u32 = 0x6F7E_16C5;
const MAKE_STARTS: [u8; 7] = [0x6A, 0x10, 0x68, 0x30, 0xAB, 0xA4, 0x6F];
/// `eh vector destructor iterator` (stdcall: the array, an element's size,
/// how many, its destructor): from the last.
const END: u32 = 0x6F7E_1662;
const END_STARTS: [u8; 7] = [0x6A, 0x0C, 0x68, 0x10, 0xAB, 0xA4, 0x6F];

/// A register: its size, its constructor, its destructor.
const SIZE: u32 = 0x28;
const REGISTER: u32 = 0x6F44_CB20;
const REGISTER_END: u32 = 0x6F45_A040;

static MAKE_ORIGINAL: AtomicU32 = AtomicU32::new(0);
static END_ORIGINAL: AtomicU32 = AtomicU32::new(0);

fn make(c: &mut Call) -> u64 {
    let [at, size, n, made, ended, ..] = c.args();
    if size != SIZE || made != REGISTER || n as i32 <= 0 {
        return hook::call_fast(c.cpu, MAKE_ORIGINAL.load(Ordering::Relaxed), c.ecx, c.edx, &[at, size, n, made, ended]) as u64;
    }
    // Their first words (the class's table: not the constructor's to set)
    // kept.
    const NONE: [u8; SIZE as usize - 4] = [0; SIZE as usize - 4];
    for i in 0..n {
        unsafe { mem::write(at + SIZE * i + 4, &NONE) };
    }
    0
}

fn end(c: &mut Call) -> u64 {
    let [at, size, n, ended, ..] = c.args();
    if size != SIZE || ended != REGISTER_END || n as i32 <= 0 {
        return hook::call_fast(c.cpu, END_ORIGINAL.load(Ordering::Relaxed), c.ecx, c.edx, &[at, size, n, ended]) as u64;
    }
    let word = |a: u32| unsafe { mem::read_u32(a) };
    for i in (0..n).rev() {
        let r = at + SIZE * i;
        // In no list (+4, +0xc) and of a type with nothing to let go
        // (+0x18, over 8 an array's): its end does nothing.
        if word(r + 4) != 0 || word(r + 0xC) != 0 || word(r + 0x18) as i32 > 8 {
            hook::call_this(c.cpu, REGISTER_END, r);
        }
    }
    0
}

/// `WC3RUN_REGISTERS=0`: the game's loops.
pub fn install(cpu: &mut dyn Cpu) {
    if std::env::var("WC3RUN_REGISTERS").is_ok_and(|v| v == "0") {
        return;
    }
    type Ours = fn(&mut Call) -> u64;
    let hooks: [(u32, [u8; 7], u16, Ours, &AtomicU32); 2] = [(MAKE, MAKE_STARTS, 20, make, &MAKE_ORIGINAL), (END, END_STARTS, 16, end, &END_ORIGINAL)];
    for (at, starts, pop, ours, original) in hooks {
        if unsafe { mem::slice(at, 7) } != starts {
            log::error!("registers: Game.dll's {at:#x} isn't what's expected");
            continue;
        }
        match hook::switchable(cpu, at, pop, Arc::new(ours), true) {
            Ok(s) => original.store(s.original, Ordering::Relaxed),
            Err(e) => log::error!("registers: {at:#x}: {e}"),
        }
    }
}
