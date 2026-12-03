//! The emulator checked against the processor form by form: each form of
//! instruction (iced's `Code`) the game's code has, a few of its
//! instructions as the code has them (registers, immediates), each run on
//! many random inputs (registers, flags, the x87 or MMX, the memory it
//! reads) by the processor (compat32) and by the emulator, the results
//! compared as `diff.rs` compares them, the memory too. Where `diff.rs`
//! sees what the game happens to run, this sees every form, on inputs the
//! game may never give (`tests/forms.rs`). With `WC3_FORMS_JIT=1` an
//! instruction the JIT translates is compiled alone and run so.
//!
//! An instruction runs natively in a stub: the host's registers kept, the
//! x87 loaded by `frstor`, the flags by `popfd`, the registers by `mov`s,
//! the instruction, the registers stored by `mov`s, then the flags and the
//! x87 (`fnsave`). Its memory is a buffer of its own: a memory operand's
//! registers are made to point in it (the base made what's left after the
//! index and displacement; an absolute address written in again), the
//! stack too (ESP, EBP), strings' ESI and EDI; a case whose memory isn't
//! all in it isn't run.
//!
//! Not checked: what jumps (its target is no stub's), what traps or the
//! user mode can't run (privileged, I/O, segment registers, FS's memory,
//! 16-bit addresses), what's past the processor the emulator is (SSE ...), `cpuid` and `rdtsc`
//! (its own answers). A division's operands are made what doesn't trap; a
//! `popf`'s value hasn't the trap flag. The x87's control word is the
//! game's precisions (24 and 53 bits: a double can't hold 64), its
//! rounding any; a case with an x87 value past a double's normal range
//! (the x87's exponent's is wider: `emu/fpu.rs`) isn't compared. The
//! emulator panicking is said as such: a form it doesn't know.

use super::diff::{self, Native, X87};
use super::emu::{self, State};
use super::Cpu;
use crate::mem;
use iced_x86::{Code, Decoder, DecoderOptions, Encoder, FlowControl, Instruction, InstructionInfoFactory, Mnemonic, OpKind, Register};
use std::collections::BTreeMap;

/// The buffer an instruction's memory is in, and where in it things are.
const BUFFER: u32 = 0x2000;
const TARGET: u32 = 0xC00;
const STACK: u32 = 0x1800;
const FRAME: u32 = 0x1400;
const SOURCE: u32 = 0x400;
const DESTINATION: u32 = 0x700;

/// A form's instructions taken from the code (at most).
const SAMPLES: usize = 4;

/// What a form's check found.
pub struct Form {
    pub code: Code,
    /// Its instructions in the code.
    pub count: usize,
    /// The cases run, the ones differing.
    pub run: u32,
    pub differing: u32,
    /// The emulator doesn't know it.
    pub panicked: bool,
    /// The first difference: the instruction, its input, what differed.
    pub first: Option<String>,
}

/// The forms of `code` (pieces of it: their addresses and bytes), each
/// instruction kept run on `cases` inputs (from `seed`).
pub fn check(cpu: &mut dyn Cpu, code: &[(u32, &[u8])], cases: u32, seed: u64) -> Vec<Form> {
    let mut forms: BTreeMap<Code, (usize, Vec<Instruction>)> = BTreeMap::new();
    for &(at, bytes) in code {
        let mut d = Decoder::with_ip(32, bytes, at as u64, DecoderOptions::NONE);
        while d.can_decode() {
            let i = d.decode();
            if i.is_invalid() || !checkable(&i) {
                continue;
            }
            let f = forms.entry(i.code()).or_default();
            f.0 += 1;
            if f.1.len() < SAMPLES && !f.1.iter().any(|s| same_operands(s, &i)) {
                f.1.push(i);
            }
        }
    }
    let mut t = Tester::new(seed);
    let mut out = Vec::new();
    for (code, (count, samples)) in forms {
        let mut f = Form { code, count, run: 0, differing: 0, panicked: false, first: None };
        'samples: for s in &samples {
            for _ in 0..cases {
                match t.case(cpu, s) {
                    Outcome::Skipped => {}
                    Outcome::Same => f.run += 1,
                    Outcome::Panicked => {
                        f.panicked = true;
                        break 'samples;
                    }
                    Outcome::Differs(d) => {
                        f.run += 1;
                        f.differing += 1;
                        f.first.get_or_insert(d);
                    }
                }
            }
        }
        out.push(f);
    }
    out
}

/// Whether the emulator's side is the JIT's (`WC3_FORMS_JIT=1`) where it
/// translates the instruction.
fn jit() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("WC3_FORMS_JIT").is_some())
}

fn same_operands(a: &Instruction, b: &Instruction) -> bool {
    (0..a.op_count()).all(|k| a.op_kind(k) == b.op_kind(k) && a.op_register(k) == b.op_register(k) && (a.op_kind(k) != OpKind::Memory || (a.memory_base(), a.memory_index(), a.memory_index_scale()) == (b.memory_base(), b.memory_index(), b.memory_index_scale())))
}

/// Whether the instruction can be run in a stub.
fn checkable(i: &Instruction) -> bool {
    use Mnemonic as M;
    if i.flow_control() != FlowControl::Next {
        return false;
    }
    // The processor the emulator is (its `cpuid`): a Pentium with MMX and CMOV
    // (not what only older ones had).
    let foreign = i.cpuid_features().iter().any(|f| {
        use iced_x86::CpuidFeature as F;
        !matches!(f, F::INTEL8086 | F::INTEL186 | F::INTEL286 | F::INTEL386 | F::INTEL486 | F::FPU | F::FPU287 | F::FPU387 | F::CMOV | F::CX8 | F::MMX)
    });
    let special = (0..i.op_count()).any(|k| {
        i.op_kind(k) == OpKind::Register && {
            let r = i.op_register(k);
            r.is_segment_register() || r.is_cr() || r.is_dr() || r.is_tr()
        }
    });
    let memory = (0..i.op_count()).any(|k| i.op_kind(k) == OpKind::Memory);
    let wide = memory && (i.memory_base().size() == 2 || i.memory_index().size() == 2 || i.memory_displ_size() == 2);
    let segment = memory && matches!(i.memory_segment(), Register::FS | Register::GS) || i.segment_prefix() == Register::FS || i.segment_prefix() == Register::GS;
    let banned = matches!(
        i.mnemonic(),
        M::In | M::Out | M::Insb | M::Insw | M::Insd | M::Outsb | M::Outsw | M::Outsd | M::Hlt | M::Cli | M::Sti | M::Clts | M::Lgdt | M::Lidt | M::Lldt | M::Ltr | M::Lmsw
            | M::Sgdt | M::Sidt | M::Sldt | M::Str | M::Smsw | M::Invd | M::Wbinvd | M::Invlpg | M::Rdmsr | M::Wrmsr | M::Rdpmc | M::Rdtsc | M::Cpuid | M::Lar | M::Lsl
            | M::Verr | M::Verw | M::Arpl | M::Lds | M::Les | M::Lfs | M::Lgs | M::Lss | M::Bound
    ) || i.mnemonic() == M::Aam && i.immediate8() == 0
        || i.mnemonic() == M::Aad && i.immediate8() == 0
        // A nesting level's frame pointers, a frame past the buffer (its
        // new top is written to): where the buffer isn't.
        || i.mnemonic() == M::Enter && (i.immediate8_2nd() != 0 || i.immediate16() as u32 > STACK - 0x100);
    !(foreign || special || wide || segment || banned)
}

enum Outcome {
    Skipped,
    Same,
    Differs(String),
    Panicked,
}

struct Tester {
    rng: u64,
    stub: u32,
    data: u32,
    buffer: u32,
    emu: Box<State>,
    info: InstructionInfoFactory,
}

/// The data page: the host's ESP, the input, the output.
const SAVED: u32 = 0;
const IN: u32 = 0x10;
const IN_FLAGS: u32 = 0x30;
const IN_X87: u32 = 0x40;
const OUT: u32 = 0x100;
const OUT_FLAGS: u32 = 0x120;
const OUT_X87: u32 = 0x140;

impl Tester {
    fn new(seed: u64) -> Self {
        Tester {
            rng: seed | 1,
            stub: mem::map(0, 0x1000, true).expect("a page for the stub"),
            data: mem::map(0, 0x1000, false).expect("a page for the data"),
            buffer: mem::map(0, BUFFER, false).expect("the buffer"),
            emu: State::new(0, 0),
            info: InstructionInfoFactory::new(),
        }
    }

    fn next(&mut self) -> u64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        self.rng
    }

    /// A value of a register or memory: the edges as often as not.
    fn value(&mut self) -> u32 {
        const EDGES: [u32; 12] = [0, 1, 2, 0xFFFF_FFFF, 0x8000_0000, 0x7FFF_FFFF, 0x80, 0x7F, 0xFF, 0x8000, 0x7FFF, 0xFFFF];
        let r = self.next();
        match r % 4 {
            0 => EDGES[(r >> 8) as usize % EDGES.len()],
            1 => (r >> 8) as u32 & 0xFF,
            _ => (r >> 16) as u32,
        }
    }

    /// A value of the x87's.
    fn real(&mut self) -> f64 {
        const EDGES: [f64; 10] = [0.0, -0.0, 1.0, -1.0, 0.5, f64::INFINITY, f64::NEG_INFINITY, f64::NAN, f64::MIN_POSITIVE, 1e300];
        let r = self.next();
        match r % 5 {
            0 => EDGES[(r >> 8) as usize % EDGES.len()],
            1 => ((r >> 8) as i32 % 1000) as f64,
            2 => f64::from_bits(self.next()),
            _ => ((r >> 11) as f64 / (1u64 << 53) as f64 - 0.5) * 10f64.powi((r >> 3) as i32 % 20 - 10),
        }
    }

    fn case(&mut self, cpu: &mut dyn Cpu, sample: &Instruction) -> Outcome {
        let b = self.buffer;
        let mut ins = *sample;
        let mut r: [u32; 8] = std::array::from_fn(|_| self.value());
        let flags = 0x202 | (self.next() as u32 & (emu::exec::CF | emu::exec::PF | emu::exec::AF | emu::exec::ZF | emu::exec::SF | emu::exec::DF | emu::exec::OF));
        let mut memory: Vec<u8> = (0..BUFFER).map(|_| self.next() as u8).collect();
        let n = |reg: Register| reg.full_register32().number() - Register::EAX.number();
        r[4] = b + STACK;
        r[5] = b + FRAME;
        if is_string(&ins) {
            r[6] = b + SOURCE;
            r[7] = b + DESTINATION;
            if ins.has_rep_prefix() || ins.has_repne_prefix() {
                r[1] = self.next() as u32 % 17;
            }
        }
        if ins.mnemonic() == Mnemonic::Xlatb {
            r[3] = b + TARGET;
        }
        if (0..ins.op_count()).any(|k| ins.op_kind(k) == OpKind::Memory) {
            let target = b + TARGET + (self.next() as u32 % 0x100);
            let disp = ins.memory_displacement32();
            let (base, index, scale) = (ins.memory_base(), ins.memory_index(), ins.memory_index_scale());
            match (base, index) {
                (Register::None, Register::None) => ins.set_memory_displacement32(target),
                (Register::None, x) => {
                    let t = target.wrapping_sub(disp);
                    r[n(x)] = t / scale;
                    if !t.is_multiple_of(scale) {
                        return Outcome::Skipped;
                    }
                }
                (x, Register::None) => r[n(x)] = target.wrapping_sub(disp),
                (x, y) if x == y => {
                    // v·(1 + scale): odd but for scale 1.
                    let t = target.wrapping_sub(disp);
                    let m = 1 + scale;
                    if m.is_multiple_of(2) && !t.is_multiple_of(2) {
                        return Outcome::Skipped;
                    }
                    r[n(x)] = if m.is_multiple_of(2) { t / 2 } else { t.wrapping_mul(inverse(m)) };
                }
                (x, y) => {
                    let v = self.next() as u32 % 64;
                    r[n(y)] = v;
                    r[n(x)] = target.wrapping_sub(disp).wrapping_sub(v.wrapping_mul(scale));
                }
            }
        }
        // The memory it uses, all in the buffer.
        let Some(used) = self.used(&ins, &r) else { return Outcome::Skipped };
        if used.iter().any(|&(a, s)| a.wrapping_sub(b) >= BUFFER || a.wrapping_sub(b) + s > BUFFER) {
            return Outcome::Skipped;
        }
        if matches!(ins.mnemonic(), Mnemonic::Popfd | Mnemonic::Popf) {
            let at = (r[4] - b) as usize;
            memory[at + 1] &= !0x01; // TF
            if ins.mnemonic() == Mnemonic::Popfd {
                memory[at + 2] &= !0x04; // AC
            }
        }
        if !self.dividable(&ins, &mut r, &mut memory) {
            return Outcome::Skipped;
        }
        let (x87, images) = self.x87(emu::mmx::is_mmx(&ins));

        // The processor.
        let at = self.stub + 0x100;
        let Ok(bytes) = encode(&ins, at) else { return Outcome::Skipped };
        let d = self.data;
        let stub = stub(d, at - self.stub, &bytes);
        unsafe {
            mem::write(self.stub, &stub);
            mem::write(b, &memory);
            for (k, v) in r.iter().enumerate() {
                mem::write_u32(d + IN + 4 * k as u32, *v);
            }
            mem::write_u32(d + IN_FLAGS, flags);
            mem::write(d + IN_X87, &fnsave_image(&x87, &images));
        }
        cpu.call(self.stub, &[]);
        let native = unsafe {
            Native {
                eip: at + bytes.len() as u32,
                r: std::array::from_fn(|k| mem::read_u32(d + OUT + 4 * k as u32)),
                flags: mem::read_u32(d + OUT_FLAGS),
                x87: from_fnsave(mem::slice(d + OUT_X87, 108)),
            }
        };
        let native_memory = unsafe { mem::slice(b, BUFFER) }.to_vec();

        // The emulator.
        unsafe { mem::write(b, &memory) };
        let e = &mut self.emu;
        e.r = r;
        e.eip = at;
        e.flags = flags;
        e.fpu.load(x87.cw, x87.sw, x87.valid, x87.st);
        e.fpu.mm = x87.mm;
        let hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        // The instruction compiled (`WC3_FORMS_JIT`) if the JIT translates it.
        let compiled = jit() && emu::jit::translated(&ins);
        let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if compiled {
                let i = Decoder::with_ip(32, &bytes, at as u64, DecoderOptions::NONE).decode();
                emu::jit::run_compiled(e, &[i]);
            } else {
                emu::step(e)
            }
        }));
        std::panic::set_hook(hook);
        if let Err(e) = ok {
            // A form the interpreter knows the JIT must too.
            if compiled {
                let m = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()));
                return Outcome::Differs(format!("compiled, it panicked: {}", m.unwrap_or_default()));
            }
            return Outcome::Panicked;
        }
        // The x87's exponent's range is wider than a double's: a value past
        // a double's normal range isn't the emulator's to hold.
        let beyond = |v: f64| v != 0.0 && v.abs() < f64::MIN_POSITIVE;
        if (0..8).any(|i| beyond(native.x87.st[i]) || beyond(e.fpu.st(i as u32))) {
            return Outcome::Skipped;
        }
        let emulated = unsafe { mem::slice(b, BUFFER) }.to_vec();
        let mut diffs = diff::differences(&ins, r[1], &native, e);
        if !matches!(ins.mnemonic(), Mnemonic::Fnstenv | Mnemonic::Fstenv | Mnemonic::Fnsave | Mnemonic::Fsave) {
            for (k, (x, y)) in native_memory.iter().zip(&emulated).enumerate() {
                if x != y {
                    diffs.push(format!("[buffer+{k:#x}] {x:02x}, emulated {y:02x}"));
                    break;
                }
            }
        }
        if diffs.is_empty() {
            return Outcome::Same;
        }
        let st: Vec<String> = (0..8).filter(|&i| x87.valid & 1 << (((x87.sw as u32 >> 11) + i) & 7) != 0).map(|i| format!("st({i}) {:e}", x87.st[i as usize])).collect();
        Outcome::Differs(format!(
            "{sample}: {}\n    before: eax {:08x} ecx {:08x} edx {:08x} ebx {:08x} esp {:08x} ebp {:08x} esi {:08x} edi {:08x} flags {flags:08x} cw {:04x} sw {:04x} {}",
            diffs.join("; "),
            r[0],
            r[1],
            r[2],
            r[3],
            r[4],
            r[5],
            r[6],
            r[7],
            x87.cw,
            x87.sw,
            st.join(" ")
        ))
    }

    /// The memory an instruction uses with these registers: where and its size.
    fn used(&mut self, ins: &Instruction, r: &[u32; 8]) -> Option<Vec<(u32, u32)>> {
        let value = |reg: Register, _: usize, _: usize| -> Option<u64> { Some(if reg.is_segment_register() { 0 } else { r[reg.full_register32().number() - Register::EAX.number()] as u64 }) };
        self.info.info(ins).used_memory().iter().map(|m| m.virtual_address(0, value).map(|a| (a as u32, m.memory_size().size().max(1) as u32))).collect()
    }

    /// A division's operands made what doesn't trap: the divisor not 0,
    /// the quotient in range.
    fn dividable(&mut self, ins: &Instruction, r: &mut [u32; 8], memory: &mut [u8]) -> bool {
        if !matches!(ins.mnemonic(), Mnemonic::Div | Mnemonic::Idiv) {
            return true;
        }
        let size = if ins.op_kind(0) == OpKind::Register { ins.op_register(0).size() } else { ins.memory_size().size() } as u32;
        let bits = 8 * size;
        let mask = if bits == 32 { u32::MAX } else { (1 << bits) - 1 };
        // The divisor: where it is.
        let divisor = if ins.op_kind(0) == OpKind::Register {
            let reg = ins.op_register(0);
            let k = reg.full_register32().number() - Register::EAX.number();
            let high = matches!(reg, Register::AH | Register::CH | Register::DH | Register::BH);
            let mut v = if high { r[k] >> 8 & 0xFF } else { r[k] & mask };
            if v == 0 {
                v = 1;
                r[k] = if high { r[k] & !0xFF00 | 0x100 } else { r[k] & !mask | 1 };
            }
            v
        } else {
            let Some(&(a, _)) = self.used(ins, r).as_ref().and_then(|u| u.first()) else { return false };
            let at = (a - self.buffer) as usize;
            let mut v = 0u32;
            for k in 0..size as usize {
                v |= (memory[at + k] as u32) << (8 * k);
            }
            if v == 0 {
                v = 1;
                memory[at] = 1;
            }
            v
        };
        // The dividend's low part (AL, AX, EAX) and its high one (AH, DX, EDX):
        // the divisor's register may be one of them, read again after.
        let (low, high) = match bits {
            8 => (r[0] & 0xFF, r[0] >> 8 & 0xFF),
            16 => (r[0] & 0xFFFF, r[2] & 0xFFFF),
            _ => (r[0], r[2]),
        };
        let sign = |v: u32| v & (1 << (bits - 1)) != 0;
        let (low, high) = if ins.mnemonic() == Mnemonic::Div {
            (low, high % divisor)
        } else {
            let mut low = low;
            if sign(divisor) && divisor == mask && low == 1 << (bits - 1) {
                low -= 1;
            }
            (low, if sign(low) { mask } else { 0 })
        };
        match bits {
            8 => r[0] = r[0] & !0xFFFF | high << 8 | low,
            16 => {
                r[0] = r[0] & !0xFFFF | low;
                r[2] = r[2] & !0xFFFF | high;
            }
            _ => {
                r[0] = low;
                r[2] = high;
            }
        }
        // The divisor in one of those: changed, so it's checked again.
        if ins.op_kind(0) == OpKind::Register {
            let reg = ins.op_register(0);
            let k = reg.full_register32().number() - Register::EAX.number();
            let high_byte = matches!(reg, Register::AH | Register::CH | Register::DH | Register::BH);
            let v = if high_byte { r[k] >> 8 & 0xFF } else { r[k] & mask };
            if v != divisor {
                return false;
            }
        }
        true
    }

    /// The x87 an instruction starts with (and its registers' 80 bits,
    /// ST(0) first): values or (MMX) mantissas.
    fn x87(&mut self, mmx: bool) -> (X87, [[u8; 10]; 8]) {
        let cw = [0x027F, 0x007F][self.next() as usize % 2] | (self.next() as u16 & 3) << 10;
        let top = self.next() as u16 % 8;
        let valid = if self.next().is_multiple_of(3) { self.next() as u8 } else { 0xFF };
        let mut images = [[0u8; 10]; 8];
        for img in &mut images {
            *img = if mmx {
                let mut b = [0xFF; 10];
                b[..8].copy_from_slice(&(self.value() as u64 | (self.value() as u64) << 32).to_le_bytes());
                b
            } else {
                emu::fpu::to_ext(self.real())
            };
        }
        let st = images.map(|b| emu::fpu::from_ext(&b));
        let mm = std::array::from_fn(|p| u64::from_le_bytes(images[(p + 8 - top as usize) & 7][..8].try_into().unwrap()));
        (X87 { cw, sw: top << 11, valid, st, mm }, images)
    }
}

fn is_string(ins: &Instruction) -> bool {
    (0..ins.op_count()).any(|k| matches!(ins.op_kind(k), OpKind::MemoryESEDI | OpKind::MemorySegESI | OpKind::MemoryESDI | OpKind::MemorySegSI))
}

/// The inverse of an odd number modulo 2³².
fn inverse(m: u32) -> u32 {
    let mut x = m;
    for _ in 0..5 {
        x = x.wrapping_mul(2u32.wrapping_sub(m.wrapping_mul(x)));
    }
    x
}

fn encode(ins: &Instruction, at: u32) -> Result<Vec<u8>, iced_x86::IcedError> {
    let mut e = Encoder::new(32);
    e.encode(ins, at as u64)?;
    Ok(e.take_buffer())
}

/// The stub: the instruction (its bytes) at `offset`, the data at `d`.
fn stub(d: u32, offset: u32, ins: &[u8]) -> Vec<u8> {
    let mut c = Vec::new();
    let abs = |c: &mut Vec<u8>, op: &[u8], a: u32| {
        c.extend(op);
        c.extend(a.to_le_bytes());
    };
    c.extend([0x60, 0x9C]); // pushad; pushfd
    abs(&mut c, &[0x89, 0x25], d + SAVED); // mov [saved], esp
    abs(&mut c, &[0xDD, 0x25], d + IN_X87); // frstor
    abs(&mut c, &[0xFF, 0x35], d + IN_FLAGS); // push [flags]
    c.push(0x9D); // popfd
    for k in [0u8, 1, 2, 3, 5, 6, 7, 4] {
        abs(&mut c, &[0x8B, 0x05 | k << 3], d + IN + 4 * k as u32); // mov reg, [in + 4k]
    }
    while c.len() < offset as usize {
        c.push(0x90);
    }
    assert_eq!(c.len(), offset as usize, "the stub's start is longer than its offset");
    c.extend(ins);
    for k in 0..8u8 {
        abs(&mut c, &[0x89, 0x05 | k << 3], d + OUT + 4 * k as u32); // mov [out + 4k], reg
    }
    abs(&mut c, &[0x8B, 0x25], d + SAVED); // mov esp, [saved]
    c.push(0x9C); // pushfd
    abs(&mut c, &[0x8F, 0x05], d + OUT_FLAGS); // pop [out flags]
    abs(&mut c, &[0xDD, 0x35], d + OUT_X87); // fnsave
    c.extend([0x9D, 0x61, 0xC3]); // popfd; popad; ret
    c
}

/// `frstor`'s 108 bytes (32-bit protected mode): the control, status and
/// tag words, the pointers (0), ST(0) to ST(7). A tag says what the
/// register holds (valid, zero, special) or that it's empty.
fn fnsave_image(x: &X87, regs: &[[u8; 10]; 8]) -> [u8; 108] {
    let mut out = [0u8; 108];
    let top = (x.sw >> 11 & 7) as usize;
    let mut tag = 0u16;
    for p in 0..8 {
        let img = &regs[(p + 8 - top) & 7];
        let exp = u16::from_le_bytes([img[8], img[9]]) & 0x7FFF;
        let mant = u64::from_le_bytes(img[..8].try_into().unwrap());
        let t = if x.valid & 1 << p == 0 {
            3
        } else if exp == 0 && mant == 0 {
            1
        } else if exp == 0 || exp == 0x7FFF || mant >> 63 == 0 {
            2
        } else {
            0
        };
        tag |= t << (2 * p);
    }
    out[0..2].copy_from_slice(&x.cw.to_le_bytes());
    out[4..6].copy_from_slice(&x.sw.to_le_bytes());
    out[8..10].copy_from_slice(&tag.to_le_bytes());
    for (i, r) in regs.iter().enumerate() {
        out[28 + 10 * i..38 + 10 * i].copy_from_slice(r);
    }
    out
}

/// The x87 from `fnsave`'s bytes.
fn from_fnsave(b: &[u8]) -> X87 {
    let w = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]);
    let (cw, sw, tag) = (w(0), w(4), w(8));
    let valid = (0..8).fold(0u8, |v, p| if tag >> (2 * p) & 3 != 3 { v | 1 << p } else { v });
    let regs: [&[u8]; 8] = std::array::from_fn(|i| &b[28 + 10 * i..38 + 10 * i]);
    let st = regs.map(emu::fpu::from_ext);
    let top = (sw >> 11 & 7) as usize;
    let mm = std::array::from_fn(|p| u64::from_le_bytes(regs[(p + 8 - top) & 7][..8].try_into().unwrap()));
    X87 { cw, sw, valid, st, mm }
}
