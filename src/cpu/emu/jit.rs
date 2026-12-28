//! Blocks compiled for the host by Cranelift (x86-64 and arm64 from one
//! translation). A block run [`HOT`] times is sent to the compilers'
//! threads ([`request`]) and interpreted till its code (a function of the
//! thread's [`State`]) is in its [`Slot`]; the interpreter's blocks are the
//! same blocks. Of the blocks waiting, the one run most since it was sent
//! is compiled first (a loading's thousands at once: its hot loops not
//! left to the interpreter behind them), one no longer used not at all.
//!
//! - The usual integer instructions are translated (`mov`, `lea`, `push`,
//!   `pop`, arithmetic and logic with their flags, shifts by a constant,
//!   `imul`, `setcc`, `cmovcc`, jumps, calls, returns, `movsd` and
//!   `stosd` with their repeats), SSE's moves and scalars (`jit/sse.rs`);
//!   any other is the
//!   interpreter's (a call of [`exec_one`] with the instruction), after
//!   which the block is left if EIP isn't the next instruction's.
//! - The registers and the flags are variables while the block runs:
//!   loaded where first used, stored where the block is left or before
//!   the interpreter is called. A flag is computed only if it's read
//!   before it's written again: at the block's end and around the
//!   interpreter every flag is.
//! - Guest memory is the host's at the same address; a store's page is
//!   looked up in the code pages ([`super::written`]) inline, the call made
//!   only for a page with code.
//! - A block's code checks its pages first (old: 1 returned, the run loop
//!   decodes it again); a jump to a known address goes on to its block's
//!   code by a tail call once the run loop has put it in the jump's
//!   [`Cell`]; a block jumping to its own start loops in its code.
//! - On x86-64 the code is packed block after block ([`Packed`]), not a
//!   page or more each.
//! - The flags live where a block is left are those the blocks it goes on
//!   to read before writing (decoded two deep; their pages checked too).
//! - A stretch of x87 instructions (to the interpreter's next or the
//!   block's end) is done on variables: what its registers must be
//!   (relative to TOP) and the rounding checked once at its start (else
//!   2 returned: the run loop interprets from there), the registers put
//!   back in the state at its end; the interpreter's function called (the
//!   stretch put in the state first) only where an operation at 24 bits
//!   isn't the double's rounded.
//!
//! The results are the interpreter's, flag for flag (`tests/forms.rs` with
//! `WC3_FORMS_JIT=1` checks every form compiled against the processor).

mod sse;

use super::exec::{self, AF, CF, DF, OF, PF, SF, ZF};
use super::fpu;
use super::{State, NEAR_CODE};
use cranelift_codegen::ir::condcodes::{FloatCC, IntCC};
use cranelift_codegen::ir::{types, AbiParam, InstBuilder, MemFlagsData, Signature, Value};
use cranelift_codegen::isa::CallConv;
use cranelift_codegen::settings::{self, Configurable};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext, Variable};
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{default_libcall_names, Module};
use iced_x86::{ConditionCode, FlowControl, Instruction, Mnemonic, OpKind, Register};
use std::cell::RefCell;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};

/// The runs after which a block is compiled.
pub const HOT: u32 = 32;

/// A compiled block: a function of the thread's state in Cranelift's
/// `tail` convention (run by [`Code::enter`]), 0 returned, or 1 if its code
/// is old (a page it was decoded from written since).
#[derive(Clone, Copy)]
pub struct Code(std::ptr::NonNull<u8>);

impl Code {
    /// The block run on the state `s` (and the blocks it goes on to).
    ///
    /// # Safety
    /// `s` is the running thread's state.
    pub unsafe fn enter(self, s: *mut State) -> u32 {
        let enter: unsafe extern "C" fn(*mut State, *const u8) -> u32 = unsafe { std::mem::transmute(entry()) };
        unsafe { enter(s, self.0.as_ptr()) }
    }

    pub fn addr(self) -> usize {
        self.0.as_ptr() as usize
    }

    fn at(p: usize) -> Option<Code> {
        std::ptr::NonNull::new(p as *mut u8).map(Code)
    }
}

/// A jump's cell: the code at its address once the run loop has found it.
#[repr(transparent)]
pub struct Cell(AtomicUsize);

impl Cell {
    pub fn store(&self, code: Code) {
        self.0.store(code.addr(), Ordering::Release);
    }

    /// Its code taken out (its jump goes back to the run loop): the code's
    /// address, 0 if none.
    pub fn clear(&self) -> usize {
        self.0.swap(0, Ordering::AcqRel)
    }
}

/// Code packed block after block in memory always readable, writable and
/// executable (x86-64: no instruction cache to clear). The system's
/// provider gives each block's code pages of its own (made executable
/// when it's finished): a loading's hot code on thousands of pages.
#[cfg(target_arch = "x86_64")]
struct Packed {
    at: usize,
    left: usize,
}

#[cfg(target_arch = "x86_64")]
impl cranelift_jit::JITMemoryProvider for Packed {
    fn allocate(&mut self, size: usize, align: u64, _: cranelift_jit::JITMemoryKind) -> std::io::Result<*mut u8> {
        let pad = self.at.next_multiple_of(align as usize) - self.at;
        if self.left < pad + size {
            const CHUNK: usize = 16 << 20;
            let len = CHUNK.max(size.next_multiple_of(4096));
            (self.at, self.left) = (crate::os::code(len)?, len);
            return Ok(self.take(size));
        }
        self.at += pad;
        self.left -= pad;
        Ok(self.take(size))
    }

    unsafe fn free_memory(&mut self) {}

    fn finalize(&mut self, _: cranelift_jit::BranchProtection) -> cranelift_module::ModuleResult<()> {
        Ok(())
    }
}

#[cfg(target_arch = "x86_64")]
impl Packed {
    fn take(&mut self, size: usize) -> *mut u8 {
        let p = self.at;
        self.at += size;
        self.left -= size;
        p as *mut u8
    }
}

/// A module for compiled code (on x86-64 packed, see [`Packed`]).
fn module() -> JITModule {
    #[allow(unused_mut)]
    let mut b = JITBuilder::with_isa(isa(), default_libcall_names());
    #[cfg(target_arch = "x86_64")]
    b.memory_provider(Box::new(Packed { at: 0, left: 0 }));
    JITModule::new(b)
}

/// The host's settings for Cranelift (frame pointers kept: tail calls).
fn isa() -> std::sync::Arc<dyn cranelift_codegen::isa::TargetIsa> {
    let mut flags = settings::builder();
    flags.set("opt_level", "speed").unwrap();
    flags.set("use_colocated_libcalls", "false").unwrap();
    flags.set("is_pic", "false").unwrap();
    flags.set("enable_verifier", "false").unwrap();
    flags.set("preserve_frame_pointers", "true").unwrap();
    // The state's pointer in a register of its own (r15 on x86-64, x21 on
    // ARM64) in all compiled code: never spilled, never reloaded.
    flags.set("enable_pinned_reg", "true").unwrap();
    cranelift_native::builder().expect("a host Cranelift compiles for").finish(settings::Flags::new(flags)).expect("the host's ISA")
}

/// A block's signature: the state in, 0 or 1 (old) out, `tail`.
fn block_signature(ptr: types::Type) -> Signature {
    let mut sig = Signature::new(CallConv::Tail);
    sig.params.push(AbiParam::new(ptr));
    sig.returns.push(AbiParam::new(types::I32));
    sig
}

/// The host's way into a block: a function of the host's convention
/// calling a block's code (`tail`) with the state.
fn entry() -> usize {
    static ENTRY: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *ENTRY.get_or_init(|| {
        let mut module = module();
        let config = module.target_config();
        let ptr = config.pointer_type();
        let mut ctx = module.make_context();
        ctx.func.signature.params.extend([AbiParam::new(ptr), AbiParam::new(ptr)]);
        ctx.func.signature.returns.push(AbiParam::new(types::I32));
        let mut fctx = FunctionBuilderContext::new();
        {
            let mut b = FunctionBuilder::new(&mut ctx.func, &mut fctx);
            let e = b.create_block();
            b.append_block_params_for_function_params(e);
            b.switch_to_block(e);
            let (st, code) = (b.block_params(e)[0], b.block_params(e)[1]);
            let sig = b.import_signature(block_signature(ptr));
            // The host's register kept (it's the host's, callee-saved).
            let host = b.ins().get_pinned_reg(ptr);
            b.ins().set_pinned_reg(st);
            let call = b.ins().call_indirect(sig, code, &[st]);
            let r = b.inst_results(call)[0];
            b.ins().set_pinned_reg(host);
            b.ins().return_(&[r]);
            b.seal_all_blocks();
            b.finalize(config);
        }
        let id = module.declare_anonymous_function(&ctx.func.signature).expect("the entry declared");
        module.define_function(id, &mut ctx).expect("the entry compiled");
        module.finalize_definitions().expect("the entry finalized");
        let f = module.get_finalized_function(id) as usize;
        Box::leak(Box::new(module));
        f
    })
}

/// A block's code when it's made (0: not yet) and its runs since it was
/// sent to be compiled (which waiting block goes first).
#[derive(Default)]
struct Made {
    code: AtomicUsize,
    runs: AtomicU32,
}

/// Where a block's code is put when it's made.
#[derive(Default)]
pub struct Slot(Arc<Made>);

impl Slot {
    pub fn get(&self) -> Option<Code> {
        Code::at(self.0.code.load(Ordering::Acquire))
    }

    /// Run again while it waits to be compiled.
    pub fn ran(&self) {
        let r = &self.0.runs;
        r.store(r.load(Ordering::Relaxed).wrapping_add(1), Ordering::Relaxed);
    }
}

/// A block's first and last pages and their generations when it was decoded.
pub type Pages = [(u32, u32); 2];

/// A block waiting to be compiled: its instructions, pages and slot.
type Waiting = (Vec<Instruction>, Pages, Arc<Made>);

/// The blocks waiting to be compiled.
static WAITING: Mutex<Vec<Waiting>> = Mutex::new(Vec::new());
static READY: Condvar = Condvar::new();

/// A block's instructions sent to be compiled, its code put in `slot` then
/// (a block made old meanwhile: not compiled).
pub fn request(ins: &[Instruction], pages: Pages, slot: &Slot) {
    static THREADS: std::sync::Once = std::sync::Once::new();
    THREADS.call_once(|| {
        let n = std::thread::available_parallelism().map_or(1, |n| n.get() / 4).clamp(1, 4);
        for i in 0..n {
            std::thread::Builder::new().name(format!("jit {i}")).spawn(compiler).expect("a compiler's thread");
        }
    });
    WAITING.lock().unwrap().push((ins.to_vec(), pages, slot.0.clone()));
    READY.notify_one();
}

/// A compiler's thread: the waiting block run most, compiled.
fn compiler() {
    loop {
        let (ins, pages, made) = {
            let mut w = WAITING.lock().unwrap();
            loop {
                // A block made old is held by nothing else.
                w.retain(|(_, _, m)| Arc::strong_count(m) > 1);
                if let Some(i) = (0..w.len()).max_by_key(|&i| w[i].2.runs.load(Ordering::Relaxed)) {
                    break w.swap_remove(i);
                }
                w = READY.wait(w).unwrap();
            }
        };
        let code = compile(&ins, Some(pages));
        made.code.store(code.addr(), Ordering::Release);
    }
}

const ARITH: u32 = CF | PF | AF | ZF | SF | OF;
const ALL: u32 = ARITH | DF;

struct Jit {
    module: JITModule,
    fctx: FunctionBuilderContext,
}

thread_local! {
    /// Each compiler's thread its own module.
    static JIT: RefCell<Option<Jit>> = const { RefCell::new(None) };
}

/// Whether blocks are compiled (`WC3RUN_JIT=0`: never).
pub fn enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("WC3RUN_JIT").map_or(true, |v| v != "0"))
}

/// A thunk's handler, for compiled code (the run loop's way: EIP where it
/// returns to).
unsafe extern "C" fn thunk_one(s: *mut State, index: u32) {
    // The guest past the handler that started this run: EIP is the thunk's,
    // which no code is found for, and the run loop, returned to, ends.
    if unsafe { (*s).past() } {
        return;
    }
    if super::stats::on() {
        super::stats::THUNK.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        super::stats::THUNKS[index as usize & 65535].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    super::thunk(s, index)
}

/// A compiled store of `N` bytes at `at` near code: [`written`].
extern "C" fn written_n<const N: u32>(at: u32) {
    written(at, N)
}

/// `n` words moved from `from` to `to`, each `step` (4, or down by 4)
/// after the last: one at a time where they overlap.
extern "C" fn words_moved(to: u32, from: u32, n: u32, step: u32) {
    if n == 0 {
        return;
    }
    let len = n as u64 * 4;
    if step == 4 && (to as u64 + len <= from as u64 || from as u64 + len <= to as u64) {
        written(to, len as u32);
        unsafe { std::ptr::copy_nonoverlapping(from as usize as *const u8, to as usize as *mut u8, len as usize) };
        return;
    }
    let (mut to, mut from) = (to, from);
    for _ in 0..n {
        written(to, 4);
        unsafe { (to as usize as *mut u32).write_unaligned((from as usize as *const u32).read_unaligned()) };
        (to, from) = (to.wrapping_add(step), from.wrapping_add(step));
    }
}

/// `n` words at `to` (and on, or down) made `v`.
extern "C" fn words_set(to: u32, v: u32, n: u32, step: u32) {
    let mut to = to;
    if step == 4 && n != 0 {
        written(to, n.wrapping_mul(4));
    }
    for _ in 0..n {
        if step != 4 {
            written(to, 4);
        }
        unsafe { (to as usize as *mut u32).write_unaligned(v) };
        to = to.wrapping_add(step);
    }
}

/// An instruction of compiled code about to touch a page not mapped (its
/// state put back as before it): 1 if it's become the guest's exception.
unsafe extern "C" fn memory_fault_one(s: *mut State, ins: *const Instruction) -> u32 {
    unsafe { super::memory_fault(&mut *s, &*ins) as u32 }
}

/// Whether a string instruction with these registers would.
unsafe extern "C" fn bad_string(ins: *const Instruction, esi: u32, edi: u32, ecx: u32, down: u32) -> u32 {
    let ins = unsafe { &*ins };
    let size = (ins.memory_size().size() as u32).max(1);
    let n = if ins.has_rep_prefix() || ins.has_repne_prefix() { ecx } else { 1 };
    if n == 0 {
        return 0;
    }
    let last = (n - 1).wrapping_mul(size);
    let bad = |a: u32| !super::is_mapped(a) || !super::is_mapped(if down != 0 { a.wrapping_sub(last) } else { a.wrapping_add(last).wrapping_add(size - 1) });
    (0..ins.op_count()).any(|i| match ins.op_kind(i) {
        OpKind::MemoryESEDI => bad(edi),
        OpKind::MemorySegESI => bad(esi),
        _ => false,
    }) as u32
}

/// The interpreter's one instruction, for compiled code.
unsafe extern "C" fn exec_one(s: *mut State, ins: *const Instruction) {
    if super::stats::on() {
        super::stats::CALLED[unsafe { (*ins).mnemonic() } as usize & 4095].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    unsafe { exec::exec(&mut *s, &*ins) }
}

/// The interpreter's x87 instruction (what `exec` would hand on to it).
unsafe extern "C" fn fpu_one(s: *mut State, ins: *const Instruction) {
    if super::stats::on() {
        super::stats::CALLED[unsafe { (*ins).mnemonic() } as usize & 4095].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    unsafe { super::fpu::exec(&mut *s, &*ins) }
}

/// The interpreter's MMX instruction.
unsafe extern "C" fn mmx_one(s: *mut State, ins: *const Instruction) {
    if super::stats::on() {
        super::stats::CALLED[unsafe { (*ins).mnemonic() } as usize & 4095].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    unsafe { super::mmx::exec(&mut *s, &*ins) }
}

// The x87's usual operations (`fpu.rs`), their operands made ready by the
// compiled code.
unsafe extern "C" fn x87_push(s: *mut State, v: f64) {
    unsafe { (*s).fpu.push(v) }
}
unsafe extern "C" fn x87_load_st(s: *mut State, i: u32) {
    unsafe { fpu::load_st(&mut (*s).fpu, i) }
}
unsafe extern "C" fn x87_store_f32(s: *mut State, a: u32, pop: u32) {
    unsafe { fpu::store_f32(&mut *s, a, pop != 0) }
}
unsafe extern "C" fn x87_store_f64(s: *mut State, a: u32, pop: u32) {
    unsafe { fpu::store_f64(&mut *s, a, pop != 0) }
}
unsafe extern "C" fn x87_store_st(s: *mut State, i: u32, pop: u32) {
    unsafe { fpu::store_st(&mut (*s).fpu, i, pop != 0) }
}
unsafe extern "C" fn x87_arith(s: *mut State, op: u32, dst: u32, b: f64, pop: u32) {
    unsafe { fpu::arith_with(&mut (*s).fpu, op, dst, b, pop != 0) }
}
unsafe extern "C" fn x87_arith_st(s: *mut State, op: u32, dst: u32, i: u32, pop: u32) {
    let f = unsafe { &mut (*s).fpu };
    let b = f.get(i);
    fpu::arith_with(f, op, dst, b, pop != 0)
}
unsafe extern "C" fn x87_compare(s: *mut State, b: f64, pops: u32) {
    unsafe { fpu::compare_with(&mut (*s).fpu, b, pops) }
}
unsafe extern "C" fn x87_compare_st(s: *mut State, i: u32, pops: u32) {
    let f = unsafe { &mut (*s).fpu };
    let b = f.get(i);
    fpu::compare_with(f, b, pops)
}
unsafe extern "C" fn x87_exchange(s: *mut State, i: u32) {
    unsafe { fpu::exchange(&mut (*s).fpu, i) }
}
unsafe extern "C" fn x87_sign(s: *mut State, abs: u32) {
    unsafe { fpu::sign(&mut (*s).fpu, abs != 0) }
}

/// An argument of the interpreter's x87 function: a value, a number.
#[derive(Clone, Copy)]
enum Arg {
    V(Value),
    K(u32),
}

/// A memory operand of the x87's: a float, a double, a 16- or 32-bit integer.
#[derive(Clone, Copy)]
enum Real {
    F32,
    F64,
    I16,
    I32,
}

/// An x87 instruction the compiled code makes its operands ready for.
#[derive(Clone, Copy)]
enum X87 {
    Load(Real),
    LoadSt(u32),
    LoadConst(f64),
    Store(Real, bool),
    StoreSt(u32, bool),
    Arith(u32, Real),
    ArithSt(u32, u32, u32, bool),
    Compare(Real, u32),
    CompareSt(u32, u32),
    CompareZero(u32),
    Exchange(u32),
    Sign(bool),
    Status,
}

fn x87(ins: &Instruction) -> Option<X87> {
    use Mnemonic as M;
    let m = ins.mnemonic();
    let n = ins.op_count();
    let mem = n >= 1 && ins.op_kind(0) == OpKind::Memory;
    if mem && (!plain(ins, 0) || ins.memory_segment() == Register::FS) {
        return None;
    }
    let real = |int: bool| match (int, ins.memory_size().size()) {
        (false, 4) => Some(Real::F32),
        (false, 8) => Some(Real::F64),
        (true, 2) => Some(Real::I16),
        (true, 4) => Some(Real::I32),
        _ => None,
    };
    let st = |k: u32| fpu::sti(ins.op_register(k));
    Some(match m {
        M::Fld if mem => X87::Load(real(false)?),
        M::Fld => X87::LoadSt(st(0)),
        M::Fild if mem => X87::Load(real(true)?),
        M::Fld1 => X87::LoadConst(1.0),
        M::Fldz => X87::LoadConst(0.0),
        M::Fst | M::Fstp if mem => X87::Store(real(false)?, m == M::Fstp),
        M::Fst | M::Fstp => X87::StoreSt(st(0), m == M::Fstp),
        _ if fpu::arith_number(m).is_some() => {
            let op = fpu::arith_number(m).unwrap();
            let int = matches!(m, M::Fiadd | M::Fisub | M::Fisubr | M::Fimul | M::Fidiv | M::Fidivr);
            if mem {
                X87::Arith(op, real(int)?)
            } else {
                X87::ArithSt(op, st(0), st(1), matches!(m, M::Faddp | M::Fsubp | M::Fsubrp | M::Fmulp | M::Fdivp | M::Fdivrp))
            }
        }
        M::Fcom | M::Fcomp | M::Fucom | M::Fucomp | M::Ficom | M::Ficomp if mem => X87::Compare(real(matches!(m, M::Ficom | M::Ficomp))?, fpu::compare_pops(m)),
        M::Fcompp | M::Fucompp => X87::CompareSt(1, 2),
        M::Fcom | M::Fcomp | M::Fucom | M::Fucomp => X87::CompareSt(if n == 0 { 1 } else { st(n - 1) }, fpu::compare_pops(m)),
        M::Ftst => X87::CompareZero(0),
        M::Fxch => X87::Exchange(st(n - 1)),
        M::Fchs | M::Fabs => X87::Sign(m == M::Fabs),
        M::Fnstsw | M::Fstsw if !mem && ins.op_register(0) == Register::AX => X87::Status,
        _ => return None,
    })
}

/// An x87 register in a stretch (relative to TOP at its start): as it was
/// (not known), full, empty.
#[derive(Clone, Copy, PartialEq)]
enum Reg87 {
    Same,
    Full,
    Empty,
}

/// A stretch of x87 instructions done on variables (from one to the
/// first instruction the interpreter runs or the block's end): the
/// registers (relative to TOP at its start) it needs full and empty, and
/// whether it rounds (needs rounding to nearest).
#[derive(Clone, Copy)]
struct Plan {
    full: u8,
    empty: u8,
    rounds: bool,
}

/// The plan of the stretch starting at `ins[0]`; none if it would fault
/// whatever the registers (a push onto a register it filled, a read of
/// one it emptied: the instructions done one by one).
fn plan(ins: &[Instruction]) -> Option<Plan> {
    let mut kind = [Reg87::Same; 8];
    let (mut full, mut empty, mut rounds, mut d) = (0u8, 0u8, false, 0i32);
    let slot = |d: i32, i: u32| ((d + i as i32) & 7) as usize;
    for i in ins {
        let Some(x) = x87(i) else {
            if translated(i) {
                continue;
            }
            break;
        };
        let mut need = |q: usize, kind: &mut [Reg87; 8]| match kind[q] {
            Reg87::Same => {
                full |= 1 << q;
                kind[q] = Reg87::Full;
                true
            }
            Reg87::Full => true,
            Reg87::Empty => false,
        };
        let mut pushes = 0;
        let mut pops = 0;
        let ok = match x {
            X87::Load(_) | X87::LoadConst(_) => {
                pushes = 1;
                true
            }
            X87::LoadSt(k) => {
                pushes = 1;
                need(slot(d, k), &mut kind)
            }
            X87::Store(r, pop) => {
                rounds |= matches!(r, Real::F32);
                pops = pop as u32;
                need(slot(d, 0), &mut kind)
            }
            X87::StoreSt(k, pop) => {
                let ok = need(slot(d, 0), &mut kind);
                kind[slot(d, k)] = Reg87::Full;
                pops = pop as u32;
                ok
            }
            X87::Arith(..) => {
                rounds = true;
                need(slot(d, 0), &mut kind)
            }
            X87::ArithSt(_, a, b, pop) => {
                rounds = true;
                pops = pop as u32;
                need(slot(d, a), &mut kind) && need(slot(d, b), &mut kind)
            }
            X87::Compare(_, n) | X87::CompareZero(n) => {
                pops = n;
                need(slot(d, 0), &mut kind)
            }
            X87::CompareSt(k, n) => {
                pops = n;
                need(slot(d, 0), &mut kind) && need(slot(d, k), &mut kind)
            }
            X87::Exchange(k) => need(slot(d, 0), &mut kind) && need(slot(d, k), &mut kind),
            X87::Sign(_) => need(slot(d, 0), &mut kind),
            X87::Status => true,
        };
        if !ok {
            return None;
        }
        for _ in 0..pushes {
            d -= 1;
            let q = slot(d, 0);
            match kind[q] {
                Reg87::Same => empty |= 1 << q,
                Reg87::Empty => {}
                Reg87::Full => return None,
            }
            kind[q] = Reg87::Full;
        }
        for _ in 0..pops {
            kind[slot(d, 0)] = Reg87::Empty;
            d += 1;
        }
    }
    Some(Plan { full, empty, rounds })
}

/// A stretch being done: TOP and the empty bits at its start, the
/// control's rounding to nearest and 24-bit precision, TOP's move, each
/// register's state, its variable, whether it's read (or set) and
/// whether set since read.
#[derive(Clone)]
struct Virt {
    top: Value,
    empty: Value,
    control: Option<(Value, Value)>,
    d: i32,
    plan: Plan,
    kind: [Reg87; 8],
    vars: [Variable; 8],
    loaded: [bool; 8],
    dirty: [bool; 8],
}

/// The interpreter's function for an instruction `exec` would hand on:
/// the x87's, MMX's, else `exec` itself.
fn interpreter(ins: &Instruction) -> unsafe extern "C" fn(*mut State, *const Instruction) {
    if super::sse::is_sse(ins) {
        sse::sse_one
    } else if super::mmx::is_mmx(ins) {
        mmx_one
    } else if format!("{:?}", ins.mnemonic()).starts_with('F') {
        fpu_one
    } else {
        exec_one
    }
}

/// A store to a code page, for compiled code.
extern "C" fn written(at: u32, len: u32) {
    super::written(at, len);
}

/// `ins` compiled (a block's instructions, in order). Given its `pages`,
/// the code first checks they're as they were (else returns 1: old), and
/// a block whose last instruction jumps to its start loops in its code
/// (that check made again; its registers stored in the state and read
/// again at each turn). A jump to a known address goes straight on to its
/// block's code once the run loop has put it in the jump's cell (a tail
/// call); the run loop is left only where a cell is empty or the address
/// isn't known.
pub fn compile(ins: &[Instruction], pages: Option<Pages>) -> Code {
    // The instructions live as long as the code (the interpreter's are
    // pointed at).
    let ins: &'static [Instruction] = Box::leak(ins.to_vec().into_boxed_slice());
    JIT.with_borrow_mut(|g| compile_in(g, ins, pages))
}

fn compile_in(g: &mut Option<Jit>, ins: &'static [Instruction], pages: Option<Pages>) -> Code {
    let jit = g.get_or_insert_with(|| Jit { module: module(), fctx: FunctionBuilderContext::new() });
    let config = jit.module.target_config();
    let ptr = config.pointer_type();
    let host = config.default_call_conv;
    let mut ctx = jit.module.make_context();
    ctx.func.signature = block_signature(ptr);
    {
        let mut b = FunctionBuilder::new(&mut ctx.func, &mut jit.fctx);
        let entry = b.create_block();
        b.append_block_params_for_function_params(entry);
        b.switch_to_block(entry);
        // The state: the pinned register (the parameter the same).
        let last = ins[ins.len() - 1];
        let start = ins[0].ip32();
        if super::stats::on() {
            // Blocks run (not atomic: an estimate, the threads apart).
            let at = b.ins().iconst(ptr, super::stats::BLOCKS.as_ptr() as i64);
            let n = b.ins().load(types::I64, MemFlagsData::trusted(), at, 0);
            let n = b.ins().iadd_imm_s(n, 1);
            b.ins().store(MemFlagsData::trusted(), n, at, 0);
        }
        let looped = (last.mnemonic() == Mnemonic::Jmp || last.is_jcc_short_or_near()) && last.op_kind(0) == OpKind::NearBranch32 && last.near_branch32() == start;
        // The pages checked: the code old if one was written since.
        // The flags live where the block is left (those of the blocks it
        // goes on to; their pages checked too).
        let (pages, node) = match pages {
            Some(own) => {
                let mut pages: Vec<(u32, u32)> = Vec::new();
                for (p, g) in own {
                    if !pages.iter().any(|&(q, _)| q == p) {
                        pages.push((p, g));
                    }
                }
                let mut budget = REGION;
                let node = region(ins, start, &mut pages, &mut budget, 0, &[]);
                (Some(pages), node)
            }
            None => (None, Node { ins, out: ARITH, next: [None, None] }),
        };
        let check = pages.map(|pages| {
            let check = b.create_block();
            b.ins().jump(check, &[]);
            b.switch_to_block(check);
            let generations = b.ins().iconst(ptr, super::GENERATION.as_ptr() as i64);
            let mut same = None;
            for &(p, g) in &pages {
                let now = b.ins().load(types::I32, MemFlagsData::trusted(), generations, 4 * p as i32);
                let s = b.ins().icmp_imm_u(IntCC::Equal, now, g as i64);
                same = Some(match same {
                    Some(t) => b.ins().band(t, s),
                    None => s,
                });
            }
            let (old, top) = (b.create_block(), b.create_block());
            b.ins().brif(same.unwrap(), top, &[], old, &[]);
            b.switch_to_block(old);
            let one = b.ins().iconst(types::I32, 1);
            b.ins().return_(&[one]);
            b.switch_to_block(top);
            check
        });
        // A jump to the start from anywhere in it runs it again (its pages
        // checked).
        let _ = looped;
        let again = check.map(|c| (c, start));
        let mut t = Translator::new(b, ptr, host, again);
        t.block(&node);
        t.b.seal_all_blocks();
        t.b.finalize(config);
    }
    // WC3RUN_JITDUMP=<hex address>: the code of the block there, as
    // Cranelift's IR and as the host's instructions, to stderr.
    static DUMP: std::sync::OnceLock<Option<u32>> = std::sync::OnceLock::new();
    let dump = *DUMP.get_or_init(|| std::env::var("WC3RUN_JITDUMP").ok().and_then(|v| u32::from_str_radix(v.trim_start_matches("0x"), 16).ok())) == Some(ins[0].ip32());
    if dump {
        ctx.set_disasm(true);
        eprintln!("jit dump {:#x}: IR\n{}", ins[0].ip32(), ctx.func.display());
    }
    let id = jit.module.declare_anonymous_function(&ctx.func.signature).expect("a function declared");
    jit.module.define_function(id, &mut ctx).unwrap_or_else(|e| panic!("jit: {e:?} compiling {:#x}", ins[0].ip32()));
    if dump && let Some(c) = ctx.compiled_code() {
        eprintln!("jit dump {:#x}: host code\n{}", ins[0].ip32(), c.vcode.as_deref().unwrap_or("(none)"));
    }
    let size = ctx.compiled_code().map_or(0, |c| c.code_info().total_size);
    jit.module.clear_context(&mut ctx);
    jit.module.finalize_definitions().expect("the code finalized");
    let at = jit.module.get_finalized_function(id) as usize;
    code_map(at, size, ins[0].ip32());
    Code::at(at).expect("the code's address")
}

/// The most instructions compiled into one block's code (the blocks after
/// it its jumps go to: [`region`]). Small: every block's code is a region
/// of its own (a tree, blocks reached two ways compiled twice), and a big
/// one is long to compile (the block interpreted meanwhile) and spills
/// more (Last Guards' loading: 160 → 18 s, 64 → 16.8, 16 to 32 → 16.2).
const REGION: usize = 32;
/// How many blocks deep a region goes.
const REGION_DEPTH: u32 = 8;

/// A block of a region: its instructions, the flags live where it's left,
/// and the blocks after it compiled in with it: `[taken, next]` (a jump's
/// target; a conditional jump's target and the instruction after it; the
/// next instruction where a block was cut at its length).
struct Node {
    ins: &'static [Instruction],
    out: u32,
    next: [Option<Box<Node>>; 2],
}

/// A region from the block `ins` (`start` the region's start): the blocks
/// its direct jumps go to compiled in with it, a tree (a block reached two
/// ways twice), while the instructions last (`budget`); known code only,
/// its pages added to `pages` (the code old if one is written). Where it
/// goes on inside, nothing is spilled, no page checked, no code looked
/// up: a jump of the guest's a jump of the host's. A jump back to `start`
/// isn't followed (the code runs again from its start).
fn region(ins: &'static [Instruction], start: u32, pages: &mut Vec<(u32, u32)>, budget: &mut usize, depth: u32, rets: &[u32]) -> Node {
    let last = ins[ins.len() - 1];
    let out = live_out(&last, 2, pages);
    let mut node = Node { ins, out, next: [None, None] };
    let next = last.next_ip32();
    let near = last.op_kind(0) == OpKind::NearBranch32;
    // A call goes on into the function called, its return expected back
    // here: a return to where it's expected goes on after the call (any
    // other leaves as a return does).
    let mut inner: Vec<u32> = rets.to_vec();
    let to: [Option<u32>; 2] = if last.is_jcc_short_or_near() {
        [Some(last.near_branch32()), Some(next)]
    } else if last.mnemonic() == Mnemonic::Jmp && near {
        [Some(last.near_branch32()), None]
    } else if last.mnemonic() == Mnemonic::Call && near {
        inner.push(next);
        [Some(last.near_branch32()), None]
    } else if last.mnemonic() == Mnemonic::Ret {
        match inner.pop() {
            Some(back) => [Some(back), None],
            None => [None, None],
        }
    } else if last.flow_control() == FlowControl::Next && translated(&last) && x87(&last).is_none() {
        [None, Some(next)]
    } else {
        [None, None]
    };
    for (k, t) in to.into_iter().enumerate() {
        let Some(t) = t else { continue };
        if t == start || depth >= REGION_DEPTH || *budget == 0 || t == super::RETURN || t.wrapping_sub(super::THUNKS) < super::THUNKS_SIZE {
            continue;
        }
        let Some(child) = decode_known(t, pages) else { continue };
        if child.len() > *budget {
            continue;
        }
        *budget -= child.len();
        node.next[k] = Some(Box::new(region(child, start, pages, budget, depth + 1, &inner)));
    }
    node
}

/// The block at `eip` decoded as the run loop does (to its first jump,
/// call or return, [`super::BLOCK`] at most), from code known as code
/// only (its pages added to `pages`, their generation read before their
/// bytes); kept for good (the interpreter's are pointed at).
fn decode_known(eip: u32, pages: &mut Vec<(u32, u32)>) -> Option<&'static [Instruction]> {
    let mut ins = Vec::new();
    let mut at = eip;
    loop {
        for page in [at >> 12, at.wrapping_add(14) >> 12] {
            if !pages.iter().any(|&(p, _)| p == page) {
                let g = super::known_code(page)?;
                pages.push((page, g));
            }
        }
        let bytes = unsafe { std::slice::from_raw_parts(at as usize as *const u8, 15) };
        let i = iced_x86::Decoder::with_ip(32, bytes, at as u64, iced_x86::DecoderOptions::NONE).decode();
        if i.is_invalid() {
            if ins.is_empty() {
                return None;
            }
            break;
        }
        at = at.wrapping_add(i.len() as u32);
        ins.push(i);
        if i.flow_control() != FlowControl::Next || ins.len() == super::BLOCK || at.wrapping_sub(super::THUNKS) < super::THUNKS_SIZE {
            break;
        }
    }
    Some(Box::leak(ins.into_boxed_slice()))
}

/// `WC3RUN_JITMAP=<file>`: each block's code written down as it's made
/// (`<host address> <size> <guest address>`, hex): a host profiler's
/// samples in compiled code (`sample`, perf) told by the guest's address.
fn code_map(at: usize, size: u32, eip: u32) {
    use std::io::Write;
    static FILE: std::sync::OnceLock<Option<std::sync::Mutex<std::fs::File>>> = std::sync::OnceLock::new();
    let f = FILE.get_or_init(|| std::env::var_os("WC3RUN_JITMAP").and_then(|p| std::fs::File::create(p).ok()).map(std::sync::Mutex::new));
    if let Some(f) = f {
        let _ = writeln!(f.lock().unwrap(), "{at:x} {size:x} {eip:x}");
    }
}

/// Where a value is: a register (its number and part: 4, 2, 1 low, 0
/// high byte), memory (the address), an immediate.
#[derive(Clone, Copy)]
enum Opnd {
    Reg(usize, u8),
    Mem(Value),
    Imm(u32),
}

struct Translator<'a> {
    b: FunctionBuilder<'a>,
    ptr: types::Type,
    regs: [Variable; 8],
    flags: Variable,
    /// Loaded into its variable in this stretch, written since.
    loaded: [bool; 9],
    dirty: [bool; 9],
    /// The host's calling convention (the interpreter's functions).
    host: CallConv,
    /// A block that loops: where its code starts again (its pages
    /// checked), its start.
    again: Option<(cranelift_codegen::ir::Block, u32)>,
    /// The x87 stretch being done on variables.
    fpu: Option<Virt>,
    /// Each access to memory checked before it's made
    /// ([`super::check_faults`]).
    checked: bool,
}

const FLAGS: usize = 8;

fn off_r(n: usize) -> i32 {
    (std::mem::offset_of!(State, r) + 4 * n) as i32
}
fn off_eip() -> i32 {
    std::mem::offset_of!(State, eip) as i32
}
fn off_flags() -> i32 {
    std::mem::offset_of!(State, flags) as i32
}
fn off_fast_at() -> i32 {
    std::mem::offset_of!(State, fast_at) as i32
}
fn off_link() -> i32 {
    std::mem::offset_of!(State, link) as i32
}
fn off_fs() -> i32 {
    std::mem::offset_of!(State, fs) as i32
}

fn mask(size: u32) -> u32 {
    match size {
        1 => 0xFF,
        2 => 0xFFFF,
        _ => u32::MAX,
    }
}

fn reg(r: Register) -> Option<(usize, u8)> {
    use Register::*;
    Some(match r {
        EAX => (0, 4), ECX => (1, 4), EDX => (2, 4), EBX => (3, 4), ESP => (4, 4), EBP => (5, 4), ESI => (6, 4), EDI => (7, 4),
        AX => (0, 2), CX => (1, 2), DX => (2, 2), BX => (3, 2), SP => (4, 2), BP => (5, 2), SI => (6, 2), DI => (7, 2),
        AL => (0, 1), CL => (1, 1), DL => (2, 1), BL => (3, 1),
        AH => (0, 0), CH => (1, 0), DH => (2, 0), BH => (3, 0),
        _ => return Option::None,
    })
}

/// The flags a condition reads.
fn cond_reads(c: ConditionCode) -> u32 {
    use ConditionCode as C;
    match c {
        C::o | C::no => OF,
        C::b | C::ae => CF,
        C::e | C::ne => ZF,
        C::be | C::a => CF | ZF,
        C::s | C::ns => SF,
        C::p | C::np => PF,
        C::l | C::ge => SF | OF,
        C::le | C::g => ZF | SF | OF,
        C::None => 0,
    }
}

/// What a translated instruction does to the flags: (reads, writes);
/// `None` for one the interpreter runs.
fn flags_of(ins: &Instruction) -> Option<(u32, u32)> {
    use Mnemonic as M;
    if !translated(ins) {
        return None;
    }
    Some(match ins.mnemonic() {
        M::Add | M::Sub | M::Cmp | M::Neg | M::And | M::Or | M::Xor | M::Test | M::Imul => (0, ARITH),
        M::Adc | M::Sbb => (CF, ARITH),
        M::Inc | M::Dec => (0, ARITH & !CF),
        // A count in CL may be 0: then nothing changes (as if read).
        M::Shl | M::Sal | M::Shr | M::Sar | M::Shld | M::Shrd => (if constant_count(ins).is_some() { 0 } else { ARITH }, ARITH),
        M::Rol | M::Ror => (if constant_count(ins).is_some() { 0 } else { CF | OF }, CF | OF),
        M::Mul => (0, ARITH),
        // ZF; the others undefined (as they were).
        M::Bsf | M::Bsr => (0, ZF),
        M::Clc | M::Stc => (0, CF),
        M::Cmc => (CF, CF),
        M::Cld | M::Std => (0, DF),
        _ if sse::sets_flags(ins) => (0, ARITH),
        M::Movsd | M::Stosd if string(ins) => (DF, 0),
        _ if ins.condition_code() != ConditionCode::None => (cond_reads(ins.condition_code()), 0),
        _ => (0, 0),
    })
}

/// The arithmetic flags live where a block ending with `last` is left:
/// those the blocks it can go on to (decoded, `depth` deep) read before
/// writing; all of them where that isn't known (a return, an indirect
/// jump, a thunk, code not known as code yet). The pages decoded are
/// added to `pages`: the block's code is old if they're written.
fn live_out(last: &Instruction, depth: u32, pages: &mut Vec<(u32, u32)>) -> u32 {
    use Mnemonic as M;
    let next = last.next_ip32();
    let known = last.op_kind(0) == OpKind::NearBranch32;
    let to: &[u32] = if last.is_jcc_short_or_near() {
        &[last.near_branch32(), next]
    } else if matches!(last.mnemonic(), M::Jmp | M::Call) && known {
        &[last.near_branch32()]
    } else if last.flow_control() == FlowControl::Next {
        &[next]
    } else {
        return ARITH;
    };
    to.iter().fold(0, |live, &at| live | live_in(at, depth, pages))
}

/// The arithmetic flags the code at `eip` reads before writing (to its
/// block's end, then the blocks after it `depth - 1` deep).
fn live_in(eip: u32, depth: u32, pages: &mut Vec<(u32, u32)>) -> u32 {
    if eip == super::RETURN || eip.wrapping_sub(super::THUNKS) < super::THUNKS_SIZE {
        return ARITH;
    }
    let (mut live, mut written) = (0, 0);
    let mut at = eip;
    for _ in 0..super::BLOCK {
        // Only code known as code (its blocks decoded where the guest
        // runs): this runs on a compiler's thread, beside the guest
        // writing memory; a page it marked itself could be data, or
        // written as it was read. Its generation read before its bytes:
        // a write since makes the block old.
        for page in [at >> 12, at.wrapping_add(14) >> 12] {
            if !pages.iter().any(|&(p, _)| p == page) {
                let Some(g) = super::known_code(page) else {
                    return live | ARITH & !written;
                };
                pages.push((page, g));
            }
        }
        let bytes = unsafe { std::slice::from_raw_parts(at as usize as *const u8, 15) };
        let i = iced_x86::Decoder::with_ip(32, bytes, at as u64, iced_x86::DecoderOptions::NONE).decode();
        let Some((r, w)) = (!i.is_invalid()).then(|| flags_of(&i)).flatten() else {
            return live | ARITH & !written;
        };
        live |= r & !written;
        written |= w & ARITH;
        if written == ARITH {
            return live;
        }
        if i.flow_control() != FlowControl::Next {
            let after = if depth > 1 { live_out(&i, depth - 1, pages) } else { ARITH };
            return live | after & !written;
        }
        at = i.next_ip32();
    }
    live | ARITH & !written
}

/// A shift's or rotation's count: its operand's index.
fn count_operand(ins: &Instruction) -> Option<u32> {
    match ins.op_count() {
        1 => None,
        n => Some(n - 1),
    }
}

/// A count that's an immediate (or the one of `shl r, 1`), masked.
fn constant_count(ins: &Instruction) -> Option<u32> {
    match count_operand(ins) {
        None => Some(1),
        Some(k) if ins.op_kind(k) == OpKind::Immediate8 => Some(ins.immediate8() as u32 & 0x1F),
        _ => None,
    }
}

/// Whether an operand is one the translation knows: a general register,
/// memory (no 16-bit addressing, no segment but FS), an immediate.
fn plain(ins: &Instruction, i: u32) -> bool {
    match ins.op_kind(i) {
        OpKind::Register => reg(ins.op_register(i)).is_some(),
        OpKind::Memory => {
            ins.memory_base().size() != 2 && ins.memory_index().size() != 2 && !matches!(ins.memory_segment(), Register::GS)
        }
        OpKind::Immediate8 | OpKind::Immediate16 | OpKind::Immediate32 | OpKind::Immediate8to16 | OpKind::Immediate8to32 => true,
        _ => false,
    }
}

/// `movsd`, `stosd` (the string ones, not SSE2's), repeated or not: the
/// structures' copies and clearings, the most of what went to the
/// interpreter in a busy frame.
fn string(ins: &Instruction) -> bool {
    matches!(ins.mnemonic(), Mnemonic::Movsd | Mnemonic::Stosd)
        && (0..ins.op_count()).any(|i| ins.op_kind(i) == OpKind::MemoryESEDI)
        && ins.memory_segment() != Register::FS
        && !ins.has_repne_prefix()
}

/// Whether the translation knows the instruction (else the interpreter runs it).
pub fn translated(ins: &Instruction) -> bool {
    use Mnemonic as M;
    if x87(ins).is_some() || sse::translated(ins) {
        return true;
    }
    // `rep ret`: a return (the prefix does nothing).
    if ins.mnemonic() == Mnemonic::Ret {
        return true;
    }
    if string(ins) {
        return true;
    }
    if ins.has_lock_prefix() || ins.has_rep_prefix() || ins.has_repne_prefix() {
        return false;
    }
    let all = (0..ins.op_count()).all(|i| plain(ins, i));
    let size = |i: u32| match ins.op_kind(i) {
        OpKind::Register => ins.op_register(i).size() as u32,
        OpKind::Memory => ins.memory_size().size() as u32,
        _ => 4,
    };
    match ins.mnemonic() {
        M::Mov | M::Movzx | M::Movsx | M::Add | M::Adc | M::Sub | M::Sbb | M::Cmp | M::And | M::Or | M::Xor | M::Test | M::Inc | M::Dec | M::Neg | M::Not => all,
        M::Lea => all && size(0) == 4,
        M::Push => all && size(0) == 4,
        M::Pop => ins.op_kind(0) == OpKind::Register && all && size(0) == 4,
        M::Xchg => ins.op_kind(0) == OpKind::Register && ins.op_kind(1) == OpKind::Register && all,
        // 32 bits; a count of an immediate (not 0: nothing done) or CL.
        M::Shl | M::Sal | M::Shr | M::Sar | M::Shld | M::Shrd | M::Rol | M::Ror => {
            all && size(0) == 4
                && match constant_count(ins) {
                    Some(n) => n != 0,
                    None => ins.op_register(count_operand(ins).unwrap()) == Register::CL,
                }
        }
        M::Imul | M::Div | M::Idiv => all && size(0) == 4,
        M::Mul | M::Bsf | M::Bsr => all && size(0) == 4,
        M::Cdq | M::Nop | M::Leave | M::Clc | M::Stc | M::Cmc | M::Cld | M::Std => true,
        M::Jmp | M::Call => matches!(ins.op_kind(0), OpKind::NearBranch32) || all && size(0) == 4,
        M::Ret => true,
        _ if ins.is_jcc_short_or_near() => true,
        M::Seto | M::Setno | M::Setb | M::Setae | M::Sete | M::Setne | M::Setbe | M::Seta | M::Sets | M::Setns | M::Setp | M::Setnp | M::Setl | M::Setge | M::Setle | M::Setg => all,
        M::Cmovo | M::Cmovno | M::Cmovb | M::Cmovae | M::Cmove | M::Cmovne | M::Cmovbe | M::Cmova | M::Cmovs | M::Cmovns | M::Cmovp | M::Cmovnp | M::Cmovl | M::Cmovge | M::Cmovle | M::Cmovg => all,
        _ => false,
    }
}

impl<'a> Translator<'a> {
    fn new(mut b: FunctionBuilder<'a>, ptr: types::Type, host: CallConv, again: Option<(cranelift_codegen::ir::Block, u32)>) -> Self {
        let regs = std::array::from_fn(|_| b.declare_var(types::I32));
        let flags = b.declare_var(types::I32);
        Translator { b, ptr, regs, flags, loaded: [false; 9], dirty: [false; 9], host, again, fpu: None, checked: super::checked() && again.is_some() }
    }

    fn var(&self, n: usize) -> Variable {
        if n == FLAGS { self.flags } else { self.regs[n] }
    }

    fn off(n: usize) -> i32 {
        if n == FLAGS { off_flags() } else { off_r(n) }
    }

    fn load(&mut self, n: usize) -> Value {
        if !self.loaded[n] {
            let st_ = self.b.ins().get_pinned_reg(self.ptr);
            let v = self.b.ins().load(types::I32, MemFlagsData::trusted(), st_, Self::off(n));
            let var = self.var(n);
            self.b.def_var(var, v);
            self.loaded[n] = true;
        }
        let var = self.var(n);
        self.b.use_var(var)
    }

    fn store(&mut self, n: usize, v: Value) {
        let var = self.var(n);
        self.b.def_var(var, v);
        self.loaded[n] = true;
        self.dirty[n] = true;
    }

    /// The variables written put back in the state (an x87 stretch's too,
    /// the stretch ended).
    fn spill(&mut self) {
        if self.fpu.is_some() {
            self.x87_flush();
            self.fpu = None;
        }
        for n in 0..9 {
            if self.dirty[n] {
                let var = self.var(n);
                let v = self.b.use_var(var);
                let st_ = self.b.ins().get_pinned_reg(self.ptr);
                self.b.ins().store(MemFlagsData::trusted(), v, st_, Self::off(n));
            }
        }
    }

    fn iconst(&mut self, v: u32) -> Value {
        self.b.ins().iconst(types::I32, v as i32 as i64)
    }

    fn set_eip(&mut self, v: Value) {
        let st_ = self.b.ins().get_pinned_reg(self.ptr);
        self.b.ins().store(MemFlagsData::trusted(), v, st_, off_eip());
    }

    /// The block left: what's written stored, EIP `eip`; a looping block
    /// run again (its pages checked) if that's its start; else the code of
    /// `cell` (the jump's, see [`Translator::cell`]) gone on to if it's
    /// there, the run loop returned to if not.
    fn exit(&mut self, eip: Value, cell: Option<Value>) {
        self.spill();
        self.set_eip(eip);
        if let Some((check, start)) = self.again {
            let same = self.b.ins().icmp_imm_u(IntCC::Equal, eip, start as i64);
            let on = self.b.create_block();
            self.b.ins().brif(same, check, &[], on, &[]);
            self.b.switch_to_block(on);
        }
        let Some(cell) = cell else {
            return self.lookup(eip);
        };
        // The cell said to the run loop: it puts the code it finds there.
        let st_ = self.b.ins().get_pinned_reg(self.ptr);
        self.b.ins().store(MemFlagsData::trusted(), cell, st_, off_link());
        let code = self.b.ins().load(self.ptr, MemFlagsData::trusted(), cell, 0);
        let (go, back) = (self.b.create_block(), self.b.create_block());
        self.b.ins().brif(code, go, &[], back, &[]);
        self.b.switch_to_block(go);
        let sig = self.b.import_signature(block_signature(self.ptr));
        let st_ = self.b.ins().get_pinned_reg(self.ptr);
        self.b.ins().return_call_indirect(sig, code, &[st_]);
        self.b.switch_to_block(back);
        let zero = self.b.ins().iconst(types::I32, 0);
        self.b.ins().return_(&[zero]);
    }

    /// A return's or an indirect jump's way on (EIP `eip`, not known when
    /// compiled): the code the run loop found there last (its fast table,
    /// [`super::fast_slot`]) gone on to at once; the run loop if none.
    /// Without it every function's return went back to the run loop.
    fn lookup(&mut self, eip: Value) {
        // A thunk (a function of the host's: the C library's, Windows'):
        // its handler called from here, then on to where it returns to,
        // not through the run loop twice. (Its handler may run the guest
        // again: the state is all in memory here.)
        let off = self.b.ins().iadd_imm_s(eip, -(super::THUNKS as i64));
        let is = self.b.ins().icmp_imm_u(IntCC::UnsignedLessThan, off, super::THUNKS_SIZE as i64);
        let (host, guest) = (self.b.create_block(), self.b.create_block());
        self.b.ins().brif(is, host, &[], guest, &[]);
        self.b.switch_to_block(host);
        let index = self.b.ins().ushr_imm_u(off, super::THUNK_SIZE.trailing_zeros() as i64);
        // No jump's cell to fill: a run loop the handler starts (calling
        // the guest back) would put its first code in the last one.
        let zero = self.b.ins().iconst(self.ptr, 0);
        let st_ = self.b.ins().get_pinned_reg(self.ptr);
        self.b.ins().store(MemFlagsData::trusted(), zero, st_, off_link());
        self.call(thunk_one as *const (), &[index]);
        let st_ = self.b.ins().get_pinned_reg(self.ptr);
        let back = self.b.ins().load(types::I32, MemFlagsData::trusted(), st_, off_eip());
        self.table(back);
        self.b.switch_to_block(guest);
        self.table(eip);
    }

    /// The code at `eip` from the run loop's table, gone on to; the run
    /// loop if it isn't there.
    fn table(&mut self, eip: Value) {
        const _: () = assert!(std::mem::size_of::<super::Fast>() == 16);
        let hi = self.b.ins().ushr_imm_u(eip, 14);
        let h = self.b.ins().bxor(eip, hi);
        let h = self.b.ins().band_imm_u(h, (super::FAST - 1) as i64);
        let h = self.b.ins().uextend(self.ptr, h);
        let off = self.b.ins().ishl_imm_u(h, 4);
        let st_ = self.b.ins().get_pinned_reg(self.ptr);
        let base = self.b.ins().load(self.ptr, MemFlagsData::trusted(), st_, off_fast_at());
        let e = self.b.ins().iadd(base, off);
        let at = self.b.ins().load(types::I32, MemFlagsData::trusted(), e, 0);
        let code = self.b.ins().load(self.ptr, MemFlagsData::trusted(), e, 8);
        let same = self.b.ins().icmp(IntCC::Equal, at, eip);
        let (found, go, back) = (self.b.create_block(), self.b.create_block(), self.b.create_block());
        self.b.ins().brif(same, found, &[], back, &[]);
        self.b.switch_to_block(found);
        self.b.ins().brif(code, go, &[], back, &[]);
        self.b.switch_to_block(go);
        let zero = self.b.ins().iconst(self.ptr, 0);
        let st_ = self.b.ins().get_pinned_reg(self.ptr);
        self.b.ins().store(MemFlagsData::trusted(), zero, st_, off_link());
        let sig = self.b.import_signature(block_signature(self.ptr));
        let st_ = self.b.ins().get_pinned_reg(self.ptr);
        self.b.ins().return_call_indirect(sig, code, &[st_]);
        self.b.switch_to_block(back);
        self.leave();
    }

    /// Back to the run loop, no cell to fill.
    fn leave(&mut self) {
        let zero = self.b.ins().iconst(self.ptr, 0);
        let st_ = self.b.ins().get_pinned_reg(self.ptr);
        self.b.ins().store(MemFlagsData::trusted(), zero, st_, off_link());
        let zero = self.b.ins().iconst(types::I32, 0);
        self.b.ins().return_(&[zero]);
    }

    /// A jump's cell for the code at `to` (none for the run loop's own
    /// addresses: a thunk's, the host's return).
    fn cell(&mut self, to: u32) -> Option<Value> {
        if to == super::RETURN || to.wrapping_sub(super::THUNKS) < super::THUNKS_SIZE {
            return None;
        }
        let cell: &'static Cell = Box::leak(Box::new(Cell(AtomicUsize::new(0))));
        Some(self.b.ins().iconst(self.ptr, cell as *const Cell as i64))
    }

    // Operands.

    fn reg_value(&mut self, r: Register) -> Value {
        let (n, _) = reg(r).expect("a 32-bit register");
        self.load(n)
    }

    fn address(&mut self, ins: &Instruction) -> Value {
        let mut a = self.iconst(ins.memory_displacement32());
        if ins.memory_base() != Register::None {
            let v = self.reg_value(ins.memory_base());
            a = self.b.ins().iadd(a, v);
        }
        if ins.memory_index() != Register::None {
            let v = self.reg_value(ins.memory_index());
            let v = self.b.ins().imul_imm_s(v, ins.memory_index_scale() as i64);
            a = self.b.ins().iadd(a, v);
        }
        if ins.memory_segment() == Register::FS {
            let st_ = self.b.ins().get_pinned_reg(self.ptr);
            let fs = self.b.ins().load(types::I32, MemFlagsData::trusted(), st_, off_fs());
            a = self.b.ins().iadd(a, fs);
        }
        a
    }

    fn opnd(&mut self, ins: &Instruction, i: u32) -> Opnd {
        match ins.op_kind(i) {
            OpKind::Register => {
                let (n, p) = reg(ins.op_register(i)).unwrap();
                Opnd::Reg(n, p)
            }
            OpKind::Memory => Opnd::Mem(self.address(ins)),
            _ => Opnd::Imm(ins.immediate(i) as u32),
        }
    }

    fn size(ins: &Instruction, i: u32) -> u32 {
        match ins.op_kind(i) {
            OpKind::Register => ins.op_register(i).size() as u32,
            OpKind::Memory => ins.memory_size().size() as u32,
            _ => 4,
        }
    }

    fn host(&mut self, a: Value) -> Value {
        self.b.ins().uextend(self.ptr, a)
    }

    fn read(&mut self, a: Value, size: u32) -> Value {
        let p = self.host(a);
        match size {
            1 => self.b.ins().uload8(types::I32, MemFlagsData::new(), p, 0),
            2 => self.b.ins().uload16(types::I32, MemFlagsData::new(), p, 0),
            _ => self.b.ins().load(types::I32, MemFlagsData::new(), p, 0),
        }
    }

    fn write(&mut self, a: Value, size: u32, v: Value) {
        // The page's mark of code near (it or the next code): the call only then.
        let base = self.b.ins().iconst(self.ptr, NEAR_CODE.as_ptr() as usize as i64);
        let page = self.b.ins().ushr_imm_u(a, 12);
        let page = self.b.ins().uextend(self.ptr, page);
        let at = self.b.ins().iadd(base, page);
        let any = self.b.ins().uload8(types::I32, MemFlagsData::trusted(), at, 0);
        let (slow, cont) = (self.b.create_block(), self.b.create_block());
        self.b.ins().brif(any, slow, &[], cont, &[]);
        self.b.set_cold_block(slow);
        self.b.switch_to_block(slow);
        let mut sig = Signature::new(self.host);
        sig.params.push(AbiParam::new(types::I32));
        let sig = self.b.import_signature(sig);
        // A function a size (no length to keep at hand for the rare call).
        let f: extern "C" fn(u32) = match size {
            1 => written_n::<1>,
            2 => written_n::<2>,
            4 => written_n::<4>,
            8 => written_n::<8>,
            16 => written_n::<16>,
            _ => unreachable!("a compiled store of {size} bytes"),
        };
        let f = self.b.ins().iconst(self.ptr, f as *const () as usize as i64);
        self.b.ins().call_indirect(sig, f, &[a]);
        self.b.ins().jump(cont, &[]);
        self.b.switch_to_block(cont);
        let p = self.host(a);
        match size {
            1 => self.b.ins().istore8(MemFlagsData::new(), v, p, 0),
            2 => self.b.ins().istore16(MemFlagsData::new(), v, p, 0),
            _ => self.b.ins().store(MemFlagsData::new(), v, p, 0),
        };
    }

    fn get(&mut self, o: Opnd, size: u32) -> Value {
        match o {
            Opnd::Reg(n, 4) => self.load(n),
            Opnd::Reg(n, 2) => {
                let v = self.load(n);
                self.b.ins().band_imm_s(v, 0xFFFF)
            }
            Opnd::Reg(n, 1) => {
                let v = self.load(n);
                self.b.ins().band_imm_s(v, 0xFF)
            }
            Opnd::Reg(n, _) => {
                let v = self.load(n);
                let v = self.b.ins().ushr_imm_u(v, 8);
                self.b.ins().band_imm_s(v, 0xFF)
            }
            Opnd::Mem(a) => self.read(a, size),
            Opnd::Imm(v) => self.iconst(v & mask(size)),
        }
    }

    fn put(&mut self, o: Opnd, size: u32, v: Value) {
        match o {
            Opnd::Reg(n, 4) => self.store(n, v),
            Opnd::Reg(n, p) => {
                let old = self.load(n);
                let (keep, shift, m) = match p {
                    2 => (!0xFFFFu32, 0, 0xFFFF),
                    1 => (!0xFFu32, 0, 0xFF),
                    _ => (!0xFF00u32, 8, 0xFF),
                };
                let old = self.b.ins().band_imm_s(old, keep as i32 as i64);
                let v = self.b.ins().band_imm_s(v, m);
                let v = if shift != 0 { self.b.ins().ishl_imm_u(v, shift) } else { v };
                let r = self.b.ins().bor(old, v);
                self.store(n, r);
            }
            Opnd::Mem(a) => self.write(a, size, v),
            Opnd::Imm(_) => panic!("jit: writing an immediate"),
        }
    }

    fn push(&mut self, v: Value) {
        let sp = self.load(4);
        let sp = self.b.ins().iadd_imm_s(sp, -4);
        self.store(4, sp);
        self.write(sp, 4, v);
    }

    fn pop(&mut self) -> Value {
        let sp = self.load(4);
        let v = self.read(sp, 4);
        let sp = self.b.ins().iadd_imm_s(sp, 4);
        self.store(4, sp);
        v
    }

    // Flags.

    fn bit(&mut self, c: Value, flag: u32) -> Value {
        let v = self.b.ins().uextend(types::I32, c);
        if flag == 1 { v } else { self.b.ins().ishl_imm_u(v, flag.trailing_zeros() as i64) }
    }

    /// ZF, SF, PF of `r` (`size` bytes), those of `need`.
    fn szp(&mut self, r: Value, size: u32, need: u32) -> Value {
        let mut f = self.iconst(0);
        let r = if size == 4 { r } else { self.b.ins().band_imm_s(r, mask(size) as i64) };
        if need & ZF != 0 {
            let z = self.b.ins().icmp_imm_s(IntCC::Equal, r, 0);
            let z = self.bit(z, ZF);
            f = self.b.ins().bor(f, z);
        }
        if need & SF != 0 {
            let s = self.b.ins().ushr_imm_u(r, (size * 8 - 1) as i64);
            let s = self.b.ins().band_imm_s(s, 1);
            let s = self.b.ins().ishl_imm_u(s, 7);
            f = self.b.ins().bor(f, s);
        }
        if need & PF != 0 {
            let low = self.b.ins().band_imm_s(r, 0xFF);
            let n = self.b.ins().popcnt(low);
            let n = self.b.ins().band_imm_s(n, 1);
            let p = self.b.ins().bxor_imm_s(n, 1);
            let p = self.b.ins().ishl_imm_u(p, 2);
            f = self.b.ins().bor(f, p);
        }
        f
    }

    /// The flags of `need` set to `f`'s (the others kept).
    fn set_flags(&mut self, need: u32, f: Value) {
        if need == 0 {
            return;
        }
        let old = self.load(FLAGS);
        let old = self.b.ins().band_imm_s(old, !need as i32 as i64);
        let f = self.b.ins().band_imm_s(f, need as i64);
        let v = self.b.ins().bor(old, f);
        self.store(FLAGS, v);
    }

    fn flag(&mut self, flag: u32) -> Value {
        let f = self.load(FLAGS);
        let v = self.b.ins().ushr_imm_u(f, flag.trailing_zeros() as i64);
        self.b.ins().band_imm_s(v, 1)
    }

    /// A condition as 0 or 1.
    fn cond(&mut self, c: ConditionCode) -> Value {
        use ConditionCode as C;
        let (v, negate) = match c {
            C::o | C::no => (self.flag(OF), c == C::no),
            C::b | C::ae => (self.flag(CF), c == C::ae),
            C::e | C::ne => (self.flag(ZF), c == C::ne),
            C::s | C::ns => (self.flag(SF), c == C::ns),
            C::p | C::np => (self.flag(PF), c == C::np),
            C::be | C::a => {
                let (x, y) = (self.flag(CF), self.flag(ZF));
                (self.b.ins().bor(x, y), c == C::a)
            }
            C::l | C::ge => {
                let (x, y) = (self.flag(SF), self.flag(OF));
                (self.b.ins().bxor(x, y), c == C::ge)
            }
            C::le | C::g => {
                let (x, y, z) = (self.flag(SF), self.flag(OF), self.flag(ZF));
                let l = self.b.ins().bxor(x, y);
                (self.b.ins().bor(l, z), c == C::g)
            }
            C::None => panic!("jit: no condition"),
        };
        if negate { self.b.ins().bxor_imm_s(v, 1) } else { v }
    }

    /// `a + b + carry` (`size` bytes; `carry` 0 or 1), the flags of `need` set.
    fn add(&mut self, a: Value, b: Value, carry: Option<Value>, size: u32, need: u32) -> Value {
        let mut r = self.b.ins().iadd(a, b);
        if let Some(c) = carry {
            r = self.b.ins().iadd(r, c);
        }
        let r = if size == 4 { r } else { self.b.ins().band_imm_s(r, mask(size) as i64) };
        if need != 0 {
            let mut f = self.szp(r, size, need);
            if need & CF != 0 {
                let wide = |t: &mut Self, v: Value| t.b.ins().uextend(types::I64, v);
                let (wa, wb) = (wide(self, a), wide(self, b));
                let mut w = self.b.ins().iadd(wa, wb);
                if let Some(c) = carry {
                    let wc = wide(self, c);
                    w = self.b.ins().iadd(w, wc);
                }
                let c = self.b.ins().icmp_imm_s(IntCC::UnsignedGreaterThan, w, mask(size) as i64);
                let c = self.bit(c, CF);
                f = self.b.ins().bor(f, c);
            }
            if need & OF != 0 {
                let x = self.b.ins().bxor(a, r);
                let y = self.b.ins().bxor(b, r);
                let o = self.b.ins().band(x, y);
                let o = self.b.ins().ushr_imm_u(o, (size * 8 - 1) as i64);
                let o = self.b.ins().band_imm_s(o, 1);
                let o = self.b.ins().ishl_imm_u(o, 11);
                f = self.b.ins().bor(f, o);
            }
            if need & AF != 0 {
                let x = self.b.ins().bxor(a, b);
                let x = self.b.ins().bxor(x, r);
                let x = self.b.ins().band_imm_s(x, AF as i64);
                f = self.b.ins().bor(f, x);
            }
            self.set_flags(need, f);
        }
        r
    }

    /// `a - b - borrow`, the flags of `need` set.
    fn sub(&mut self, a: Value, b: Value, borrow: Option<Value>, size: u32, need: u32) -> Value {
        let mut r = self.b.ins().isub(a, b);
        if let Some(c) = borrow {
            r = self.b.ins().isub(r, c);
        }
        let r = if size == 4 { r } else { self.b.ins().band_imm_s(r, mask(size) as i64) };
        if need != 0 {
            let mut f = self.szp(r, size, need);
            if need & CF != 0 {
                let c = match borrow {
                    None => self.b.ins().icmp(IntCC::UnsignedLessThan, a, b),
                    Some(c) => {
                        let wa = self.b.ins().uextend(types::I64, a);
                        let wb = self.b.ins().uextend(types::I64, b);
                        let wc = self.b.ins().uextend(types::I64, c);
                        let wbc = self.b.ins().iadd(wb, wc);
                        self.b.ins().icmp(IntCC::UnsignedLessThan, wa, wbc)
                    }
                };
                let c = self.bit(c, CF);
                f = self.b.ins().bor(f, c);
            }
            if need & OF != 0 {
                let x = self.b.ins().bxor(a, b);
                let y = self.b.ins().bxor(a, r);
                let o = self.b.ins().band(x, y);
                let o = self.b.ins().ushr_imm_u(o, (size * 8 - 1) as i64);
                let o = self.b.ins().band_imm_s(o, 1);
                let o = self.b.ins().ishl_imm_u(o, 11);
                f = self.b.ins().bor(f, o);
            }
            if need & AF != 0 {
                let x = self.b.ins().bxor(a, b);
                let x = self.b.ins().bxor(x, r);
                let x = self.b.ins().band_imm_s(x, AF as i64);
                f = self.b.ins().bor(f, x);
            }
            self.set_flags(need, f);
        }
        r
    }

    // The block.

    fn block(&mut self, node: &Node) {
        let (ins, out) = (node.ins, node.out);
        // The flags each instruction must compute: read later before written.
        let mut need = vec![0u32; ins.len()];
        let mut live = out | (ALL & !ARITH);
        // The x87 stretches' plans (where they start); one's start may
        // leave the block for the interpreter: every flag computed there.
        let mut plans = vec![None; ins.len()];
        let mut stretch = false;
        for (k, i) in ins.iter().enumerate() {
            if x87(i).is_some() {
                if !stretch {
                    plans[k] = plan(&ins[k..]);
                    stretch = true;
                }
            } else if !translated(i) {
                stretch = false;
            }
        }
        for (k, i) in ins.iter().enumerate().rev() {
            match flags_of(i) {
                Some((r, w)) => {
                    need[k] = live & w;
                    live = live & !w | r;
                }
                None => live = ALL,
            }
            if plans[k].is_some() {
                live = ALL;
            }
        }
        for (k, i) in ins.iter().enumerate() {
            let next = i.next_ip32();
            if self.checked {
                // (An x87 stretch's start first: it may leave the block.)
                if let Some(plan) = plans[k].take() {
                    self.x87_begin(plan, i.ip32());
                }
                self.check(i);
            }
            if let Some(x) = x87(i) {
                if let Some(plan) = plans[k] {
                    self.x87_begin(plan, i.ip32());
                }
                if self.fpu.is_some() {
                    self.x87_virtual(i, x);
                } else {
                    self.x87(i, x);
                }
                if k + 1 == ins.len() {
                    let n = self.iconst(next);
                    let c = self.cell(next);
                    self.exit(n, c);
                }
                continue;
            }
            if !translated(i) {
                self.interpret(i, i.flow_control() != FlowControl::Next || k + 1 == ins.len());
                continue;
            }
            if k + 1 == ins.len() && node.next.iter().any(Option::is_some) && (i.is_jcc_short_or_near() || i.mnemonic() == Mnemonic::Jmp) {
                return self.branch(i, node);
            }
            if k + 1 == ins.len() && let Some(child) = &node.next[0] {
                if i.mnemonic() == Mnemonic::Call {
                    let n = self.iconst(next);
                    self.push(n);
                    return self.go_on(child);
                }
                if i.mnemonic() == Mnemonic::Ret {
                    return self.ret_to(i, child);
                }
            }
            if self.one(i, need[k]) {
                return;
            }
            if k + 1 == ins.len() {
                if let Some(child) = &node.next[1] {
                    return self.go_on(child);
                }
                let n = self.iconst(next);
                let c = self.cell(next);
                self.exit(n, c);
            }
        }
    }

    /// `i`'s access to memory looked at first ([`super::check_faults`]): its
    /// page mapped (a byte's load and a branch), or the state put back and
    /// the guest's exception raised, the block left; not one anybody
    /// wants: on, to the host's own fault. Its first byte's page only: one
    /// running into an unmapped page is the host's fault. The stack's
    /// (ESP's) and the TEB's aren't looked at.
    fn check(&mut self, i: &'static Instruction) {
        use Mnemonic as M;
        if matches!(i.mnemonic(), M::Lea | M::Nop | M::Prefetchnta | M::Prefetcht0 | M::Prefetcht1 | M::Prefetcht2 | M::Prefetchw) {
            return;
        }
        let of = |k: OpKind| (0..i.op_count()).any(|n| i.op_kind(n) == k);
        let ins = i as *const Instruction as i64;
        let bad = if of(OpKind::Memory) {
            let (base, index) = (i.memory_base(), i.memory_index());
            let fixed = base == Register::None && index == Register::None;
            if i.memory_segment() == Register::FS || base == Register::ESP && index == Register::None || fixed && super::is_mapped(i.memory_displacement32()) {
                return;
            }
            let a = self.address(i);
            let pages = self.b.ins().iconst(self.ptr, super::MAPPED_PAGES.as_ptr() as usize as i64);
            let page = self.b.ins().ushr_imm_u(a, 12);
            let page = self.b.ins().uextend(self.ptr, page);
            let at = self.b.ins().iadd(pages, page);
            let is = self.b.ins().uload8(types::I32, MemFlagsData::trusted(), at, 0);
            self.b.ins().icmp_imm_s(IntCC::Equal, is, 0)
        } else if of(OpKind::MemoryESEDI) || of(OpKind::MemorySegESI) {
            // (A search counted whole here: `memory_fault` looks at its start
            // alone and has it go on.)
            let args = [self.b.ins().iconst(self.ptr, ins), self.load(6), self.load(7), self.load(1), self.flag(DF)];
            let r = self.call_for(bad_string as *const (), &args);
            self.b.ins().icmp_imm_s(IntCC::NotEqual, r, 0)
        } else {
            return;
        };
        let (cold, on) = (self.b.create_block(), self.b.create_block());
        self.b.ins().brif(bad, cold, &[], on, &[]);
        self.b.set_cold_block(cold);
        self.b.switch_to_block(cold);
        let state = (self.loaded, self.dirty, self.fpu.clone());
        self.spill();
        let eip = self.iconst(i.ip32());
        self.set_eip(eip);
        let st_ = self.b.ins().get_pinned_reg(self.ptr);
        let p = self.b.ins().iconst(self.ptr, ins);
        let raised = self.call_for(memory_fault_one as *const (), &[st_, p]);
        let leave = self.b.create_block();
        self.b.ins().brif(raised, leave, &[], on, &[]);
        self.b.switch_to_block(leave);
        self.leave();
        (self.loaded, self.dirty, self.fpu) = state;
        self.b.switch_to_block(on);
    }

    /// A call of a function of the host's giving a u32, with `args` alone.
    fn call_for(&mut self, f: *const (), args: &[Value]) -> Value {
        let mut sig = Signature::new(self.host);
        for &a in args {
            let t = self.b.func.dfg.value_type(a);
            sig.params.push(AbiParam::new(t));
        }
        sig.returns.push(AbiParam::new(types::I32));
        let sig = self.b.import_signature(sig);
        let f = self.b.ins().iconst(self.ptr, f as usize as i64);
        let call = self.b.ins().call_indirect(sig, f, args);
        self.b.inst_results(call)[0]
    }

    /// A region's jump (the last instruction of `node`'s block) to the
    /// blocks compiled in after it; where one isn't, the block left there.
    fn branch(&mut self, i: &Instruction, node: &Node) {
        if i.mnemonic() == Mnemonic::Jmp {
            return self.go_on(node.next[0].as_deref().expect("a jump's block"));
        }
        // An x87 stretch written back first: the two ways can't share its
        // variables' state as this translation keeps it.
        if self.fpu.is_some() {
            self.x87_flush();
            self.fpu = None;
        }
        let c = self.cond(i.condition_code());
        let (taken, not) = (self.b.create_block(), self.b.create_block());
        self.b.ins().brif(c, taken, &[], not, &[]);
        let state = (self.loaded, self.dirty);
        for (k, (blk, to)) in [(taken, i.near_branch32()), (not, i.next_ip32())].into_iter().enumerate() {
            self.b.switch_to_block(blk);
            (self.loaded, self.dirty) = state;
            match &node.next[k] {
                Some(child) => {
                    let child: &Node = child;
                    self.block(child);
                }
                None => {
                    let n = self.iconst(to);
                    let cell = self.cell(to);
                    self.exit(n, cell);
                }
            }
        }
    }

    /// A return expected to `child`'s block (a call compiled in before):
    /// there if it is, else the block left as a return leaves.
    fn ret_to(&mut self, i: &Instruction, child: &Node) {
        if self.fpu.is_some() {
            self.x87_flush();
            self.fpu = None;
        }
        let t = self.pop();
        if i.op_count() == 1 {
            let sp = self.load(4);
            let sp = self.b.ins().iadd_imm_s(sp, i.immediate(0) as i64);
            self.store(4, sp);
        }
        let back = child.ins[0].ip32();
        let hit = self.b.ins().icmp_imm_s(IntCC::Equal, t, back as i32 as i64);
        let (there, elsewhere) = (self.b.create_block(), self.b.create_block());
        self.b.ins().brif(hit, there, &[], elsewhere, &[]);
        let state = (self.loaded, self.dirty);
        self.b.switch_to_block(elsewhere);
        self.exit(t, None);
        (self.loaded, self.dirty) = state;
        self.b.switch_to_block(there);
        self.block(child);
    }

    /// On to a block compiled in after this one: a jump of the host's (the
    /// registers where they are; an x87 stretch's written back).
    fn go_on(&mut self, child: &Node) {
        if self.fpu.is_some() {
            self.x87_flush();
            self.fpu = None;
        }
        let blk = self.b.create_block();
        self.b.ins().jump(blk, &[]);
        self.b.switch_to_block(blk);
        self.block(child);
    }

    /// The interpreter's instruction; then the block left if it went
    /// elsewhere (or always, `last`).
    fn interpret(&mut self, i: &'static Instruction, last: bool) {
        self.spill();
        let next = self.iconst(i.next_ip32());
        self.set_eip(next);
        let mut sig = Signature::new(self.host);
        sig.params.push(AbiParam::new(self.ptr));
        sig.params.push(AbiParam::new(self.ptr));
        let sig = self.b.import_signature(sig);
        let f = self.b.ins().iconst(self.ptr, interpreter(i) as *const () as usize as i64);
        let p = self.b.ins().iconst(self.ptr, i as *const Instruction as i64);
        let st_ = self.b.ins().get_pinned_reg(self.ptr);
        self.b.ins().call_indirect(sig, f, &[st_, p]);
        self.loaded = [false; 9];
        self.dirty = [false; 9];
        if last {
            return self.leave();
        }
        let st_ = self.b.ins().get_pinned_reg(self.ptr);
        let eip = self.b.ins().load(types::I32, MemFlagsData::trusted(), st_, off_eip());
        let away = self.b.ins().icmp(IntCC::NotEqual, eip, next);
        let (leave, cont) = (self.b.create_block(), self.b.create_block());
        self.b.ins().brif(away, leave, &[], cont, &[]);
        self.b.switch_to_block(leave);
        self.leave();
        self.b.switch_to_block(cont);
    }

    /// A call of an x87 operation (`f`) with the state and `args` (their
    /// types as given).
    fn call(&mut self, f: *const (), args: &[Value]) {
        let mut sig = Signature::new(self.host);
        sig.params.push(AbiParam::new(self.ptr));
        for &a in args {
            let t = self.b.func.dfg.value_type(a);
            sig.params.push(AbiParam::new(t));
        }
        let sig = self.b.import_signature(sig);
        let f = self.b.ins().iconst(self.ptr, f as usize as i64);
        let st_ = self.b.ins().get_pinned_reg(self.ptr);
        let mut all = vec![st_];
        all.extend_from_slice(args);
        self.b.ins().call_indirect(sig, f, &all);
    }

    fn real(&mut self, ins: &Instruction, r: Real) -> Value {
        let a = self.address(ins);
        let p = self.host(a);
        match r {
            Real::F32 => {
                let v = self.b.ins().load(types::F32, MemFlagsData::new(), p, 0);
                self.b.ins().fpromote(types::F64, v)
            }
            Real::F64 => self.b.ins().load(types::F64, MemFlagsData::new(), p, 0),
            Real::I16 => {
                let v = self.b.ins().sload16(types::I32, MemFlagsData::new(), p, 0);
                self.b.ins().fcvt_from_sint(types::F64, v)
            }
            Real::I32 => {
                let v = self.b.ins().load(types::I32, MemFlagsData::new(), p, 0);
                self.b.ins().fcvt_from_sint(types::F64, v)
            }
        }
    }

    // The x87 in compiled code: its registers read and written where they
    // are (the state), each instruction done in place when it can't fault
    // and rounds to nearest (the usual), else by the interpreter's function.

    fn fpu_at(&self, off: usize) -> i32 {
        (std::mem::offset_of!(State, fpu) + off) as i32
    }

    fn fpu_load(&mut self, t: types::Type, off: usize) -> Value {
        let off = self.fpu_at(off);
        let st_ = self.b.ins().get_pinned_reg(self.ptr);
        self.b.ins().load(t, MemFlagsData::trusted(), st_, off)
    }

    /// TOP and the empty registers' bits.
    fn x87_stack(&mut self) -> (Value, Value) {
        let top = self.fpu_load(types::I32, fpu::OFF_TOP);
        let off = self.fpu_at(fpu::OFF_EMPTY);
        let st_ = self.b.ins().get_pinned_reg(self.ptr);
        let empty = self.b.ins().uload8(types::I32, MemFlagsData::trusted(), st_, off);
        (top, empty)
    }

    /// ST(i)'s physical register.
    fn phys(&mut self, top: Value, i: u32) -> Value {
        let p = self.b.ins().iadd_imm_s(top, i as i64);
        self.b.ins().band_imm_s(p, 7)
    }

    /// Whether physical register `p` is empty (1) or not (0).
    fn empty_bit(&mut self, empty: Value, p: Value) -> Value {
        let e = self.b.ins().ushr(empty, p);
        self.b.ins().band_imm_s(e, 1)
    }

    fn full(&mut self, empty: Value, p: Value) -> Value {
        let e = self.empty_bit(empty, p);
        self.b.ins().icmp_imm_s(IntCC::Equal, e, 0)
    }

    fn st_addr(&mut self, p: Value) -> Value {
        let p = self.b.ins().uextend(self.ptr, p);
        let p = self.b.ins().ishl_imm_u(p, 3);
        let st_ = self.b.ins().get_pinned_reg(self.ptr);
        self.b.ins().iadd(st_, p)
    }

    fn st_load(&mut self, p: Value) -> Value {
        let a = self.st_addr(p);
        let off = self.fpu_at(fpu::OFF_ST);
        self.b.ins().load(types::F64, MemFlagsData::trusted(), a, off)
    }

    /// Physical register `p` set to `v`, made not empty (`empty` updated).
    fn st_store(&mut self, p: Value, v: Value, empty: Value) -> Value {
        let a = self.st_addr(p);
        let off = self.fpu_at(fpu::OFF_ST);
        self.b.ins().store(MemFlagsData::trusted(), v, a, off);
        let one = self.iconst(1);
        let bit = self.b.ins().ishl(one, p);
        let bit = self.b.ins().bnot(bit);
        self.b.ins().band(empty, bit)
    }

    /// `n` pops: their registers made empty, TOP moved; both stored.
    fn x87_put(&mut self, top: Value, empty: Value, pops: u32) {
        let mut empty = empty;
        for k in 0..pops {
            let p = self.phys(top, k);
            let one = self.iconst(1);
            let bit = self.b.ins().ishl(one, p);
            empty = self.b.ins().bor(empty, bit);
        }
        let top = self.phys(top, pops);
        let off = self.fpu_at(fpu::OFF_TOP);
        let st_ = self.b.ins().get_pinned_reg(self.ptr);
        self.b.ins().store(MemFlagsData::trusted(), top, st_, off);
        let off = self.fpu_at(fpu::OFF_EMPTY);
        let st_ = self.b.ins().get_pinned_reg(self.ptr);
        self.b.ins().istore8(MemFlagsData::trusted(), empty, st_, off);
    }

    fn and(&mut self, a: Value, b: Value) -> Value {
        self.b.ins().band(a, b)
    }

    /// The control word rounding to nearest; its precision 24 bits.
    fn x87_control(&mut self) -> (Value, Value) {
        let cw = self.fpu_load(types::I16, fpu::OFF_CW);
        let cw = self.b.ins().uextend(types::I32, cw);
        let rc = self.b.ins().band_imm_s(cw, 0xC00);
        let nearest = self.b.ins().icmp_imm_s(IntCC::Equal, rc, 0);
        let pc = self.b.ins().band_imm_s(cw, 0x300);
        let single = self.b.ins().icmp_imm_s(IntCC::Equal, pc, 0);
        (nearest, single)
    }

    /// Whether a double's mantissa fits in 24 bits.
    fn fits(&mut self, v: Value) -> Value {
        let bits = self.b.ins().bitcast(types::I64, MemFlagsData::new(), v);
        let low = self.b.ins().band_imm_s(bits, (1 << 29) - 1);
        self.b.ins().icmp_imm_s(IntCC::Equal, low, 0)
    }

    /// `a op b` ([`fpu::arith_number`]) as the x87 gives it, rounding to
    /// nearest (`fpu.rs`'s `arith`'s short way): the result and whether
    /// it's that (else the interpreter's function is called).
    fn x87_arith(&mut self, op: u32, a: Value, b: Value, control: Option<(Value, Value)>) -> (Value, Value) {
        let (nearest, single) = match control {
            Some(c) => c,
            None => self.x87_control(),
        };
        let (x, y) = if op == 2 || op == 5 { (b, a) } else { (a, b) };
        let r = match op {
            0 => self.b.ins().fadd(x, y),
            1 | 2 => self.b.ins().fsub(x, y),
            3 => self.b.ins().fmul(x, y),
            _ => self.b.ins().fdiv(x, y),
        };
        // At 24 bits: the operands of 24 bits, the result a float's normal
        // range (or 0) as the float rounding gives it (its least aside: a
        // value just below it has a bit less as a float).
        let (fa, fb) = (self.fits(a), self.fits(b));
        let both = self.and(fa, fb);
        let f = self.b.ins().fdemote(types::F32, r);
        let r24 = self.b.ins().fpromote(types::F64, f);
        let m = self.b.ins().fabs(r24);
        let low = self.b.ins().f64const(f32::MIN_POSITIVE as f64);
        let high = self.b.ins().f64const(f32::MAX as f64);
        let above = self.b.ins().fcmp(FloatCC::GreaterThan, m, low);
        let below = self.b.ins().fcmp(FloatCC::LessThanOrEqual, m, high);
        let normal = self.and(above, below);
        let zero = self.b.ins().f64const(0.0);
        let zero = self.b.ins().fcmp(FloatCC::Equal, r, zero);
        let range = self.b.ins().bor(normal, zero);
        let ok24 = self.and(both, range);
        let one = self.b.ins().iconst(types::I8, 1);
        let ok = self.b.ins().select(single, ok24, one);
        let ok = self.and(ok, nearest);
        let r = self.b.ins().select(single, r24, r);
        (r, ok)
    }

    /// The condition bits of ST(0) compared with `b`, in the status word.
    fn x87_compare(&mut self, a: Value, b: Value) {
        let uno = self.b.ins().fcmp(FloatCC::Unordered, a, b);
        let gt = self.b.ins().fcmp(FloatCC::GreaterThan, a, b);
        let lt = self.b.ins().fcmp(FloatCC::LessThan, a, b);
        let (c0, c3, c320) = (self.iconst(fpu::C0 as u32), self.iconst(fpu::C3 as u32), self.iconst((fpu::C3 | fpu::C2 | fpu::C0) as u32));
        let zero = self.iconst(0);
        let c = self.b.ins().select(lt, c0, c3);
        let c = self.b.ins().select(gt, zero, c);
        let c = self.b.ins().select(uno, c320, c);
        let sw = self.fpu_load(types::I16, fpu::OFF_SW);
        let sw = self.b.ins().uextend(types::I32, sw);
        let sw = self.b.ins().band_imm_s(sw, !((fpu::C3 | fpu::C2 | fpu::C1 | fpu::C0) as i64));
        let sw = self.b.ins().bor(sw, c);
        let off = self.fpu_at(fpu::OFF_SW);
        let st_ = self.b.ins().get_pinned_reg(self.ptr);
        self.b.ins().istore16(MemFlagsData::trusted(), sw, st_, off);
    }

    /// Two ways on `ok`: the first switched to, the second (the
    /// interpreter's function) and the join given.
    fn guarded(&mut self, ok: Value) -> (cranelift_codegen::ir::Block, cranelift_codegen::ir::Block) {
        let (fast, slow, done) = (self.b.create_block(), self.b.create_block(), self.b.create_block());
        self.b.ins().brif(ok, fast, &[], slow, &[]);
        self.b.switch_to_block(fast);
        (slow, done)
    }

    /// The slow way (`call` of `f` with `args`, values made before the
    /// two ways or numbers), then the join.
    fn slow(&mut self, (slow, done): (cranelift_codegen::ir::Block, cranelift_codegen::ir::Block), f: *const (), args: &[Arg]) {
        self.b.ins().jump(done, &[]);
        self.b.switch_to_block(slow);
        let args: Vec<Value> = args
            .iter()
            .map(|&a| match a {
                Arg::V(v) => v,
                Arg::K(k) => self.iconst(k),
            })
            .collect();
        self.call(f, &args);
        self.b.ins().jump(done, &[]);
        self.b.switch_to_block(done);
    }

    /// A push of `v` (the register below TOP empty), or `f` called.
    fn x87_push(&mut self, v: Value, f: *const (), args: &[Arg], also: Option<Value>) {
        let (top, empty) = self.x87_stack();
        let p = self.phys(top, 7);
        let free = self.empty_bit(empty, p);
        let free = self.b.ins().icmp_imm_s(IntCC::NotEqual, free, 0);
        let ok = if let Some(o) = also { self.and(free, o) } else { free };
        let ways = self.guarded(ok);
        let empty = self.st_store(p, v, empty);
        self.x87_put(p, empty, 0);
        self.slow(ways, f, args);
    }

    /// `m`'s bits (registers relative to TOP) made physical: rotated left
    /// by `top` in a byte.
    fn rot8(&mut self, m: u8, top: Value) -> Value {
        let k = self.iconst(m as u32);
        let left = self.b.ins().ishl(k, top);
        let eight = self.iconst(8);
        let back = self.b.ins().isub(eight, top);
        let right = self.b.ins().ushr(k, back);
        let v = self.b.ins().bor(left, right);
        self.b.ins().band_imm_s(v, 0xFF)
    }

    /// An x87 stretch begun (at `eip`): its registers checked as its plan
    /// needs them and the control as it rounds, else the block left for
    /// the interpreter (2 returned: the run loop interprets from there).
    fn x87_begin(&mut self, plan: Plan, eip: u32) {
        let (top, empty) = self.x87_stack();
        let full = self.rot8(plan.full, top);
        let free = self.rot8(plan.empty, top);
        let a = self.b.ins().band(empty, full);
        let ok = self.b.ins().icmp_imm_s(IntCC::Equal, a, 0);
        let b = self.b.ins().band(empty, free);
        let ok2 = self.b.ins().icmp(IntCC::Equal, b, free);
        let mut ok = self.and(ok, ok2);
        let control = plan.rounds.then(|| self.x87_control());
        if let Some((nearest, _)) = control {
            ok = self.and(ok, nearest);
        }
        let (go, back) = (self.b.create_block(), self.b.create_block());
        self.b.ins().brif(ok, go, &[], back, &[]);
        self.b.switch_to_block(back);
        self.spill();
        let at = self.iconst(eip);
        self.set_eip(at);
        let zero = self.b.ins().iconst(self.ptr, 0);
        let st_ = self.b.ins().get_pinned_reg(self.ptr);
        self.b.ins().store(MemFlagsData::trusted(), zero, st_, off_link());
        let two = self.b.ins().iconst(types::I32, 2);
        self.b.ins().return_(&[two]);
        self.b.switch_to_block(go);
        let vars = std::array::from_fn(|_| self.b.declare_var(types::F64));
        self.fpu = Some(Virt { top, empty, control, d: 0, plan, kind: [Reg87::Same; 8], vars, loaded: [false; 8], dirty: [false; 8] });
    }

    fn virt(&mut self) -> &mut Virt {
        self.fpu.as_mut().expect("an x87 stretch")
    }

    /// ST(i)'s register in the stretch (relative to its start's TOP).
    fn slot(&mut self, i: u32) -> usize {
        ((self.virt().d + i as i32) & 7) as usize
    }

    /// Relative register `q`'s physical one.
    fn phys_of(&mut self, q: usize) -> Value {
        let top = self.virt().top;
        self.phys(top, q as u32)
    }

    /// Relative register `q`'s value (read from the state the first time).
    fn get87(&mut self, q: usize) -> Value {
        if !self.virt().loaded[q] {
            let p = self.phys_of(q);
            let v = self.st_load(p);
            let var = self.virt().vars[q];
            self.b.def_var(var, v);
            self.virt().loaded[q] = true;
        }
        let var = self.virt().vars[q];
        self.b.use_var(var)
    }

    /// Relative register `q` set to `v`.
    fn put87(&mut self, q: usize, v: Value) {
        let var = self.virt().vars[q];
        self.b.def_var(var, v);
        let f = self.virt();
        f.loaded[q] = true;
        f.dirty[q] = true;
        f.kind[q] = Reg87::Full;
    }

    fn push87(&mut self, v: Value) {
        self.virt().d -= 1;
        let q = self.slot(0);
        self.put87(q, v);
    }

    /// A pop: ST(0) empty (its value stays, as the x87's does).
    fn pop87(&mut self, n: u32) {
        for _ in 0..n {
            let q = self.slot(0);
            let f = self.virt();
            f.kind[q] = Reg87::Empty;
            f.d += 1;
        }
    }

    /// The stretch's registers put in the state as they are now: the
    /// values set, TOP, the empty bits.
    fn x87_flush(&mut self) {
        for q in 0..8 {
            if self.virt().dirty[q] {
                let var = self.virt().vars[q];
                let v = self.b.use_var(var);
                let p = self.phys_of(q);
                let a = self.st_addr(p);
                let off = self.fpu_at(fpu::OFF_ST);
                self.b.ins().store(MemFlagsData::trusted(), v, a, off);
            }
        }
        // TOP and the empty bits written even when they're the stretch's
        // start's: a flush before (an arithmetic's slow way) may have put
        // others there.
        let f = self.fpu.as_ref().unwrap();
        let (top, empty, d, plan, kind) = (f.top, f.empty, f.d, f.plan, f.kind);
        let t = self.b.ins().iadd_imm_s(top, d as i64);
        let t = self.b.ins().band_imm_s(t, 7);
        let off = self.fpu_at(fpu::OFF_TOP);
        let st_ = self.b.ins().get_pinned_reg(self.ptr);
        self.b.ins().store(MemFlagsData::trusted(), t, st_, off);
        let (mut set, mut clear) = (0u8, 0u8);
        for (q, k) in kind.iter().enumerate() {
            match k {
                Reg87::Full if plan.full & (1 << q) == 0 => clear |= 1 << q,
                Reg87::Empty if plan.empty & (1 << q) == 0 => set |= 1 << q,
                _ => {}
            }
        }
        let c = self.rot8(clear, top);
        let c = self.b.ins().bnot(c);
        let e = self.b.ins().band(empty, c);
        let st = self.rot8(set, top);
        let e = self.b.ins().bor(e, st);
        let off = self.fpu_at(fpu::OFF_EMPTY);
        let st_ = self.b.ins().get_pinned_reg(self.ptr);
        self.b.ins().istore8(MemFlagsData::trusted(), e, st_, off);
    }

    /// An x87 arithmetic's result put in relative register `q`, or (not
    /// `ok`) the interpreter's function `f` called on the state (the
    /// stretch put there first) and `q` read again.
    fn arith87(&mut self, q: usize, v: Value, ok: Value, f: *const (), args: &[Arg]) {
        let (fast, slow, done) = (self.b.create_block(), self.b.create_block(), self.b.create_block());
        self.b.ins().brif(ok, fast, &[], slow, &[]);
        self.b.switch_to_block(fast);
        let var = self.virt().vars[q];
        self.b.def_var(var, v);
        self.b.ins().jump(done, &[]);
        self.b.switch_to_block(slow);
        self.x87_flush();
        let args: Vec<Value> = args
            .iter()
            .map(|&a| match a {
                Arg::V(v) => v,
                Arg::K(k) => self.iconst(k),
            })
            .collect();
        self.call(f, &args);
        let p = self.phys_of(q);
        let r = self.st_load(p);
        self.b.def_var(var, r);
        self.b.ins().jump(done, &[]);
        self.b.switch_to_block(done);
        let f = self.virt();
        f.loaded[q] = true;
        f.dirty[q] = true;
        f.kind[q] = Reg87::Full;
    }

    /// An x87 instruction of a stretch, on its variables.
    fn x87_virtual(&mut self, ins: &Instruction, x: X87) {
        match x {
            X87::Load(r) => {
                let v = self.real(ins, r);
                self.push87(v);
            }
            X87::LoadSt(i) => {
                let q = self.slot(i);
                let v = self.get87(q);
                self.push87(v);
            }
            X87::LoadConst(v) => {
                let v = self.b.ins().f64const(v);
                self.push87(v);
            }
            X87::Store(r, pop) => {
                let a = self.address(ins);
                let q = self.slot(0);
                let v = self.get87(q);
                if matches!(r, Real::F32) {
                    let f = self.b.ins().fdemote(types::F32, v);
                    let bits = self.b.ins().bitcast(types::I32, MemFlagsData::new(), f);
                    self.write(a, 4, bits);
                } else {
                    // A signaling NaN stored quiet.
                    let bits = self.b.ins().bitcast(types::I64, MemFlagsData::new(), v);
                    let quiet = self.b.ins().bor_imm_s(bits, 1 << 51);
                    let nan = self.b.ins().fcmp(FloatCC::Unordered, v, v);
                    let bits = self.b.ins().select(nan, quiet, bits);
                    self.write(a, 8, bits);
                }
                self.pop87(pop as u32);
            }
            X87::StoreSt(i, pop) => {
                let q = self.slot(0);
                let v = self.get87(q);
                let qi = self.slot(i);
                self.put87(qi, v);
                self.pop87(pop as u32);
            }
            X87::Arith(op, r) => {
                let b = self.real(ins, r);
                let q = self.slot(0);
                let a = self.get87(q);
                let control = self.virt().control;
                let (v, ok) = self.x87_arith(op, a, b, control);
                self.arith87(q, v, ok, x87_arith as *const (), &[Arg::K(op), Arg::K(0), Arg::V(b), Arg::K(0)]);
            }
            X87::ArithSt(op, d, i, pop) => {
                let (qd, qi) = (self.slot(d), self.slot(i));
                let (a, b) = (self.get87(qd), self.get87(qi));
                let control = self.virt().control;
                let (v, ok) = self.x87_arith(op, a, b, control);
                self.arith87(qd, v, ok, x87_arith_st as *const (), &[Arg::K(op), Arg::K(d), Arg::K(i), Arg::K(0)]);
                self.pop87(pop as u32);
            }
            X87::Compare(_, pops) | X87::CompareSt(_, pops) | X87::CompareZero(pops) => {
                let q = self.slot(0);
                let a = self.get87(q);
                let b = match x {
                    X87::Compare(r, _) => self.real(ins, r),
                    X87::CompareSt(i, _) => {
                        let qi = self.slot(i);
                        self.get87(qi)
                    }
                    _ => self.b.ins().f64const(0.0),
                };
                self.x87_compare(a, b);
                self.pop87(pops);
            }
            X87::Exchange(i) => {
                let (q0, qi) = (self.slot(0), self.slot(i));
                let (a, b) = (self.get87(q0), self.get87(qi));
                self.put87(q0, b);
                self.put87(qi, a);
            }
            X87::Sign(abs) => {
                let q = self.slot(0);
                let v = self.get87(q);
                let v = if abs { self.b.ins().fabs(v) } else { self.b.ins().fneg(v) };
                self.put87(q, v);
            }
            X87::Status => {
                let f = self.virt();
                let (top, d) = (f.top, f.d);
                let t = self.b.ins().iadd_imm_s(top, d as i64);
                let t = self.b.ins().band_imm_s(t, 7);
                let sw = self.fpu_load(types::I16, fpu::OFF_SW);
                let sw = self.b.ins().uextend(types::I32, sw);
                let sw = self.b.ins().band_imm_s(sw, !0x3800);
                let t = self.b.ins().ishl_imm_u(t, 11);
                let v = self.b.ins().bor(sw, t);
                self.put(Opnd::Reg(0, 2), 2, v);
            }
        }
    }

    /// An x87 instruction: done in place, else its operands made ready and
    /// its operation called (the general registers aren't the x87's: they
    /// stay in variables).
    fn x87(&mut self, ins: &Instruction, x: X87) {
        match x {
            X87::Load(r) => {
                let v = self.real(ins, r);
                self.x87_push(v, x87_push as *const (), &[Arg::V(v)], None);
            }
            X87::LoadSt(i) => {
                let (top, empty) = self.x87_stack();
                let p = self.phys(top, i);
                let ok = self.full(empty, p);
                let v = self.st_load(p);
                self.x87_push(v, x87_load_st as *const (), &[Arg::K(i)], Some(ok));
            }
            X87::LoadConst(v) => {
                let v = self.b.ins().f64const(v);
                self.x87_push(v, x87_push as *const (), &[Arg::V(v)], None);
            }
            X87::Store(r, pop) => {
                let a = self.address(ins);
                let (top, empty) = self.x87_stack();
                let p = self.phys(top, 0);
                let mut ok = self.full(empty, p);
                let f32 = matches!(r, Real::F32);
                if f32 {
                    let (nearest, _) = self.x87_control();
                    ok = self.and(ok, nearest);
                }
                let ways = self.guarded(ok);
                let v = self.st_load(p);
                if f32 {
                    let f = self.b.ins().fdemote(types::F32, v);
                    let bits = self.b.ins().bitcast(types::I32, MemFlagsData::new(), f);
                    self.write(a, 4, bits);
                } else {
                    // A signaling NaN stored quiet.
                    let bits = self.b.ins().bitcast(types::I64, MemFlagsData::new(), v);
                    let quiet = self.b.ins().bor_imm_s(bits, 1 << 51);
                    let nan = self.b.ins().fcmp(FloatCC::Unordered, v, v);
                    let bits = self.b.ins().select(nan, quiet, bits);
                    self.write(a, 8, bits);
                }
                if pop {
                    self.x87_put(top, empty, 1);
                }
                let f = if f32 { x87_store_f32 as *const () } else { x87_store_f64 as *const () };
                self.slow(ways, f, &[Arg::V(a), Arg::K(pop as u32)]);
            }
            X87::StoreSt(i, pop) => {
                let (top, empty) = self.x87_stack();
                let p0 = self.phys(top, 0);
                let ok = self.full(empty, p0);
                let ways = self.guarded(ok);
                let v = self.st_load(p0);
                let p = self.phys(top, i);
                let empty2 = self.st_store(p, v, empty);
                self.x87_put(top, empty2, pop as u32);
                self.slow(ways, x87_store_st as *const (), &[Arg::K(i), Arg::K(pop as u32)]);
            }
            X87::Arith(op, r) => {
                let b = self.real(ins, r);
                let (top, empty) = self.x87_stack();
                let p = self.phys(top, 0);
                let full = self.full(empty, p);
                let a = self.st_load(p);
                let (v, ok) = self.x87_arith(op, a, b, None);
                let ok = self.and(ok, full);
                let ways = self.guarded(ok);
                self.st_store(p, v, empty);
                self.slow(ways, x87_arith as *const (), &[Arg::K(op), Arg::K(0), Arg::V(b), Arg::K(0)]);
            }
            X87::ArithSt(op, d, i, pop) => {
                let (top, empty) = self.x87_stack();
                let (pd, pi) = (self.phys(top, d), self.phys(top, i));
                let (fd, fi) = (self.full(empty, pd), self.full(empty, pi));
                let (a, b) = (self.st_load(pd), self.st_load(pi));
                let (v, ok) = self.x87_arith(op, a, b, None);
                let ok = self.and(ok, fd);
                let ok = self.and(ok, fi);
                let ways = self.guarded(ok);
                let empty2 = self.st_store(pd, v, empty);
                if pop {
                    self.x87_put(top, empty2, 1);
                }
                self.slow(ways, x87_arith_st as *const (), &[Arg::K(op), Arg::K(d), Arg::K(i), Arg::K(pop as u32)]);
            }
            X87::Compare(_, pops) | X87::CompareSt(_, pops) | X87::CompareZero(pops) => {
                let (top, empty) = self.x87_stack();
                let p = self.phys(top, 0);
                let mut ok = self.full(empty, p);
                let a = self.st_load(p);
                let b = match x {
                    X87::Compare(r, _) => self.real(ins, r),
                    X87::CompareSt(i, _) => {
                        let pi = self.phys(top, i);
                        let fi = self.full(empty, pi);
                        ok = self.and(ok, fi);
                        self.st_load(pi)
                    }
                    _ => self.b.ins().f64const(0.0),
                };
                let ways = self.guarded(ok);
                self.x87_compare(a, b);
                if pops > 0 {
                    self.x87_put(top, empty, pops);
                }
                match x {
                    X87::CompareSt(i, _) => self.slow(ways, x87_compare_st as *const (), &[Arg::K(i), Arg::K(pops)]),
                    _ => self.slow(ways, x87_compare as *const (), &[Arg::V(b), Arg::K(pops)]),
                }
            }
            X87::Exchange(i) => {
                let (top, empty) = self.x87_stack();
                let (p0, pi) = (self.phys(top, 0), self.phys(top, i));
                let (f0, fi) = (self.full(empty, p0), self.full(empty, pi));
                let ok = self.and(f0, fi);
                let (a, b) = (self.st_load(p0), self.st_load(pi));
                let ways = self.guarded(ok);
                self.st_store(p0, b, empty);
                self.st_store(pi, a, empty);
                self.slow(ways, x87_exchange as *const (), &[Arg::K(i)]);
            }
            X87::Sign(abs) => {
                let (top, empty) = self.x87_stack();
                let p = self.phys(top, 0);
                let ok = self.full(empty, p);
                let v = self.st_load(p);
                let ways = self.guarded(ok);
                let v = if abs { self.b.ins().fabs(v) } else { self.b.ins().fneg(v) };
                self.st_store(p, v, empty);
                self.slow(ways, x87_sign as *const (), &[Arg::K(abs as u32)]);
            }
            X87::Status => {
                let (top, _) = self.x87_stack();
                let sw = self.fpu_load(types::I16, fpu::OFF_SW);
                let sw = self.b.ins().uextend(types::I32, sw);
                let sw = self.b.ins().band_imm_s(sw, !0x3800);
                let top = self.b.ins().ishl_imm_u(top, 11);
                let v = self.b.ins().bor(sw, top);
                self.put(Opnd::Reg(0, 2), 2, v);
            }
        }
    }

    /// A translated instruction (its flags of `need` computed); whether it
    /// left the block.
    fn one(&mut self, ins: &'static Instruction, need: u32) -> bool {
        use Mnemonic as M;
        let m = ins.mnemonic();
        let next = ins.next_ip32();
        if sse::translated(ins) {
            self.sse(ins, need);
            return false;
        }
        match m {
            M::Mov => {
                let size = Self::size(ins, 0);
                let src = self.opnd(ins, 1);
                let v = self.get(src, size);
                let dst = self.opnd(ins, 0);
                self.put(dst, size, v);
            }
            M::Movzx | M::Movsx => {
                let ss = Self::size(ins, 1);
                let src = self.opnd(ins, 1);
                let v = self.get(src, ss);
                let v = if m == M::Movsx {
                    let sh = (32 - 8 * ss) as i64;
                    let v = self.b.ins().ishl_imm_u(v, sh);
                    self.b.ins().sshr_imm_u(v, sh)
                } else {
                    v
                };
                let (size, dst) = (Self::size(ins, 0), self.opnd(ins, 0));
                self.put(dst, size, v);
            }
            M::Lea => {
                let a = {
                    let mut a = self.iconst(ins.memory_displacement32());
                    if ins.memory_base() != Register::None {
                        let v = self.reg_value(ins.memory_base());
                        a = self.b.ins().iadd(a, v);
                    }
                    if ins.memory_index() != Register::None {
                        let v = self.reg_value(ins.memory_index());
                        let v = self.b.ins().imul_imm_s(v, ins.memory_index_scale() as i64);
                        a = self.b.ins().iadd(a, v);
                    }
                    a
                };
                let dst = self.opnd(ins, 0);
                self.put(dst, 4, a);
            }
            M::Push => {
                let src = self.opnd(ins, 0);
                let v = self.get(src, 4);
                self.push(v);
            }
            M::Pop => {
                let v = self.pop();
                let dst = self.opnd(ins, 0);
                self.put(dst, 4, v);
            }
            M::Xchg => {
                let size = Self::size(ins, 0);
                let (a, b) = (self.opnd(ins, 0), self.opnd(ins, 1));
                let (va, vb) = (self.get(a, size), self.get(b, size));
                self.put(a, size, vb);
                self.put(b, size, va);
            }
            M::Add | M::Adc | M::Sub | M::Sbb | M::Cmp => {
                let size = Self::size(ins, 0);
                let dst = self.opnd(ins, 0);
                let src = self.opnd(ins, 1);
                let b = self.get(src, size);
                let a = self.get(dst, size);
                let carry = matches!(m, M::Adc | M::Sbb).then(|| self.flag(CF));
                let r = if matches!(m, M::Add | M::Adc) { self.add(a, b, carry, size, need) } else { self.sub(a, b, carry, size, need) };
                if m != M::Cmp {
                    self.put(dst, size, r);
                }
            }
            M::And | M::Or | M::Xor | M::Test => {
                let size = Self::size(ins, 0);
                let dst = self.opnd(ins, 0);
                let src = self.opnd(ins, 1);
                let b = self.get(src, size);
                let a = self.get(dst, size);
                let r = match m {
                    M::And | M::Test => self.b.ins().band(a, b),
                    M::Or => self.b.ins().bor(a, b),
                    _ => self.b.ins().bxor(a, b),
                };
                let f = self.szp(r, size, need);
                self.set_flags(need, f);
                if m != M::Test {
                    self.put(dst, size, r);
                }
            }
            M::Inc | M::Dec => {
                let size = Self::size(ins, 0);
                let dst = self.opnd(ins, 0);
                let a = self.get(dst, size);
                let one = self.iconst(1);
                let r = if m == M::Inc { self.add(a, one, None, size, need) } else { self.sub(a, one, None, size, need) };
                self.put(dst, size, r);
            }
            M::Neg => {
                let size = Self::size(ins, 0);
                let dst = self.opnd(ins, 0);
                let a = self.get(dst, size);
                let zero = self.iconst(0);
                let r = self.sub(zero, a, None, size, need);
                self.put(dst, size, r);
            }
            M::Not => {
                let size = Self::size(ins, 0);
                let dst = self.opnd(ins, 0);
                let a = self.get(dst, size);
                let r = self.b.ins().bnot(a);
                self.put(dst, size, r);
            }
            M::Shl | M::Sal | M::Shr | M::Sar | M::Shld | M::Shrd | M::Rol | M::Ror => {
                // The count: 1..31, or CL's (0: nothing changes, selected).
                let n = match constant_count(ins) {
                    Some(n) => self.iconst(n),
                    None => {
                        let c = self.opnd(ins, count_operand(ins).unwrap());
                        let c = self.get(c, 1);
                        self.b.ins().band_imm_s(c, 0x1F)
                    }
                };
                let dst = self.opnd(ins, 0);
                let a = self.get(dst, 4);
                let one = self.iconst(1);
                let thirty_two = self.iconst(32);
                let n1 = self.b.ins().isub(n, one);
                let back = self.b.ins().isub(thirty_two, n);
                let msb = |t: &mut Self, v: Value| t.b.ins().ushr_imm_u(v, 31);
                let (r, cf, of, written) = match m {
                    M::Shr => {
                        let r = self.b.ins().ushr(a, n);
                        let c = self.b.ins().ushr(a, n1);
                        (r, c, Some(msb(self, a)), ARITH)
                    }
                    M::Sar => {
                        let r = self.b.ins().sshr(a, n);
                        let c = self.b.ins().sshr(a, n1);
                        (r, c, None, ARITH)
                    }
                    M::Shl | M::Sal => {
                        let r = self.b.ins().ishl(a, n);
                        let c = self.b.ins().ushr(a, back);
                        let c1 = self.b.ins().band_imm_s(c, 1);
                        let m = msb(self, r);
                        (r, c, Some(self.b.ins().bxor(m, c1)), ARITH)
                    }
                    M::Shld | M::Shrd => {
                        let o = self.opnd(ins, 1);
                        let b = self.get(o, 4);
                        let (r, c) = if m == M::Shld {
                            let hi = self.b.ins().ishl(a, n);
                            let lo = self.b.ins().ushr(b, back);
                            (self.b.ins().bor(hi, lo), self.b.ins().ushr(a, back))
                        } else {
                            let lo = self.b.ins().ushr(a, n);
                            let hi = self.b.ins().ishl(b, back);
                            (self.b.ins().bor(lo, hi), self.b.ins().ushr(a, n1))
                        };
                        let x = self.b.ins().bxor(r, a);
                        (r, c, Some(msb(self, x)), ARITH)
                    }
                    M::Rol => {
                        let r = self.b.ins().rotl(a, n);
                        let m = msb(self, r);
                        let c = self.b.ins().band_imm_s(r, 1);
                        (r, c, Some(self.b.ins().bxor(m, c)), CF | OF)
                    }
                    _ => {
                        let r = self.b.ins().rotr(a, n);
                        let m = msb(self, r);
                        let below = self.b.ins().ushr_imm_u(r, 30);
                        let below = self.b.ins().band_imm_s(below, 1);
                        (r, m, Some(self.b.ins().bxor(m, below)), CF | OF)
                    }
                };
                // With a count of CL: 0 leaves the value and flags as they were.
                let zero = constant_count(ins).is_none().then(|| self.b.ins().icmp_imm_s(IntCC::Equal, n, 0));
                let need = need & written;
                if need != 0 {
                    let old = self.load(FLAGS);
                    let mut f = if written == ARITH { self.szp(r, 4, need) } else { self.iconst(0) };
                    let c = self.b.ins().band_imm_s(cf, 1);
                    f = self.b.ins().bor(f, c);
                    if let Some(o) = of {
                        let o = self.b.ins().band_imm_s(o, 1);
                        let o = self.b.ins().ishl_imm_u(o, 11);
                        f = self.b.ins().bor(f, o);
                    }
                    self.set_flags(need, f);
                    if let Some(z) = zero {
                        let new = self.load(FLAGS);
                        let v = self.b.ins().select(z, old, new);
                        self.store(FLAGS, v);
                    }
                }
                let r = match zero {
                    Some(z) => self.b.ins().select(z, a, r),
                    None => r,
                };
                self.put(dst, 4, r);
            }
            M::Mul => {
                let o = self.opnd(ins, 0);
                let b = self.get(o, 4);
                let a = self.load(0);
                let lo = self.b.ins().imul(a, b);
                let hi = self.b.ins().umulhi(a, b);
                if need != 0 {
                    let f = self.szp(lo, 4, need);
                    let over = self.b.ins().icmp_imm_s(IntCC::NotEqual, hi, 0);
                    let (c, o) = (self.bit(over, CF), self.bit(over, OF));
                    let f = self.b.ins().bor(f, c);
                    let f = self.b.ins().bor(f, o);
                    self.set_flags(need, f);
                }
                self.store(0, lo);
                self.store(2, hi);
            }
            M::Bsf | M::Bsr => {
                let o = self.opnd(ins, 1);
                let v = self.get(o, 4);
                let dst = self.opnd(ins, 0);
                let old = self.get(dst, 4);
                let r = if m == M::Bsf {
                    self.b.ins().ctz(v)
                } else {
                    let z = self.b.ins().clz(v);
                    let k = self.iconst(31);
                    self.b.ins().isub(k, z)
                };
                // 0: ZF, the destination as it was.
                let zero = self.b.ins().icmp_imm_s(IntCC::Equal, v, 0);
                if need != 0 {
                    let z = self.bit(zero, ZF);
                    self.set_flags(ZF, z);
                }
                let r = self.b.ins().select(zero, old, r);
                self.put(dst, 4, r);
            }
            // edx:eax = eax * the operand (MSVC's division by a constant).
            M::Imul if ins.op_count() == 1 => {
                let o = self.opnd(ins, 0);
                let b = self.get(o, 4);
                let a = self.load(0);
                let lo = self.b.ins().imul(a, b);
                let hi = self.b.ins().smulhi(a, b);
                if need != 0 {
                    let f = self.szp(lo, 4, need);
                    let sign = self.b.ins().sshr_imm_u(lo, 31);
                    let over = self.b.ins().icmp(IntCC::NotEqual, hi, sign);
                    let (c, o) = (self.bit(over, CF), self.bit(over, OF));
                    let f = self.b.ins().bor(f, c);
                    let f = self.b.ins().bor(f, o);
                    self.set_flags(need, f);
                }
                self.store(0, lo);
                self.store(2, hi);
            }
            // eax, edx = edx:eax / the operand, % it. A divisor of 0 or a
            // quotient too big: the interpreter's (its error).
            M::Div | M::Idiv => {
                if self.fpu.is_some() {
                    self.x87_flush();
                    self.fpu = None;
                }
                let o = self.opnd(ins, 0);
                let d = self.get(o, 4);
                let lo = self.load(0);
                let hi = self.load(2);
                let lo64 = self.b.ins().uextend(types::I64, lo);
                let hi64 = self.b.ins().uextend(types::I64, hi);
                let hi64 = self.b.ins().ishl_imm_u(hi64, 32);
                let n = self.b.ins().bor(hi64, lo64);
                let zero = self.b.ins().icmp_imm_s(IntCC::Equal, d, 0);
                let (q, r, fits) = if ins.mnemonic() == M::Div {
                    let one = self.b.ins().iconst(types::I64, 1);
                    let d64 = self.b.ins().uextend(types::I64, d);
                    let dd = self.b.ins().select(zero, one, d64);
                    let q = self.b.ins().udiv(n, dd);
                    let r = self.b.ins().urem(n, dd);
                    let small = self.b.ins().icmp_imm_u(IntCC::UnsignedLessThanOrEqual, q, u32::MAX as i64);
                    (q, r, small)
                } else {
                    // -1 apart (i64::MIN / -1 would trap the host).
                    let one = self.b.ins().iconst(types::I64, 1);
                    let d64 = self.b.ins().sextend(types::I64, d);
                    let minus = self.b.ins().icmp_imm_s(IntCC::Equal, d, -1);
                    let odd = self.b.ins().bor(zero, minus);
                    let dd = self.b.ins().select(odd, one, d64);
                    let q = self.b.ins().sdiv(n, dd);
                    let r = self.b.ins().srem(n, dd);
                    let neg = self.b.ins().ineg(n);
                    let q = self.b.ins().select(minus, neg, q);
                    let z64 = self.b.ins().iconst(types::I64, 0);
                    let r = self.b.ins().select(minus, z64, r);
                    let q32 = self.b.ins().ireduce(types::I32, q);
                    let back = self.b.ins().sextend(types::I64, q32);
                    let small = self.b.ins().icmp(IntCC::Equal, back, q);
                    (q, r, small)
                };
                let nz = self.b.ins().bxor_imm_s(zero, 1);
                let fits = self.b.ins().band(fits, nz);
                let (fast, slow) = (self.b.create_block(), self.b.create_block());
                self.b.ins().brif(fits, fast, &[], slow, &[]);
                self.b.switch_to_block(slow);
                let state = (self.loaded, self.dirty);
                self.interpret(ins, true);
                (self.loaded, self.dirty) = state;
                self.b.switch_to_block(fast);
                let q = self.b.ins().ireduce(types::I32, q);
                let r = self.b.ins().ireduce(types::I32, r);
                self.store(0, q);
                self.store(2, r);
            }
            M::Imul => {
                let (x, y) = if ins.op_count() == 3 { (self.opnd(ins, 1), self.opnd(ins, 2)) } else { (self.opnd(ins, 0), self.opnd(ins, 1)) };
                let a = self.get(x, 4);
                let b = self.get(y, 4);
                let lo = self.b.ins().imul(a, b);
                if need != 0 {
                    let mut f = self.szp(lo, 4, need);
                    if need & (CF | OF) != 0 {
                        let wa = self.b.ins().sextend(types::I64, a);
                        let wb = self.b.ins().sextend(types::I64, b);
                        let w = self.b.ins().imul(wa, wb);
                        let wl = self.b.ins().sextend(types::I64, lo);
                        let over = self.b.ins().icmp(IntCC::NotEqual, w, wl);
                        let over = self.b.ins().uextend(types::I32, over);
                        let o = self.b.ins().imul_imm_s(over, (CF | OF) as i64);
                        f = self.b.ins().bor(f, o);
                    }
                    self.set_flags(need, f);
                }
                let dst = self.opnd(ins, 0);
                self.put(dst, 4, lo);
            }
            M::Cdq => {
                let a = self.load(0);
                let d = self.b.ins().sshr_imm_u(a, 31);
                self.store(2, d);
            }
            M::Nop => {}
            M::Leave => {
                let bp = self.load(5);
                self.store(4, bp);
                let v = self.pop();
                self.store(5, v);
            }
            M::Clc | M::Stc | M::Cmc | M::Cld | M::Std => {
                let f = self.load(FLAGS);
                let v = match m {
                    M::Clc => self.b.ins().band_imm_s(f, !CF as i32 as i64),
                    M::Stc => self.b.ins().bor_imm_s(f, CF as i64),
                    M::Cmc => self.b.ins().bxor_imm_s(f, CF as i64),
                    M::Cld => self.b.ins().band_imm_s(f, !DF as i32 as i64),
                    _ => self.b.ins().bor_imm_s(f, DF as i64),
                };
                self.store(FLAGS, v);
            }
            M::Movsd | M::Stosd => {
                // EAX 0, ECX 1, ESI 6, EDI 7.
                let moves = m == M::Movsd;
                let to = self.load(7);
                let what = self.load(if moves { 6 } else { 0 });
                let f = self.load(FLAGS);
                let down = self.b.ins().band_imm_s(f, DF as i64);
                let (up4, down4) = (self.iconst(4), self.iconst(4u32.wrapping_neg()));
                let step = self.b.ins().select(down, down4, up4);
                let by = if ins.has_rep_prefix() {
                    let n = self.load(1);
                    let mut sig = Signature::new(self.host);
                    for _ in 0..4 {
                        sig.params.push(AbiParam::new(types::I32));
                    }
                    let sig = self.b.import_signature(sig);
                    let f: extern "C" fn(u32, u32, u32, u32) = if moves { words_moved } else { words_set };
                    let f = self.b.ins().iconst(self.ptr, f as *const () as usize as i64);
                    self.b.ins().call_indirect(sig, f, &[to, what, n, step]);
                    let none = self.iconst(0);
                    self.store(1, none);
                    self.b.ins().imul(n, step)
                } else {
                    let v = if moves { self.read(what, 4) } else { what };
                    self.write(to, 4, v);
                    step
                };
                let end = self.b.ins().iadd(to, by);
                self.store(7, end);
                if moves {
                    let end = self.b.ins().iadd(what, by);
                    self.store(6, end);
                }
            }
            M::Jmp => {
                let t = self.target(ins);
                let c = self.target_cell(ins);
                self.exit(t, c);
                return true;
            }
            M::Call => {
                let t = self.target(ins);
                if super::calls_on() && ins.op_kind(0) != OpKind::NearBranch32 {
                    // `WC3RUN_CALLS`: the site and where it goes, noted.
                    let mut sig = Signature::new(self.host);
                    sig.params.push(AbiParam::new(types::I32));
                    sig.params.push(AbiParam::new(types::I32));
                    let sig = self.b.import_signature(sig);
                    let f = self.b.ins().iconst(self.ptr, super::note_call as *const () as usize as i64);
                    let site = self.iconst(ins.ip32());
                    self.b.ins().call_indirect(sig, f, &[site, t]);
                }
                let n = self.iconst(next);
                self.push(n);
                let c = self.target_cell(ins);
                self.exit(t, c);
                return true;
            }
            M::Ret => {
                let t = self.pop();
                if ins.op_count() == 1 {
                    let sp = self.load(4);
                    let sp = self.b.ins().iadd_imm_s(sp, ins.immediate(0) as i64);
                    self.store(4, sp);
                }
                self.exit(t, None);
                return true;
            }
            _ if ins.is_jcc_short_or_near() => {
                let c = self.cond(ins.condition_code());
                let (t, n) = (self.iconst(ins.near_branch32()), self.iconst(next));
                let to = self.b.ins().select(c, t, n);
                let cell = match (self.cell(ins.near_branch32()), self.cell(next)) {
                    (Some(a), Some(b)) => Some(self.b.ins().select(c, a, b)),
                    _ => None,
                };
                self.exit(to, cell);
                return true;
            }
            _ if ins.op_count() == 1 => {
                // setcc
                let c = self.cond(ins.condition_code());
                let dst = self.opnd(ins, 0);
                self.put(dst, 1, c);
            }
            _ => {
                // cmovcc: the source read whatever the condition.
                let size = Self::size(ins, 0);
                let c = self.cond(ins.condition_code());
                let src = self.opnd(ins, 1);
                let v = self.get(src, size);
                let dst = self.opnd(ins, 0);
                let old = self.get(dst, size);
                let r = self.b.ins().select(c, v, old);
                self.put(dst, size, r);
            }
        }
        false
    }

    /// A jump's or call's cell, if its address is known.
    fn target_cell(&mut self, ins: &Instruction) -> Option<Value> {
        match ins.op_kind(0) {
            OpKind::NearBranch32 => self.cell(ins.near_branch32()),
            _ => None,
        }
    }

    fn target(&mut self, ins: &Instruction) -> Value {
        match ins.op_kind(0) {
            OpKind::NearBranch32 => self.iconst(ins.near_branch32()),
            _ => {
                let o = self.opnd(ins, 0);
                self.get(o, 4)
            }
        }
    }
}

/// A block's instructions compiled and run once (the forms' check).
pub fn run_compiled(s: &mut State, ins: &[Instruction]) {
    let code = compile(ins, None);
    if unsafe { code.enter(s) } == 2 {
        // Left for the interpreter: the rest of the block interpreted.
        let from = ins.iter().position(|i| i.ip32() == s.eip).expect("where the code left");
        for i in &ins[from..] {
            let next = i.next_ip32();
            s.eip = next;
            exec::exec(s, i);
            if s.eip != next {
                break;
            }
        }
    }
}
