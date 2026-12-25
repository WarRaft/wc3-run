//! `WC3RUN_LIVE`: the replacements made of ops (`native_calls`) against
//! their originals on what the game itself calls them with. The original
//! runs once, recorded (`emu::tape`): the game gets what it did. Ours then
//! runs on a view of the memory as it was, each call it makes answered from
//! the tape (its registers and words the original's, else a difference),
//! what it writes kept to the view: nothing is done twice, nothing undone,
//! so a function with any calls in it can be checked, those the self-test
//! has no inputs for (`tools/native_calls_unchecked.txt`) among them.
//!
//! `WC3RUN_LIVE=1`: every such replacement; a file: those at its addresses
//! (hex, one a line). Of each, its first 16 calls and every 2^n-th after.
//! With `WC3RUN_REPLACE=1` (it's the replacements' handlers that do it).

use super::native_calls::{self, Op};
use crate::cpu::Call;
use crate::cpu::emu::{AddressHash, tape};
use crate::mem::{self, Journal};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::BuildHasherDefault;
use std::sync::{LazyLock, Mutex};

/// Which sites: none, all, those.
static WHICH: LazyLock<Option<Option<HashSet<u32>>>> = LazyLock::new(|| {
    let v = std::env::var_os("WC3RUN_LIVE").filter(|v| !v.is_empty() && v != "0" && crate::cpu::emulated())?;
    if v == "1" {
        return Some(None);
    }
    let list = std::fs::read_to_string(&v).unwrap_or_else(|e| panic!("WC3RUN_LIVE={v:?}: {e}"));
    Some(Some(list.lines().filter_map(|l| u32::from_str_radix(l.trim().trim_start_matches("0x"), 16).ok()).collect()))
});

#[derive(Default)]
struct Seen {
    calls: u64,
    compared: u64,
    differ: u64,
    /// Recorded, but too much for the tape.
    left: u64,
}

static SEEN: Mutex<BTreeMap<u32, Seen>> = Mutex::new(BTreeMap::new());

type Bytes = HashMap<u32, u8, BuildHasherDefault<AddressHash>>;

#[derive(Default)]
struct View {
    /// The memory as ours sees it, where it isn't as it is now.
    ours: Bytes,
    /// As the original saw it, at the call ours is at.
    theirs: Bytes,
    /// Written by ours since the last call.
    fresh: HashSet<u32, BuildHasherDefault<AddressHash>>,
}

thread_local! {
    static VIEW: RefCell<View> = RefCell::default();
    static ON: Cell<bool> = const { Cell::new(false) };
}

/// Whether ours is running on the view.
#[inline]
pub fn on() -> bool {
    ON.get()
}

fn now(a: u32) -> Option<u8> {
    mem::readable(a, 1).then(|| unsafe { mem::slice(a, 1)[0] })
}

/// `n` bytes at `a` as ours sees them (None: nothing is there).
pub fn read(a: u32, n: u32) -> Option<u32> {
    VIEW.with_borrow(|v| {
        (0..n).try_fold(0, |x, i| {
            let a = a.wrapping_add(i);
            Some(x | (v.ours.get(&a).copied().or_else(|| now(a))? as u32) << (8 * i))
        })
    })
}

pub fn write(a: u32, n: u32, x: u32) -> bool {
    if !mem::readable(a, n) {
        return false;
    }
    VIEW.with_borrow_mut(|v| {
        for i in 0..n {
            v.ours.insert(a + i, (x >> (8 * i)) as u8);
            v.fresh.insert(a + i);
        }
    });
    true
}

/// Whether the replacement at `at` is to be checked on this call.
pub fn wanted(at: u32) -> bool {
    let Some(which) = &*WHICH else { return false };
    if which.as_ref().is_some_and(|w| !w.contains(&at)) || tape::recording() || ON.get() {
        return false;
    }
    let mut g = SEEN.lock().unwrap();
    let s = g.entry(at).or_default();
    s.calls += 1;
    s.calls <= 16 || s.calls.is_power_of_two()
}

/// The original recorded, ours compared with it; the guest goes on from
/// the original's return. `n` the site's words on the stack.
pub fn check(c: &mut Call, at: u32, n: u32, ops: &[Op], exact: bool) -> u64 {
    let Some(original) = super::original_at(at) else { panic!("{at:#x}: no way on to its original") };
    let regs = [c.eax, c.ecx, c.edx, c.ebx, c.esp, c.ebp, c.esi, c.edi];
    log::debug!("{at:#x} {regs:x?}");
    // All of them: the short ones; those asked for: nearly any.
    let most = if matches!(&*WHICH, Some(Some(_))) { 4_000_000 } else { 200_000 };
    let back = unsafe { mem::read_u32(c.esp) };
    let (out, flags, done) = tape::record(original, at, |a| super::original_at(a).is_some(), CHKSTK, most, regs);
    let mut diffs = Vec::new();
    let full = done.is_none();
    if let Some(done) = done {
        let s = crate::cpu::emu::state().unwrap();
        s.fpu = done.before.clone();
        compare(&done, n, ops, exact, regs, &mut diffs);
        s.fpu = done.after;
    }
    let mut g = SEEN.lock().unwrap();
    let s = g.entry(at).or_default();
    if full {
        s.left += 1;
    } else {
        s.compared += 1;
        s.differ += !diffs.is_empty() as u64;
    }
    if !diffs.is_empty() && s.differ <= 3 {
        diffs.truncate(6);
        log::error!("live {at:#x}: call {}: {}", s.calls, diffs.join("; "));
    }
    if s.calls.is_power_of_two() {
        log::info!("live {at:#x}: {} calls, {} compared, {} differ, {} left out", s.calls, s.compared, s.differ, s.left);
    }
    drop(g);
    // On after the call as the original leaves it (what it pops too: a
    // `TAIL_ONLY` site's thunk pops nothing).
    crate::cpu::emu::go_on(back, out, flags);
    0
}

/// `_chkstk`.
const CHKSTK: u32 = 0x6F7E_1190;
/// `__security_check_cookie`: the ops have it not (nothing but a smashed
/// stack makes it matter).
const COOKIE_CHECK: u32 = 0x6F7E_1059;

fn compare(done: &tape::Done, n: u32, ops: &[Op], exact: bool, regs: [u32; 8], diffs: &mut Vec<String>) {
    let esp = regs[4];
    // `fs:[0]`: a frame of the original's put there and taken off, which
    // the ops have not.
    let fs = crate::cpu::emu::state().unwrap().fs;
    let handlers = |a: u32| (fs..fs + 4).contains(&a);
    VIEW.with_borrow_mut(|v| {
        *v = View::default();
        for &w in done.writes.writes.iter().rev() {
            for (i, &b) in Journal::bytes(&done.writes.old, w).iter().enumerate() {
                v.ours.insert(w.0 + i as u32, b);
            }
        }
        v.theirs = v.ours.clone();
    });
    // The original's writes `from..till` seen by it, and by ours too when
    // they're a callee's.
    let pass = |from: usize, till: usize, both: bool| {
        VIEW.with_borrow_mut(|v| {
            for &w in &done.writes.writes[from..till] {
                let a = w.0;
                for (i, &b) in Journal::bytes(&done.writes.new, w).iter().enumerate() {
                    v.theirs.insert(a + i as u32, b);
                    if both {
                        v.ours.insert(a + i as u32, b);
                        v.fresh.remove(&(a + i as u32));
                    }
                }
            }
        })
    };
    // What ours wrote since the last call, from `floor` up, as the original
    // has it there.
    let same = |floor: u32, what: &str, diffs: &mut Vec<String>| {
        VIEW.with_borrow_mut(|v| {
            let mut bad: Vec<u32> = std::mem::take(&mut v.fresh)
                .into_iter()
                .filter(|&a| !(a < floor && esp - a.min(esp) <= 0x10_0000 || (esp..esp + 4).contains(&a)) && !handlers(a))
                .filter(|a| v.ours.get(a) != v.theirs.get(a).copied().or_else(|| now(*a)).as_ref())
                .collect();
            bad.sort();
            if let Some(&a) = bad.first() {
                let w = |m: &Bytes| (0..4).rev().map(|i| m.get(&(a + i)).copied().or_else(|| now(a + i)).map_or("??".into(), |b| format!("{b:02x}"))).collect::<String>();
                diffs.push(format!("{what}: [{a:#x}] (ESP {esp:#x}) the original {}, ours {} ({} bytes)", w(&v.theirs), w(&v.ours), bad.len()));
            }
        })
    };
    let (mut k, mut at) = (0, 0);
    ON.set(true);
    let r = native_calls::run_live(ops, n, regs, |f, r, e, how| {
        let Some(to) = done.calls[k..].iter().position(|c| c.to == f) else {
            diffs.push(format!("call {k}: ours of {f:#x}, the original's {:x?}", done.calls[k..].iter().map(|c| c.to).take(4).collect::<Vec<_>>()));
            return None;
        };
        for c in done.calls[k..k + to].iter().filter(|c| c.to != COOKIE_CHECK) {
            diffs.push(format!("call {k}: the original's of {:#x}, not ours", c.to));
        }
        k += to;
        let c = &done.calls[k];
        pass(at, c.from, false);
        let who = format!("call {k} ({f:#x})");
        let names = ["eax", "ecx", "edx", "ebx", "esp", "ebp", "esi", "edi"];
        for i in [1, 2, 3, 6, 7] {
            if c.regs[i] != r[i] {
                diffs.push(format!("{who}: {} {:#x}, ours {:#x}", names[i], c.regs[i], r[i]));
            }
        }
        match how {
            // The words where the original's are.
            Ok(_) if c.regs[4] != e => diffs.push(format!("{who}: esp {:#x}, ours {e:#x}", c.regs[4])),
            Ok(words) => {
                for i in 0..words {
                    let a = e + 4 * i;
                    let theirs = VIEW.with_borrow(|v| (0..4).fold(0, |x, i| x | (v.theirs.get(&(a + i)).copied().or_else(|| now(a + i)).unwrap_or(0) as u32) << (8 * i)));
                    let ours = read(a, 4).unwrap_or(0);
                    if ours != theirs {
                        diffs.push(format!("{who}: word {i} {theirs:#x}, ours {ours:#x}"));
                    }
                }
            }
            Err(_) if !c.tail => diffs.push(format!("{who}: ours a tail call, the original's not")),
            Err(_) => {}
        }
        same(e, &who, diffs);
        pass(c.from, c.till, true);
        at = c.till;
        k += 1;
        crate::cpu::emu::state().unwrap().fpu = c.fpu.clone();
        Some((c.out[0], c.out[1], c.out[2]))
    });
    ON.set(false);
    if let Some(why) = r.stopped {
        diffs.push(why);
    }
    let left: Vec<u32> = done.calls[k..].iter().map(|c| c.to).filter(|&f| f != COOKIE_CHECK).collect();
    if !left.is_empty() && diffs.is_empty() {
        diffs.push(format!("the original's calls not ours: {left:x?}"));
    }
    pass(at, done.writes.writes.len(), false);
    same(esp + 4, "at the end", diffs);
    // What the original wrote and ours didn't (past its own words).
    VIEW.with_borrow(|v| {
        let mut bad: Vec<u32> = v.theirs.iter().filter(|(a, b)| !(**a < esp + 4 + 4 * n && esp.saturating_sub(**a) <= 0x10_0000) && !handlers(**a) && v.ours.get(a) != Some(b)).map(|(a, _)| *a).collect();
        bad.sort();
        if let Some(&a) = bad.first() {
            diffs.push(format!("at the end: [{a:#x}] the original {:x?}, ours {:x?} ({} bytes)", v.theirs.get(&a), v.ours.get(&a), bad.len()));
        }
    });
    let mut give = |name: &str, theirs: u32, ours: u32| {
        if theirs != ours {
            diffs.push(format!("{name} {theirs:#x}, ours {ours:#x}"));
        }
    };
    if !r.eax_undef {
        give("eax", done.regs[0], r.regs.0);
    }
    if exact {
        give("ecx", done.regs[1], r.regs.1);
    }
    give("edx", done.regs[2], r.regs.2);
    if done.after.snapshot() != crate::cpu::emu::state().unwrap().fpu.snapshot() {
        diffs.push("the x87's state".into());
    }
}
