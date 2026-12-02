//! The guest emulated: its x86 code interpreted, an instruction at a time,
//! by the host whatever it is (x86-64 or arm64; macOS, Windows, Linux). The
//! backend for every system (README, "The CPU layer"); compat32 the
//! reference it's checked against.
//!
//! - Instructions are decoded by iced-x86 and kept (a table by address,
//!   each entry with its bytes: code written again is decoded again).
//! - The integer instructions with their flags exact (`exec`), the x87 in
//!   software (`fpu`): the precision and rounding its control word says.
//! - Guest memory is the host's at the same addresses (`mem`): the guest's
//!   loads and stores are the host's.
//! - Host to guest ([`Cpu::call`]): the arguments and a return address no
//!   code is at ([`RETURN`]) pushed, the guest run until it returns there,
//!   its registers then put back as they were (EAX given).
//! - Guest to host: a thunk is an address in [`THUNKS`]; the interpreter,
//!   getting there, calls its handler with the guest's ESP, ECX, EDX ...,
//!   then returns for it (EDX:EAX, the arguments `stdcall` pops popped).
//! - Threads: each guest thread is a host thread with registers, an FPU
//!   and a table of decoded instructions of its own; FS's base its TEB.
//!   `lock`ed instructions (and `xchg` with memory) under one lock.

pub mod exec;
pub mod fpu;
pub mod mmx;

use super::{Call, Cpu, Handler};
use crate::mem;
use iced_x86::{Decoder, DecoderOptions, Instruction};
use std::cell::Cell;
use std::io;
use std::sync::Mutex;

/// Where a call from the host returns to: nothing is there, the
/// interpreter stops.
const RETURN: u32 = 0x1000_0000;
/// The thunks' addresses: `THUNK_SIZE` bytes each (`int3`s, never run).
const THUNKS: u32 = 0x1001_0000;
const THUNK_SIZE: u32 = 16;
const THUNKS_SIZE: u32 = 0x10_0000;

static HANDLERS: Mutex<Vec<(Handler, u16)>> = Mutex::new(Vec::new());
static MAPPED: std::sync::OnceLock<()> = std::sync::OnceLock::new();

/// The registers in the order of their numbers in instructions.
pub const EAX: usize = 0;
pub const ECX: usize = 1;
pub const EDX: usize = 2;
pub const EBX: usize = 3;
pub const ESP: usize = 4;
pub const EBP: usize = 5;
pub const ESI: usize = 6;
pub const EDI: usize = 7;

/// A guest thread's processor.
pub struct State {
    pub r: [u32; 8],
    pub eip: u32,
    pub flags: u32,
    /// FS's base: the thread's TEB.
    pub fs: u32,
    pub fpu: fpu::Fpu,
    stack_top: u32,
    /// The guest's ESP at each thunk being handled (innermost last).
    sps: Vec<u32>,
    cache: Vec<Slot>,
    /// The last instructions' addresses (`trail`), for a crash's report.
    recent: [u32; 16],
    next: usize,
}

impl State {
    /// A thread's processor as it starts: FS's base `teb`, ESP `stack_top`.
    pub fn new(teb: u32, stack_top: u32) -> Box<Self> {
        let empty = Slot { eip: 0, len: 0, bytes: [0; 15], ins: Instruction::default() };
        Box::new(State {
            r: [0, 0, 0, 0, stack_top, 0, 0, 0],
            eip: 0,
            flags: 0x202,
            fs: teb,
            fpu: fpu::Fpu::default(),
            stack_top,
            sps: Vec::new(),
            cache: vec![empty; CACHE],
            recent: [0; 16],
            next: 0,
        })
    }

    /// The last instructions run, the oldest first.
    pub fn trail(&self) -> Vec<u32> {
        (0..16).map(|i| self.recent[(self.next + i) % 16]).filter(|&a| a != 0).collect()
    }
}

#[derive(Clone, Copy)]
struct Slot {
    eip: u32,
    len: u8,
    bytes: [u8; 15],
    ins: Instruction,
}

const CACHE: usize = 1 << 16;

thread_local! {
    static STATE: Cell<*mut State> = const { Cell::new(std::ptr::null_mut()) };
}

/// The host thread's guest processor (none before [`Cpu::thread`]).
pub fn state() -> Option<&'static mut State> {
    let p = STATE.with(Cell::get);
    unsafe { p.as_mut() }
}

/// A handle on the process's guest.
pub struct Emu(());

impl Emu {
    pub fn new() -> io::Result<Self> {
        if MAPPED.get().is_none() {
            mem::map(RETURN, 0x1000, false)?;
            let t = mem::map(THUNKS, THUNKS_SIZE, false)?;
            unsafe { mem::write(t, &vec![0xCC; THUNKS_SIZE as usize]) };
            let _ = MAPPED.set(());
        }
        Ok(Self(()))
    }
}

impl Cpu for Emu {
    fn call(&mut self, addr: u32, args: &[u32]) -> u32 {
        let s = state().expect("no guest thread on this host thread (Cpu::thread)");
        let top = s.sps.last().copied().unwrap_or(s.stack_top);
        let saved = (s.r, s.eip, s.flags);
        let mut sp = top - 4 * args.len() as u32;
        for (i, a) in args.iter().enumerate() {
            unsafe { mem::write_u32(sp + 4 * i as u32, *a) };
        }
        sp -= 4;
        unsafe { mem::write_u32(sp, RETURN) };
        s.r[ESP] = sp;
        s.eip = addr;
        run();
        let s = state().unwrap();
        let eax = s.r[EAX];
        (s.r, s.eip, s.flags) = saved;
        eax
    }

    fn thread(&mut self, teb: u32, stack_top: u32) -> io::Result<()> {
        let s = State::new(teb, stack_top);
        let old = STATE.with(|c| c.replace(Box::into_raw(s)));
        if !old.is_null() {
            drop(unsafe { Box::from_raw(old) });
        }
        Ok(())
    }

    fn thunk(&mut self, pop: u16, handler: Handler) -> io::Result<u32> {
        let mut h = HANDLERS.lock().unwrap();
        let index = h.len() as u32;
        if (index + 1) * THUNK_SIZE > THUNKS_SIZE {
            return Err(io::Error::other("no room for more thunks"));
        }
        h.push((handler, pop));
        Ok(THUNKS + index * THUNK_SIZE)
    }
}

/// Runs the host thread's guest until it returns to [`RETURN`].
fn run() {
    loop {
        let s = state().unwrap();
        let eip = s.eip;
        if eip == RETURN {
            return;
        }
        if eip.wrapping_sub(THUNKS) < THUNKS_SIZE {
            thunk((eip - THUNKS) / THUNK_SIZE);
            continue;
        }
        step(s);
    }
}

/// Runs the instruction at EIP.
pub fn step(s: &mut State) {
    let eip = s.eip;
    s.recent[s.next] = eip;
    s.next = (s.next + 1) % 16;
    let ins = fetch(s, eip);
    s.eip = eip.wrapping_add(ins.len() as u32);
    exec::exec(s, &ins);
}

/// The instruction at `eip`, decoded once while its bytes stay the same.
fn fetch(s: &mut State, eip: u32) -> Instruction {
    let i = (eip as usize ^ (eip as usize >> 16)) & (CACHE - 1);
    let slot = &s.cache[i];
    let bytes = unsafe { std::slice::from_raw_parts(eip as usize as *const u8, 15) };
    if slot.eip == eip && slot.len != 0 && slot.bytes[..slot.len as usize] == bytes[..slot.len as usize] {
        return slot.ins;
    }
    let mut d = Decoder::with_ip(32, bytes, eip as u64, DecoderOptions::NONE);
    let ins = d.decode();
    if ins.is_invalid() {
        panic!("emu: no instruction decodes at {eip:#x}: {:02x?}", &bytes[..8]);
    }
    let mut b = [0u8; 15];
    b[..ins.len()].copy_from_slice(&bytes[..ins.len()]);
    s.cache[i] = Slot { eip, len: ins.len() as u8, bytes: b, ins };
    ins
}

/// A thunk reached: its handler called as the guest called it.
fn thunk(index: u32) {
    let (handler, pop) = HANDLERS.lock().unwrap()[index as usize].clone();
    let s = state().unwrap();
    let esp = s.r[ESP];
    let saved = s.r;
    s.sps.push(esp);
    let mut cpu = Emu(());
    let value = handler(&mut Call { esp, ecx: s.r[ECX], edx: s.r[EDX], ebx: s.r[EBX], esi: s.r[ESI], edi: s.r[EDI], ebp: s.r[EBP], cpu: &mut cpu });
    let s = state().unwrap();
    s.sps.pop();
    s.r = saved;
    s.eip = unsafe { mem::read_u32(esp) };
    s.r[ESP] = esp + 4 + pop as u32;
    s.r[EAX] = value as u32;
    s.r[EDX] = (value >> 32) as u32;
}

/// The lock `lock`ed instructions take.
pub(crate) static LOCK: Mutex<()> = Mutex::new(());
