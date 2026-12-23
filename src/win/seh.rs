//! The guest's exceptions (Windows' structured exception handling, 32-bit):
//! `RaiseException`, `RtlUnwind`, the handlers' chain at `fs:[0]` walked,
//! what a handler answers done, the filter of those nothing handles; the
//! guest's own faults given to it as exceptions. A C++ `throw` of a DLL
//! with its own runtime is these: `__CxxFrameHandler3`, `_except_handler4`
//! are guest code, and this the system's half they need.
//!
//! **No host frame is held while a handler runs.** A handler that catches
//! never returns: it calls `RtlUnwind`, then jumps into the catch with the
//! ESP and EBP of the frame that has it. Were handlers called from Rust
//! ([`Cpu::call`]), each throw would leave a run of the emulator and a
//! handler of ours behind on the host's stack. So nothing here calls the
//! guest. A thunk (`RaiseException`, `RtlUnwind`) writes what Windows does
//! on the guest's stack (the EXCEPTION_RECORD, the CONTEXT, and the
//! dispatch's own few words, [`KIND`]...), says where the guest goes on
//! (`emu::go_on`: the handler's start) and ends. The return address the
//! handler is given is another thunk, [`after`]: it finds the dispatch by
//! `fs:[0]`, as Windows does, and says the next step the same way. A
//! dispatch left in the middle by a catch is just the guest's stack below
//! its ESP, and leaves nothing of the host's.
//!
//! (Handlers of ours the exception passes, the guest having called one that
//! called it back, are the emulator's to leave: `emu::State::over`.)
//!
//! Between a handler's call and the chain it's found on stands a guard, as
//! Windows': a frame at `fs:[0]` whose handler tells an exception raised in
//! the handler from one raised under it (nested exceptions, unwinds that
//! meet).
//!
//! **Faults** ([`fault`]): a bad access, a division by zero, an `int3`, an
//! instruction that's none become exceptions only when a handler (or the
//! unhandled exceptions' filter) that isn't the game's own is there to see
//! them; else all is as it was, and `crash` tells of them. Bad accesses are
//! looked for once a module that isn't the game's is loaded
//! (`emu::check_faults`). A bad pointer given to a function of ours is still
//! the host's fault.

use super::*;
use crate::cpu::emu::{self, EAX, EBP, EBX, ECX, EDI, EDX, ESI, ESP, State, fpu};
use std::sync::atomic::{AtomicU32, Ordering};

pub const ACCESS_VIOLATION: u32 = 0xC000_0005;
pub const ILLEGAL_INSTRUCTION: u32 = 0xC000_001D;
pub const DIVIDE_BY_ZERO: u32 = 0xC000_0094;
pub const INTEGER_OVERFLOW: u32 = 0xC000_0095;
pub const BREAKPOINT: u32 = 0x8000_0003;
const NONCONTINUABLE_EXCEPTION: u32 = 0xC000_0025;
const INVALID_DISPOSITION: u32 = 0xC000_0026;
const UNWIND: u32 = 0xC000_0027;
const BAD_STACK: u32 = 0xC000_0028;
const INVALID_UNWIND_TARGET: u32 = 0xC000_0029;
/// MSVC's `throw`.
const CXX: u32 = 0xE06D_7363;
/// MSVC's "set thread name", for a debugger.
const THREAD_NAME: u32 = 0x406D_1388;

// EXCEPTION_RECORD: the code, the flags, the record this one came of, the
// address, the parameters' count, the parameters (15).
const REC_FLAGS: u32 = 4;
const REC_CHAINED: u32 = 8;
const REC_ADDRESS: u32 = 12;
const REC_COUNT: u32 = 16;
const REC_PARAMS: u32 = 20;
const REC_SIZE: u32 = 80;
// Its flags.
const NONCONTINUABLE: u32 = 1;
const UNWINDING: u32 = 2;
const EXIT_UNWIND: u32 = 4;
const STACK_INVALID: u32 = 8;
const NESTED_CALL: u32 = 0x10;

// What a handler answers.
const CONTINUE_EXECUTION: u32 = 0;
const CONTINUE_SEARCH: u32 = 1;
const NESTED_EXCEPTION: u32 = 2;
const COLLIDED_UNWIND: u32 = 3;

// CONTEXT's places.
const CTX_FLOAT: u32 = 0x1C;
const CTX_GS: u32 = 0x8C;
/// EDI, ESI, EBX, EDX, ECX, EAX, a word each; then EBP, EIP, CS, EFlags,
/// ESP, SS.
const CTX_INTEGER: u32 = 0x9C;
const CTX_EBP: u32 = 0xB4;
const CTX_EIP: u32 = 0xB8;
const CTX_EFLAGS: u32 = 0xC0;
const CTX_ESP: u32 = 0xC4;
const CTX_EXTENDED: u32 = 0xCC;
const CTX_SIZE: u32 = 0x2CC;
/// CONTEXT_i386, and its parts: control, integer, segments, floating point.
const CTX_CONTROL: u32 = 1;
const CTX_INTEGERS: u32 = 2;
const CTX_FLOATING: u32 = 8;
const CTX_FULL: u32 = 0x1_0007;
const INTEGER_ORDER: [usize; 6] = [EDI, ESI, EBX, EDX, ECX, EAX];

/// The chain's end.
const END: u32 = 0xFFFF_FFFF;

// A dispatch's words, on the guest's stack under its record and context.
/// What it does: [`SEARCH`], [`UNWINDING_TO`], [`FILTERING`].
const KIND: u32 = 0;
const REC: u32 = 4;
const CTX: u32 = 8;
/// The frame whose handler is being asked.
const REG: u32 = 12;
/// The frame a nested exception's search goes on till, as nested.
const NESTED: u32 = 16;
/// `RtlUnwind`'s target.
const TARGET: u32 = 20;
/// The DISPATCHER_CONTEXT a guard answers in: a frame.
const DISPATCHER: u32 = 24;
/// The EXCEPTION_POINTERS the filter's given (two words).
const POINTERS: u32 = 28;
/// The last instructions before it, for the report (16 words, 0: none).
const TRAIL: u32 = 36;
const DISPATCH_SIZE: u32 = 100;

const SEARCH: u32 = 0x5EA2_0000;
const UNWINDING_TO: u32 = 0x5EA2_0001;
const FILTERING: u32 = 0x5EA2_0002;

/// The stack a dispatch needs, and leaves its handlers at least.
const ROOM: u32 = 0x2000;

/// `SetUnhandledExceptionFilter`'s.
static FILTER: AtomicU32 = AtomicU32::new(0);

/// The game's own modules: what they have on the chain is there for
/// themselves (Game.dll's destructors), and no fault of the game's was ever
/// given to it.
const GAMES: [&str; 7] = ["game.dll", "storm.dll", "war3.exe", "worldedit.exe", "ijl15.dll", "mss32.dll", "msvcr80.dll"];

/// Whether a module of this name (lowercase) is another's than the game's
/// (Miles' codecs are the game's).
pub fn foreign_module(name: &str) -> bool {
    !GAMES.contains(&name) && !name.ends_with(".asi") && !name.ends_with(".m3d") && !name.ends_with(".flt")
}

fn rd(a: u32) -> u32 {
    unsafe { mem::read_u32(a) }
}

fn wr(a: u32, v: u32) {
    unsafe { mem::write_u32(a, v) }
}

/// Where the guest goes on, with what registers and flags.
struct Go {
    eip: u32,
    r: [u32; 8],
    flags: u32,
}

/// The thunks: a handler's return, the two guards.
struct Thunks {
    after: u32,
    guard_search: u32,
    guard_unwind: u32,
}

fn thunks() -> &'static Thunks {
    static MADE: OnceLock<Thunks> = OnceLock::new();
    MADE.get_or_init(|| {
        let mut cpu = crate::cpu::new().expect("the guest");
        let mut thunk = |f: fn(&mut Call) -> u64| cpu.thunk(0, Arc::new(f)).expect("a thunk");
        Thunks { after: thunk(after), guard_search: thunk(guard_search), guard_unwind: thunk(guard_unwind) }
    })
}

fn state() -> &'static mut State {
    emu::state().expect("a guest thread")
}

pub fn get(name: &str) -> Imp {
    match name {
        "RaiseException" => stdcall(4, raise_exception),
        "RtlUnwind" => stdcall(4, rtl_unwind),
        "SetUnhandledExceptionFilter" => stdcall(1, |c| FILTER.swap(c.arg(0), Ordering::Relaxed) as u64),
        "UnhandledExceptionFilter" => stdcall(1, unhandled_filter),
        _ => None,
    }
}

fn raise_exception(c: &mut Call) -> u64 {
    let (code, flags, n, params) = (c.arg(0), c.arg(1), c.arg(2), c.arg(3));
    // MSVC's "set thread name" for a debugger: with none, the raiser's own
    // __except takes it at once and goes on.
    if code == THREAD_NAME {
        if params != 0 && rd(params) == 0x1000 {
            log::debug!("thread named {:?}", cstr(rd(params + 4)));
        }
        return 0;
    }
    if !crate::cpu::emulated() {
        // compat32 (the emulator's reference) can't go on elsewhere than
        // where a handler was called.
        eprintln!("RaiseException({code:#x}) from {}", caller(c));
        std::process::exit(4)
    }
    let n = if params == 0 { 0 } else { n.min(15) };
    let params: Vec<u32> = (0..n).map(|i| rd(params + 4 * i)).collect();
    // The context: as RaiseException returns.
    let s = state();
    let (eip, mut r) = (rd(c.esp), s.r);
    r[ESP] = c.esp + 20;
    let go = match raise(s, eip, r, c.esp, code, flags & NONCONTINUABLE, 0, &params) {
        Some(go) => go,
        None => no_room(code, eip, c.esp),
    };
    emu::go_on(go.eip, go.r, go.flags);
    0
}

/// No room on the stack for an exception: said, the process ended.
fn no_room(code: u32, eip: u32, esp: u32) -> ! {
    eprintln!("\nwc3-run: exception {code:#010x} at {}: no room on the guest's stack for its dispatch (esp {esp:#x})", loader::describe(eip));
    std::process::exit(4)
}

/// A fault of the guest's at `eip` (the state as before the instruction):
/// its exception `code` raised, if somebody other than the game wants it;
/// false: nobody (nothing's changed).
pub fn fault(s: &mut State, eip: u32, code: u32, params: &[u32]) -> bool {
    if s.fs == 0 || !crate::cpu::emulated() || !wanted(s) {
        return false;
    }
    let (r, esp) = (s.r, s.r[ESP] & !3);
    let Some(go) = raise(s, eip, r, esp, code, 0, 0, params) else { return false };
    log::debug!("exception {code:#x} at {} ({params:x?})", loader::describe(eip));
    (s.eip, s.r, s.flags) = (go.eip, go.r, go.flags);
    true
}

/// Whether the chain has a handler that isn't the game's, or the filter is
/// another's.
fn wanted(s: &State) -> bool {
    let mut reg = rd(s.fs);
    while reg != END && frame_ok(s, reg) {
        if foreign(rd(reg + 4)) {
            return true;
        }
        reg = rd(reg);
    }
    foreign(FILTER.load(Ordering::Relaxed))
}

/// Code of neither the game's modules nor the host's.
fn foreign(at: u32) -> bool {
    if at.wrapping_sub(emu::THUNKS) < emu::THUNKS_SIZE || !mem::readable(at, 1) {
        return false;
    }
    let d = loader::describe(at);
    d.split_once('+').is_none_or(|(module, _)| foreign_module(module))
}

/// A frame of the chain on the thread's stack, its handler somewhere that
/// can be called and not on the stack (as Windows looks).
fn frame_ok(s: &State, reg: u32) -> bool {
    let (top, low) = (rd(s.fs + 4), rd(s.fs + 8));
    if reg & 3 != 0 || reg < low || reg > top - 8 {
        return false;
    }
    let handler = rd(reg + 4);
    !(low..top).contains(&handler) && mem::readable(handler, 1)
}

/// The exception `code` raised at `eip` with the registers `r` (the
/// CONTEXT's), all of it written below `sp`: the first handler's call.
/// None: no room.
#[allow(clippy::too_many_arguments)]
fn raise(s: &mut State, eip: u32, r: [u32; 8], sp: u32, code: u32, flags: u32, chained: u32, params: &[u32]) -> Option<Go> {
    let d = dispatch(s, SEARCH, eip, r, sp)?;
    let rec = rd(d + REC);
    for (o, v) in [(0, code), (REC_FLAGS, flags), (REC_CHAINED, chained), (REC_ADDRESS, eip), (REC_COUNT, params.len() as u32)] {
        wr(rec + o, v);
    }
    for (i, &p) in params.iter().enumerate() {
        wr(rec + REC_PARAMS + 4 * i as u32, p);
    }
    wr(d + REG, rd(s.fs));
    Some(search(s, d))
}

/// A dispatch made below `sp`: an empty record, the context, its words;
/// where they are. None: no room on the stack.
fn dispatch(s: &mut State, kind: u32, eip: u32, r: [u32; 8], sp: u32) -> Option<u32> {
    let (top, low) = (rd(s.fs + 4), rd(s.fs + 8));
    if sp > top || sp < low + ROOM {
        return None;
    }
    let rec = sp - REC_SIZE;
    let ctx = rec - CTX_SIZE;
    let d = ctx - DISPATCH_SIZE;
    unsafe { mem::write(d, &[0; (REC_SIZE + CTX_SIZE + DISPATCH_SIZE) as usize]) };
    put_context(s, ctx, eip, r);
    for (o, v) in [(KIND, kind), (REC, rec), (CTX, ctx), (POINTERS, rec), (POINTERS + 4, ctx)] {
        wr(d + o, v);
    }
    for (i, at) in s.trail().into_iter().enumerate() {
        wr(d + TRAIL + 4 * i as u32, at);
    }
    Some(d)
}

/// The CONTEXT at `at`: the registers `r` and EIP given, the rest the
/// state's.
fn put_context(s: &State, at: u32, eip: u32, r: [u32; 8]) {
    wr(at, CTX_FULL | CTX_FLOATING);
    fpu::save(&s.fpu, at + CTX_FLOAT);
    put_xmm(s, at);
    // GS, FS, ES, DS as a 32-bit Windows has them.
    for (i, v) in [0, 0x3B, 0x23, 0x23].into_iter().enumerate() {
        wr(at + CTX_GS + 4 * i as u32, v);
    }
    for (i, n) in INTEGER_ORDER.into_iter().enumerate() {
        wr(at + CTX_INTEGER + 4 * i as u32, r[n]);
    }
    // EBP, EIP, CS, EFlags, ESP, SS.
    for (i, v) in [r[EBP], eip, 0x1B, s.flags, r[ESP], 0x23].into_iter().enumerate() {
        wr(at + CTX_EBP + 4 * i as u32, v);
    }
}

/// The CONTEXT's flag of its ExtendedRegisters.
const CTX_XMM: u32 = 0x1_0020;

/// The xmm registers in ExtendedRegisters: `fxsave`'s 512 bytes, MXCSR at
/// 24, XMM0 to XMM7 from 160, 16 bytes each.
fn put_xmm(s: &State, ctx: u32) {
    wr(ctx, rd(ctx) | CTX_XMM);
    wr(ctx + CTX_EXTENDED + 24, s.mxcsr);
    for (i, x) in s.xmm.iter().enumerate() {
        unsafe { mem::write(ctx + CTX_EXTENDED + 160 + 16 * i as u32, &x.to_le_bytes()) };
    }
}

/// And put back, when the context's flags have them.
fn take_xmm(s: &mut State, ctx: u32) {
    if rd(ctx) & CTX_XMM != CTX_XMM {
        return;
    }
    s.mxcsr = rd(ctx + CTX_EXTENDED + 24) & 0xFFFF;
    for (i, x) in s.xmm.iter_mut().enumerate() {
        let at = ctx + CTX_EXTENDED + 160 + 16 * i as u32;
        *x = (0..4).fold(0, |v, k| v | (rd(at + 4 * k) as u128) << (32 * k));
    }
}

/// The context at `at` gone on with (NtContinue): the parts its flags name,
/// the rest as it is.
fn resume(s: &mut State, at: u32) -> Go {
    let flags = rd(at);
    let mut go = Go { eip: s.eip, r: s.r, flags: s.flags };
    if flags & CTX_FLOATING != 0 {
        fpu::restore(&mut s.fpu, at + CTX_FLOAT);
    }
    take_xmm(s, at);
    if flags & CTX_INTEGERS != 0 {
        for (i, n) in INTEGER_ORDER.into_iter().enumerate() {
            go.r[n] = rd(at + CTX_INTEGER + 4 * i as u32);
        }
    }
    if flags & CTX_CONTROL != 0 {
        go.r[EBP] = rd(at + CTX_EBP);
        go.r[ESP] = rd(at + CTX_ESP);
        go.eip = rd(at + CTX_EIP);
        // The arithmetic's and DF: the rest aren't a program's to change.
        go.flags = rd(at + CTX_EFLAGS) & 0xCD5 | 0x202;
    }
    go
}

/// The handler of the frame `reg` called: (record, frame, context,
/// dispatcher's context), `guard` on the chain before it, its return
/// address [`after`]; the registers Windows clears cleared.
fn call(s: &mut State, d: u32, reg: u32, handler: u32, guard: u32) -> Go {
    wr(d + REG, reg);
    let args = [rd(d + REC), reg, rd(d + CTX), d + DISPATCHER];
    call_with(s, d, reg, handler, guard, &args)
}

fn call_with(s: &mut State, d: u32, reg: u32, f: u32, guard: u32, args: &[u32]) -> Go {
    // The guard: the next frame, its handler; ours: the frame asked, the
    // dispatch.
    let g = d - 16;
    for (i, v) in [rd(s.fs), guard, reg, d].into_iter().enumerate() {
        wr(g + 4 * i as u32, v);
    }
    wr(s.fs, g);
    let mut sp = g;
    for &a in args.iter().rev() {
        sp -= 4;
        wr(sp, a);
    }
    sp -= 4;
    wr(sp, thunks().after);
    let mut r = s.r;
    for n in [EAX, EBX, ECX, EDX, ESI, EDI] {
        r[n] = 0;
    }
    r[ESP] = sp;
    Go { eip: f, r, flags: s.flags & !emu::exec::DF }
}

/// The search from the dispatch's frame on: its handler's call; at the
/// chain's end, the filter's.
fn search(s: &mut State, d: u32) -> Go {
    let reg = rd(d + REG);
    if reg != END {
        if frame_ok(s, reg) {
            return call(s, d, reg, rd(reg + 4), thunks().guard_search);
        }
        // Windows stops here too: the chain isn't to be trusted.
        let rec = rd(d + REC);
        wr(rec + REC_FLAGS, rd(rec + REC_FLAGS) | STACK_INVALID);
        log::warn!("the exception handlers' chain is broken at {reg:#x}");
    }
    // The filter, unless it's the game's (Storm's dumps: never called for a
    // fault, `crash` tells of it).
    let filter = FILTER.load(Ordering::Relaxed);
    if foreign(filter) {
        wr(d + KIND, FILTERING);
        return call_with(s, d, END, filter, thunks().guard_search, &[d + POINTERS]);
    }
    unhandled(d)
}

/// The unwind's next frame (the chain's first): there, on after RtlUnwind;
/// else its handler's call, told it's unwound.
fn unwind(s: &mut State, d: u32) -> Go {
    let (reg, target, ctx) = (rd(s.fs), rd(d + TARGET), rd(d + CTX));
    if reg == target || reg == END && target == 0 {
        return resume(s, ctx);
    }
    let bad = if reg == END {
        // No such frame (Windows gives it to a debugger and ends).
        unhandled(d)
    } else if target != 0 && target < reg {
        Some(INVALID_UNWIND_TARGET)
    } else if !frame_ok(s, reg) {
        Some(BAD_STACK)
    } else {
        None
    };
    match bad {
        Some(code) => raise_from(s, d, code),
        None => call(s, d, reg, rd(reg + 4), thunks().guard_unwind),
    }
}

/// An exception of the dispatch's own (a wrong answer, a wrong target),
/// come of the one it dispatches: not to be continued.
fn raise_from(s: &mut State, d: u32, code: u32) -> Go {
    let ctx = rd(d + CTX);
    let eip = rd(ctx + CTX_EIP);
    let mut r = s.r;
    r[ESP] = d;
    raise(s, eip, r, d, code, NONCONTINUABLE, rd(d + REC), &[]).unwrap_or_else(|| no_room(code, eip, d))
}

/// A handler (or the filter) has returned: its answer in EAX; the dispatch
/// found by the guard at `fs:[0]`, whatever the handler popped.
fn after(c: &mut Call) -> u64 {
    let s = state();
    let g = rd(s.fs);
    let t = thunks();
    if !frame_ok(s, g) || ![t.guard_search, t.guard_unwind].contains(&rd(g + 4)) {
        eprintln!("\nwc3-run: an exception's handler returned with its frames still on the chain (fs:[0] {g:#x}, {})", loader::describe(rd(g + 4)));
        std::process::exit(4)
    }
    let d = rd(g + 12);
    wr(s.fs, rd(g));
    let answer = c.eax;
    let go = match rd(d + KIND) {
        UNWINDING_TO => {
            let reg = match answer {
                CONTINUE_SEARCH => rd(d + REG),
                // The frame was being unwound already when this unwind's
                // exception came: past it.
                COLLIDED_UNWIND => rd(d + DISPATCHER),
                _ => 0,
            };
            if reg == 0 {
                raise_from(s, d, INVALID_DISPOSITION)
            } else {
                // The frame off the chain.
                wr(s.fs, rd(reg));
                unwind(s, d)
            }
        }
        // EXCEPTION_CONTINUE_EXECUTION, a filter's -1.
        FILTERING if answer == u32::MAX => go_on_as_it_was(s, d),
        FILTERING => unhandled(d),
        _ => {
            let (rec, reg) = (rd(d + REC), rd(d + REG));
            let mut flags = rd(rec + REC_FLAGS);
            if rd(d + NESTED) == reg {
                flags &= !NESTED_CALL;
                wr(d + NESTED, 0);
            }
            match answer {
                CONTINUE_EXECUTION => return go(go_on_as_it_was(s, d)),
                CONTINUE_SEARCH => {}
                // Raised in a handler: the frames till the one it was
                // asked for are its search's again, and told so.
                NESTED_EXCEPTION => {
                    flags |= NESTED_CALL;
                    let to = rd(d + DISPATCHER);
                    if to > rd(d + NESTED) {
                        wr(d + NESTED, to);
                    }
                }
                _ => return go(raise_from(s, d, INVALID_DISPOSITION)),
            }
            wr(rec + REC_FLAGS, flags);
            wr(d + REG, rd(reg));
            search(s, d)
        }
    };
    self::go(go)
}

fn go(g: Go) -> u64 {
    emu::go_on(g.eip, g.r, g.flags);
    0
}

/// A handler that had it go on: the context (as the handler left it), if
/// the exception allows that.
fn go_on_as_it_was(s: &mut State, d: u32) -> Go {
    if rd(rd(d + REC) + REC_FLAGS) & NONCONTINUABLE != 0 {
        return raise_from(s, d, NONCONTINUABLE_EXCEPTION);
    }
    resume(s, rd(d + CTX))
}

/// The guard's handler in a search: an exception raised in the handler
/// asked. Unwound past: nothing to do.
fn guard_search(c: &mut Call) -> u64 {
    guard(c, false, NESTED_EXCEPTION)
}

/// The guard's in an unwind: another unwind come through it.
fn guard_unwind(c: &mut Call) -> u64 {
    guard(c, true, COLLIDED_UNWIND)
}

/// (record, the guard's frame, context, where to say the frame asked.)
fn guard(c: &mut Call, unwinding: bool, answer: u32) -> u64 {
    if (rd(c.arg(0) + REC_FLAGS) & (UNWINDING | EXIT_UNWIND) != 0) != unwinding {
        return CONTINUE_SEARCH as u64;
    }
    wr(c.arg(3), rd(c.arg(1) + 8));
    answer as u64
}

/// `RtlUnwind(frame, where to, record, value)`: the handlers of the frames
/// before `frame` called to clean up, each taken off the chain; then back
/// to the caller, EAX the value (32-bit Windows doesn't look at the second
/// argument; its callers give the address after the call). What the frame's
/// code does next (a jump into a catch, `longjmp`'s registers) is its own.
fn rtl_unwind(c: &mut Call) -> u64 {
    if !crate::cpu::emulated() {
        eprintln!("RtlUnwind from {}: compat32 has no exceptions", caller(c));
        std::process::exit(4)
    }
    let (target, given, value) = (c.arg(0), c.arg(2), c.arg(3));
    let s = state();
    let (eip, mut r) = (rd(c.esp), s.r);
    r[ESP] = c.esp + 20;
    r[EAX] = value;
    let Some(d) = dispatch(s, UNWINDING_TO, eip, r, c.esp) else { no_room(UNWIND, eip, c.esp) };
    // The x87 stays as the handlers leave it.
    wr(rd(d + CTX), CTX_FULL);
    let mut rec = rd(d + REC);
    if given != 0 {
        rec = given;
        wr(d + REC, rec);
        wr(d + POINTERS, rec);
    } else {
        wr(rec, UNWIND);
        wr(rec + REC_ADDRESS, eip);
    }
    wr(rec + REC_FLAGS, rd(rec + REC_FLAGS) | if target == 0 { UNWINDING | EXIT_UNWIND } else { UNWINDING });
    wr(d + TARGET, target);
    go(unwind(s, d))
}

/// `UnhandledExceptionFilter(pointers)`: the filter set, if it's another's
/// (gone on to in its place); else the exception told of, 1
/// (EXCEPTION_EXECUTE_HANDLER: its caller ends the process).
fn unhandled_filter(c: &mut Call) -> u64 {
    let filter = FILTER.load(Ordering::Relaxed);
    if crate::cpu::emulated() {
        if foreign(filter) {
            let r = state().r;
            emu::tail(filter, r);
            return 0;
        }
        let p = c.arg(0);
        if mem::readable(p, 8) && mem::readable(rd(p), REC_SIZE) && mem::readable(rd(p + 4), CTX_SIZE) {
            report(rd(p), rd(p + 4), &[]);
        }
    }
    1
}

/// Nothing handles the exception: said, the process ended.
fn unhandled(d: u32) -> ! {
    let trail: Vec<u32> = (0..16).map(|i| rd(d + TRAIL + 4 * i)).filter(|&a| a != 0).collect();
    report(rd(d + REC), rd(d + CTX), &trail);
    std::process::exit(4)
}

fn report(rec: u32, ctx: u32, trail: &[u32]) {
    let mut r = [0; 8];
    for (i, n) in INTEGER_ORDER.into_iter().enumerate() {
        r[n] = rd(ctx + CTX_INTEGER + 4 * i as u32);
    }
    (r[EBP], r[ESP]) = (rd(ctx + CTX_EBP), rd(ctx + CTX_ESP));
    crate::crash::exception(&describe(rec), rd(rec + REC_ADDRESS), r, trail);
}

/// An exception in words: its code, its name, what it's about.
pub fn describe(rec: u32) -> String {
    let (code, n) = (rd(rec), rd(rec + REC_COUNT).min(15));
    let p = |i: u32| if i < n { rd(rec + REC_PARAMS + 4 * i) } else { 0 };
    let what = match code {
        ACCESS_VIOLATION => format!("an access violation {} {:#x}", if p(0) == 1 { "writing" } else { "reading" }, p(1)),
        ILLEGAL_INSTRUCTION => "an illegal instruction".into(),
        DIVIDE_BY_ZERO => "a division by zero".into(),
        INTEGER_OVERFLOW => "a division's overflow".into(),
        BREAKPOINT => "int3".into(),
        NONCONTINUABLE_EXCEPTION => "continuing one that can't be".into(),
        INVALID_DISPOSITION => "a handler's wrong answer".into(),
        UNWIND => "RtlUnwind to a frame not on the chain".into(),
        BAD_STACK => "a broken chain of handlers".into(),
        INVALID_UNWIND_TARGET => "RtlUnwind to a frame passed already".into(),
        CXX => match thrown(p(1), p(2)) {
            Some(t) => format!("a C++ exception, {t}"),
            None => "a C++ exception".into(),
        },
        _ => return format!("exception {code:#010x}"),
    };
    format!("exception {code:#010x} ({what})")
}

/// What a C++ `throw` threw: its type's name, by its ThrowInfo {attributes,
/// destructor, compatibility, the types it can be caught as {how many,
/// each {properties, type {vtable, spare, name}, this's displacement
/// ...}}}; and `what()`'s text of a `std::exception`.
fn thrown(object: u32, info: u32) -> Option<String> {
    let word = |a: u32| (a != 0 && mem::readable(a, 4)).then(|| rd(a));
    let text = |a: u32| mem::readable(a, 1).then(|| (0..256).map(|i| a.wrapping_add(i)).take_while(|&a| mem::readable(a, 1)).map(|a| unsafe { mem::slice(a, 1) }[0]).take_while(|&b| b != 0).map(|b| b as char).collect::<String>());
    let types = word(info.wrapping_add(12))?;
    let mut said = None;
    for i in 0..word(types)?.min(32) {
        let t = word(types + 4 + 4 * i)?;
        let name = text(word(t.wrapping_add(4))?.wrapping_add(8))?;
        if name == ".?AVexception@std@@" && let Some(what) = word(object.wrapping_add(word(t + 8)?).wrapping_add(4)).and_then(text) {
            said = Some(format!("{}: {what:?}", said.unwrap_or_else(|| plain(&name))));
            break;
        }
        said.get_or_insert_with(|| plain(&name));
    }
    said
}

/// A type_info's name in words, for the plain ones: `.?AVerror@net@@` is
/// `net::error`; others as they are.
fn plain(name: &str) -> String {
    match name {
        ".H" => return "int".into(),
        ".I" => return "unsigned int".into(),
        ".N" => return "double".into(),
        ".PAD" => return "char *".into(),
        ".PBD" => return "char const *".into(),
        _ => {}
    }
    let class = [".?AV", ".?AU"].iter().find_map(|p| name.strip_prefix(p)).and_then(|n| n.strip_suffix("@@"));
    match class {
        Some(n) if !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '@') => n.split('@').rev().collect::<Vec<_>>().join("::"),
        _ => name.into(),
    }
}

/// The C runtime's handlers Game.dll and Storm.dll import, for an exception
/// of another's that passes their frames (they have no `catch` of their
/// own: 7528 functions with destructors to run, none with a try block).
pub fn frame_handler(name: &str) -> Imp {
    match name {
        "__CxxFrameHandler3" => cdecl(cxx_frame_handler),
        // (The runtime's own `__try`s, around a DLL's start and exit.)
        "_except_handler4_common" => cdecl(|_| CONTINUE_SEARCH as u64),
        _ => None,
    }
}

/// `__CxxFrameHandler3(record, frame, context, dispatcher)`, EAX the
/// function's FuncInfo {magic, states, its unwind map {to state, action},
/// try blocks ...}. The frame is {next, handler, state}, EBP 12 above.
/// Unwinding: the destructors from the state it's in down, each called with
/// the frame's EBP. A search: none of theirs.
fn cxx_frame_handler(c: &mut Call) -> u64 {
    let (info, rec, frame) = (c.eax, c.arg(0), c.arg(1));
    if rd(rec + REC_FLAGS) & (UNWINDING | EXIT_UNWIND) == 0 {
        if rd(info + 12) != 0 {
            log::warn!("a try block of a module on msvcr80.dll ({}) isn't looked at", loader::describe(info));
        }
        return CONTINUE_SEARCH as u64;
    }
    let (states, map) = (rd(info + 4), rd(info + 8));
    loop {
        let state = rd(frame + 8);
        if state >= states {
            return CONTINUE_SEARCH as u64;
        }
        // The state left first: an exception of the destructor's own
        // doesn't run it again.
        wr(frame + 8, rd(map + 8 * state));
        let action = rd(map + 8 * state + 4);
        if action != 0 {
            crate::hook::CALL_EBP.set(Some(frame + 12));
            crate::hook::call_regs(&mut *c.cpu, action, Default::default(), &[]);
        }
    }
}
