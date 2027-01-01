//! The guest emulated: its x86 code interpreted, an instruction at a time,
//! by the host whatever it is (x86-64 or arm64; macOS, Windows, Linux). The
//! backend for every system (docs/cpu.md); compat32 the
//! reference it's checked against.
//!
//! - Instructions are decoded by iced-x86 into blocks (from an address to
//!   the first jump, call or return, at most [`BLOCK`] instructions), kept
//!   by each thread by their start. A page code was decoded from is marked;
//!   a write to a marked page (the guest's, by `exec::write`; the host's, by
//!   `mem::write`, `map`, `unmap`) makes its generation the next one, and a
//!   block of a page whose generation isn't its own is decoded again.
//! - The integer instructions with their flags exact (`exec`), the x87 in
//!   software (`fpu`): the precision and rounding its control word says;
//!   SSE and SSE2 (`sse`) for the modules told of them.
//! - Guest memory is the host's at the same addresses (`mem`): the guest's
//!   loads and stores are the host's.
//! - Host to guest ([`Cpu::call`]): the arguments and a return address no
//!   code is at ([`RETURN`]) pushed, the guest run until it returns there,
//!   its registers then put back as they were (EAX given).
//! - Guest to host: a thunk is an address in [`THUNKS`]; the interpreter,
//!   getting there, calls its handler with the guest's ESP, ECX, EDX ...,
//!   then returns for it (EDX:EAX, the arguments `stdcall` pops popped).
//! - An exception caught past a handler of ours (guest, handler, guest
//!   again, a throw there caught by the first): the guest just goes on with
//!   its ESP above the handler's, from within the inner run. That run and
//!   the handler are then left ([`Left`]) at the next thunk or [`RETURN`]
//!   the guest gets to: see [`State::over`].
//! - Threads: each guest thread is a host thread with registers, an FPU
//!   and a table of decoded instructions of its own; FS's base its TEB.
//!   `lock`ed instructions (and `xchg` with memory) are the host's atomics
//!   on the guest's word itself; only an unaligned one takes the lock (a
//!   lock for all loses the plain stores other threads make meanwhile:
//!   Game.dll's locks hung).

pub mod exec;
pub mod fpu;
pub mod tape;
pub mod jit;
pub mod mmx;
pub mod sse;

use super::{Call, Cpu, Handler};
use crate::mem;
use iced_x86::{Decoder, DecoderOptions, Instruction};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io;
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};
use std::sync::Mutex;

/// Where a call from the host returns to: nothing is there, the
/// interpreter stops.
pub(super) const RETURN: u32 = 0x1000_0000;
/// The thunks' addresses: `THUNK_SIZE` bytes each (`int3`s, never run).
pub const THUNKS: u32 = 0x1001_0000;
pub(super) const THUNK_SIZE: u32 = 16;
pub const THUNKS_SIZE: u32 = 0x40_0000;

/// The thunks' handlers and what they pop (made once, kept for good:
/// each thread reads its own copy of the list, no lock per call).
/// The thunks' handlers by index (and their bytes popped): one load a
/// call, no lock, no thread's own copy; the lock only to add one.
static HANDLERS: [std::sync::atomic::AtomicPtr<(Handler, u16)>; (THUNKS_SIZE / THUNK_SIZE) as usize] =
    [const { std::sync::atomic::AtomicPtr::new(std::ptr::null_mut()) }; (THUNKS_SIZE / THUNK_SIZE) as usize];
static HANDLERS_ADDED: Mutex<u32> = Mutex::new(0);

fn handler(index: u32) -> &'static (Handler, u16) {
    let p = HANDLERS[index as usize].load(std::sync::atomic::Ordering::Acquire);
    unsafe { p.as_ref() }.expect("a thunk's handler")
}
/// The thunks whose handler is a native function's too (`wc3_guest::F`,
/// 0: none): called in its place.
static NATIVE: [std::sync::atomic::AtomicUsize; (THUNKS_SIZE / THUNK_SIZE) as usize] = [const { std::sync::atomic::AtomicUsize::new(0) }; (THUNKS_SIZE / THUNK_SIZE) as usize];

/// The thunk at `thunk` runs `f` in place of its handler (whose bytes
/// popped are known: not `native_calls::TAIL_ONLY`'s).
pub fn native(thunk: u32, f: wc3_guest::F) {
    NATIVE[((thunk - THUNKS) / THUNK_SIZE) as usize].store(f as usize, Ordering::Release);
}

#[inline]
fn native_of(index: u32) -> Option<wc3_guest::F> {
    let f = NATIVE[index as usize].load(Ordering::Acquire);
    // SAFETY: 0, or an `F` stored by `native`.
    unsafe { std::mem::transmute(f) }
}

/// `f` with these registers: EAX, ECX, EDX back.
#[inline]
unsafe fn run_native(s: *mut State, f: wc3_guest::F, r: &[u32; 8], at: u32) -> (u32, u32, u32) {
    use wc3_guest::pair;
    let (ad, c) = unsafe { f(&raw mut (*s).fpu, pair(r[EAX], r[ECX]), pair(r[EDX], r[EBX]), pair(r[ESI], r[EDI]), pair(r[EBP], r[ESP]), at) };
    (ad as u32, c as u32, (ad >> 32) as u32)
}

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

/// The most instructions a block has.
pub(super) const BLOCK: usize = 64;

/// The pages code was decoded from (a byte each, of the 2^20: 1) and each
/// page's generation (written since: the next one).
pub(crate) static CODE: [AtomicU8; 1 << 20] = [const { AtomicU8::new(0) }; 1 << 20];
pub(super) static GENERATION: [AtomicU32; 1 << 20] = [const { AtomicU32::new(0) }; 1 << 20];
pub(super) use wc3_guest::NEAR_CODE;

/// `len` bytes at `at` written: their pages' code (if any) is old.
#[inline]
pub fn written(at: u32, len: u32) {
    mem::journal(at, len as usize);
    let (first, last) = (at >> 12, at.wrapping_add(len.max(1) - 1) >> 12);
    let marked = |p: u32| CODE[p as usize].load(Ordering::Relaxed) != 0;
    if !marked(first) && (first == last || !marked(last)) {
        return;
    }
    let mut p = first;
    loop {
        if marked(p) {
            CODE[p as usize].store(0, Ordering::Relaxed);
            GENERATION[p as usize].fetch_add(1, Ordering::Release);
        }
        if p == last {
            break;
        }
        p = (p + 1) & 0xF_FFFF;
    }
}

/// A page's generation, the page marked as code from here on.
pub(super) fn mark(page: u32) -> u32 {
    NEAR_CODE[page as usize].store(1, Ordering::Relaxed);
    NEAR_CODE[(page.wrapping_sub(1) & 0xF_FFFF) as usize].store(1, Ordering::Relaxed);
    CODE[page as usize].store(1, Ordering::Relaxed);
    GENERATION[page as usize].load(Ordering::Acquire)
}

/// A page's generation if it's marked as code (else None), read with
/// what was written before it was marked: for reading its bytes after.
pub(super) fn known_code(page: u32) -> Option<u32> {
    if CODE[page as usize].load(Ordering::Acquire) == 0 {
        return None;
    }
    std::sync::atomic::fence(Ordering::SeqCst);
    Some(GENERATION[page as usize].load(Ordering::Acquire))
}

/// Instructions decoded from one address on, run one after another.
struct Block {
    ins: std::rc::Rc<[Instruction]>,
    /// Its runs till its code is made, then its code (when a compiler's
    /// thread has made it).
    runs: Cell<u32>,
    code: jit::Slot,
    /// Its first and last pages and their generations when it was decoded.
    pages: [(u32, u32); 2],
}

impl Block {
    fn current(&self) -> bool {
        self.pages.iter().all(|&(p, g)| GENERATION[p as usize].load(Ordering::Relaxed) == g)
    }

    /// None: no instruction decodes at `eip`.
    fn decode(eip: u32) -> Option<Block> {
        let first = eip >> 12;
        let mut pages = [(first, mark(first)); 2];
        let mut ins = Vec::new();
        let mut at = eip;
        loop {
            let page = at.wrapping_add(14) >> 12;
            if page != pages[1].0 {
                pages[1] = (page, mark(page));
            }
            let bytes = unsafe { std::slice::from_raw_parts(at as usize as *const u8, 15) };
            let i = Decoder::with_ip(32, bytes, at as u64, DecoderOptions::NONE).decode();
            if i.is_invalid() {
                // Run up to it, then said where it is.
                if ins.is_empty() {
                    return None;
                }
                break;
            }
            at = at.wrapping_add(i.len() as u32);
            ins.push(i);
            if i.flow_control() != iced_x86::FlowControl::Next || ins.len() == BLOCK || at.wrapping_sub(THUNKS) < THUNKS_SIZE {
                break;
            }
        }
        Some(Block { ins: ins.into(), pages, runs: Cell::new(0), code: jit::Slot::default() })
    }
}

/// A compiled block where the run loop finds it first (its code checks
/// its pages itself).
/// Laid out as compiled code reads it (`jit`: a return's or an indirect
/// jump's code looked up there, the run loop not returned to): EIP at 0,
/// the code's address at 8 (0: none).
#[derive(Clone, Copy)]
#[repr(C)]
pub(super) struct Fast {
    eip: u32,
    code: Option<jit::Code>,
}

pub(super) const FAST: usize = 1 << 14;

pub(super) fn fast_slot(eip: u32) -> usize {
    (eip as usize ^ (eip as usize >> 14)) & (FAST - 1)
}

/// A multiplicative hash of a block's address.
#[derive(Default)]
pub struct AddressHash(u64);

impl std::hash::Hasher for AddressHash {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, _: &[u8]) {
        unreachable!("only u32 addresses are hashed")
    }
    fn write_u32(&mut self, v: u32) {
        self.0 = (v as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 20;
    }
}

type Blocks = HashMap<u32, Block, std::hash::BuildHasherDefault<AddressHash>>;

/// A guest thread's processor.
pub struct State {
    pub r: [u32; 8],
    pub eip: u32,
    pub flags: u32,
    /// FS's base: the thread's TEB.
    pub fs: u32,
    pub fpu: fpu::Fpu,
    /// The XMM registers and MXCSR (`sse`).
    pub xmm: [u128; 8],
    pub mxcsr: u32,
    stack_top: u32,
    /// The ESP of the thunk whose handler started the run going on (none:
    /// the largest). The guest at or above it has left that handler's call
    /// for good: a catch, a longjmp. As on Windows, where the handler's
    /// frame would be the same stack's: gone when ESP is above it.
    over: u32,
    /// Where the run going on, and the run around it, had [`RETURN`] put
    /// (none: the largest): whose return a [`RETURN`] is.
    base: u32,
    outer: u32,
    /// The ESP of the thunk being handled (none: the largest).
    handled: u32,
    /// The guest's ESP at each thunk being handled (innermost last).
    sps: Vec<u32>,
    /// How the handler running leaves, if not just by its value ([`go_on`],
    /// [`tail`], [`leave_ecx`]).
    leaves: Option<Leaves>,
    cache: Vec<Slot>,
    /// The blocks decoded on this thread, by their start.
    blocks: RefCell<Blocks>,
    /// The compiled ones last run, by their start's hash: looked up first.
    fast: Vec<Fast>,
    /// `fast`'s entries (made once, never moved): for compiled code.
    pub(super) fast_at: usize,
    /// The cell of the jump compiled code last left by, for the code at
    /// EIP (0: none).
    pub(super) link: usize,
    /// What the function being recorded does ([`tape`]).
    tape: Option<Box<tape::Tape>>,
    /// The last instructions' addresses (`trail`), for a crash's report.
    recent: [u32; 16],
    next: usize,
}

impl State {
    /// A thread's processor as it starts: FS's base `teb`, ESP `stack_top`.
    pub fn new(teb: u32, stack_top: u32) -> Box<Self> {
        let empty = Slot { eip: 0, len: 0, bytes: [0; 15], ins: Instruction::default() };
        let mut s = Box::new(State {
            r: [0, 0, 0, 0, stack_top, 0, 0, 0],
            eip: 0,
            flags: 0x202,
            fs: teb,
            fpu: fpu::Fpu::default(),
            xmm: [0; 8],
            mxcsr: sse::MXCSR,
            stack_top,
            over: u32::MAX,
            base: u32::MAX,
            outer: u32::MAX,
            handled: u32::MAX,
            sps: Vec::new(),
            leaves: None,
            cache: vec![empty; CACHE],
            blocks: RefCell::new(Blocks::default()),
            fast: vec![Fast { eip: 0, code: None }; FAST],
            fast_at: 0,
            link: 0,
            tape: None,
            recent: [0; 16],
            next: 0,
        });
        s.fast_at = s.fast.as_ptr() as usize;
        s
    }

    /// Whether the guest, at a thunk, is past the handler that started the
    /// run going on (its ESP above, on the thread's own stack).
    #[inline]
    fn past(&self) -> bool {
        self.r[ESP] >= self.over && self.r[ESP] <= self.stack_top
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

/// The FPU's stack as it is: its top, which are empty. (None: no guest's
/// processor here.)
pub fn fpu_held() -> Option<(u32, u32)> {
    state().map(|s| (s.fpu.top as u32, s.fpu.empty as u32))
}

/// The FPU's stack as it was: what the guest's functions a handler called
/// left there (a real it gives that no one took; eight such and the next
/// real is no number). Whether there was something.
pub fn fpu_back(was: Option<(u32, u32)>) -> bool {
    let (Some((top, empty)), Some(s)) = (was, state()) else { return false };
    let now = (s.fpu.top as u32, s.fpu.empty as u32);
    (s.fpu.top, s.fpu.empty) = (top as _, empty as _);
    now != (top, empty)
}

/// A handler's call of the guest that won't return: the guest went on past
/// the handler (an exception caught above it). Thrown by [`Cpu::call`] and
/// caught by [`thunk`], so only the handler's own Rust frames are unwound
/// (its locals dropped, its locks let go): compiled code and the
/// interpreter's run are left by returning.
struct Left;

/// Whether the guest's accesses to memory are checked before they're made
/// ([`check_faults`]).
static CHECKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The pages the guest may use (1: `mem`'s, no guards), for the checks.
pub(super) static MAPPED_PAGES: [AtomicU8; 1 << 20] = [const { AtomicU8::new(0) }; 1 << 20];

/// `at..at + len` (whole pages) mapped, or not any more.
pub fn mapped(at: u32, len: u32, yes: bool) {
    if len == 0 {
        return;
    }
    for p in at >> 12..=(at + (len - 1)) >> 12 {
        MAPPED_PAGES[p as usize].store(yes as u8, Ordering::Relaxed);
    }
}

fn is_mapped(at: u32) -> bool {
    MAPPED_PAGES[(at >> 12) as usize].load(Ordering::Relaxed) != 0
}

/// From here on every instruction's access to memory is checked before
/// it's made, in the interpreter and in compiled code, and a bad one may
/// become the guest's exception (`win::seh::fault`), its registers exact.
/// Off (nothing but the game loaded) the code is as it always was, and a
/// bad access the host's own fault (`crash`).
pub fn check_faults() {
    if CHECKED.swap(true, Ordering::SeqCst) {
        return;
    }
    // Compiled without the checks: old.
    for p in 0..1u32 << 20 {
        written(p << 12, 1);
    }
}

pub(super) fn checked() -> bool {
    CHECKED.load(Ordering::Relaxed)
}

/// The access `ins` would make to a page not mapped: where, and whether it
/// writes. A string instruction's: its first element's and its last's (the
/// processor would do those before the bad one first). The stack's own
/// (`push`, `ret`) isn't looked at.
fn bad_access(s: &State, ins: &Instruction) -> Option<(u32, bool)> {
    use iced_x86::{Mnemonic as M, OpKind};
    if matches!(ins.mnemonic(), M::Lea | M::Nop | M::Prefetchnta | M::Prefetcht0 | M::Prefetcht1 | M::Prefetcht2 | M::Prefetchw) {
        return None;
    }
    for i in 0..ins.op_count() {
        let (first, last) = match ins.op_kind(i) {
            OpKind::Memory => {
                let a = s.addr(ins);
                (a, a.wrapping_add((ins.memory_size().size() as u32).max(1) - 1))
            }
            k @ (OpKind::MemoryESEDI | OpKind::MemorySegESI) => {
                let size = (ins.memory_size().size() as u32).max(1);
                let a = s.r[if k == OpKind::MemoryESEDI { EDI } else { ESI }];
                let repeats = ins.has_rep_prefix() || ins.has_repne_prefix();
                let n = if repeats { s.r[ECX] } else { 1 };
                // A search (`repne scasb`) stops where it finds: only its
                // start is sure.
                let n = if matches!(ins.mnemonic(), M::Scasb | M::Scasw | M::Scasd | M::Cmpsb | M::Cmpsw | M::Cmpsd) { n.min(1) } else { n };
                if n == 0 {
                    continue;
                }
                let end = a.wrapping_add((n - 1).wrapping_mul(size));
                if s.flags & exec::DF != 0 { (a, a.wrapping_sub((n - 1).wrapping_mul(size))) } else { (a, end.wrapping_add(size - 1)) }
            }
            _ => continue,
        };
        if let Some(at) = [first, last].into_iter().find(|&a| !is_mapped(a)) {
            // A page's start, when the access only runs into it.
            let at = if at == first { at } else { at & !0xFFF };
            let mut info = iced_x86::InstructionInfoFactory::new();
            use iced_x86::OpAccess as A;
            let write = matches!(info.info(ins).op_access(i), A::Write | A::CondWrite | A::ReadWrite | A::ReadCondWrite);
            return Some((at, write));
        }
    }
    None
}

/// `ins` (not run yet, the state as before it) would touch memory that
/// isn't there: the guest's exception, if it's wanted (true: EIP where the
/// guest goes on).
#[cold]
pub(super) fn memory_fault(s: &mut State, ins: &Instruction) -> bool {
    let Some((at, write)) = bad_access(s, ins) else { return false };
    crate::win::seh::fault(s, ins.ip32(), crate::win::seh::ACCESS_VIOLATION, &[write as u32, at])
}

/// A handle on the process's guest.
pub struct Emu(());

impl Emu {
    pub fn new() -> io::Result<Self> {
        stats::start();
        if MAPPED.get().is_none() {
            mem::map(RETURN, 0x1000, false)?;
            let t = mem::map(THUNKS, THUNKS_SIZE, false)?;
            unsafe { mem::write(t, &vec![0xCC; THUNKS_SIZE as usize]) };
            let _ = MAPPED.set(());
        }
        Ok(Self(()))
    }
}

/// The arguments of a call from here pushed (the last one first); the
/// address of the first.
pub fn place(args: &[u32]) -> u32 {
    let s = state().expect("no guest thread on this host thread (Cpu::thread)");
    let top = s.sps.last().copied().unwrap_or(s.stack_top);
    let sp = top - 4 * args.len() as u32;
    for (i, a) in args.iter().enumerate() {
        unsafe { mem::write_u32(sp + 4 * i as u32, *a) };
    }
    sp
}

/// Calls `addr` with these registers, ESP where its return address goes
/// (its arguments above it already); the registers as it returned: EAX,
/// ECX, EDX (the rest are the caller's to keep). The caller's own
/// processor is as it was after.
///
/// A function of ours (a replacement that's on, a hook, an import) is
/// called here and now, [`direct`]: no guest code, no turn of the run loop.
/// Anything else is the guest's, [`run`] till it returns.
pub fn enter(addr: u32, regs: [u32; 8]) -> [u32; 8] {
    let s = state().expect("no guest thread on this host thread (Cpu::thread)");
    let sp = regs[ESP];
    let mut to = ours(s, addr);
    // (A native function leaves its caller's processor as it is.)
    if let Some(f) = to.and_then(native_of) {
        // The return address isn't used, but may be read: past the end of a
        // buffer on the stack (0x6F7E2B50). No code there: no `written`.
        unsafe { (sp as usize as *mut u32).write_unaligned(RETURN) };
        let mut out = regs;
        (out[EAX], out[ECX], out[EDX]) = unsafe { run_native(s, f, &regs, addr) };
        return out;
    }
    unsafe { mem::write_u32(sp, RETURN) };
    // The XMM registers too (a call made in the middle of a function that
    // has them in use); MXCSR stays as the guest left it, as the x87's
    // control word.
    let (r, eip, flags) = (s.r, s.eip, s.flags);
    (s.r, s.eip) = (regs, addr);
    while let Some(index) = to {
        if let Some(f) = native_of(index) {
            let mut out = s.r;
            (out[EAX], out[ECX], out[EDX]) = unsafe { run_native(s, f, &out, s.eip) };
            (s.r, s.eip, s.flags) = (r, eip, flags);
            return out;
        }
        let (handler, _) = handler(index);
        let (held, handled) = (s.sps.len(), std::mem::replace(&mut s.handled, sp));
        s.sps.push(sp);
        let g = s.r;
        let mut cpu = Emu(());
        let mut call = Call { esp: sp, eax: g[EAX], ecx: g[ECX], edx: g[EDX], ebx: g[EBX], esi: g[ESI], edi: g[EDI], ebp: g[EBP], cpu: &mut cpu };
        // (`Left` goes on through here: no guest code is between this
        // handler and the one that called it, so no catch either; the thunk
        // the run loop reached puts `sps` and `handled` back.)
        let value = handler(&mut call);
        s.sps.truncate(held);
        s.handled = handled;
        let mut out = g;
        match s.leaves.take() {
            None => {}
            Some(Leaves::Ecx(v)) => out[ECX] = v,
            Some(Leaves::GoOn(at, regs, f)) => {
                (s.r, s.eip, s.flags) = (regs, at, f);
                break;
            }
            Some(Leaves::Tail(at, regs)) => {
                s.r = regs;
                s.r[ESP] = sp;
                s.eip = at;
                to = ours(s, at);
                continue;
            }
        }
        out[EAX] = value as u32;
        out[EDX] = (value >> 32) as u32;
        (s.r, s.eip, s.flags) = (r, eip, flags);
        return out;
    }
    let xmm = s.xmm;
    let runs = (s.over, s.base, s.outer);
    (s.over, s.outer, s.base) = (s.handled, s.base, sp);
    let returned = run();
    let s = state().unwrap();
    (s.over, s.base, s.outer) = runs;
    if !returned {
        // The registers are where the guest goes on, in the run around
        // the handler that called this. No panic: its hook isn't run.
        std::panic::resume_unwind(Box::new(Left));
    }
    let out = s.r;
    (s.r, s.eip, s.flags, s.xmm) = (r, eip, flags, xmm);
    out
}

/// The handler the guest would come to from `a` by nothing but jumps:
/// ours (`hook::replace`'s, a switch's stub: `cmp byte [flag], 0; je; jmp`),
/// an import's (`jmp [slot]`),
/// read from the code as it is now, so whatever is hooked or switched is
/// followed; none: the guest's own code (or a function being recorded,
/// which the run loop does).
#[inline]
fn ours(s: &State, mut a: u32) -> Option<u32> {
    if s.tape.is_some() {
        return None;
    }
    let trap = TRAP.load(std::sync::atomic::Ordering::Relaxed);
    for _ in 0..6 {
        if a.wrapping_sub(THUNKS) < THUNKS_SIZE {
            if stats::on() {
                stats::DIRECT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
            return Some((a - THUNKS) / THUNK_SIZE);
        }
        if a < 0x1_0000 || trap != 0 && a.wrapping_sub(trap as u32) < (trap >> 32) as u32 || checked() && !is_mapped(a) {
            return None;
        }
        let byte = |o: u32| unsafe { *((a + o) as usize as *const u8) };
        let word = |o: u32| unsafe { mem::read_u32(a + o) };
        a = match byte(0) {
            0xE9 => a.wrapping_add(5).wrapping_add(word(1)),
            0xFF if byte(1) == 0x25 => unsafe { mem::read_u32(word(2)) },
            0x80 if byte(1) == 0x3D && word(6) & 0xFF_FFFF == 0x84_0F00 => {
                if unsafe { *(word(2) as usize as *const u8) } == 0 {
                    return None;
                }
                a + 13
            }
            _ => return None,
        };
    }
    None
}

impl Cpu for Emu {
    fn call(&mut self, addr: u32, args: &[u32]) -> u32 {
        let s = state().expect("no guest thread on this host thread (Cpu::thread)");
        let mut regs = s.r;
        regs[ESP] = place(args) - 4;
        enter(addr, regs)[EAX]
    }

    fn reserve(&mut self, bytes: u32) {
        let s = state().expect("no guest thread on this host thread (Cpu::thread)");
        let top = s.sps.last().copied().unwrap_or(s.stack_top);
        s.sps.push(top - bytes);
    }

    fn release(&mut self) {
        state().expect("no guest thread on this host thread (Cpu::thread)").sps.pop();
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
        let mut n = HANDLERS_ADDED.lock().unwrap();
        let index = *n;
        if (index + 1) * THUNK_SIZE > THUNKS_SIZE {
            return Err(io::Error::other("no room for more thunks"));
        }
        HANDLERS[index as usize].store(Box::leak(Box::new((handler, pop))), std::sync::atomic::Ordering::Release);
        *n += 1;
        Ok(THUNKS + index * THUNK_SIZE)
    }
}

/// Runs the host thread's guest until it returns to [`RETURN`]: block by
/// block, a block left where an instruction went elsewhere than the next.
/// Compiled code returning 2 (its x87 registers not as it does them) has
/// the interpreter run the block from where it left.
/// Addresses that go on elsewhere when jumped to (their bytes as they
/// are): (from, its length) in a word each, 0: none; and where to. The
/// checks' object (`game::native_calls`): its words methods' addresses,
/// read as data, and what the function wrote into it too.
static TRAP: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static TRAP_TO: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// Where the last jump `trap` sent on went (the method's own address).
static TRAPPED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// `WC3RUN_CALLS=<file>`: each call through a register or memory (a
/// method's, a pointer's) and where it went, a line `site target` (hex)
/// the first time the pair is seen: what a method's call reaches, for
/// `tools/native_calls.py` (the callee's pops).
pub fn calls_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("WC3RUN_CALLS").is_some())
}

pub extern "C" fn note_call(site: u32, target: u32) {
    use std::io::Write;
    static SEEN: std::sync::Mutex<Option<(std::collections::HashSet<u64>, Option<std::fs::File>)>> = std::sync::Mutex::new(None);
    let mut g = SEEN.lock().unwrap();
    let (seen, file) = g.get_or_insert_with(|| {
        let f = std::env::var_os("WC3RUN_CALLS").and_then(|p| std::fs::OpenOptions::new().create(true).append(true).open(p).ok());
        (std::collections::HashSet::new(), f)
    });
    if seen.insert((site as u64) << 32 | target as u64)
        && let Some(f) = file
    {
        let _ = writeln!(f, "{site:x} {target:x}");
    }
}

/// Code watched (`watch`): its start and length in a word each, 0: none.
static WATCH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// From here on, each block of `at..at + len` decoded (its code made old
/// now, so whatever ran of it before is decoded again) is written to
/// `file`: `<block> <the instruction before> <[esp]>` (hex), the first
/// time the pair of the first two is seen: which of a module's code still
/// runs (`WC3RUN_STORM_REACHED`: Storm's, its replacements in).
pub fn watch(at: u32, len: u32, file: std::path::PathBuf) {
    let _ = WATCH_FILE.set(std::sync::Mutex::new((std::collections::HashSet::new(), std::fs::File::create(file).ok())));
    WATCH.store(at as u64 | (len as u64) << 32, std::sync::atomic::Ordering::Relaxed);
    written(at, len);
}

static WATCH_FILE: std::sync::OnceLock<std::sync::Mutex<(std::collections::HashSet<u64>, Option<std::fs::File>)>> = std::sync::OnceLock::new();

#[cold]
fn watched(eip: u32, before: u32, esp: u32) {
    use std::io::Write;
    let Some(m) = WATCH_FILE.get() else { return };
    let mut g = m.lock().unwrap();
    let (seen, file) = &mut *g;
    if seen.insert((eip as u64) << 32 | before as u64)
        && let Some(f) = file
    {
        let top = if crate::mem::readable(esp, 4) { unsafe { crate::mem::read_u32(esp) } } else { 0 };
        let _ = writeln!(f, "{eip:x} {before:x} {top:x}");
        let _ = f.flush();
    }
}

/// Jumps to `at..at + len`, and to the first 64 KB (nothing is mapped
/// there: a method's pointer 0 or a small number), go to `to` (0, 0, 0:
/// none).
pub fn trap(at: u32, len: u32, to: u32) {
    TRAP_TO.store(to, std::sync::atomic::Ordering::Relaxed);
    TRAP.store(at as u64 | (len as u64) << 32, std::sync::atomic::Ordering::Relaxed);
}

/// Where the last jump [`trap`] sent on went.
pub fn trapped() -> u32 {
    TRAPPED.load(std::sync::atomic::Ordering::Relaxed)
}

/// False: the guest has left the handler that started this run ([`Left`]),
/// its state where it goes on.
fn run() -> bool {
    let sp = STATE.with(Cell::get);
    let mut interpret = false;
    loop {
        let s = unsafe { &mut *sp };
        let eip = s.eip;
        if let Some(t) = &mut s.tape {
            if mem::journal_full() {
                s.tape = None;
            } else {
                mem::journal_fill();
                t.turn(&s.r, eip, &s.fpu);
                interpret = true;
            }
        }
        if eip == RETURN {
            // The run's own, unless it was popped from where the run
            // around it had its.
            return s.r[ESP] <= s.outer;
        }
        let trap = TRAP.load(std::sync::atomic::Ordering::Relaxed);
        if trap != 0 && (eip.wrapping_sub(trap as u32) < (trap >> 32) as u32 || eip < 0x1_0000) {
            TRAPPED.store(eip, std::sync::atomic::Ordering::Relaxed);
            s.eip = TRAP_TO.load(std::sync::atomic::Ordering::Relaxed);
            continue;
        }
        if eip.wrapping_sub(THUNKS) < THUNKS_SIZE {
            if s.past() {
                return false;
            }
            if stats::on() {
                stats::THUNK.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                stats::THUNKS[((eip - THUNKS) / THUNK_SIZE) as usize & 65535].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
            thunk(sp, (eip - THUNKS) / THUNK_SIZE);
            continue;
        }
        let link = std::mem::take(&mut s.link);
        let slot = fast_slot(eip);
        let f = s.fast[slot];
        if f.eip == eip
            && !interpret
            && let Some(code) = f.code
        {
            if stats::on() {
                stats::FAST.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
            fill(link, code);
            match unsafe { code.enter(sp) } {
                0 => continue,
                2 => {
                    interpret = true;
                    continue;
                }
                // EIP the old block's (gone on to through cells, maybe
                // not this one): the loop again from there.
                _ => {
                    old(sp, code);
                    continue;
                }
            }
        }
        let s = unsafe { &mut *sp };
        // The block's instructions (or code) held apart from the table (a
        // thunk's handler may call back into the guest and decode again).
        let found = 'find: {
            let mut blocks = s.blocks.borrow_mut();
            let b = match blocks.get(&eip) {
                Some(b) if b.current() => b,
                _ => {
                    // Nothing there to run (a null pointer called).
                    if checked() && !is_mapped(eip) {
                        break 'find Err(true);
                    }
                    let w = WATCH.load(std::sync::atomic::Ordering::Relaxed);
                    if w != 0 && eip.wrapping_sub(w as u32) < (w >> 32) as u32 {
                        watched(eip, s.recent[(s.next + 15) & 15], s.r[ESP]);
                    }
                    let Some(block) = Block::decode(eip) else { break 'find Err(false) };
                    blocks.insert(eip, block);
                    &blocks[&eip]
                }
            };
            let code = b.code.get();
            if code.is_none() && jit::enabled() {
                let runs = b.runs.get() + 1;
                b.runs.set(runs);
                if runs == jit::HOT {
                    jit::request(&b.ins, b.pages, &b.code);
                } else if runs > jit::HOT {
                    b.code.ran();
                }
            }
            if let Some(code) = code {
                s.fast[slot] = Fast { eip, code: Some(code) };
            }
            Ok((b.ins.clone(), code))
        };
        let (ins, code) = match found {
            Ok(f) => f,
            Err(unmapped) => {
                nothing_at(s, eip, unmapped);
                continue;
            }
        };
        if let Some(code) = code
            && !interpret
        {
            s.recent[s.next] = eip;
            s.next = (s.next + 1) & 15;
            if stats::on() {
                stats::DECODED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
            fill(link, code);
            match unsafe { code.enter(sp) } {
                2 => interpret = true,
                1 => old(sp, code),
                _ => {}
            }
            continue;
        }
        interpret = false;
        if stats::on() {
            stats::INTERPRETED.fetch_add(ins.len() as u64, std::sync::atomic::Ordering::Relaxed);
        }
        let checked = checked();
        for i in ins.iter() {
            let s = unsafe { &mut *sp };
            if checked && bad_access(s, i).is_some() {
                s.recent[s.next] = i.ip32();
                s.next = (s.next + 1) & 15;
                s.eip = i.ip32();
                if memory_fault(s, i) {
                    break;
                }
            }
            let next = i.next_ip32();
            s.recent[s.next] = i.ip32();
            s.next = (s.next + 1) & 15;
            s.eip = next;
            exec::exec(s, i);
            if s.tape.is_some() {
                mem::journal_fill();
            }
            if s.eip != next {
                if let Some(mut t) = s.tape.take() {
                    t.jumped(s, i);
                    s.tape = Some(t);
                }
                break;
            }
        }
    }
}

/// No instruction at `eip` (its page `unmapped`, or bytes that are none):
/// the guest's exception if it's wanted, else as it always was, the host's
/// fault or the emulator's word.
#[cold]
fn nothing_at(s: &mut State, eip: u32, unmapped: bool) {
    use crate::win::seh;
    let raised = if unmapped { seh::fault(s, eip, seh::ACCESS_VIOLATION, &[0, eip]) } else { seh::fault(s, eip, seh::ILLEGAL_INSTRUCTION, &[]) };
    if !raised {
        let bytes: [u8; 8] = std::array::from_fn(|i| exec::read(eip.wrapping_add(i as u32), 1) as u8);
        panic!("emu: no instruction decodes at {eip:#x}: {bytes:02x?}");
    }
}

/// A jump's cell (`link`, 0: none) given the code it goes to.
fn fill(link: usize, code: jit::Code) {
    if link != 0 {
        unsafe { (*(link as *const jit::Cell)).store(code) };
    }
}

/// Code that found a page it was made from written (it returned 1, EIP
/// its block's start; `entered` the code the run loop called, which may
/// have gone on to it): no jump goes to it, and its block is decoded
/// again (made again), not only when the block's own pages were written:
/// the code watches the pages of the blocks after it too (its flags).
fn old(sp: *mut State, entered: jit::Code) {
    let s = unsafe { &mut *sp };
    let eip = s.eip;
    // Gone on to through a jump's cell: that one's code; else the one
    // entered.
    let link = std::mem::take(&mut s.link);
    let code = match link {
        0 => entered.addr(),
        cell => unsafe { (*(cell as *const jit::Cell)).clear() },
    };
    let slot = fast_slot(eip);
    if s.fast[slot].code.is_some_and(|c| c.addr() == code) {
        s.fast[slot].code = None;
    }
    let mut blocks = s.blocks.borrow_mut();
    if blocks.get(&eip).and_then(|b| b.code.get()).is_some_and(|c| c.addr() == code) {
        blocks.remove(&eip);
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

/// A handler's way out other than its value.
enum Leaves {
    /// A tail jump ([`tail`]): where to, the registers.
    Tail(u32, [u32; 8]),
    /// ECX as the handler leaves it ([`leave_ecx`]).
    Ecx(u32),
    /// [`go_on`]'s: where to, the registers, the flags.
    GoOn(u32, [u32; 8], u32),
}

fn leaves(by: Leaves) {
    state().expect("no guest thread on this host thread (Cpu::thread)").leaves = Some(by);
}

/// The handler running doesn't return to its caller: the guest goes on at
/// `eip` with `regs` (ESP too) and `flags` (`win::seh`: an exception's
/// handler called, a context continued).
pub fn go_on(eip: u32, regs: [u32; 8], flags: u32) {
    leaves(Leaves::GoOn(eip, regs, flags));
}

/// The handler running ends as a tail jump: on to `to` with `regs` (but
/// ESP), the return address and arguments left as they came (a function
/// whose exits are all `jmp r`: what it pops is its target's).
pub fn tail(to: u32, regs: [u32; 8]) {
    leaves(Leaves::Tail(to, regs));
}

/// The handler running returns with this in ECX (else the caller's is put
/// back): a function whose callers read what it leaves there. Said last,
/// right before it returns.
pub fn leave_ecx(v: u32) {
    leaves(Leaves::Ecx(v));
}

/// A thunk reached: its handler called as the guest called it.
pub(super) fn thunk(sp: *mut State, index: u32) {
    let (handler, pop) = handler(index);
    let s = unsafe { &mut *sp };
    let esp = s.r[ESP];
    let saved = s.r;
    if let Some(f) = native_of(index) {
        // (A tail call out of it has the emulator's own word there.)
        let back = unsafe { mem::read_u32(esp) };
        let (held, handled) = (s.sps.len(), std::mem::replace(&mut s.handled, esp));
        let value = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe { run_native(sp, f, &saved, 0) }));
        let s = unsafe { &mut *sp };
        s.sps.truncate(held);
        s.handled = handled;
        match value {
            Ok((eax, ecx, edx)) => {
                s.r = saved;
                (s.r[EAX], s.r[ECX], s.r[EDX]) = (eax, ecx, edx);
                s.r[ESP] = esp + 4 + *pop as u32;
                s.eip = back;
            }
            Err(e) if e.is::<Left>() => s.link = 0,
            Err(e) => std::panic::resume_unwind(e),
        }
        return;
    }
    let (held, handled) = (s.sps.len(), std::mem::replace(&mut s.handled, esp));
    s.sps.push(esp);
    let mut cpu = Emu(());
    let mut call = Call { esp, eax: s.r[EAX], ecx: s.r[ECX], edx: s.r[EDX], ebx: s.r[EBX], esi: s.r[ESI], edi: s.r[EDI], ebp: s.r[EBP], cpu: &mut cpu };
    let value = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handler(&mut call)));
    let s = unsafe { &mut *sp };
    // (What the handler reserved and didn't release too, when it was left.)
    s.sps.truncate(held);
    s.handled = handled;
    let value = match value {
        Ok(v) => v,
        Err(e) if e.is::<Left>() => {
            // The guest is where it goes on already; whether that's past
            // the run around this too, its next thunk or RETURN tells.
            s.link = 0;
            return;
        }
        Err(e) => std::panic::resume_unwind(e),
    };
    s.r = saved;
    match s.leaves.take() {
        None => {}
        Some(Leaves::Ecx(v)) => s.r[ECX] = v,
        Some(Leaves::GoOn(to, regs, flags)) => {
            (s.r, s.eip, s.flags) = (regs, to, flags);
            return;
        }
        Some(Leaves::Tail(to, regs)) => {
            s.r = regs;
            s.r[ESP] = esp;
            s.eip = to;
            return;
        }
    }
    s.eip = unsafe { mem::read_u32(esp) };
    s.r[ESP] = esp + 4 + *pop as u32;
    s.r[EAX] = value as u32;
    s.r[EDX] = (value >> 32) as u32;
}

/// The lock `lock`ed instructions take.
pub(crate) static LOCK: Mutex<()> = Mutex::new(());

/// `WC3RUN_JITSTATS=1`: what the run loop and compiled code hand to the
/// interpreter, logged every 5 s (the counts since the last): the run
/// loop's turns (a block entered from the fast table, from the decoded
/// blocks, a thunk), instructions interpreted in the loop, and those
/// compiled code called the interpreter for, by mnemonic.
pub mod stats {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
    pub static ON: AtomicBool = AtomicBool::new(false);
    pub static FAST: AtomicU64 = AtomicU64::new(0);
    pub static DECODED: AtomicU64 = AtomicU64::new(0);
    pub static THUNK: AtomicU64 = AtomicU64::new(0);
    /// Ours called by ours, no guest between (`enter`).
    pub static DIRECT: AtomicU64 = AtomicU64::new(0);
    pub static INTERPRETED: AtomicU64 = AtomicU64::new(0);
    pub static BLOCKS: AtomicU64 = AtomicU64::new(0);
    pub static CALLED: [AtomicU64; 4096] = [const { AtomicU64::new(0) }; 4096];
    pub static THUNKS: [AtomicU64; 65536] = [const { AtomicU64::new(0) }; 65536];

    #[inline]
    pub fn on() -> bool {
        ON.load(Relaxed)
    }

    pub fn start() {
        if std::env::var("WC3RUN_JITSTATS").map_or(true, |v| v.is_empty() || v == "0") || ON.swap(true, Relaxed) {
            return;
        }
        std::thread::spawn(|| loop {
            std::thread::sleep(std::time::Duration::from_secs(5));
            let mut by: Vec<(u64, usize)> = CALLED.iter().enumerate().map(|(i, c)| (c.swap(0, Relaxed), i)).filter(|c| c.0 > 0).collect();
            by.sort_unstable_by(|a, b| b.cmp(a));
            let named: Vec<String> = by
                .iter()
                .take(15)
                .map(|&(n, i)| format!("{:?} {n}", iced_x86::Mnemonic::values().nth(i).unwrap_or_default()))
                .collect();
            let mut t: Vec<(u64, usize)> = THUNKS.iter().enumerate().map(|(i, c)| (c.swap(0, Relaxed), i)).filter(|c| c.0 > 0).collect();
            t.sort_unstable_by(|a, b| b.cmp(a));
            let t: Vec<String> = t
                .iter()
                .take(12)
                .map(|&(n, i)| {
                    let a = super::THUNKS + i as u32 * super::THUNK_SIZE;
                    format!("{} {n}", crate::win::import_at(a).unwrap_or_else(|| format!("{a:#x}")))
                })
                .collect();
            log::info!("jit stats: thunks by import: {}", t.join(", "));
            log::info!(
                "jit stats: compiled blocks run {} fast {} decoded {} thunks {} direct {} interpreted {}; compiled code's calls: {}",
                BLOCKS.swap(0, Relaxed),
                FAST.swap(0, Relaxed),
                DECODED.swap(0, Relaxed),
                THUNK.swap(0, Relaxed),
                DIRECT.swap(0, Relaxed),
                INTERPRETED.swap(0, Relaxed),
                named.join(", ")
            );
        });
    }
}
