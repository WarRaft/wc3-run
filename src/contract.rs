//! What a function of Game.dll promises beyond its arguments: checked for
//! each one replaced in Rust (`wc3-run contract <game.dll>`), from the
//! whole binary's code.
//!
//! - **Entries.** Every place the code goes to: direct jumps and calls,
//!   and every address the relocations name (a function pointer, a vtable,
//!   a switch's jump table). One inside a replaced function's body that
//!   isn't its start is a hidden entry: the compiler sharing a tail, a
//!   jump into its middle. The first 5 bytes are overwritten by the jump
//!   to ours: one into them is a problem; one into the rest runs the
//!   original's code, as it is, with what the jump's source has.
//! - **Exits.** The body: what's reached from the start by jumps and falls,
//!   to its returns. A jump leaving it (a tail call, code shared with
//!   another function) or one through a register or memory (a switch).
//! - **Registers.** A caller compiled knowing the callee (link-time code
//!   generation) may keep a value in ECX or EDX across the call when the
//!   callee leaves them alone, or read what it leaves there. At each call
//!   site, the registers the caller reads after the call before writing
//!   them; what the original's body writes; what ours gives back (EAX the
//!   result, EDX its high half, ECX whatever the host left).

use crate::pe::Pe;
use iced_x86::{Decoder, DecoderOptions, FlowControl, Instruction, InstructionInfoFactory, Mnemonic, OpAccess, Register};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The decoded code: each instruction at its address, in order.
pub struct Code {
    /// The code section's bytes, from `text.0`.
    pub bytes: Vec<u8>,
    pub base: u32,
    pub text: (u32, u32),
    pub ins: BTreeMap<u32, Instruction>,
    /// Who goes where: target → (source, kind).
    pub refs: HashMap<u32, Vec<(u32, &'static str)>>,
}

fn text_section(pe: &Pe) -> Option<&crate::pe::Section> {
    pe.sections.iter().find(|s| s.characteristics & 0x20 != 0)
}

/// Decodes the code section (a linear sweep: data inside it decodes as
/// junk, the relocations still name what's code), and gathers references.
impl Code {
    /// The instruction at `a`: the linear decoding's, or decoded there (a
    /// sweep can go past a start, out of step after data).
    pub fn at(&self, a: u32) -> Option<Instruction> {
        if let Some(i) = self.ins.get(&a) {
            return Some(*i);
        }
        if !(self.text.0..self.text.1).contains(&a) {
            return None;
        }
        let off = (a - self.text.0) as usize;
        let mut d = Decoder::with_ip(32, &self.bytes[off..(off + 16).min(self.bytes.len())], a as u64, DecoderOptions::NONE);
        let i = d.decode();
        (!i.is_invalid()).then_some(i)
    }
}

pub fn decode(bytes: &[u8], pe: &Pe) -> Result<Code, String> {
    let t = text_section(pe).ok_or("no code section")?;
    let base = pe.image_base;
    let start = base + t.va;
    let data = &bytes[t.raw as usize..(t.raw + t.raw_size.min(t.virtual_size.max(t.raw_size))) as usize];
    let mut ins = BTreeMap::new();
    let mut refs: HashMap<u32, Vec<(u32, &'static str)>> = HashMap::new();
    let mut d = Decoder::with_ip(32, data, start as u64, DecoderOptions::NONE);
    let mut i = Instruction::default();
    while d.can_decode() {
        d.decode_out(&mut i);
        let at = i.ip32();
        match i.flow_control() {
            FlowControl::Call | FlowControl::UnconditionalBranch | FlowControl::ConditionalBranch if i.near_branch_target() != 0 => {
                let kind = match i.flow_control() {
                    FlowControl::Call => "call",
                    FlowControl::UnconditionalBranch => "jmp",
                    _ => "jcc",
                };
                refs.entry(i.near_branch32()).or_default().push((at, kind));
            }
            _ => {}
        }
        ins.insert(at, i);
    }
    // The relocations: every absolute address the image holds.
    let end = start + t.virtual_size.max(t.raw_size);
    let mut words = std::collections::HashSet::new();
    if let Some(&(rva, size)) = pe.dirs.get(5) {
        let off = |rva: u32| pe.sections.iter().find(|s| (s.va..s.va + s.raw_size).contains(&rva)).map(|s| (s.raw + rva - s.va) as usize);
        let mut p = rva;
        while p < rva + size {
            let Some(o) = off(p) else { break };
            let page = u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
            let block = u32::from_le_bytes(bytes[o + 4..o + 8].try_into().unwrap());
            if block < 8 {
                break;
            }
            for k in 0..(block - 8) / 2 {
                let e = u16::from_le_bytes(bytes[o + 8 + 2 * k as usize..o + 10 + 2 * k as usize].try_into().unwrap());
                if e >> 12 != 3 {
                    continue;
                }
                let at_rva = page + (e & 0xFFF) as u32;
                let Some(ao) = off(at_rva) else { continue };
                words.insert(base + at_rva);
                let v = u32::from_le_bytes(bytes[ao..ao + 4].try_into().unwrap());
                if (start..end).contains(&v) {
                    refs.entry(v).or_default().push((base + at_rva, "pointer"));
                }
            }
            p += block;
        }
    }
    // What decodes from within an absolute address is no instruction (that's
    // an operand's word, or a switch's table swept as code): it goes nowhere.
    for v in refs.values_mut() {
        v.retain(|&(from, kind)| kind == "pointer" || !(0..4).any(|k| words.contains(&(from - k))));
    }
    refs.retain(|_, v| !v.is_empty());
    Ok(Code { bytes: data.to_vec(), base, text: (start, end), ins, refs })
}

/// A function's body: the instructions reached from `entry` by falls and
/// direct jumps (a jump to another function's start a tail call, not
/// followed), and how it leaves.
pub struct Body {
    pub at: BTreeSet<u32>,
    /// Its switches' tables: where each starts and ends.
    pub tables: Vec<(u32, u32)>,
    pub exits: Vec<String>,
    pub writes: BTreeSet<&'static str>,
    pub calls: usize,
}

const REGS: [(Register, &str); 7] =
    [(Register::EAX, "eax"), (Register::ECX, "ecx"), (Register::EDX, "edx"), (Register::EBX, "ebx"), (Register::ESI, "esi"), (Register::EDI, "edi"), (Register::EBP, "ebp")];

fn reg_name(r: Register) -> Option<&'static str> {
    let full = r.full_register32();
    REGS.iter().find(|(x, _)| *x == full).map(|(_, n)| *n)
}

pub fn body(code: &Code, entry: u32, starts: &BTreeSet<u32>) -> Body {
    body_tails(code, entry, starts, false)
}

/// The replacements that make their original's tail jumps themselves (a
/// `jmp` out a call of theirs): their jumps not followed, not exits.
const TAILS: &[&str] = &["Unwind_Funclet", "Native_Calls", "Call_Chain", EXACT, "SRgnDeleteRegion"];

/// Families whose ours leaves ECX, EDX and EAX as the original does (ECX
/// the thunk's put back, EDX and EAX the ops' registers, as they came where
/// the original leaves them): callers reading them after aren't a problem.
const KEEPS: &[&str] = &["Native_Calls", "Call_Chain", EXACT];

/// Those whose result is 64 bits, its high half in EDX, ours's too (the
/// check compares it): callers read it.
const IN_EDX: &[&str] = &["__alldiv", "__allrem", "__aulldiv"];

/// Those of them that give ECX too as the original leaves it (their thunk
/// doesn't put the caller's back): what callers read after is never a
/// problem.
pub const EXACT: &str = "Call_Chain_Regs";

/// [`body`]; `tails`, an unconditional jump out of the function (to before
/// it, or to the next one's start or past it) a tail call (a call).
pub fn body_tails(code: &Code, entry: u32, starts: &BTreeSet<u32>, tails: bool) -> Body {
    let next_start = starts.range(entry + 1..).next().copied().unwrap_or(u32::MAX);
    let mut at = BTreeSet::new();
    let mut exits = Vec::new();
    let mut tables = Vec::new();
    let mut writes = BTreeSet::new();
    let mut calls = 0;
    let mut todo = vec![entry];
    let mut info = InstructionInfoFactory::new();
    while let Some(a) = todo.pop() {
        if at.contains(&a) || at.len() > 4000 {
            continue;
        }
        let Some(i) = code.at(a) else {
            exits.push(format!("{a:#x}: no instruction decodes there"));
            continue;
        };
        let i = &i;
        at.insert(a);
        for u in info.info(i).used_registers() {
            if matches!(u.access(), OpAccess::Write | OpAccess::ReadWrite | OpAccess::CondWrite | OpAccess::ReadCondWrite)
                && let Some(n) = reg_name(u.register())
            {
                writes.insert(n);
            }
        }
        let next = i.next_ip32();
        match i.flow_control() {
            FlowControl::Next => todo.push(next),
            FlowControl::Call => {
                calls += 1;
                todo.push(next);
            }
            FlowControl::IndirectCall => {
                calls += 1;
                todo.push(next);
            }
            FlowControl::ConditionalBranch => {
                todo.push(next);
                todo.push(i.near_branch32());
            }
            FlowControl::UnconditionalBranch => {
                let t = i.near_branch32();
                if tails && !(entry..next_start).contains(&t) {
                    calls += 1;
                } else if t != entry && starts.contains(&t) {
                    exits.push(format!("{a:#x}: jmp {t:#x}, another function's start (a tail call)"));
                } else {
                    todo.push(t);
                }
            }
            // `jmp [import]`: a tail call to an imported function (its
            // slot a relocation into the import table), not a switch.
            FlowControl::IndirectBranch if i.is_ip_rel_memory_operand() || (i.memory_base() == Register::None && i.memory_index() == Register::None) => {
                calls += 1;
            }
            // `jmp [reg*4 + table]`, the table in the code just after the
            // function's (MSVC's switch): its targets the table's words
            // while they're between the function's start and the table
            // (they look like functions' starts, pointers being to them).
            FlowControl::IndirectBranch if i.memory_base() == Register::None && i.memory_index_scale() == 4 && (entry..code.text.1).contains(&i.memory_displacement32()) => {
                let table = i.memory_displacement32();
                let end = table;
                let word = |at: u32| -> Option<u32> {
                    let off = at.checked_sub(code.text.0)? as usize;
                    code.bytes.get(off..off + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()))
                };
                let targets: Vec<u32> = (0..256).map_while(|k| word(table + 4 * k).filter(|t| (entry..end).contains(t))).collect();
                if targets.is_empty() {
                    exits.push(format!("{a:#x}: an indirect jump ({i}): a jump through memory"));
                }
                tables.push((table, table + 4 * targets.len() as u32));
                todo.extend(targets);
            }
            FlowControl::IndirectBranch => exits.push(format!("{a:#x}: an indirect jump ({i}): a switch's table, or a jump through memory")),
            FlowControl::Return => {}
            // Right after `call [import]`: one that never returns (`exit`).
            FlowControl::Interrupt if i.mnemonic() == Mnemonic::Int3 && at.contains(&(a - 6)) && code.at(a - 6).is_some_and(|c| c.flow_control() == FlowControl::IndirectCall && c.next_ip32() == a) => {}
            FlowControl::Interrupt if i.mnemonic() == Mnemonic::Int3 => exits.push(format!("{a:#x}: falls into int3 padding")),
            _ => exits.push(format!("{a:#x}: {i}")),
        }
    }
    Body { at, tables, exits, writes, calls }
}

/// The registers read after the call at `site` before being written (its
/// fall, then the first jumps' both ways, a few dozen instructions; a call
/// or a return ends a path: a call's convention gives ECX, EDX anew).
pub fn read_after(code: &Code, site: u32) -> BTreeSet<&'static str> {
    let mut out = BTreeSet::new();
    let Some(call) = code.ins.get(&site) else { return out };
    let mut info = InstructionInfoFactory::new();
    // (address, registers written so far on this path, steps)
    let mut todo = vec![(call.next_ip32(), BTreeSet::<&str>::new(), 0)];
    let mut seen = BTreeSet::new();
    while let Some((a, mut written, steps)) = todo.pop() {
        if steps > 40 || !seen.insert((a, written.clone())) {
            continue;
        }
        let Some(i) = code.at(a) else { continue };
        let i = &i;
        let used = info.info(i).used_registers().to_vec();
        // Idioms that read nothing: `or r, -1` (r = -1), `and r, 0`, and
        // `push r` making room on the stack, the slot written next.
        let imm = |i: &Instruction| (i.op_count() == 2 && i.op1_kind() != iced_x86::OpKind::Register && i.op1_kind() != iced_x86::OpKind::Memory).then(|| i.immediate(1) as u32);
        let write_only = i.op0_kind() == iced_x86::OpKind::Register
            && (i.mnemonic() == Mnemonic::Or && imm(i) == Some(u32::MAX) || i.mnemonic() == Mnemonic::And && imm(i) == Some(0));
        let room = i.mnemonic() == Mnemonic::Push && i.op0_kind() == iced_x86::OpKind::Register && slot_written_next(code, i.next_ip32());
        // Padding that changes nothing (`lea ecx, [ecx]`, `mov edi, edi`:
        // a compiler's alignment before a loop): neither read nor written.
        let padding = i.op_count() == 2
            && i.op0_kind() == iced_x86::OpKind::Register
            && (i.mnemonic() == Mnemonic::Lea
                && i.memory_base() == i.op0_register()
                && i.memory_index() == Register::None
                && i.memory_displacement32() == 0
                || i.mnemonic() == Mnemonic::Mov && i.op1_kind() == iced_x86::OpKind::Register && i.op1_register() == i.op0_register());
        if padding {
            todo.push((i.next_ip32(), written, steps + 1));
            continue;
        }
        if write_only || room {
            if let Some(n) = reg_name(i.op0_register())
                && write_only {
                    written.insert(n);
                }
            if let FlowControl::Next = i.flow_control() {
                todo.push((i.next_ip32(), written, steps + 1));
            }
            continue;
        }
        for u in &used {
            if let Some(n) = reg_name(u.register())
                && matches!(u.access(), OpAccess::Read | OpAccess::ReadWrite | OpAccess::CondRead | OpAccess::ReadCondWrite)
                && !written.contains(n)
                && n != "ebp"
            {
                if std::env::var_os("WC3RUN_CONTRACT_DEBUG").is_some() && (n == "ecx" || n == "edx") {
                    eprintln!("after {site:#x}: {n} read by {a:#x} {i}");
                }
                out.insert(n);
            }
        }
        for u in &used {
            if let Some(n) = reg_name(u.register())
                && matches!(u.access(), OpAccess::Write)
            {
                written.insert(n);
            }
        }
        // xor r, r and sub r, r read nothing.
        if matches!(i.mnemonic(), Mnemonic::Xor | Mnemonic::Sub) && i.op_count() == 2 && i.op0_register() == i.op1_register()
            && let Some(n) = reg_name(i.op0_register()) {
                out.remove(n);
                written.insert(n);
            }
        match i.flow_control() {
            FlowControl::Next => todo.push((i.next_ip32(), written, steps + 1)),
            FlowControl::ConditionalBranch => {
                todo.push((i.next_ip32(), written.clone(), steps + 1));
                todo.push((i.near_branch32(), written, steps + 1));
            }
            FlowControl::UnconditionalBranch => todo.push((i.near_branch32(), written, steps + 1)),
            // A call: its arguments read ECX/EDX only if the convention
            // says so; what's read is found above when they're set first.
            _ => {}
        }
    }
    out
}

/// Is the stack's top word written before anything reads it, in the next
/// few instructions (`push ecx` making room: `mov eax, esp; mov [eax],
/// x`, `fstp dword ptr [esp]`, `mov dword ptr [esp], x`)?
fn slot_written_next(code: &Code, mut a: u32) -> bool {
    // The slot: `pushed` bytes below ESP's top as it was after the push;
    // or at a register that took ESP's value then (`mov eax, esp`).
    let (mut alias, mut pushed) = (Register::None, 0i32);
    let mut info = InstructionInfoFactory::new();
    for _ in 0..8 {
        let Some(i) = code.at(a) else { return false };
        if i.mnemonic() == Mnemonic::Mov && i.op0_kind() == iced_x86::OpKind::Register && i.op1_kind() == iced_x86::OpKind::Register && i.op1_register() == Register::ESP && pushed == 0 {
            alias = i.op0_register();
            a = i.next_ip32();
            continue;
        }
        // The slot handed to a call as where to write (`mov ecx, esp;
        // call f`: f's out pointer): the call's own business; taken as a
        // write (the replaced ones write theirs first).
        if i.flow_control() == FlowControl::Call {
            return alias == Register::ECX || alias == Register::EDX;
        }
        if i.flow_control() != FlowControl::Next {
            return false;
        }
        let used = info.info(&i).used_memory().to_vec();
        for m in &used {
            let top = m.index() == Register::None
                && (m.base() == Register::ESP && m.displacement() as i32 == pushed || alias != Register::None && m.base() == alias && m.displacement() == 0);
            if top && m.access() != OpAccess::NoMemAccess {
                return matches!(m.access(), OpAccess::Write);
            }
        }
        if alias != Register::None && i.op0_kind() == iced_x86::OpKind::Register && i.op0_register().full_register32() == alias.full_register32() {
            alias = Register::None;
        }
        pushed -= i.stack_pointer_increment();
        a = i.next_ip32();
    }
    false
}

/// One replaced function's report.
pub struct Report {
    pub name: &'static str,
    pub at: u32,
    pub lines: Vec<String>,
    pub problems: usize,
}

/// `replaced`: (address, name, the bytes our jump overwrites).
pub fn check(code: &Code, replaced: &[(u32, &'static str)]) -> Vec<Report> {
    // Function starts: call targets, and what pointers name.
    let starts: BTreeSet<u32> = code.refs.iter().filter(|(_, v)| v.iter().any(|(_, k)| *k == "call" || *k == "pointer")).map(|(t, _)| *t).collect();
    let mut out = Vec::new();
    for &(at, name) in replaced {
        let b = body_tails(code, at, &starts, TAILS.contains(&name));
        let mut lines = Vec::new();
        let mut problems = 0;
        // Hidden entries: references into the body from outside it.
        let span = (*b.at.first().unwrap_or(&at), *b.at.last().unwrap_or(&at));
        for &a in b.at.iter().filter(|&&a| a != at) {
            for &(from, kind) in code.refs.get(&a).into_iter().flatten() {
                if (span.0..=span.1).contains(&from) && !b.at.contains(&from) {
                    lines.push(format!("{a:#x} from {from:#x} ({kind}): code inside the function nothing reaches (padding)"));
                    continue;
                }
                // From its own switch's table: its own.
                if b.tables.iter().any(|&(s, e)| (s..e).contains(&from)) {
                    continue;
                }
                // Past the jump to ours: the original's code goes on there,
                // whole, with what its source has.
                if !b.at.contains(&from) && !(at + 1..at + 5).contains(&a) {
                    lines.push(format!("{a:#x} from {from:#x} ({kind}): entered past the bytes overwritten, the original's code"));
                    continue;
                }
                if !b.at.contains(&from) {
                    problems += 1;
                    lines.push(format!("ENTRY in the middle: {a:#x} from {from:#x} ({kind})"));
                }
            }
        }
        for e in &b.exits {
            problems += 1;
            lines.push(format!("EXIT {e}"));
        }
        // EAX too when the original never writes it (its caller's left:
        // a caller reading it after the call counts on that).
        let keeps: Vec<&str> = ["eax", "ecx", "edx"].into_iter().filter(|r| !b.writes.contains(r) && b.calls == 0).collect();
        lines.push(format!(
            "body {} instructions, {} calls; writes {}; leaves {} as they came",
            b.at.len(),
            b.calls,
            b.writes.iter().copied().collect::<Vec<_>>().join(" "),
            if keeps.is_empty() { "none of eax, ecx, edx".to_string() } else { keeps.join(", ") }
        ));
        // Call sites reading ECX/EDX after the call (EAX is the result,
        // unless the original leaves it).
        let sites: Vec<(u32, &str)> = code.refs.get(&at).into_iter().flatten().copied().filter(|(f, _)| !b.at.contains(f)).collect();
        let mut reading: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
        let mut pointers = 0;
        for &(from, kind) in &sites {
            if kind == "pointer" {
                pointers += 1;
                continue;
            }
            if kind != "call" {
                lines.push(format!("reached by {kind} from {from:#x} (a tail call into it)"));
                continue;
            }
            for r in read_after(code, from) {
                if r == "ecx" || r == "edx" || r == "eax" && keeps.contains(&"eax") {
                    reading.entry(r).or_default().push(from);
                }
            }
        }
        lines.push(format!("{} call sites, {} pointers to it", sites.len() - pointers, pointers));
        for (r, at_sites) in &reading {
            let kept = keeps.contains(r);
            if kept && !KEEPS.contains(&name) {
                problems += 1;
            }
            let list: Vec<String> = at_sites.iter().take(6).map(|a| format!("{a:#x}")).collect();
            lines.push(format!(
                "{}{r} read after the call at {} site(s): {}{}{}",
                if kept { "REGISTER " } else { "" },
                at_sites.len(),
                list.join(" "),
                if at_sites.len() > 6 { " ..." } else { "" },
                if kept { " (the original leaves it as it came: ours must too)" } else { " (the original writes it: what it leaves there is read)" }
            ));
            if !kept && name != EXACT && !(*r == "edx" && IN_EDX.contains(&name)) {
                problems += 1;
            }
        }
        out.push(Report { name, at, lines, problems });
    }
    out
}
