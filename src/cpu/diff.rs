//! The emulator checked against the processor (`WC3RUN_DIFF=<n>`, with
//! compat32 on an Intel Mac: `WC3RUN_CPU=compat32`): the guest runs natively, and from time to
//! time (a profiling timer's tick that lands in guest code) a thread is
//! single-stepped for `n` instructions (the trap flag). Before each, its
//! registers, x87 and the memory it will write (iced's operands, the stack
//! included) are kept; after it, the emulator runs the same instruction
//! from the same state, and the registers, the flags the instruction
//! defines, the x87 and that memory are compared. The processor's result
//! stays (the memory as it made it), a difference is said once a place.
//! An instruction whose input another thread wrote meanwhile isn't checked.
//!
//! MMX compared as the MMX registers (the x87's mantissas), not as x87
//! values. SSE and SSE2 compared too, the XMM registers and MXCSR (the
//! processor's `cpuid` has them, so the game takes those paths here; under
//! the emulator only a module told of them does). Not compared: what's
//! after SSE2 and `rcpps`, `rsqrtps` (an approximation of each maker's own), `cpuid` and `rdtsc` (the emulator's own answers), a
//! `rep` string instruction (the processor traps each repetition), segment
//! registers' selectors, `fnstenv`'s and `fnsave`'s pointers, the x87's
//! exception bits and C1 (but after `fxam` and `fprem`). Known to differ:
//! the x87 with 64-bit precision (the control word's 3: Miles' mp3
//! decoder's thread), its last bits (a double holds 53).

use super::emu::{self, exec, State};
use crate::{loader, mem};
use iced_x86::{Decoder, DecoderOptions, Instruction, InstructionInfoFactory, Mnemonic, OpAccess, OpKind, Register};
use std::cell::Cell;
use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

const TF: u64 = 0x100;
/// The flags compared: CF, PF, AF, ZF, SF, DF, OF.
const FLAGS: u32 = exec::CF | exec::PF | exec::AF | exec::ZF | exec::SF | exec::DF | exec::OF;
/// The stubs' and thunks' pages (compat32's and the emulator's): never
/// stepped (they jump to the host's code).
const STUBS: std::ops::Range<u32> = 0x1000_0000..0x1011_0000;

/// Instructions single-stepped a tick (0: no checking).
static BURST: OnceLock<u64> = OnceLock::new();
static CHECKED: AtomicU64 = AtomicU64::new(0);
static DIFFERING: AtomicU64 = AtomicU64::new(0);
static SEEN: Mutex<Option<HashSet<u32>>> = Mutex::new(None);
/// The addresses checked (how much of the code the samples covered).
static COVERED: Mutex<Option<HashSet<u32>>> = Mutex::new(None);

fn burst() -> u64 {
    *BURST.get_or_init(|| std::env::var("WC3RUN_DIFF").ok().and_then(|v| v.parse().ok()).unwrap_or(0))
}

#[derive(PartialEq)]
enum Check {
    All,
    /// The registers only (the memory's has the processor's own pointers).
    Registers,
    No,
}

/// The x87 as the processor has it.
#[derive(Clone, Copy)]
pub(super) struct X87 {
    pub cw: u16,
    pub sw: u16,
    /// A bit a physical register: full.
    pub valid: u8,
    /// ST(0) to ST(7).
    pub st: [f64; 8],
    /// The MMX registers: the physical registers' mantissas.
    pub mm: [u64; 8],
}

/// The XMM registers and MXCSR as the processor has them.
#[derive(Clone, Copy)]
pub(super) struct Sse {
    pub xmm: [u128; 8],
    pub mxcsr: u32,
}

/// A thread's state before an instruction.
struct Before {
    eip: u32,
    r: [u32; 8],
    flags: u32,
    x87: X87,
    sse: Sse,
    ins: Instruction,
    check: Check,
    /// The memory it writes: where and its bytes.
    memory: Vec<(u32, Vec<u8>)>,
    /// The memory it only reads.
    read_only: Vec<(u32, Vec<u8>)>,
}

struct Tracer {
    teb: u32,
    left: u64,
    before: Option<Before>,
    emu: Box<State>,
    info: InstructionInfoFactory,
}

thread_local! {
    static TRACER: Cell<*mut Tracer> = const { Cell::new(std::ptr::null_mut()) };
}

/// The handlers and the timer, once for the process, if `WC3RUN_DIFF` asks.
pub fn install() {
    static ONCE: OnceLock<()> = OnceLock::new();
    if burst() == 0 || ONCE.set(()).is_err() {
        return;
    }
    unsafe {
        for (sig, f) in [(libc::SIGTRAP, on_trap as *const () as usize), (libc::SIGPROF, on_tick as *const () as usize)] {
            let mut sa: libc::sigaction = std::mem::zeroed();
            sa.sa_sigaction = f;
            sa.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK | libc::SA_RESTART;
            libc::sigaction(sig, &sa, std::ptr::null_mut());
        }
        let t = libc::timeval { tv_sec: 0, tv_usec: 100_000 };
        let it = libc::itimerval { it_interval: t, it_value: t };
        libc::setitimer(libc::ITIMER_PROF, &it, std::ptr::null_mut());
    }
    log::info!("WC3RUN_DIFF: the emulator checked against the processor, {} instructions a tick", burst());
}

/// A guest thread on this host thread (FS's base `teb`): its tracer and a
/// stack for the handlers (not the guest's).
pub fn thread(teb: u32) {
    if burst() == 0 {
        return;
    }
    unsafe {
        let mut old: libc::stack_t = std::mem::zeroed();
        libc::sigaltstack(std::ptr::null(), &mut old);
        if old.ss_flags & libc::SS_DISABLE != 0 {
            let size = 1 << 20;
            let stack = libc::mmap(std::ptr::null_mut(), size, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_PRIVATE | libc::MAP_ANON, -1, 0);
            let ss = libc::stack_t { ss_sp: stack, ss_size: size, ss_flags: 0 };
            libc::sigaltstack(&ss, std::ptr::null_mut());
        }
    }
    let t = Box::new(Tracer { teb, left: 0, before: None, emu: State::new(teb, 0), info: InstructionInfoFactory::new() });
    let old = TRACER.with(|c| c.replace(Box::into_raw(t)));
    if !old.is_null() {
        drop(unsafe { Box::from_raw(old) });
    }
}

fn tracer() -> Option<&'static mut Tracer> {
    unsafe { TRACER.with(Cell::get).as_mut() }
}

type Ss = libc::__darwin_x86_thread_state64;
type Fs = libc::__darwin_x86_float_state64;

/// The thread's registers and x87. A thread with LDT segments (in the
/// guest's) gets the full thread state (`x86_THREAD_FULL_STATE64`: DS, ES,
/// SS and GS's base after the usual one), the float state 32 bytes on.
unsafe fn context(uc: *mut libc::c_void) -> (&'static mut Ss, &'static Fs) {
    let uc = unsafe { &mut *(uc as *mut libc::ucontext_t) };
    let m = unsafe { &mut *uc.uc_mcontext };
    let full = uc.uc_mcsize > std::mem::size_of::<libc::__darwin_mcontext64>() + 32 - 1;
    let fs = unsafe { &*((&m.__ss as *const Ss).add(1) as *const u8).add(if full { 32 } else { 0 }).cast::<Fs>() };
    (&mut m.__ss, fs)
}

fn in_guest(ss: &Ss) -> bool {
    ss.__rip < 1 << 32 && !STUBS.contains(&(ss.__rip as u32))
}

/// A tick: a thread in guest code and not stepping starts.
extern "C" fn on_tick(_: i32, _: *mut libc::siginfo_t, uc: *mut libc::c_void) {
    let Some(t) = tracer() else { return };
    let (ss, _) = unsafe { context(uc) };
    if t.left == 0 && in_guest(ss) {
        t.left = burst();
        t.before = None;
        ss.__rflags |= TF;
    }
}

/// After an instruction stepped: the last one checked, the next one kept.
extern "C" fn on_trap(_: i32, _: *mut libc::siginfo_t, uc: *mut libc::c_void) {
    let (ss, fs) = unsafe { context(uc) };
    let Some(t) = tracer() else {
        ss.__rflags &= !TF;
        return;
    };
    if let Some(b) = t.before.take() {
        check(t, b, ss, fs);
    }
    if t.left == 0 || !in_guest(ss) {
        t.left = 0;
        ss.__rflags &= !TF;
        return;
    }
    t.left -= 1;
    t.before = before(t, ss, fs);
}

fn registers(ss: &Ss) -> [u32; 8] {
    [ss.__rax, ss.__rcx, ss.__rdx, ss.__rbx, ss.__rsp, ss.__rbp, ss.__rsi, ss.__rdi].map(|v| v as u32)
}

fn x87(fs: &Fs) -> X87 {
    let p = fs as *const Fs as *const u8;
    let (cw, sw) = unsafe { ((p.add(8) as *const u16).read_unaligned(), (p.add(10) as *const u16).read_unaligned()) };
    let regs = [&fs.__fpu_stmm0, &fs.__fpu_stmm1, &fs.__fpu_stmm2, &fs.__fpu_stmm3, &fs.__fpu_stmm4, &fs.__fpu_stmm5, &fs.__fpu_stmm6, &fs.__fpu_stmm7];
    let st = regs.map(|r| emu::fpu::from_ext(&r.__mmst_reg.map(|b| b as u8)));
    let top = (sw >> 11 & 7) as usize;
    let mm = std::array::from_fn(|p| u64::from_le_bytes(regs[(p + 8 - top) & 7].__mmst_reg.map(|b| b as u8)[..8].try_into().unwrap()));
    X87 { cw, sw, valid: fs.__fpu_ftw, st, mm }
}

fn sse(fs: &Fs) -> Sse {
    let regs = [&fs.__fpu_xmm0, &fs.__fpu_xmm1, &fs.__fpu_xmm2, &fs.__fpu_xmm3, &fs.__fpu_xmm4, &fs.__fpu_xmm5, &fs.__fpu_xmm6, &fs.__fpu_xmm7];
    Sse { xmm: regs.map(|r| u128::from_le_bytes(r.__xmm_reg.map(|b| b as u8))), mxcsr: fs.__fpu_mxcsr }
}

fn string(ins: &Instruction) -> bool {
    (0..ins.op_count()).any(|i| matches!(ins.op_kind(i), OpKind::MemoryESEDI | OpKind::MemorySegESI | OpKind::MemoryESDI | OpKind::MemorySegSI))
}

fn before(t: &mut Tracer, ss: &Ss, fs: &Fs) -> Option<Before> {
    let eip = ss.__rip as u32;
    let mut n = 15;
    if (eip & 0xFFF) > 0x1000 - 15 && !mem::readable((eip | 0xFFF) + 1, 1) {
        n = 0x1000 - (eip & 0xFFF);
    }
    let bytes = unsafe { std::slice::from_raw_parts(eip as usize as *const u8, n as usize) };
    let ins = Decoder::with_ip(32, bytes, eip as u64, DecoderOptions::NONE).decode();
    if ins.is_invalid() {
        return None;
    }
    let r = registers(ss);
    use Mnemonic as M;
    let segment = (0..ins.op_count()).any(|i| ins.op_kind(i) == OpKind::Register && ins.op_register(i).is_segment_register());
    let simd = matches!(ins.mnemonic(), M::Rcpss | M::Rcpps | M::Rsqrtss | M::Rsqrtps)
        || ins.cpuid_features().iter().any(|f| {
            let f = format!("{f:?}");
            !matches!(f.as_str(), "SSE" | "SSE2") && ["SSE", "SSSE", "AVX", "D3NOW", "_3DNOW"].iter().any(|p| f.starts_with(p))
        });
    let check = match ins.mnemonic() {
        _ if simd => Check::No,
        M::Cpuid | M::Rdtsc | M::Int3 | M::Int => Check::No,
        _ if segment => Check::No,
        _ if string(&ins) && (ins.has_rep_prefix() || ins.has_repne_prefix()) => Check::No,
        M::Fnstenv | M::Fstenv | M::Fnsave | M::Fsave => Check::Registers,
        _ => Check::All,
    };
    let (mut memory, mut read_only) = (Vec::new(), Vec::new());
    if check != Check::No {
        let value = |reg: Register, _: usize, _: usize| -> Option<u64> {
            Some(match reg {
                Register::FS => t.teb as u64,
                _ if reg.is_segment_register() => 0,
                _ => r[reg.full_register32().number() - Register::EAX.number()] as u64,
            })
        };
        for m in t.info.info(&ins).used_memory() {
            let Some(a) = m.virtual_address(0, value) else { continue };
            let size = m.memory_size().size().clamp(1, 512);
            let a = a as u32;
            let bytes = unsafe { std::slice::from_raw_parts(a as usize as *const u8, size) }.to_vec();
            // What it only reads isn't put back (another thread may write
            // it meanwhile: that would be lost), only seen the same.
            if matches!(m.access(), OpAccess::Write | OpAccess::CondWrite | OpAccess::ReadWrite | OpAccess::ReadCondWrite) {
                memory.push((a, bytes));
            } else {
                read_only.push((a, bytes));
            }
        }
    }
    Some(Before { eip, r, flags: ss.__rflags as u32, x87: x87(fs), sse: sse(fs), ins, check, memory, read_only })
}

/// The flags the instruction leaves undefined (not compared); `ecx` before it.
pub(super) fn undefined(ins: &Instruction, ecx: u32) -> u32 {
    use exec::*;
    use Mnemonic as M;
    let count = || {
        let c = match ins.op_count() {
            n if n >= 2 && ins.op_register(n - 1) == Register::CL => ecx & 0xFF,
            n if n >= 2 => ins.immediate(n - 1) as u32,
            _ => 1,
        };
        c & 0x1F
    };
    let bits = || ins.memory_size().size().max(if ins.op_kind(0) == OpKind::Register { ins.op_register(0).size() } else { 0 }) as u32 * 8;
    match ins.mnemonic() {
        M::And | M::Or | M::Xor | M::Test => AF,
        M::Shl | M::Sal | M::Shr | M::Sar => match count() {
            0 => 0,
            1 => AF,
            c if c >= bits() => AF | OF | CF,
            _ => AF | OF,
        },
        M::Rol | M::Ror | M::Rcl | M::Rcr => {
            if count() == 1 {
                0
            } else {
                OF
            }
        }
        M::Shld | M::Shrd => match count() {
            0 => 0,
            1 => AF,
            c if c > bits() => FLAGS,
            _ => AF | OF,
        },
        M::Mul | M::Imul => SF | ZF | AF | PF,
        M::Div | M::Idiv => FLAGS,
        M::Bsf | M::Bsr => CF | OF | SF | AF | PF,
        M::Bt | M::Bts | M::Btr | M::Btc => OF | SF | AF | PF,
        M::Daa | M::Das => OF,
        M::Aaa | M::Aas => OF | SF | ZF | PF,
        M::Aam | M::Aad => OF | AF | CF,
        _ => 0,
    }
}

/// The processor's registers after an instruction.
pub(super) struct Native {
    pub eip: u32,
    pub r: [u32; 8],
    pub flags: u32,
    pub x87: X87,
    pub sse: Sse,
}

/// Where the emulator's registers, flags, x87 and XMM ones after an instruction
/// aren't the processor's (`ecx` before it: a shift's count).
pub(super) fn differences(ins: &Instruction, ecx: u32, n: &Native, e: &State) -> Vec<String> {
    let mut d = Vec::new();
    let (nr, neip, nflags, nx) = (n.r, n.eip, n.flags, n.x87);
    if e.eip != neip {
        d.push(format!("eip {neip:#x}, emulated {:#x}", e.eip));
    }
    const NAMES: [&str; 8] = ["eax", "ecx", "edx", "ebx", "esp", "ebp", "esi", "edi"];
    for i in 0..8 {
        if e.r[i] != nr[i] {
            d.push(format!("{} {:#x}, emulated {:#x}", NAMES[i], nr[i], e.r[i]));
        }
    }
    let m = FLAGS & !undefined(ins, ecx);
    if (e.flags ^ nflags) & m != 0 {
        d.push(format!("flags {:#x}, emulated {:#x} (compared {m:#x})", nflags & m, e.flags & m));
    }
    let f = &e.fpu;
    let c1 = matches!(ins.mnemonic(), Mnemonic::Fxam | Mnemonic::Fprem | Mnemonic::Fprem1);
    let sm = 0x7D00 | if c1 { 0x200 } else { 0 };
    if (f.sw() ^ nx.sw) & sm != 0 {
        d.push(format!("x87 status {:#x}, emulated {:#x}", nx.sw & sm, f.sw() & sm));
    }
    if f.cw != nx.cw {
        d.push(format!("x87 control {:#x}, emulated {:#x}", nx.cw, f.cw));
    }
    let top = (nx.sw >> 11 & 7) as u32;
    let mmx = emu::mmx::is_mmx(ins);
    for p in 0..8 {
        if mmx && f.mm[p] != nx.mm[p] {
            d.push(format!("mm{p} {:#018x}, emulated {:#018x}", nx.mm[p], f.mm[p]));
        }
    }
    for i in 0..8u32 {
        let empty = nx.valid & 1 << ((top + i) & 7) == 0;
        if empty != f.is_empty(i) {
            d.push(format!("st({i}) {}, emulated {}", if empty { "empty" } else { "full" }, if f.is_empty(i) { "empty" } else { "full" }));
        } else if !empty && !mmx && !same(nx.st[i as usize], f.st(i)) {
            d.push(format!("st({i}) {:e}, emulated {:e}", nx.st[i as usize], f.st(i)));
        }
    }
    for i in 0..8 {
        if e.xmm[i] != n.sse.xmm[i] {
            d.push(format!("xmm{i} {:#034x}, emulated {:#034x}", n.sse.xmm[i], e.xmm[i]));
        }
    }
    if e.mxcsr != n.sse.mxcsr {
        d.push(format!("mxcsr {:#x}, emulated {:#x}", n.sse.mxcsr, e.mxcsr));
    }
    d
}

fn read(memory: &[(u32, Vec<u8>)]) -> Vec<Vec<u8>> {
    memory.iter().map(|(a, v)| unsafe { std::slice::from_raw_parts(*a as usize as *const u8, v.len()) }.to_vec()).collect()
}

fn put(memory: &[(u32, Vec<u8>)], values: &[Vec<u8>]) {
    for ((a, _), v) in memory.iter().zip(values) {
        unsafe { mem::write(*a, v) };
    }
}

fn same(a: f64, b: f64) -> bool {
    a.to_bits() == b.to_bits() || a.is_nan() && b.is_nan()
}

fn check(t: &mut Tracer, b: Before, ss: &Ss, fs: &Fs) {
    // Another thread wrote what it read meanwhile: not the same input.
    if b.check == Check::No || read(&b.read_only).iter().zip(&b.read_only).any(|(now, (_, then))| now != then) {
        return;
    }
    let native = read(&b.memory);
    let (nr, neip, nflags, nx) = (registers(ss), ss.__rip as u32, ss.__rflags as u32, x87(fs));
    put(&b.memory, &b.memory.iter().map(|(_, v)| v.clone()).collect::<Vec<_>>());
    let e = &mut t.emu;
    e.r = b.r;
    e.eip = b.eip;
    e.flags = b.flags;
    e.fs = t.teb;
    e.fpu.load(b.x87.cw, b.x87.sw, b.x87.valid, b.x87.st);
    e.fpu.mm = b.x87.mm;
    (e.xmm, e.mxcsr) = (b.sse.xmm, b.sse.mxcsr);
    let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| emu::step(e))).is_ok();
    let emulated = read(&b.memory);
    put(&b.memory, &native);

    let mut d = Vec::new();
    if !ok {
        d.push("the emulator panicked".to_string());
    } else {
        d = differences(&b.ins, b.r[1], &Native { eip: neip, r: nr, flags: nflags, x87: nx, sse: sse(fs) }, e);
        if b.check == Check::All {
            for (((a, _), n), em) in b.memory.iter().zip(&native).zip(&emulated) {
                if n != em {
                    d.push(format!("[{a:#x}] {n:02x?}, emulated {em:02x?}"));
                }
            }
        }
    }
    let n = CHECKED.fetch_add(1, Ordering::Relaxed) + 1;
    COVERED.lock().unwrap().get_or_insert_default().insert(b.eip);
    if !d.is_empty() {
        DIFFERING.fetch_add(1, Ordering::Relaxed);
        let first = SEEN.lock().unwrap().get_or_insert_default().insert(b.eip);
        if first {
            let place = loader::try_describe(b.eip).unwrap_or_else(|| format!("{:#x}", b.eip));
            let r = b.r;
            eprintln!(
                "diff: {place} {}: {}\n  before: eax {:08x} ecx {:08x} edx {:08x} ebx {:08x} esp {:08x} ebp {:08x} esi {:08x} edi {:08x} flags {:08x}",
                b.ins,
                d.join("; "),
                r[0],
                r[1],
                r[2],
                r[3],
                r[4],
                r[5],
                r[6],
                r[7],
                b.flags
            );
        }
    }
    if n.is_multiple_of(100_000) {
        let places = SEEN.lock().unwrap().as_ref().map_or(0, |s| s.len());
        let covered = COVERED.lock().unwrap().as_ref().map_or(0, |s| s.len());
        eprintln!("diff: {n} instructions checked ({covered} addresses), {} differing, at {places} places", DIFFERING.load(Ordering::Relaxed));
    }
}
