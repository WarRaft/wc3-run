//! Game.dll's JASS natives that are a chain of calls (`tools/native_calls.py`:
//! an argument's handle to its object, a method on it, the result's field
//! ...), and the other functions of that shape (`--all`: Call_Chain). Ours runs the ops on EAX, ECX, EDX as the original does, calling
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
    /// `test r, r; je` a `ret` when r is 0: EAX as it is, or (the second
    /// 1: `xor eax, eax` before the `ret`) 0.
    ZeroOut(u32, u32),
    /// `jmp T` (the bytes T pops).
    Tail(u32, u32),
    /// `jmp r`
    TailReg(u32),
    /// `call r` of the last n pushed (the bytes it pops).
    CallReg(u32, u32, u32),
    /// The kept registers popped (before a tail jump): EBX, ESI, EDI as
    /// they came.
    Restore,
    /// `ret`
    Ret,
    /// `ret n`
    RetN(u32),
    /// `sub esp, n` first: n bytes of locals (ours: the same place on the
    /// guest's stack, `Cpu::reserve`).
    Frame(u32),
    /// `lea r, [esp+k]`: the local at offset o of the frame.
    Local(u32, u32),
    /// `mov r, [esp+k]` of a local.
    LoadLocal(u32, u32),
    /// `mov [esp+k], s` of a local.
    StoreLocal(u32, u32),
    /// `mov dword [esp+k], c` of a local.
    StoreLocalImm(u32, u32),
    /// `cmp dword [esp+k], c` ... `sete r8`: r's low byte 1 if the local
    /// (base 0, its offset) or argument (base 1, its index) is c, else 0.
    SetEq(u32, u32, u32, u32),
    /// `add r, s`
    Add(u32, u32),
    /// `sub r, s`
    Sub(u32, u32),
    /// `pop r` of a kept register: as it came.
    RestoreReg(u32),
}

fn rd(a: u32) -> u32 {
    unsafe { mem::read_u32(a) }
}

fn wr(a: u32, v: u32) {
    unsafe { mem::write_u32(a, v) }
}

/// The ops on the native's arguments, the registers as they came (EAX
/// not known: 0), the locals at `frame`; `call(f, registers, args)` a
/// call (EAX, ECX, EDX back; EBX, ESI, EDI kept). (EAX, EDX) at the end.
pub fn run(ops: &[Op], args: &[u32], regs: [u32; 8], frame: u32, mut call: impl FnMut(u32, [u32; 8], &[u32]) -> (u32, u32, u32)) -> (u32, u32) {
    let mut r = regs;
    let kept = regs;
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
                (r[0], r[1], r[2]) = call(f, r, &a);
            }
            Op::ZeroOut(s, zero) => {
                if r[s as usize] == 0 {
                    return (if zero == 1 { 0 } else { r[0] }, r[2]);
                }
            }
            Op::Tail(f, _) => {
                let (eax, _, edx) = call(f, r, args);
                return (eax, edx);
            }
            Op::TailReg(s) => {
                let (eax, _, edx) = call(r[s as usize], r, args);
                return (eax, edx);
            }
            Op::Restore => (r[3], r[6], r[7]) = (kept[3], kept[6], kept[7]),
            Op::Ret | Op::RetN(_) => return (r[0], r[2]),
            Op::Frame(_) => {}
            Op::Local(d, o) => r[d as usize] = frame + o,
            Op::LoadLocal(d, o) => r[d as usize] = rd(frame + o),
            Op::StoreLocal(o, s) => wr(frame + o, r[s as usize]),
            Op::StoreLocalImm(o, c) => wr(frame + o, c),
            Op::SetEq(d, base, o, c) => {
                let v = if base == 0 { rd(frame + o) } else { args[o as usize] };
                r[d as usize] = r[d as usize] & !0xFF | (v == c) as u32;
            }
            Op::Add(d, s) => r[d as usize] = r[d as usize].wrapping_add(r[s as usize]),
            Op::Sub(d, s) => r[d as usize] = r[d as usize].wrapping_sub(r[s as usize]),
            Op::RestoreReg(d) => r[d as usize] = kept[d as usize],
        }
    }
    (r[0], r[2])
}

type Site = (u32, u32, u16, &'static [Op]);

fn native_h(c: &mut Call) -> u64 {
    run_site(c, SITES)
}

fn chain_h(c: &mut Call) -> u64 {
    run_site(c, super::call_chains_sites::SITES)
}

fn run_site(c: &mut Call, sites: &[Site]) -> u64 {
    let Ok(k) = sites.binary_search_by_key(&super::site(), |s| s.0) else { return (c.edx as u64) << 32 };
    let (_, n, _, ops) = sites[k];
    exec(c, n, ops)
}

/// A site's ops for a call to it: its locals where the original has them
/// (below the return address), the guest's calls below them.
fn exec(c: &mut Call, n: u32, ops: &[Op]) -> u64 {
    let size = match ops.first() {
        Some(&Op::Frame(k)) => k,
        _ => 0,
    };
    let args: Vec<u32> = (0..n).map(|i| c.arg(i)).collect();
    let regs = [0, c.ecx, c.edx, c.ebx, 0, 0, c.esi, c.edi];
    let frame = c.esp - size;
    let cpu = &mut *c.cpu;
    if size > 0 {
        cpu.reserve(size);
    }
    let (eax, edx) = run(ops, &args, regs, frame, |f, r, a| hook::call_regs_out(&mut *cpu, f, r[0], hook::Regs32 { ecx: r[1], edx: r[2], ebx: r[3], esi: r[6], edi: r[7] }, a));
    if size > 0 {
        cpu.release();
    }
    eax as u64 | (edx as u64) << 32
}

thread_local! {
    /// What the stand-ins saw: the function, ECX, EDX, EBX, ESI, EDI, its
    /// arguments.
    static SEEN: std::cell::RefCell<Vec<Vec<u32>>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The calls answered so far, and the one answered 0 (the rest the
    /// object).
    static CALLS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static ZERO_AT: std::cell::Cell<u32> = const { std::cell::Cell::new(u32::MAX) };
    /// The site the check's thunk for ours runs: its stack words, ops.
    static OURS: std::cell::Cell<(u32, &'static [Op])> = const { std::cell::Cell::new((0, &[])) };
}

const LOW: u32 = 0x9090_0000;
const OBJECT: u32 = 0x9090_9090;
const LEN: u32 = 0x2_0000;

/// Whether a call's answer (EAX after it) is tested for 0 by these ops
/// (those after it) before anything reads through it or calls again.
fn tested(ops: &[Op]) -> bool {
    let mut holds = 1u32 << 0;
    for op in ops {
        match *op {
            Op::ZeroOut(r, _) => {
                if holds >> r & 1 == 1 {
                    return true;
                }
            }
            Op::Move(d, s) => holds = holds & !(1 << d) | (holds >> s & 1) << d,
            Op::Field(_, s, _) if holds >> s & 1 == 1 => return false,
            Op::Arg(d, _) | Op::Imm(d, _) | Op::Global(d, _) | Op::Field(d, _, _) | Op::Lea(d, _, _) | Op::Local(d, _) | Op::LoadLocal(d, _) | Op::SetEq(d, ..) | Op::Add(d, _) | Op::Sub(d, _) | Op::RestoreReg(d) => holds &= !(1 << d),
            Op::Push(_) | Op::PushImm(_) | Op::Restore | Op::Frame(_) | Op::StoreLocal(..) | Op::StoreLocalImm(..) => {}
            _ => return false,
        }
    }
    false
}

/// A stand-in's answer: a pointer into the object (each call's its own),
/// or 0 for the call `ZERO_AT`.
fn answer() -> u32 {
    let k = CALLS.get();
    CALLS.set(k + 1);
    if k == ZERO_AT.get() { 0 } else { OBJECT + 0x100 + 4 * k }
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
    check_sites(cpu, SITES)
}

fn check_chains(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_sites(cpu, super::call_chains_sites::SITES)
}

fn check_sites(cpu: &mut dyn Cpu, sites: &[Site]) -> Result<usize, String> {
    let mut stands = std::collections::HashMap::new();
    let mut stand = |cpu: &mut dyn Cpu, f: u32, pop: u32, n: u32| -> Result<u32, String> {
        if let Some(&t) = stands.get(&(f, pop, n)) {
            return Ok(t);
        }
        let t = cpu
            .thunk(
                pop as u16,
                std::sync::Arc::new(move |c: &mut Call| {
                    let mut v = vec![f, c.ecx, c.edx, c.ebx, c.esi, c.edi];
                    v.extend((0..n).map(|i| c.arg(i)));
                    SEEN.with(|s| s.borrow_mut().push(v));
                    // EDX left as it came (ECX too: the thunk's).
                    answer() as u64 | (c.edx as u64) << 32
                }),
            )
            .map_err(|e| e.to_string())?;
        stands.insert((f, pop, n), t);
        Ok(t)
    };
    // The object: 0x90909090, in 128 KB of 0x90 bytes. Every word of it
    // 0x90909090 (any field of any object read is one), and its code NOPs
    // down to a jump at the end to the stand-in of a method called (any
    // pointer called runs into it). Pointers into it given apart: the
    // arguments, ECX, EDX, each call's answer.
    // Mapped once and kept (code that ran there may be the JIT's still).
    static MAPPED: std::sync::OnceLock<Result<(), String>> = std::sync::OnceLock::new();
    MAPPED.get_or_init(|| mem::map_at(LOW, LEN, true).map_err(|e| e.to_string())).clone()?;
    unsafe { mem::write(LOW, &vec![0x90u8; LEN as usize]) };
    let object = OBJECT;
    let code = LOW + LEN - 0x10;
    // Ours: a thunk (one for each pop) running `OURS`, called as the
    // original is, so its locals are where the original's are and its
    // calls reach the same stand-ins.
    let mut ours_thunks: std::collections::HashMap<u16, u32> = std::collections::HashMap::new();
    let mut total = 0;
    for &(at, n, pop, ops) in sites {
        let ours_at = match ours_thunks.get(&pop) {
            Some(&t) => t,
            None => {
                let t = cpu
                    .thunk(
                        pop,
                        std::sync::Arc::new(|c: &mut Call| {
                            let (n, ops) = OURS.get();
                            exec(c, n, ops)
                        }),
                    )
                    .map_err(|e| e.to_string())?;
                ours_thunks.insert(pop, t);
                t
            }
        };
        OURS.set((n, ops));
        if let Some(&Op::RetN(k)) = ops.last()
            && k != pop as u32
        {
            return Err(format!("{at:#x}: pops {pop}, its ret {k}"));
        }
        // The calls a 0 is looked at after (a ZeroOut before the next
        // call): those answered 0 in turn (a 0 elsewhere the original's
        // fault too).
        let mut zeroable = Vec::new();
        let mut k = 0;
        for (i, op) in ops.iter().enumerate() {
            if matches!(op, Op::Call(..) | Op::CallReg(..)) {
                if tested(&ops[i + 1..]) {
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
        // Whatever a method's pointer, the stand-in notes `code` for it.
        // Each call's argument count, in order (a stand-in records the
        // most its function is given; each call compared on its own).
        let counts: Vec<usize> = ops
            .iter()
            .filter_map(|o| match *o {
                Op::Call(_, k, _) | Op::CallReg(_, k, _) => Some(k as usize),
                Op::Tail(..) => Some(n as usize),
                Op::TailReg(_) => Some(n as usize),
                _ => None,
            })
            .collect();
        let mut kept = Vec::new();
        for op in ops {
            let (f, pop) = match *op {
                Op::Call(f, _, pop) | Op::Tail(f, pop) => (f, pop),
                _ => continue,
            };
            if kept.iter().any(|(g, _)| *g == f) {
                continue;
            }
            let k = ops
                .iter()
                .filter_map(|o| match *o {
                    Op::Call(g, k, _) if g == f => Some(k),
                    Op::Tail(g, _) if g == f => Some(n),
                    _ => None,
                })
                .max()
                .unwrap_or(0);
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
            let args: Vec<u32> = (0..n).map(|i| object + 0x800 + 0x10 * i + 4 * (zero.wrapping_add(1) % 4)).collect();
            // ECX and EDX into the object too (a method's this is read).
            let (ecx, edx) = (object + 0x40, object + 0x80);
            ZERO_AT.set(zero);
            CALLS.set(0);
            // EBX, ESI, EDI into it too (some read the caller's).
            let (ebx, esi, edi) = (object + 0xC0, object + 0x100 - 0x20, object + 0x140);
            let t = hook::call_regs(cpu, at, hook::Regs32 { ecx, edx, ebx, esi, edi }, &args);
            let theirs = SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
            CALLS.set(0);
            let o = hook::call_regs(cpu, ours_at, hook::Regs32 { ecx, edx, ebx, esi, edi }, &args);
            let ours = SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
            let mut theirs = theirs;
            let mut ours = ours;
            for (i, (t, o)) in theirs.iter_mut().zip(ours.iter_mut()).enumerate() {
                if let Some(&k) = counts.get(i) {
                    t.truncate(6 + k);
                    o.truncate(6 + k);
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
    let mut v: Vec<Replacement> = SITES.iter().map(|&(at, _, pop, _)| Replacement { name: "Native_Calls", at, starts: &[], pop, handler: native_h, check: Some(check), eax: false }).collect();
    v.extend(super::call_chains_sites::SITES.iter().map(|&(at, _, pop, _)| Replacement { name: "Call_Chain", at, starts: &[], pop, handler: chain_h, check: Some(check_chains), eax: false }));
    v
}
