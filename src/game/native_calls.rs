//! Game.dll's JASS natives that are a chain of calls (`tools/native_calls.py`:
//! an argument's handle to its object, a method on it, the result's field
//! ...). Ours runs the ops on EAX, ECX, EDX as the original does, calling
//! the same functions with the same registers and arguments (the caller's
//! EBX, ESI, EDI); a tail jump a call given the native's own arguments.
//! The ops in `native_calls_sites.rs`, read from the DLL's code.

use super::Replacement;
use super::native_calls_sites::SITES;
use crate::cpu::{Call, Cpu};
use crate::{hook, mem};

/// An op (r, s: registers by number: EAX 0, ECX 1, EDX 2, EBX 3, ESI 6,
/// EDI 7).
#[derive(Clone, Copy, Debug)]
pub enum Op {
    /// `mov r, [esp+k]`: the native's argument i.
    Arg(u32, u32),
    /// `mov r, c` / `xor r, r`
    Imm(u32, u32),
    /// `mov r, [g]`
    Global(u32, u32),
    /// `mov r, [s+o]`
    Field(u32, u32, u32),
    /// `lea r, [s+o]` / `add r, o`
    Lea(u32, u32, u32),
    /// `mov r, s`
    Move(u32, u32),
    /// `push r`
    Push(u32),
    /// `push c`
    PushImm(u32),
    /// `call T` of the last n pushed (the bytes T pops: the check's).
    Call(u32, u32, u32),
    /// `test eax, eax; je` a `ret`.
    ZeroOut,
    /// `jmp T` (the bytes T pops).
    Tail(u32, u32),
    /// `jmp r`
    TailReg(u32),
    /// `call r` of the last n pushed (the bytes it pops).
    CallReg(u32, u32, u32),
    /// `ret`
    Ret,
}

/// ECX after a call (the callee's: never read after, `native_calls.py`).
const UNKNOWN: u32 = 0xDEAD_EC0C;

fn rd(a: u32) -> u32 {
    unsafe { mem::read_u32(a) }
}

/// The ops on the native's arguments, the registers as they came (EAX
/// not known: 0); `call(f, registers, args)` a call (EAX, EDX back; EBX,
/// ESI, EDI kept, ECX not known after). (EAX, EDX) at the end.
pub fn run(ops: &[Op], args: &[u32], regs: [u32; 8], mut call: impl FnMut(u32, [u32; 8], &[u32]) -> (u32, u32)) -> (u32, u32) {
    let mut r = regs;
    let mut pushed: Vec<u32> = Vec::new();
    for op in ops {
        match *op {
            Op::Arg(d, i) => r[d as usize] = args[i as usize],
            Op::Imm(d, c) => r[d as usize] = c,
            Op::Global(d, g) => r[d as usize] = rd(g),
            Op::Field(d, s, o) => r[d as usize] = rd(r[s as usize].wrapping_add(o)),
            Op::Lea(d, s, o) => r[d as usize] = r[s as usize].wrapping_add(o),
            Op::Move(d, s) => r[d as usize] = r[s as usize],
            Op::Push(s) => pushed.push(r[s as usize]),
            Op::PushImm(c) => pushed.push(c),
            Op::Call(_, n, _) | Op::CallReg(_, n, _) => {
                let f = match *op {
                    Op::CallReg(s, ..) => r[s as usize],
                    Op::Call(f, ..) => f,
                    _ => unreachable!(),
                };
                let a: Vec<u32> = pushed.drain(pushed.len() - n as usize..).rev().collect();
                let (eax, edx) = call(f, r, &a);
                (r[0], r[1], r[2]) = (eax, UNKNOWN, edx);
            }
            Op::ZeroOut => {
                if r[0] == 0 {
                    return (0, r[2]);
                }
            }
            Op::Tail(f, _) => return call(f, r, args),
            Op::TailReg(s) => return call(r[s as usize], r, args),
            Op::Ret => return (r[0], r[2]),
        }
    }
    (r[0], r[2])
}

fn native_h(c: &mut Call) -> u64 {
    let Ok(k) = SITES.binary_search_by_key(&super::site(), |s| s.0) else { return (c.edx as u64) << 32 };
    let (_, n, _, ops) = SITES[k];
    let args: Vec<u32> = (0..n).map(|i| c.arg(i)).collect();
    let regs = [0, c.ecx, c.edx, c.ebx, 0, 0, c.esi, c.edi];
    let cpu = &mut *c.cpu;
    let (eax, edx) = run(ops, &args, regs, |f, r, a| hook::call_regs_eax_edx(cpu, f, r[0], hook::Regs32 { ecx: r[1], edx: r[2], ebx: r[3], esi: r[6], edi: r[7] }, a));
    eax as u64 | (edx as u64) << 32
}

thread_local! {
    /// What the stand-ins saw: the function, EAX, ECX, EDX, its arguments.
    static SEEN: std::cell::RefCell<Vec<Vec<u32>>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The calls answered so far, and the one answered 0 (the rest the
    /// object).
    static CALLS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static ZERO_AT: std::cell::Cell<u32> = const { std::cell::Cell::new(u32::MAX) };
    static OBJECT: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// A stand-in's answer: the object, or 0 for the call `ZERO_AT`.
fn answer() -> u32 {
    let k = CALLS.get();
    CALLS.set(k + 1);
    if k == ZERO_AT.get() { 0 } else { OBJECT.get() }
}

/// Each site, the original against ours: every function it calls (and
/// its tail's) a jump to a stand-in popping what that one pops (put back
/// after), a virtual tail jump reaching one through the object; the
/// stand-ins note what they're given and answer an object (every word of
/// it its vtable, every word of the vtable a stand-in's code) or, one
/// call at a time, 0 (those a 0 is looked at after); the arguments words of the object, the globals read
/// the object for the while. The calls (the function, EAX at a tail, ECX, EDX,
/// the arguments) and EAX compared.
fn check(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let mut stands = std::collections::HashMap::new();
    let mut stand = |cpu: &mut dyn Cpu, f: u32, pop: u32, n: u32| -> Result<u32, String> {
        if let Some(&t) = stands.get(&(f, pop, n)) {
            return Ok(t);
        }
        let t = cpu
            .thunk(
                pop as u16,
                std::sync::Arc::new(move |c: &mut Call| {
                    let mut v = vec![f, c.ecx, c.edx];
                    v.extend((0..n).map(|i| c.arg(i)));
                    SEEN.with(|s| s.borrow_mut().push(v));
                    answer() as u64
                }),
            )
            .map_err(|e| e.to_string())?;
        stands.insert((f, pop, n), t);
        Ok(t)
    };
    // The object (every word its vtable), the vtable (every word the code
    // page), the code page a jump to a stand-in of a virtual call.
    let object = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let vtable = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let code = mem::map(0, 0x1000, true).map_err(|e| e.to_string())?;
    for w in (0..0x1000).step_by(4) {
        unsafe {
            mem::write_u32(object + w, vtable);
            mem::write_u32(vtable + w, code);
        }
    }
    OBJECT.set(object);
    let mut total = 0;
    for &(at, n, _, ops) in SITES {
        // The calls a 0 is looked at after (`test eax, eax; je ret`): those
        // answered 0 in turn (a 0 elsewhere the original's fault too).
        let mut zeroable = Vec::new();
        let mut k = 0;
        for (i, op) in ops.iter().enumerate() {
            if matches!(op, Op::Call(..) | Op::CallReg(..)) {
                if matches!(ops.get(i + 1), Some(Op::ZeroOut)) {
                    zeroable.push(k);
                }
                k += 1;
            }
        }
        // The virtual one: a method called (its pop and arguments) or a tail
        // jump's (the native's arguments, none popped).
        let mut virt: Vec<(u32, u32)> = ops
            .iter()
            .filter_map(|o| match *o {
                Op::CallReg(_, k, pop) => Some((pop, k)),
                Op::TailReg(_) => Some((0, n)),
                _ => None,
            })
            .collect();
        virt.dedup();
        if virt.len() > 1 {
            return Err(format!("{at:#x}: methods of different pops"));
        }
        let (vpop, vn) = virt.first().copied().unwrap_or((0, n));
        let v = stand(cpu, code, vpop, vn)?;
        let mut j = [0xE9, 0, 0, 0, 0];
        j[1..].copy_from_slice(&v.wrapping_sub(code + 5).to_le_bytes());
        unsafe { mem::write(code, &j) };
        let mut kept = Vec::new();
        for op in ops {
            let (f, pop, k) = match *op {
                Op::Call(f, k, pop) => (f, pop, k),
                Op::Tail(f, pop) => (f, pop, n),
                _ => continue,
            };
            if kept.iter().any(|(g, _)| *g == f) {
                continue;
            }
            let t = stand(cpu, f, pop, k)?;
            let mut j = [0xE9, 0, 0, 0, 0];
            j[1..].copy_from_slice(&t.wrapping_sub(f + 5).to_le_bytes());
            let mut k5 = [0u8; 5];
            unsafe {
                k5.copy_from_slice(std::slice::from_raw_parts(f as usize as *const u8, 5));
                mem::write(f, &j);
            }
            kept.push((f, k5));
        }
        // The globals it reads the object for now (the game's may not be
        // made yet), put back after.
        let mut globals: Vec<(u32, u32)> = Vec::new();
        for op in ops {
            if let Op::Global(_, g) = *op
                && !globals.iter().any(|(h, _)| *h == g)
            {
                globals.push((g, rd(g)));
                unsafe { mem::write_u32(g, object) };
            }
        }
        let mut r = Ok(());
        for zero in zeroable.into_iter().chain([u32::MAX]) {
            // Arguments into the object (a real's a pointer to its float, a
            // handle's read by some): each its own word.
            let args: Vec<u32> = (0..n).map(|i| object + 0x100 + 0x10 * i + 4 * (zero.wrapping_add(1) % 4)).collect();
            let (ecx, edx) = (0x0EC0_0000 ^ at, 0x0ED0_0000 ^ at);
            ZERO_AT.set(zero);
            CALLS.set(0);
            let t = hook::call_regs(cpu, at, hook::Regs32 { ecx, edx, ..Default::default() }, &args);
            let theirs = SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
            CALLS.set(0);
            let (o, _) = run(ops, &args, [0, ecx, edx, 0, 0, 0, 0, 0], |f, r, a| {
                let mut v = vec![f, r[1], r[2]];
                v.extend_from_slice(a);
                // A virtual call's stand-in notes the code page.
                if f == code {
                    v[0] = code;
                }
                SEEN.with(|s| s.borrow_mut().push(v));
                (answer(), 0)
            });
            let ours = SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
            // ECX after a call isn't known (ours UNKNOWN): not compared.
            let mut theirs = theirs;
            for (t, o) in theirs.iter_mut().zip(&ours) {
                if o[1] == UNKNOWN {
                    t[1] = UNKNOWN;
                }
            }
            if t != o || theirs != ours {
                r = Err(format!("{at:#x} (0 at call {zero}): EAX the original {t:#x}, ours {o:#x}; calls the original {theirs:x?}, ours {ours:x?}"));
                break;
            }
            total += 1;
        }
        for (f, k5) in kept.into_iter().rev() {
            unsafe { mem::write(f, &k5) };
        }
        for (g, v) in globals.into_iter().rev() {
            unsafe { mem::write_u32(g, v) };
        }
        r?;
    }
    Ok(total)
}

pub fn all() -> Vec<Replacement> {
    SITES.iter().map(|&(at, _, pop, _)| Replacement { name: "Native_Calls", at, starts: &[], pop, handler: native_h, check: Some(check), eax: false }).collect()
}
