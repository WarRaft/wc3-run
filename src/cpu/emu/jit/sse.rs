//! SSE and SSE2 compiled: the moves, the bitwise ones, the scalar
//! arithmetic, compares and conversions (what a compiler makes of floats
//! and doubles). The rest (packed arithmetic, shuffles ...) is the
//! interpreter's, called for one instruction.
//!
//! The XMM registers stay in the state (loaded and stored by each
//! instruction), so the interpreter's functions find them there. An
//! operation that rounds is the host's own where that's surely what the
//! interpreter gives (`emu/sse.rs`, `plain`: MXCSR rounding to nearest
//! with its inexact flag set already, no denormal operand, a normal
//! result), else the interpreter's function called: MXCSR's flags are
//! exact either way.

use super::*;
use crate::cpu::emu::sse::{self, Op, DAZ, FZ, PE, RC};

/// The interpreter's scalar arithmetic: register `dst` and `b`.
unsafe extern "C" fn arith_one(s: *mut State, op: u32, double: u32, dst: u32, b: u64) {
    sse::arith_with(unsafe { &mut *s }, op, double != 0, dst as usize, b)
}

/// Its compare of register `a` with `b`: the flags of EFLAGS.
unsafe extern "C" fn compare_one(s: *mut State, double: u32, quiet: u32, a: u32, b: u64) -> u32 {
    sse::compare_with(unsafe { &mut *s }, double != 0, quiet != 0, a as usize, b)
}

/// Its conversion of `v` to an integer, towards zero.
unsafe extern "C" fn to_int_one(s: *mut State, double: u32, v: u64) -> u32 {
    sse::to_int_with(unsafe { &mut *s }, double != 0, v)
}

/// Its conversion of `v` to register `dst`'s float or double: of the
/// other's, or of an integer.
unsafe extern "C" fn convert_one(s: *mut State, to_double: u32, int: u32, dst: u32, v: u64) {
    sse::convert_with(unsafe { &mut *s }, to_double != 0, int != 0, dst as usize, v)
}

/// The interpreter's SSE instruction.
pub(super) unsafe extern "C" fn sse_one(s: *mut State, ins: *const Instruction) {
    if crate::cpu::emu::stats::on() {
        crate::cpu::emu::stats::CALLED[unsafe { (*ins).mnemonic() } as usize & 4095].fetch_add(1, Ordering::Relaxed);
    }
    unsafe { sse::exec(&mut *s, &*ins) }
}

/// Whether the translation knows it.
pub(super) fn translated(ins: &Instruction) -> bool {
    use Mnemonic as M;
    // An XMM register, or an operand the integer instructions have.
    let known = (0..ins.op_count()).all(|i| ins.op_kind(i) == OpKind::Register && ins.op_register(i).is_xmm() || plain(ins, i));
    sse::is_sse(ins)
        && known
        && match ins.mnemonic() {
            M::Movss | M::Movsd | M::Movaps | M::Movups | M::Movapd | M::Movupd | M::Movdqa | M::Movdqu | M::Movntps | M::Movntpd | M::Movntdq | M::Movnti => true,
            M::Movd | M::Movq | M::Movlps | M::Movlpd | M::Movhps | M::Movhpd | M::Movlhps | M::Movhlps => true,
            M::Andps | M::Andpd | M::Andnps | M::Andnpd | M::Orps | M::Orpd | M::Xorps | M::Xorpd | M::Pand | M::Pandn | M::Por | M::Pxor => true,
            M::Pcmpeqb | M::Pcmpeqw | M::Pcmpeqd | M::Pmovmskb => true,
            M::Comiss | M::Ucomiss | M::Comisd | M::Ucomisd => true,
            M::Cvtsi2ss | M::Cvtsi2sd | M::Cvttss2si | M::Cvttsd2si | M::Cvtss2sd | M::Cvtsd2ss => true,
            m => sse::scalar(m).is_some(),
        }
}

/// A compare's: it sets all the arithmetic flags.
pub(super) fn sets_flags(ins: &Instruction) -> bool {
    matches!(ins.mnemonic(), Mnemonic::Comiss | Mnemonic::Ucomiss | Mnemonic::Comisd | Mnemonic::Ucomisd)
}

/// A float's (or a double's) least normal number and infinity, its bits.
fn bounds(double: bool) -> (i64, i64) {
    if double { (1 << 52, 0x7FF << 52) } else { (1 << 23, 0xFF << 23) }
}

impl Translator<'_> {
    fn xmm_at(r: Register) -> i32 {
        (std::mem::offset_of!(State, xmm) + 16 * r.number()) as i32
    }

    fn xmm_load(&mut self, t: types::Type, at: i32) -> Value {
        let st_ = self.b.ins().get_pinned_reg(self.ptr);
        self.b.ins().load(t, MemFlagsData::trusted(), st_, at)
    }

    fn xmm_store(&mut self, at: i32, v: Value) {
        let st_ = self.b.ins().get_pinned_reg(self.ptr);
        self.b.ins().store(MemFlagsData::trusted(), v, st_, at);
    }

    /// Operand `i`'s low lane, or all of it: `t` read from its register or
    /// memory.
    fn sse_get(&mut self, ins: &Instruction, i: u32, t: types::Type) -> Value {
        if ins.op_kind(i) == OpKind::Memory {
            let a = self.address(ins);
            let p = self.host(a);
            return self.b.ins().load(t, MemFlagsData::new(), p, 0);
        }
        self.xmm_load(t, Self::xmm_at(ins.op_register(i)))
    }

    /// A register whole: `low` (64 bits), zeros above.
    fn sse_zeroed(&mut self, at: i32, low: Value) {
        self.xmm_store(at, low);
        let zero = self.b.ins().iconst(types::I64, 0);
        self.xmm_store(at + 8, zero);
    }

    fn all(&mut self, conditions: &[Value]) -> Value {
        let mut r = conditions[0];
        for &c in &conditions[1..] {
            r = self.b.ins().band(r, c);
        }
        r
    }

    fn magnitude(&mut self, v: Value, double: bool) -> Value {
        self.b.ins().band_imm_s(v, if double { i64::MAX } else { 0x7FFF_FFFF })
    }

    /// Whether a value (its magnitude) isn't a denormal.
    fn no_denormal(&mut self, abs: Value, double: bool) -> Value {
        let t = self.b.func.dfg.value_type(abs);
        let v = self.b.ins().iadd_imm_s(abs, -1);
        // A zero wraps round.
        let least = self.b.ins().iconst(t, bounds(double).0 - 1);
        self.b.ins().icmp(IntCC::UnsignedGreaterThanOrEqual, v, least)
    }

    /// Whether a result (its magnitude) is a normal number past the least.
    fn normal(&mut self, abs: Value, double: bool) -> Value {
        let t = self.b.func.dfg.value_type(abs);
        let (least, inf) = bounds(double);
        let past = self.b.ins().iconst(t, -(least + 1));
        let v = self.b.ins().iadd(abs, past);
        let room = self.b.ins().iconst(t, inf - least - 1);
        self.b.ins().icmp(IntCC::UnsignedLessThan, v, room)
    }

    fn zero(&mut self, abs: Value) -> Value {
        self.b.ins().icmp_imm_s(IntCC::Equal, abs, 0)
    }

    /// Whether MXCSR is as the host's own operations need it.
    fn usual(&mut self) -> Value {
        let csr = self.xmm_load(types::I32, std::mem::offset_of!(State, mxcsr) as i32);
        let csr = self.b.ins().band_imm_s(csr, (RC | FZ | DAZ | PE) as i64);
        self.b.ins().icmp_imm_s(IntCC::Equal, csr, PE as i64)
    }

    /// A lane's bits as the functions take them.
    fn wide(&mut self, v: Value) -> Value {
        if self.b.func.dfg.value_type(v) == types::I64 { v } else { self.b.ins().uextend(types::I64, v) }
    }

    /// `fast` where `ok`, else what `f` (with the state and `args`) returns.
    fn either(&mut self, ok: Value, fast: Value, f: *const (), args: &[Value]) -> Value {
        let var = self.b.declare_var(types::I32);
        self.b.def_var(var, fast);
        let (slow, done) = (self.b.create_block(), self.b.create_block());
        self.b.ins().brif(ok, done, &[], slow, &[]);
        self.b.set_cold_block(slow);
        self.b.switch_to_block(slow);
        let mut sig = Signature::new(self.host);
        sig.params.push(AbiParam::new(self.ptr));
        for &a in args {
            let t = self.b.func.dfg.value_type(a);
            sig.params.push(AbiParam::new(t));
        }
        sig.returns.push(AbiParam::new(types::I32));
        let sig = self.b.import_signature(sig);
        let f = self.b.ins().iconst(self.ptr, f as usize as i64);
        let st_ = self.b.ins().get_pinned_reg(self.ptr);
        let mut all = vec![st_];
        all.extend_from_slice(args);
        let call = self.b.ins().call_indirect(sig, f, &all);
        let r = self.b.inst_results(call)[0];
        self.b.def_var(var, r);
        self.b.ins().jump(done, &[]);
        self.b.switch_to_block(done);
        self.b.use_var(var)
    }

    /// A translated SSE instruction (a compare's flags those of `need`).
    pub(super) fn sse(&mut self, ins: &Instruction, need: u32) {
        use Mnemonic as M;
        let m = ins.mnemonic();
        let xmm = |i: u32| ins.op_kind(i) == OpKind::Register && ins.op_register(i).is_xmm();
        let (to, from) = (xmm(0).then(|| Self::xmm_at(ins.op_register(0))), xmm(1).then(|| Self::xmm_at(ins.op_register(1))));
        const ALL: types::Type = types::I8X16;
        match m {
            M::Movaps | M::Movups | M::Movapd | M::Movupd | M::Movdqa | M::Movdqu | M::Movntps | M::Movntpd | M::Movntdq => {
                let v = self.sse_get(ins, 1, ALL);
                match to {
                    Some(at) => self.xmm_store(at, v),
                    None => {
                        let a = self.address(ins);
                        self.write(a, 16, v);
                    }
                }
            }
            M::Movss | M::Movsd | M::Movlps | M::Movlpd => {
                let (t, size) = if m == M::Movss { (types::I32, 4) } else { (types::I64, 8) };
                let v = self.sse_get(ins, 1, t);
                match (to, from) {
                    (None, _) => {
                        let a = self.address(ins);
                        self.write(a, size, v);
                    }
                    (Some(at), None) if matches!(m, M::Movss | M::Movsd) => {
                        let v = self.wide(v);
                        self.sse_zeroed(at, v);
                    }
                    (Some(at), _) => self.xmm_store(at, v),
                }
            }
            M::Movhps | M::Movhpd => match to {
                Some(at) => {
                    let v = self.sse_get(ins, 1, types::I64);
                    self.xmm_store(at + 8, v);
                }
                None => {
                    let v = self.xmm_load(types::I64, from.unwrap() + 8);
                    let a = self.address(ins);
                    self.write(a, 8, v);
                }
            },
            M::Movlhps => {
                let v = self.xmm_load(types::I64, from.unwrap());
                self.xmm_store(to.unwrap() + 8, v);
            }
            M::Movhlps => {
                let v = self.xmm_load(types::I64, from.unwrap() + 8);
                self.xmm_store(to.unwrap(), v);
            }
            M::Movq => {
                let v = self.sse_get(ins, 1, types::I64);
                match to {
                    Some(at) => self.sse_zeroed(at, v),
                    None => {
                        let a = self.address(ins);
                        self.write(a, 8, v);
                    }
                }
            }
            M::Movd | M::Movnti => {
                let v = match from {
                    Some(at) => self.xmm_load(types::I32, at),
                    None => {
                        let o = self.opnd(ins, 1);
                        self.get(o, 4)
                    }
                };
                match to {
                    Some(at) => {
                        let v = self.wide(v);
                        self.sse_zeroed(at, v);
                    }
                    None => {
                        let o = self.opnd(ins, 0);
                        self.put(o, 4, v);
                    }
                }
            }
            M::Andps | M::Andpd | M::Andnps | M::Andnpd | M::Orps | M::Orpd | M::Xorps | M::Xorpd | M::Pand | M::Pandn | M::Por | M::Pxor => {
                let at = to.unwrap();
                // A register cleared, the usual way.
                let v = if from == to && matches!(m, M::Xorps | M::Xorpd | M::Pxor) {
                    let zero = self.b.ins().iconst(types::I64, 0);
                    return self.sse_zeroed(at, zero);
                } else {
                    let b = self.sse_get(ins, 1, ALL);
                    let a = self.xmm_load(ALL, at);
                    match m {
                        M::Andps | M::Andpd | M::Pand => self.b.ins().band(a, b),
                        M::Andnps | M::Andnpd | M::Pandn => {
                            let a = self.b.ins().bnot(a);
                            self.b.ins().band(a, b)
                        }
                        M::Orps | M::Orpd | M::Por => self.b.ins().bor(a, b),
                        _ => self.b.ins().bxor(a, b),
                    }
                };
                self.xmm_store(at, v);
            }
            M::Pcmpeqb | M::Pcmpeqw | M::Pcmpeqd => {
                let t = if m == M::Pcmpeqb { types::I8X16 } else if m == M::Pcmpeqw { types::I16X8 } else { types::I32X4 };
                let b = self.sse_get(ins, 1, t);
                let a = self.xmm_load(t, to.unwrap());
                let v = self.b.ins().icmp(IntCC::Equal, a, b);
                self.xmm_store(to.unwrap(), v);
            }
            M::Pmovmskb => {
                let v = self.xmm_load(ALL, from.unwrap());
                let v = self.b.ins().vhigh_bits(types::I32, v);
                let o = self.opnd(ins, 0);
                self.put(o, 4, v);
            }
            M::Comiss | M::Ucomiss | M::Comisd | M::Ucomisd => {
                let double = matches!(m, M::Comisd | M::Ucomisd);
                let (int, float) = if double { (types::I64, types::F64) } else { (types::I32, types::F32) };
                let b = self.sse_get(ins, 1, int);
                let a = self.xmm_load(int, to.unwrap());
                let (fa, fb) = (self.b.ins().bitcast(float, MemFlagsData::new(), a), self.b.ins().bitcast(float, MemFlagsData::new(), b));
                let ordered = self.b.ins().fcmp(FloatCC::Ordered, fa, fb);
                let (xa, xb) = (self.magnitude(a, double), self.magnitude(b, double));
                let (da, db) = (self.no_denormal(xa, double), self.no_denormal(xb, double));
                let ok = self.all(&[ordered, da, db]);
                let less = self.b.ins().fcmp(FloatCC::LessThan, fa, fb);
                let equal = self.b.ins().fcmp(FloatCC::Equal, fa, fb);
                let (less, equal) = (self.bit(less, CF), self.bit(equal, ZF));
                let flags = self.b.ins().bor(less, equal);
                let quiet = matches!(m, M::Ucomiss | M::Ucomisd) as u32;
                let args = [self.iconst(double as u32), self.iconst(quiet), self.iconst(ins.op_register(0).number() as u32), self.wide(b)];
                let flags = self.either(ok, flags, compare_one as *const (), &args);
                self.set_flags(need, flags);
            }
            M::Cvtsi2sd => {
                let o = self.opnd(ins, 1);
                let v = self.get(o, 4);
                let v = self.b.ins().fcvt_from_sint(types::F64, v);
                self.xmm_store(to.unwrap(), v);
            }
            M::Cvtsi2ss => {
                let o = self.opnd(ins, 1);
                let v = self.get(o, 4);
                let bits = self.wide(v);
                let ok = self.usual();
                let ways = self.guarded(ok);
                let r = self.b.ins().fcvt_from_sint(types::F32, v);
                self.xmm_store(to.unwrap(), r);
                self.slow(ways, convert_one as *const (), &[Arg::K(0), Arg::K(1), Arg::K(ins.op_register(0).number() as u32), Arg::V(bits)]);
            }
            M::Cvtss2sd => {
                let b = self.sse_get(ins, 1, types::I32);
                let f = self.b.ins().bitcast(types::F32, MemFlagsData::new(), b);
                let bits = self.wide(b);
                let number = self.b.ins().fcmp(FloatCC::Ordered, f, f);
                let abs = self.magnitude(b, false);
                let no_denormal = self.no_denormal(abs, false);
                let ok = self.all(&[number, no_denormal]);
                let ways = self.guarded(ok);
                let r = self.b.ins().fpromote(types::F64, f);
                self.xmm_store(to.unwrap(), r);
                self.slow(ways, convert_one as *const (), &[Arg::K(1), Arg::K(0), Arg::K(ins.op_register(0).number() as u32), Arg::V(bits)]);
            }
            M::Cvtsd2ss => {
                let b = self.sse_get(ins, 1, types::I64);
                let f = self.b.ins().bitcast(types::F64, MemFlagsData::new(), b);
                let r = self.b.ins().fdemote(types::F32, f);
                let bits = self.b.ins().bitcast(types::I32, MemFlagsData::new(), r);
                let abs = self.magnitude(bits, false);
                let normal = self.normal(abs, false);
                let from = self.magnitude(b, true);
                let zero = self.zero(from);
                let good = self.b.ins().bor(normal, zero);
                let usual = self.usual();
                let ok = self.all(&[good, usual]);
                let ways = self.guarded(ok);
                self.xmm_store(to.unwrap(), r);
                self.slow(ways, convert_one as *const (), &[Arg::K(0), Arg::K(0), Arg::K(ins.op_register(0).number() as u32), Arg::V(b)]);
            }
            M::Cvttss2si | M::Cvttsd2si => {
                let double = m == M::Cvttsd2si;
                let v = self.sse_get(ins, 1, if double { types::I64 } else { types::I32 });
                let f = self.b.ins().bitcast(if double { types::F64 } else { types::F32 }, MemFlagsData::new(), v);
                let f = if double { f } else { self.b.ins().fpromote(types::F64, f) };
                let (least, most) = (self.b.ins().f64const(-2147483649.0), self.b.ins().f64const(2147483648.0));
                let above = self.b.ins().fcmp(FloatCC::GreaterThan, f, least);
                let below = self.b.ins().fcmp(FloatCC::LessThan, f, most);
                // Towards zero whatever the rounding: only the inexact flag.
                let csr = self.xmm_load(types::I32, std::mem::offset_of!(State, mxcsr) as i32);
                let inexact = self.b.ins().band_imm_s(csr, PE as i64);
                let inexact = self.b.ins().icmp_imm_s(IntCC::NotEqual, inexact, 0);
                let ok = self.all(&[above, below, inexact]);
                let r = self.b.ins().fcvt_to_sint_sat(types::I32, f);
                let args = [self.iconst(double as u32), self.wide(v)];
                let r = self.either(ok, r, to_int_one as *const (), &args);
                let o = self.opnd(ins, 0);
                self.put(o, 4, r);
            }
            _ => {
                let (op, double) = sse::scalar(m).expect("a scalar operation");
                let (int, float) = if double { (types::I64, types::F64) } else { (types::I32, types::F32) };
                let at = to.unwrap();
                let b = self.sse_get(ins, 1, int);
                let a = self.xmm_load(int, at);
                let (fa, fb) = (self.b.ins().bitcast(float, MemFlagsData::new(), a), self.b.ins().bitcast(float, MemFlagsData::new(), b));
                let r = match op {
                    Op::Add => self.b.ins().fadd(fa, fb),
                    Op::Sub => self.b.ins().fsub(fa, fb),
                    Op::Mul => self.b.ins().fmul(fa, fb),
                    Op::Div => self.b.ins().fdiv(fa, fb),
                    Op::Sqrt => self.b.ins().sqrt(fb),
                };
                let bits = self.b.ins().bitcast(int, MemFlagsData::new(), r);
                let (xa, xb, xr) = (self.magnitude(a, double), self.magnitude(b, double), self.magnitude(bits, double));
                // The result normal, or a zero that's exact.
                let normal = self.normal(xr, double);
                let mut zero = self.zero(xr);
                if !matches!(op, Op::Add | Op::Sub) {
                    let za = self.zero(xa);
                    let zb = self.zero(xb);
                    let exact = match op {
                        Op::Mul => self.b.ins().bor(za, zb),
                        Op::Div => za,
                        _ => zb,
                    };
                    zero = self.b.ins().band(zero, exact);
                }
                let good = self.b.ins().bor(normal, zero);
                let db = self.no_denormal(xb, double);
                let da = if op == Op::Sqrt { db } else { self.no_denormal(xa, double) };
                let usual = self.usual();
                let ok = self.all(&[good, da, db, usual]);
                let wide = self.wide(b);
                let ways = self.guarded(ok);
                self.xmm_store(at, r);
                self.slow(ways, arith_one as *const (), &[Arg::K(op as u32), Arg::K(double as u32), Arg::K(ins.op_register(0).number() as u32), Arg::V(wide)]);
            }
        }
    }
}
