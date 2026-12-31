//! Hooks: the start of a function of the game's made a jump to a thunk.
//! The handler sees the call as the function would (the return address at
//! ESP, the arguments above it, ECX/EDX); what it returns goes back to the
//! function's caller. The function's own code is not run.

use crate::cpu::{Cpu, Handler};
use crate::{loader, mem};
use std::io;
use std::sync::Arc;

/// Replaces the function at `addr` with `handler` (`pop`: the bytes of
/// arguments it pops on return).
pub fn replace(cpu: &mut dyn Cpu, addr: u32, pop: u16, handler: Handler) -> io::Result<()> {
    let t = cpu.thunk(pop, handler)?;
    let mut j = [0xE9, 0, 0, 0, 0];
    j[1..].copy_from_slice(&t.wrapping_sub(addr + 5).to_le_bytes());
    unsafe { mem::write(addr, &j) };
    hooked(addr);
    Ok(())
}

/// Where a hook's jump was written (`replace`, the switches, the probes).
static JUMPS: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());

/// The places a hook's jump was written over so far.
pub fn jumps() -> Vec<u32> {
    JUMPS.lock().unwrap().clone()
}

/// A function's original code still callable after its start is
/// overwritten: its first instructions (whole ones, at least the 5 bytes a
/// jump takes) moved, their relative jumps and calls fixed for where they
/// are now, then a jump back to the instruction after them.
pub fn trampoline(addr: u32) -> io::Result<(u32, u32)> {
    use iced_x86::{BlockEncoder, BlockEncoderOptions, Decoder, DecoderOptions, FlowControl, Instruction, InstructionBlock};
    let code = unsafe { mem::slice(addr, 32) }.to_vec();
    let mut d = Decoder::with_ip(32, &code, addr as u64, DecoderOptions::NONE);
    let mut moved: Vec<Instruction> = Vec::new();
    let mut len = 0u32;
    while len < 5 {
        let i = d.decode();
        if i.is_invalid() {
            return Err(io::Error::other(format!("{addr:#x}: no instruction decodes at +{len}")));
        }
        // A return or a jump among them: the function ends (or leaves)
        // before 5 bytes, and the jump back would land past its end.
        // Unless only int3 padding follows (a tiny function: `ret`, `xor
        // eax, eax; ret`): it moved whole, the jump back never reached.
        let end = len + i.len() as u32;
        if i.flow_control() == FlowControl::Return && end < 5 && code[end as usize..5].iter().all(|&b| b == 0xCC) {
            moved.push(i);
            len = 5;
            break;
        }
        if matches!(i.flow_control(), FlowControl::Return | FlowControl::UnconditionalBranch | FlowControl::IndirectBranch) && len + (i.len() as u32) < 5 {
            return Err(io::Error::other(format!("{addr:#x}: leaves within its first 5 bytes")));
        }
        len += i.len() as u32;
        moved.push(i);
    }
    // A jump among them into the bytes overwritten: moved, it would go to
    // the jump that's there now.
    for i in &moved {
        let t = i.near_branch_target() as u32;
        if t > addr && t < addr + len {
            return Err(io::Error::other(format!("{addr:#x}: a jump within its first {len} bytes")));
        }
    }
    // A jump from further on in the function back into them (a loop to its
    // start, `jmp +2`): it would land in the middle of the jump put there.
    // The function's body read on (linearly) till it ends: a return or a
    // jump with no branch seen past it, at most 4 KiB.
    // Then the whole function is moved (its branches within it follow it).
    if let Some(from) = jumps_into(addr, len) {
        return moved_whole(addr).map(|at| (at, len)).ok_or_else(|| io::Error::other(format!("{addr:#x}: {from:#x} jumps into its first {len} bytes, and it can't be moved whole")));
    }
    // A slot of 64 bytes in a page of them (moved instructions grow: a
    // short jump becomes a long one).
    static POOL: std::sync::Mutex<(u32, u32)> = std::sync::Mutex::new((0, 0x1000));
    let at = {
        let mut p = POOL.lock().unwrap();
        if p.1 + 64 > 0x1000 {
            *p = (mem::map(0, 0x1000, true)?, 0);
        }
        p.1 += 64;
        p.0 + p.1 - 64
    };
    let mut back = Instruction::with_branch(iced_x86::Code::Jmp_rel32_32, (addr + len) as u64).map_err(|e| io::Error::other(e.to_string()))?;
    back.set_ip(0);
    moved.push(back);
    let block = InstructionBlock::new(&moved, at as u64);
    let r = BlockEncoder::encode(32, block, BlockEncoderOptions::NONE).map_err(|e| io::Error::other(e.to_string()))?;
    if r.code_buffer.len() > 64 {
        return Err(io::Error::other(format!("{addr:#x}: its moved start is {} bytes", r.code_buffer.len())));
    }
    unsafe { mem::write(at, &r.code_buffer) };
    Ok((at, len))
}

/// The function at `addr` (read on from its start till it ends, as
/// [`jumps_into`]) copied whole elsewhere, its branches within it to the
/// copy, those out of it to where they went: the copy's address. None for
/// one with an indirect jump (a switch's table names the old places) or
/// longer than 1 KiB.
/// The 5 bytes a switch's jump overwrote at each function's start.
static OVERWRITTEN: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<u32, [u8; 5]>>> = std::sync::LazyLock::new(Default::default);

fn moved_whole(addr: u32) -> Option<u32> {
    moved_whole_calling(addr, None)
}

/// As [`moved_whole`], its calls of its own start (a recursion) to
/// `self_to` when given (the checks' stand-in for it: the copy is the
/// original run once, not again within itself).
pub fn moved_whole_calling(addr: u32, self_to: Option<u32>) -> Option<u32> {
    use iced_x86::{BlockEncoder, BlockEncoderOptions, Decoder, DecoderOptions, FlowControl, InstructionBlock};
    let mut code = unsafe { mem::slice(addr, 0x400) }.to_vec();
    // Its own first bytes, not a switch's jump over them.
    if let Some(was) = OVERWRITTEN.lock().unwrap().get(&addr) {
        code[..5].copy_from_slice(was);
    }
    let mut d = Decoder::with_ip(32, &code, addr as u64, DecoderOptions::NONE);
    let (mut reach, mut body) = (addr, Vec::new());
    loop {
        if !d.can_decode() {
            return None;
        }
        let mut i = d.decode();
        // An indirect jump through a register (a tail call of a method:
        // `jmp eax`) goes where it goes from anywhere; through memory (a
        // switch's table of the original's addresses) it doesn't move.
        let by_register = i.flow_control() == FlowControl::IndirectBranch && i.op0_kind() == iced_x86::OpKind::Register;
        if i.is_invalid() || (i.flow_control() == FlowControl::IndirectBranch && !by_register) {
            return None;
        }
        if let Some(to) = self_to
            && i.flow_control() == FlowControl::Call
            && i.near_branch_target() == addr as u64
        {
            i.set_near_branch32(to);
        }
        body.push(i);
        let end = i.next_ip32();
        if matches!(i.flow_control(), FlowControl::ConditionalBranch | FlowControl::UnconditionalBranch) {
            let t = i.near_branch_target() as u32;
            if t > reach && t < addr + 0x400 {
                reach = t;
            }
        }
        if (matches!(i.flow_control(), FlowControl::Return | FlowControl::UnconditionalBranch) || by_register) && end > reach {
            break;
        }
    }
    static POOL: std::sync::Mutex<(u32, u32)> = std::sync::Mutex::new((0, 0x1000));
    // Encoded once to know its size (a short branch may grow), then at its
    // place.
    let size = BlockEncoder::encode(32, InstructionBlock::new(&body, 0x1000_0000), BlockEncoderOptions::NONE).ok()?.code_buffer.len() as u32 + 16;
    let at = {
        let mut p = POOL.lock().unwrap();
        if p.1 + size > 0x1000 {
            *p = (mem::map(0, 0x1000, true).ok()?, 0);
        }
        p.1 += (size + 15) & !15;
        p.0 + p.1 - ((size + 15) & !15)
    };
    let r = BlockEncoder::encode(32, InstructionBlock::new(&body, at as u64), BlockEncoderOptions::NONE).ok()?;
    if r.code_buffer.len() as u32 > size {
        return None;
    }
    unsafe { mem::write(at, &r.code_buffer) };
    Some(at)
}

/// What's at a copy of [`moved_whole_calling`]'s, no further than its page:
/// the next one may not be there.
pub fn of_copy(at: u32) -> Vec<u8> {
    unsafe { mem::slice(at, (0x1000 - (at & 0xFFF)).min(0x200)) }.to_vec()
}

/// The first branch of the function at `addr` (read on from its start till
/// it ends) that goes into (addr, addr + len).
fn jumps_into(addr: u32, len: u32) -> Option<u32> {
    use iced_x86::{Decoder, DecoderOptions, FlowControl};
    let code = unsafe { mem::slice(addr, 0x1000) }.to_vec();
    let mut d = Decoder::with_ip(32, &code, addr as u64, DecoderOptions::NONE);
    let mut reach = addr;
    while d.can_decode() {
        let i = d.decode();
        if i.is_invalid() {
            return None;
        }
        let end = i.next_ip32();
        if matches!(i.flow_control(), FlowControl::ConditionalBranch | FlowControl::UnconditionalBranch) {
            let t = i.near_branch_target() as u32;
            if t > addr && t < addr + len && i.ip32() >= addr + len {
                return Some(i.ip32());
            }
            if t > reach {
                reach = t;
            }
        }
        if matches!(i.flow_control(), FlowControl::Return | FlowControl::UnconditionalBranch | FlowControl::IndirectBranch) && end > reach {
            return None;
        }
    }
    None
}

/// A function made switchable: its start jumps to a stub that reads a
/// byte (`flag`): 0 the original's code (through its trampoline: nothing
/// of the call touched), else `handler` (a thunk). Switched at any time by
/// writing the byte (`set_switch`), from any thread; the cost of the
/// original's way a compare and two jumps.
pub struct Switch {
    pub flag: u32,
    pub original: u32,
    /// The function, its stub (`flag`'s compare), the handler's thunk.
    at: u32,
    stub: u32,
    thunk: u32,
    /// The handler's own as a native function (`game::native`): called in
    /// its place while the switch is on.
    pub native: Option<(usize, wc3_guest::F)>,
}

/// The function at `at` has another hook from here: the natives call it by
/// its address (its number in their table, if it has one).
fn hooked(at: u32) {
    if let Some((i, _)) = crate::game::native::of(at) {
        crate::game::native::table(i, at, None);
    }
    JUMPS.lock().unwrap().push(at);
}

pub fn switchable(cpu: &mut dyn Cpu, addr: u32, pop: u16, handler: Handler, on: bool) -> io::Result<Switch> {
    switchable_with(cpu, addr, pop, handler, on, &[])
}

/// [`switchable`] for a function that takes a value in EAX: on, EAX goes
/// on the stack as the first argument (`pop ecx; push eax; push ecx`), so
/// the handler has it as `arg(0)` and pops 4 bytes more than the original.
/// ECX is the return address in the handler: not for one that takes ECX.
pub fn switchable_eax(cpu: &mut dyn Cpu, addr: u32, pop: u16, handler: Handler, on: bool) -> io::Result<Switch> {
    switchable_with(cpu, addr, pop + 4, handler, on, &[0x59, 0x50, 0x51])
}

fn switchable_with(cpu: &mut dyn Cpu, addr: u32, pop: u16, handler: Handler, on: bool, pre: &[u8]) -> io::Result<Switch> {
    use std::sync::Mutex;
    // Stubs and flags: a page at a time.
    static PAGE: Mutex<(u32, u32)> = Mutex::new((0, 0x1000));
    let (original, _) = trampoline(addr)?;
    let t = cpu.thunk(pop, handler)?;
    let (stub, flag) = {
        let mut p = PAGE.lock().unwrap();
        if p.1 + 32 > 0x1000 {
            *p = (mem::map(0, 0x1000, true)?, 0);
        }
        let stub = p.0 + p.1;
        p.1 += 32;
        (stub, stub + 24)
    };
    // cmp byte [flag], 0; je original; (pre); jmp thunk
    let mut c = vec![0x80, 0x3D];
    c.extend(flag.to_le_bytes());
    c.push(0);
    c.extend([0x0F, 0x84]);
    c.extend(original.wrapping_sub(stub + c.len() as u32 + 4).to_le_bytes());
    c.extend(pre);
    c.push(0xE9);
    c.extend(t.wrapping_sub(stub + c.len() as u32 + 4).to_le_bytes());
    unsafe {
        mem::write(stub, &c);
        mem::write(flag, &[on as u8]);
    }
    let mut j = [0xE9, 0, 0, 0, 0];
    j[1..].copy_from_slice(&stub.wrapping_sub(addr + 5).to_le_bytes());
    let mut was = [0u8; 5];
    unsafe {
        was.copy_from_slice(mem::slice(addr, 5));
        mem::write(addr, &j);
    }
    OVERWRITTEN.lock().unwrap().entry(addr).or_insert(was);
    hooked(addr);
    Ok(Switch { flag, original, at: addr, stub, thunk: t, native: None })
}

pub fn set_switch(s: &Switch, on: bool) {
    unsafe { mem::write(s.flag, &[on as u8]) };
    if let Some((i, f)) = s.native {
        // (Another hook over it since: theirs.)
        let mine = unsafe { mem::slice(s.at, 1)[0] == 0xE9 && s.at.wrapping_add(5).wrapping_add(mem::read_u32(s.at + 1)) == s.stub };
        crate::game::native::table(i, s.at, (on && mine).then_some(f));
        // (Not one that goes on to a method, its bytes popped the method's:
        // the thunk would leave the guest's ESP short of them. The guest
        // comes to it by its ops, which go on there with ESP as it came.)
        if crate::game::native::takes(s.at) {
            crate::cpu::emu::native(s.thunk, f);
        }
    }
}

/// `WC3RUN_STOP=0x6f0068c0,...`: the game stops when it gets to one of
/// these, saying from where and with what.
/// Each is set once its module is loaded (called after every load).
pub fn stops_from_env_once(cpu: &mut dyn Cpu) {
    static SET: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());
    let Ok(v) = std::env::var("WC3RUN_STOP") else { return };
    for a in v.split(',').filter_map(|s| u32::from_str_radix(s.trim().trim_start_matches("0x"), 16).ok()) {
        if SET.lock().unwrap().contains(&a) || loader::describe(a).starts_with("0x") {
            continue;
        }
        SET.lock().unwrap().push(a);
        let r = replace(cpu, a, 0, Arc::new(move |c| {
            let args: Vec<String> = (0..6).map(|i| format!("{:#x}", c.arg(i))).collect();
            let stack: Vec<String> = (0..16).map(|i| format!("{:08x}", unsafe { mem::read_u32(c.esp + 4 * i) })).collect();
            eprintln!("stack at {:#x}: {}", c.esp, stack.join(" "));
            eprintln!(
                "stop at {}: ecx={:#x} edx={:#x} ebx={:#x} esi={:#x} edi={:#x} ebp={:#x} args [{}], called from {}",
                loader::describe(a),
                c.ecx,
                c.edx,
                c.ebx,
                c.esi,
                c.edi,
                c.ebp,
                args.join(", "),
                loader::describe(unsafe { mem::read_u32(c.esp) })
            );
            std::process::exit(5)
        }));
        if let Err(e) = r {
            eprintln!("WC3RUN_STOP {a:#x}: {e}");
        }
    }
}

/// The guest's registers at a probe (`pushad`'s order).
#[derive(Debug, Clone, Copy)]
pub struct Regs {
    pub eax: u32,
    pub ecx: u32,
    pub edx: u32,
    pub ebx: u32,
    pub esp: u32,
    pub ebp: u32,
    pub esi: u32,
    pub edi: u32,
}

/// Runs `handler` with the guest's registers whenever the guest gets to
/// `addr`, then goes on as if nothing happened. `len`: the bytes of whole
/// instructions at `addr` (at least 5, none relative: no call, jmp, jcc),
/// moved to the probe's own code. (A hook's jump there already, a switch's
/// say, is relative: it's followed instead, only its 5 bytes written over.)
pub fn probe(cpu: &mut dyn Cpu, addr: u32, len: u32, handler: impl Fn(&Regs) + Send + Sync + 'static) -> io::Result<()> {
    probe_cpu(cpu, addr, len, move |r, _| handler(r))
}

/// A probe whose handler may call guest code itself.
pub fn probe_cpu(cpu: &mut dyn Cpu, addr: u32, len: u32, handler: impl Fn(&Regs, &mut dyn Cpu) + Send + Sync + 'static) -> io::Result<()> {
    install_probe(cpu, addr, len, move |r, c| handler(r, c))
}

/// A probe whose handler may change the registers the guest goes on with
/// (all but ESP).
pub fn probe_mut(cpu: &mut dyn Cpu, addr: u32, len: u32, handler: impl Fn(&mut Regs) + Send + Sync + 'static) -> io::Result<()> {
    install_probe(cpu, addr, len, move |r, _| handler(r))
}

/// Both: it may change the registers and call guest code.
pub fn probe_mut_cpu(cpu: &mut dyn Cpu, addr: u32, len: u32, handler: impl Fn(&mut Regs, &mut dyn Cpu) + Send + Sync + 'static) -> io::Result<()> {
    install_probe(cpu, addr, len, handler)
}

fn install_probe(cpu: &mut dyn Cpu, addr: u32, len: u32, handler: impl Fn(&mut Regs, &mut dyn Cpu) + Send + Sync + 'static) -> io::Result<()> {
    assert!(len >= 5);
    let t = cpu.thunk(0, Arc::new(move |c| {
        // [esp]: the return into the probe; [esp+4]: flags; then pushad,
        // which popad gives back.
        let at = |i: u32| c.esp + 8 + 4 * i;
        let r = |i: u32| unsafe { mem::read_u32(at(i)) };
        let mut regs = Regs { edi: r(0), esi: r(1), ebp: r(2), esp: r(3), ebx: r(4), edx: r(5), ecx: r(6), eax: r(7) };
        handler(&mut regs, c.cpu);
        for (i, v) in [(0, regs.edi), (1, regs.esi), (2, regs.ebp), (4, regs.ebx), (5, regs.edx), (6, regs.ecx), (7, regs.eax)] {
            unsafe { mem::write_u32(at(i), v) };
        }
        0
    }))?;
    let code = mem::map(0, 0x1000, true)?;
    let mut p = vec![0x60, 0x9C, 0xE8, 0, 0, 0, 0, 0x9D, 0x61]; // pushad; pushfd; call t; popfd; popad
    p[3..7].copy_from_slice(&t.wrapping_sub(code + 7).to_le_bytes());
    let there = unsafe { mem::slice(addr, len) };
    let (len, on) = if there[0] == 0xE9 {
        let to = i32::from_le_bytes([there[1], there[2], there[3], there[4]]);
        (5, (addr + 5).wrapping_add_signed(to))
    } else {
        p.extend(there);
        (len, addr + len)
    };
    let back = code + p.len() as u32 + 5;
    p.push(0xE9);
    p.extend(on.wrapping_sub(back).to_le_bytes());
    unsafe { mem::write(code, &p) };
    let mut j = vec![0x90; len as usize];
    j[0] = 0xE9;
    j[1..5].copy_from_slice(&code.wrapping_sub(addr + 5).to_le_bytes());
    unsafe { mem::write(addr, &j) };
    hooked(addr);
    Ok(())
}

/// A depth of calls within calls put back when the call ends, returned
/// from or left (an exception caught past it: `cpu::emu::Left`).
struct Depth(&'static std::thread::LocalKey<std::cell::Cell<u32>>, u32);

impl Drop for Depth {
    fn drop(&mut self) {
        self.0.set(self.1);
    }
}

/// Calls `func` with these registers (EAX too) and stack arguments through
/// a stub written once (one for each depth of calls within calls), the
/// values in a page of data: `push ebx; push esi; push edi; push ebp; mov
/// ebp, esp`, the arguments pushed again from the stub's own (`Cpu::call`
/// gave them it), the registers loaded, `call [func]`, the stack and the
/// caller's EBX, ESI, EDI, EBP put back. (A stub written for each call with
/// the values in its code was code changed under the JIT: compiled again
/// each time.)
fn call_stub(cpu: &mut dyn Cpu, func: u32, eax: u32, r: Regs32, args: &[u32]) -> u32 {
    stub_call(cpu, func, eax, r, args, false)
}

/// [`call_regs_out`] of a function whose arguments are on the guest's
/// stack already, where the caller's code put them: the `n` words above
/// the place [`Cpu::reserve`] gives (its return address the word below
/// them, as the original's `call` puts it; nothing copied, so what was
/// written into them or pointed at stays).
pub fn call_in_place(cpu: &mut dyn Cpu, func: u32, eax: u32, r: Regs32) -> (u32, u32, u32) {
    let eax = stub_call(cpu, func, eax, r, &[], true);
    (eax, LAST_ECX.get(), LAST_EDX.get())
}

/// [`call_stub`]'s, `in_place`: no arguments pushed, the stub's own return
/// address the function's (kept in its data, put back after).
fn stub_call(cpu: &mut dyn Cpu, func: u32, eax: u32, r: Regs32, args: &[u32], in_place: bool) -> u32 {
    if crate::cpu::emulated() {
        // No stub: the emulator takes the registers as they are. The
        // stack as the stub has it: a word of its own above the arguments
        // pushed, none in place.
        use crate::cpu::emu::{self, EAX, EBP, EBX, ECX, EDI, EDX, ESI, ESP};
        let mut regs = emu::state().expect("no guest thread on this host thread (Cpu::thread)").r;
        let top = emu::place(&[]);
        regs[ESP] = if in_place {
            top - 4
        } else {
            let first = top - 4 - 4 * args.len() as u32;
            for (i, a) in args.iter().enumerate() {
                unsafe { mem::write_u32(first + 4 * i as u32, *a) };
            }
            first - 4
        };
        (regs[EAX], regs[ECX], regs[EDX], regs[EBX], regs[ESI], regs[EDI]) = (eax, r.ecx, r.edx, r.ebx, r.esi, r.edi);
        if let Some(ebp) = CALL_EBP.take() {
            regs[EBP] = ebp;
        }
        let out = emu::enter(func, regs);
        LAST_EDX.set(out[EDX]);
        LAST_ECX.set(out[ECX]);
        return out[EAX];
    }
    use std::cell::Cell;
    // As deep as `call_fast`: replacements calling replaced functions
    // through the guest nest (a list or tree walked by recursion).
    const DEPTHS: u32 = 2048;
    const DATA: u32 = 256;
    const CODE: u32 = 0x100;
    // The data: 0 EBX, 4 ESI, 8 EDI, 12 ECX, 16 EDX, 20 EAX, 24 the
    // function, 28 the arguments' count, 32/36 EDX/ECX it left, 40 EBP to
    // give it (44 whether), 48 ESP, 52..64 EBX ESI EDI EBP kept, 128.. the
    // arguments (68: in place, the stub's return address). Nothing of the
    // stub's on the stack: the function's ESP is the stub's return
    // address's word below (`Cpu::reserve` places it).
    const ARGS: u32 = 128;
    thread_local! {
        static PAGES: Cell<(u32, u32, u32)> = const { Cell::new((0, 0, 0)) };
        static DEPTH: Cell<u32> = const { Cell::new(0) };
    }
    let (code, placed, data) = PAGES.with(|p| {
        if p.get().0 == 0 {
            let code = mem::map(0, DEPTHS * CODE, true).expect("a page");
            let placed = mem::map(0, DEPTHS * CODE, true).expect("a page");
            let data = mem::map(0, DEPTHS * DATA, false).expect("a page");
            for (base, in_place) in [(code, false), (placed, true)] {
            for k in 0..DEPTHS {
                let d = data + k * DATA;
                let at = |o: u32| (d + o).to_le_bytes();
                let mut c: Vec<u8> = Vec::new();
                // mov [d+52..], ebx/esi/edi/ebp; mov [d+48], esp
                for (op, o) in [([0x89u8, 0x1D], 52), ([0x89, 0x35], 56), ([0x89, 0x3D], 60), ([0x89, 0x2D], 64), ([0x89, 0x25], 48)] {
                    c.extend(op);
                    c.extend(at(o));
                }
                if in_place {
                    // pop dword [d+68]: the function's return address goes
                    // where the stub's is, right under its arguments.
                    c.extend([0x8F, 0x05]);
                    c.extend(at(68));
                } else {
                    // mov ecx, [d+28]; L: test ecx, ecx; jz done; push
                    // [ecx*4 + d+ARGS-4]; dec ecx; jmp L
                    c.extend([0x8B, 0x0D]);
                    c.extend(at(28));
                    c.extend([0x85, 0xC9, 0x74, 0x0A, 0xFF, 0x34, 0x8D]);
                    c.extend(at(ARGS - 4));
                    c.extend([0x49, 0xEB, 0xF2]);
                }
                for (op, o) in [(&[0x8B, 0x1D][..], 0), (&[0x8B, 0x35], 4), (&[0x8B, 0x3D], 8), (&[0x8B, 0x0D], 12), (&[0x8B, 0x15], 16), (&[0xA1], 20)] {
                    c.extend(op);
                    c.extend(at(o));
                }
                // cmp byte [d+44], 0; je +6; mov ebp, [d+40]: the caller's
                // EBP when it gave one (CALL_EBP), else its own.
                c.extend([0x80, 0x3D]);
                c.extend(at(44));
                c.extend([0x00, 0x74, 0x06, 0x8B, 0x2D]);
                c.extend(at(40));
                c.extend([0xFF, 0x15]);
                c.extend(at(24));
                // mov [d+32], edx; mov [d+36], ecx: what the function left
                // there.
                c.extend([0x89, 0x15]);
                c.extend(at(32));
                c.extend([0x89, 0x0D]);
                c.extend(at(36));
                // mov esp, [d+48]; mov ebx/esi/edi/ebp, [d+52..]; ret
                for (op, o) in [([0x8Bu8, 0x25], 48), ([0x8B, 0x1D], 52), ([0x8B, 0x35], 56), ([0x8B, 0x3D], 60), ([0x8B, 0x2D], 64)] {
                    c.extend(op);
                    c.extend(at(o));
                }
                if in_place {
                    // mov [esp], [d+68] (by push): the stub's return
                    // address again, where the call put the function's.
                    c.extend([0x83, 0xC4, 0x04, 0xFF, 0x35]);
                    c.extend(at(68));
                }
                c.push(0xC3);
                assert!(c.len() as u32 <= CODE);
                unsafe { mem::write(base + k * CODE, &c) };
            }
            }
            p.set((code, placed, data));
        }
        p.get()
    });
    let code = if in_place { placed } else { code };
    let _back = Depth(&DEPTH, DEPTH.get());
    let depth = DEPTH.replace(DEPTH.get() + 1);
    assert!(depth < DEPTHS, "calls nested too deep (calling {func:#x})");
    assert!(args.len() as u32 <= (DATA - ARGS) / 4, "{} arguments (calling {func:#x})", args.len());
    let d = data + depth * DATA;
    // (Straight: data of ours, nothing for a shadowed call's journal.)
    let p = d as usize as *mut u32;
    for (i, v) in [r.ebx, r.esi, r.edi, r.ecx, r.edx, eax, func, args.len() as u32].into_iter().enumerate() {
        unsafe { p.add(i).write_unaligned(v) };
    }
    let ebp = CALL_EBP.take();
    unsafe {
        p.add(10).write_unaligned(ebp.unwrap_or(0));
        p.add(11).write_unaligned(ebp.is_some() as u32);
        for (i, &a) in args.iter().enumerate() {
            p.add(ARGS as usize / 4 + i).write_unaligned(a);
        }
    }
    let r = cpu.call(code + depth * CODE, &[]);
    LAST_EDX.set(unsafe { p.add(8).read_unaligned() });
    LAST_ECX.set(unsafe { p.add(9).read_unaligned() });
    r
}

thread_local! {
    /// The EBP the next `call_stub` call gives the function (the caller's,
    /// as the original has it there); none: the stub's frame.
    pub static CALL_EBP: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
    static LAST_EDX: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static LAST_ECX: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// [`call_regs_eax_edx`], with what the function left in ECX too: (EAX,
/// ECX, EDX).
pub fn call_regs_out(cpu: &mut dyn Cpu, func: u32, eax: u32, r: Regs32, args: &[u32]) -> (u32, u32, u32) {
    let eax = call_stub(cpu, func, eax, r, args);
    (eax, LAST_ECX.get(), LAST_EDX.get())
}

/// [`call_regs_eax`], with what the function left in EDX: (EAX, EDX).
pub fn call_regs_eax_edx(cpu: &mut dyn Cpu, func: u32, eax: u32, r: Regs32, args: &[u32]) -> (u32, u32) {
    let eax = call_stub(cpu, func, eax, r, args);
    (eax, LAST_EDX.get())
}

/// [`call_regs`], with what the function left in EDX: (EAX, EDX).
pub fn call_regs_edx(cpu: &mut dyn Cpu, func: u32, r: Regs32, args: &[u32]) -> (u32, u32) {
    let eax = call_stub(cpu, func, 0, r, args);
    (eax, LAST_EDX.get())
}

/// Calls a `thiscall` method of the guest's with no arguments (a stub that
/// loads ECX); what it leaves in EAX.
pub fn call_this(cpu: &mut dyn Cpu, func: u32, this: u32) -> u32 {
    call_fast(cpu, func, this, 0, &[])
}

/// Registers a guest function is called with (besides the stack).
#[derive(Default, Clone, Copy)]
pub struct Regs32 {
    pub ecx: u32,
    pub edx: u32,
    pub ebx: u32,
    pub esi: u32,
    pub edi: u32,
}

/// A guest function of registers of its own choosing (the game's own
/// conventions: ESI a vector, EBX the result ...), then the stack; the
/// caller's EBX, ESI, EDI, EBP kept.
pub fn call_regs(cpu: &mut dyn Cpu, func: u32, r: Regs32, args: &[u32]) -> u32 {
    call_stub(cpu, func, 0, r, args)
}

/// [`call_regs`] with EAX given too (the game's conventions that pass a
/// value in it).
pub fn call_regs_eax(cpu: &mut dyn Cpu, func: u32, eax: u32, r: Regs32, args: &[u32]) -> u32 {
    call_stub(cpu, func, eax, r, args)
}

/// A `fastcall` (or `thiscall`) guest function: ECX, EDX, then the stack;
/// whether it pops its arguments or not (the stack is put back either way:
/// `Cpu::call` keeps the caller's registers).
///
/// Through a stub written once (one for each depth of calls within calls):
/// `mov ecx, [d]; mov edx, [d+4]; jmp [d+8]`, the registers and the
/// function in a page of data. A stub written anew for each call (the
/// values in its code) was code changed under the JIT each time: each call
/// compiled again, a replacement calling back into the guest slower than
/// the guest's own.
pub fn call_fast(cpu: &mut dyn Cpu, func: u32, ecx: u32, edx: u32, args: &[u32]) -> u32 {
    if crate::cpu::emulated() {
        use crate::cpu::emu::{self, EAX, ECX, EDX, ESP};
        let mut regs = emu::state().expect("no guest thread on this host thread (Cpu::thread)").r;
        (regs[ESP], regs[ECX], regs[EDX]) = (emu::place(args) - 4, ecx, edx);
        return emu::enter(func, regs)[EAX];
    }
    use std::cell::Cell;
    // As deep as the data makes it: a tree of objects each deleting its
    // children (a deleting destructor replaced, its destructor the
    // guest's) goes past 60. About 1.7 KB of the host's stack a depth (8
    // MB the main thread's): 2048 of them 3.4 MB.
    const DEPTHS: u32 = 2048;
    thread_local! {
        /// The stubs' page, then their data's.
        static PAGES: Cell<(u32, u32)> = const { Cell::new((0, 0)) };
        static DEPTH: Cell<u32> = const { Cell::new(0) };
    }
    let (code, data) = PAGES.with(|p| {
        if p.get().0 == 0 {
            let code = mem::map(0, DEPTHS * 32, true).expect("a page");
            let data = mem::map(0, DEPTHS * 16, false).expect("a page");
            for d in 0..DEPTHS {
                let at = data + d * 16;
                let mut c = vec![0x8B, 0x0D];
                c.extend(at.to_le_bytes());
                c.extend([0x8B, 0x15]);
                c.extend((at + 4).to_le_bytes());
                c.extend([0xFF, 0x25]);
                c.extend((at + 8).to_le_bytes());
                unsafe { mem::write(code + d * 32, &c) };
            }
            p.set((code, data));
        }
        p.get()
    });
    let _back = Depth(&DEPTH, DEPTH.get());
    let depth = DEPTH.replace(DEPTH.get() + 1);
    assert!(depth < DEPTHS, "calls nested too deep");
    let at = data + depth * 16;
    // (Straight: data of ours, not code, nothing for a shadowed call's
    // journal.)
    let p = at as usize as *mut u32;
    unsafe {
        p.write_unaligned(ecx);
        p.add(1).write_unaligned(edx);
        p.add(2).write_unaligned(func);
    }
    cpu.call(code + depth * 32, args)
}

/// A string a register points to, if it looks like one (debugging).
pub fn text_at(p: u32) -> Option<String> {
    if !mem::readable(p, 64) {
        return None;
    }
    let b = unsafe { mem::slice(p, 64) };
    let n = b.iter().position(|&x| x == 0).unwrap_or(64);
    (n >= 2 && b[..n].iter().all(|&x| (0x20..0x7F).contains(&x))).then(|| String::from_utf8_lossy(&b[..n]).into())
}

/// `WC3RUN_PROBE=15018f3b:7,...`: the registers (and the strings they point
/// to) each time the guest gets to these.
pub fn probes_from_env_once(cpu: &mut dyn Cpu) {
    static SET: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());
    let Ok(v) = std::env::var("WC3RUN_PROBE") else { return };
    for item in v.split(',') {
        let Some((a, l)) = item.split_once(':') else { continue };
        let (Ok(a), Ok(l)) = (u32::from_str_radix(a.trim().trim_start_matches("0x"), 16), l.trim().parse::<u32>()) else { continue };
        if SET.lock().unwrap().contains(&a) || loader::describe(a).starts_with("0x") {
            continue;
        }
        SET.lock().unwrap().push(a);
        let at = loader::describe(a);
        let r = probe(cpu, a, l, move |r| {
            let mut s = format!("probe {at}: eax={:x} ecx={:x} edx={:x} ebx={:x} esp={:x} ebp={:x} esi={:x} edi={:x}", r.eax, r.ecx, r.edx, r.ebx, r.esp, r.ebp, r.esi, r.edi);
            let top: Vec<String> = (0..4).map(|i| format!("{:x}", unsafe { mem::read_u32(r.esp + 4 * i) })).collect();
            s += &format!(" [esp]={}", top.join(" "));
            for (n, v) in [("eax", r.eax), ("ecx", r.ecx), ("edx", r.edx), ("ebx", r.ebx), ("esi", r.esi), ("edi", r.edi), ("ebp", r.ebp)] {
                if let Some(t) = text_at(v) {
                    s += &format!(" {n}={t:?}");
                }
            }
            // The strings its stack's top points to: a function's arguments.
            for i in 0..4 {
                if let Some(t) = text_at(unsafe { mem::read_u32(r.esp + 4 * i) }) {
                    s += &format!(" [esp+{:x}]={t:?}", 4 * i);
                }
            }
            eprintln!("{s}");
            // WC3RUN_PROBE_MEM=ebx+c:200,ecx+0:40 → the bytes there (hex).
            if let Ok(spec) = std::env::var("WC3RUN_PROBE_MEM") {
                for item in spec.split(',') {
                    let Some((at, n)) = item.split_once(':') else { continue };
                    let (reg, off) = at.split_once('+').unwrap_or((at, "0"));
                    let base = match reg {
                        "eax" => r.eax, "ecx" => r.ecx, "edx" => r.edx, "ebx" => r.ebx,
                        "esp" => r.esp, "ebp" => r.ebp, "esi" => r.esi, "edi" => r.edi,
                        _ => continue,
                    };
                    // `esi+1ec>20`: what's at 0x20 of what the word at 0x1ec points to.
                    let mut steps = off.split('>').map(|x| u32::from_str_radix(x, 16));
                    let (Some(Ok(off)), Ok(n)) = (steps.next(), u32::from_str_radix(n, 16)) else { continue };
                    let mut a = base.wrapping_add(off);
                    for step in steps {
                        let Ok(step) = step else { break };
                        a = if mem::readable(a, 4) { unsafe { mem::read_u32(a) }.wrapping_add(step) } else { 0 };
                    }
                    if !mem::readable(a, n) {
                        continue;
                    }
                    let b = unsafe { mem::slice(a, n) };
                    for (i, row) in b.chunks(16).enumerate() {
                        let hex: Vec<String> = row.iter().map(|x| format!("{x:02x}")).collect();
                        let txt: String = row.iter().map(|&x| if (0x20..0x7f).contains(&x) { x as char } else { '.' }).collect();
                        eprintln!("  {item} {:08x}: {} {txt}", a + 16 * i as u32, hex.join(" "));
                    }
                }
            }
            // WC3RUN_DUMP=1504c2e4:8 → the words at *0x1504c2e4.
            if let Some((p, n)) = std::env::var("WC3RUN_DUMP").ok().and_then(|v| {
                let (p, n) = v.split_once(':')?;
                Some((u32::from_str_radix(p, 16).ok()?, n.parse::<u32>().ok()?))
            }) {
                let base = unsafe { mem::read_u32(p) };
                let w: Vec<String> = (0..n).map(|i| format!("{:08x}", unsafe { mem::read_u32(base + 4 * i) })).collect();
                eprintln!("  *{p:#x} = {base:#x}: {}", w.join(" "));
            }
        });
        if let Err(e) = r {
            eprintln!("WC3RUN_PROBE {a:#x}: {e}");
        }
    }
}

/// `WC3RUN_DESYNC=1`: each turn's checksum of the game's state against
/// the one the replay's recorder wrote (block 0x22), as the game compares
/// them (game.dll 1.26a: the handler of message 0x22, once it's read:
/// the replay's checksum at [esp+0x51] (its length at [esp+0x50]), the
/// game's own at [game+0x1c64]; the game compares them only in some
/// modes, and a mismatch does nothing there). The first that differs is the turn where this
/// game went another way than the recorder's: a desync.
/// The function the turn's probe (`TURN` below) is in: a replacement of
/// it (Call_Chain's) never reaches it, so it's left off with
/// `WC3RUN_DESYNC`.
pub const DESYNC_IN: u32 = 0x6F55_16E0;

pub fn desync_check_once(cpu: &mut dyn Cpu) {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    static SET: AtomicBool = AtomicBool::new(false);
    const AT: u32 = 0x6F55_2C9B; // cmp dword ptr [esi+0x610], ebx
    if std::env::var_os("WC3RUN_DESYNC").is_none() || SET.load(Ordering::Relaxed) || loader::describe(AT) != "game.dll+0x552c9b" {
        return;
    }
    SET.store(true, Ordering::Relaxed);
    static SAME: AtomicU64 = AtomicU64::new(0);
    static DIFF: AtomicU64 = AtomicU64::new(0);
    // =2: ours of each turn said, to compare two runs.
    let every = std::env::var("WC3RUN_DESYNC").is_ok_and(|v| v == "2");
    let r = probe(cpu, AT, 6, move |r| {
        if unsafe { *((r.esp + 0x50) as usize as *const u8) } != 4 {
            return;
        }
        let (theirs, ours) = unsafe { (mem::read_u32(r.esp + 0x51), mem::read_u32(r.esi + 0x1c64)) };
        static SEEN: AtomicU64 = AtomicU64::new(0);
        if SEEN.fetch_add(1, Ordering::Relaxed) < 10 {
            log::debug!("desync check: the replay's {theirs:#010x}, ours {ours:#010x}");
        }
        if SAME.load(Ordering::Relaxed) + DIFF.load(Ordering::Relaxed) == 0 {
            let f = |o: u32| unsafe { mem::read_u32(r.esi + o) };
            log::debug!("desync check: the game's flags 0x610={:#x} 0x2270={:#x} 0x226c={:#x}, turn {:#x}", f(0x610), f(0x2270), f(0x226c), f(0x1c68));
        }
        let n = SAME.load(Ordering::Relaxed) + DIFF.load(Ordering::Relaxed) + 1;
        if every {
            log::info!("desync check: turn {n}: {ours:#010x}");
        }
        if theirs == ours {
            let s = SAME.fetch_add(1, Ordering::Relaxed) + 1;
            if s == 1 || s.is_multiple_of(100) {
                log::info!("desync check: {s} turns the same");
            }
        } else if DIFF.fetch_add(1, Ordering::Relaxed) < 10 {
            log::warn!("desync check: turn {n} differs: the replay's checksum {theirs:#010x}, ours {ours:#010x}");
        }
    });
    if let Err(e) = r {
        log::error!("WC3RUN_DESYNC: {e}");
    }
    // Viewing a replay the game doesn't compute its checksum: computed here
    // where the turn's code would (just after it doesn't), the game's own
    // function (game+0x545840, a method of the game, writing [+0x1c64]).
    const TURN: u32 = 0x6F55_181D; // cmp ebx, dword ptr [esi+0x610]
    const CHECKSUM: u32 = 0x6F54_5840;
    if let Err(e) = probe_cpu(cpu, TURN, 6, |r, cpu| {
        // As the game: only on a turn some time went by in (EBP) with EBX 0
        // (a turn of actions only keeps the last checksum).
        if r.ebx == 0 && r.ebp != 0 {
            call_this(cpu, CHECKSUM, r.esi);
        }
    }) {
        log::error!("WC3RUN_DESYNC: {e}");
    }
    // The count when the turns stop (a replay's end: the game would stay
    // on it), then the game left (status 1 if a turn differed); and the
    // count at the end.
    std::thread::spawn(|| {
        let mut last = (0, 0);
        let mut still = 0;
        loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
            let now = (SAME.load(Ordering::Relaxed), DIFF.load(Ordering::Relaxed));
            if now != last {
                (last, still) = (now, 0);
                continue;
            }
            still += 1;
            // (Slow with every call recorded.)
            let most = if std::env::var_os("WC3RUN_LIVE").is_some() { 60 } else { 5 };
            if still == most && now != (0, 0) {
                log::info!("desync check: {} turns the same, {} different (no turn for {most} s)", now.0, now.1);
                std::process::exit(if now.1 == 0 { 0 } else { 1 });
            }
        }
    });
    extern "C" fn at_exit() {
        let (s, d) = (SAME.load(Ordering::Relaxed), DIFF.load(Ordering::Relaxed));
        eprintln!("desync check: {s} turns the same, {d} different");
    }
    unsafe { libc::atexit(at_exit) };
}
