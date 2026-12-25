//! A guest function run once with everything it does noted: each call it
//! makes (the registers, where the stack was, what came back) and each
//! write to the guest's memory, its own and its callees'. What
//! `WC3RUN_LIVE` (`game::live`) runs a replacement against: ours answered
//! from the tape, nothing done twice.
//!
//! The function is interpreted, its callees too (compiled code notes
//! nothing), so it is slow: for a call now and then.

use super::*;

/// A call the function made itself (not its callees').
pub struct Called {
    /// Where to; the registers at the call, ESP before its push.
    pub to: u32,
    pub regs: [u32; 8],
    /// A jump out of the function with the stack as it came (`jmp f`).
    pub tail: bool,
    /// The writes made in it: `writes[from..till]`.
    pub from: usize,
    pub till: usize,
    /// The registers it came back with, and the x87.
    pub out: [u32; 8],
    pub fpu: fpu::Fpu,
}

pub struct Tape {
    /// The function's own address (a jump within `LONGEST` of it is its
    /// own, but to a `start`) and its ESP at entry.
    at: u32,
    /// Its way on past the replacement's jump.
    func: u32,
    start: fn(u32) -> bool,
    esp: u32,
    chkstk: u32,
    pub calls: Vec<Called>,
    /// The call going on: where it returns to, the ESP it's above then.
    open: Option<(u32, u32)>,
}

/// What a run of a function did.
pub struct Done {
    pub calls: Vec<Called>,
    pub writes: mem::Journal,
    pub regs: [u32; 8],
    pub before: fpu::Fpu,
    pub after: fpu::Fpu,
}

const LONGEST: u32 = 0x3000;

impl Tape {
    /// After an instruction that went elsewhere than the next.
    pub(super) fn jumped(&mut self, s: &mut State, ins: &Instruction) {
        use iced_x86::FlowControl::*;
        if self.open.is_some() {
            return;
        }
        // A jump back to its own start (a loop of the whole of it), where
        // the replacement's is: the original's again.
        if s.eip == self.at && s.r[ESP] == self.esp && !matches!(ins.flow_control(), Call | IndirectCall | Return) {
            s.eip = self.func;
            return;
        }
        let call = match ins.flow_control() {
            // (`_chkstk`: it comes back with the stack lowered, a part of
            // the function's own start.)
            Call | IndirectCall if s.eip == self.chkstk => return,
            Call | IndirectCall => true,
            UnconditionalBranch | IndirectBranch if s.r[ESP] == self.esp && (s.eip.wrapping_sub(self.at) >= LONGEST || s.eip != self.at && (self.start)(s.eip)) => false,
            _ => return,
        };
        let mut regs = s.r;
        if call {
            regs[ESP] += 4;
        }
        let back = if call { ins.next_ip32() } else { RETURN };
        self.open = Some((back, s.r[ESP]));
        // (The return address's push the call's own.)
        let from = mem::journal_len().saturating_sub(call as usize);
        self.calls.push(Called { to: s.eip, regs, tail: !call, from, till: from, out: regs, fpu: s.fpu.clone() });
    }

    /// At each turn of the run loop: whether the call going on is over.
    pub(super) fn turn(&mut self, r: &[u32; 8], eip: u32, fpu: &fpu::Fpu) {
        if let Some((back, esp)) = self.open
            && eip == back
            && r[ESP] > esp
        {
            self.open = None;
            let c = self.calls.last_mut().unwrap();
            (c.till, c.out, c.fpu) = (mem::journal_len(), *r, fpu.clone());
        }
    }
}

/// Runs `func` (the original's way on, of the function at `at`) as the
/// thunk being handled was called: `regs`, its ESP at the return address;
/// `start` says whether another function starts at an address. The
/// registers and flags as it returned (its words popped).
/// None: it wrote more than `most`, the journal's (it ran all the same: the
/// registers are given back either way).
pub fn record(func: u32, at: u32, start: fn(u32) -> bool, chkstk: u32, most: usize, regs: [u32; 8]) -> ([u32; 8], u32, Option<Done>) {
    let s = state().expect("a guest thread");
    let sp = regs[ESP];
    let saved = (s.r, s.eip, s.flags, s.xmm);
    let runs = (s.over, s.base, s.outer);
    let back = unsafe { mem::read_u32(sp) };
    unsafe { mem::write_u32(sp, RETURN) };
    let before = s.fpu.clone();
    (s.r, s.eip) = (regs, func);
    // (A tail call's thunk is at this very ESP: not past it. Its return may
    // be above where the run around has its own, when its words are there:
    // `hook::call_in_place`.)
    (s.over, s.outer, s.base) = (s.handled.saturating_add(4), s.base.max(sp.saturating_add(0x400)), sp);
    mem::journal_begin();
    mem::journal_most(most);
    s.tape = Some(Box::new(Tape { at, func, start, chkstk, esp: sp, calls: Vec::new(), open: None }));
    let returned = run();
    let s = state().unwrap();
    let tape = s.tape.take();
    let full = mem::journal_full();
    let writes = mem::journal_take();
    (s.over, s.base, s.outer) = runs;
    if !returned {
        std::panic::resume_unwind(Box::new(Left));
    }
    let (out, flags) = (s.r, s.flags);
    let after = s.fpu.clone();
    (s.r, s.eip, s.flags, s.xmm) = saved;
    unsafe { mem::write_u32(sp, back) };
    let tape = match tape {
        Some(t) if !full && t.open.is_none() => t,
        _ => return (out, flags, None),
    };
    (out, flags, Some(Done { calls: tape.calls, writes, regs: out, before, after }))
}

/// Whether a function is being recorded on this thread.
pub fn recording() -> bool {
    state().is_some_and(|s| s.tape.is_some())
}
