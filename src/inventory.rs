//! A DLL's functions marked by what writing them again whole would take
//! (`wc3-run inventory`): from Ghidra's listing of every function
//! (`tools/ghidra/inventory.sh`, `Inventory.java`'s columns), what's known
//! of them (`symbols/<dll>.json`: names, natives, the replaced) and the
//! byte-matched ones (`matching/functions.txt`).
//!
//! Each function's **kind**, by what it and everything it calls touch:
//!
//! - `pure-leaf`: calls nothing, reads no writable global (its arguments,
//!   memory they point to, constants): a function of its inputs, checked
//!   on random ones.
//! - `leaf`: calls nothing, reads or writes globals.
//! - `pure-tree`: everything it calls (and they call) is direct and inside
//!   the DLL, and none of it touches a writable global: written again whole
//!   with its callees, checked as a pure leaf is.
//! - `tree`: the same, globals touched.
//! - `runtime-tree`: closed but for the runtime it calls ([`RUNTIME`]:
//!   Storm's memory and string functions, the C library's `memset`,
//!   `memcpy`...: ours already, or a few lines each; and the imports
//!   replaced in this build, `mark`'s `ours`: Storm's in Rust).
//! - `open`: something it reaches calls another import (Storm's files,
//!   the system) or calls indirectly (a virtual method, a callback):
//!   written again only with those, or around them. Its `blocks` say
//!   what: `indirect`, the imports, `jump` (a jump into a middle).
//!
//! **Twins**: functions of the same code but for the globals they name and
//! the functions they call (a C++ template's instances: Storm's
//! `TSHashTable` lookup is hundreds): written once in Rust, all replaced.
//! Their group is its first's address and its count.
//!
//! A **file** is the source the function's own strings name (an assertion's
//! `__FILE__`, `.cpp`/`.c` only: a header's inline functions land in any
//! object); a function between two of the same file gets it too (`~`): the
//! linker lays an object's functions out together.

use std::collections::{BTreeMap, HashMap, HashSet};

/// Imports that leave a tree closed: what a rewrite has anyway. Storm by
/// ordinal (1.26a's Storm.dll exports none by name).
pub const RUNTIME: &[(&str, &str)] = &[
    ("STORM.DLL!Ordinal_401", "SMemAlloc"),
    ("STORM.DLL!Ordinal_403", "SMemFree"),
    ("STORM.DLL!Ordinal_405", "SMemReAlloc"),
    ("STORM.DLL!Ordinal_465", "SErrSetLastError"),
    ("STORM.DLL!Ordinal_501", "SStrCopy"),
    ("STORM.DLL!Ordinal_506", "SStrLen"),
    ("STORM.DLL!Ordinal_507", "SStrDupA"),
    ("STORM.DLL!Ordinal_508", "SStrCmp"),
    ("STORM.DLL!Ordinal_509", "SStrCmpI"),
    ("STORM.DLL!Ordinal_578", "SStrPrintf"),
    ("STORM.DLL!Ordinal_590", "SStrHashHT"),
    ("MSVCR80.DLL!memset", "memset"),
    ("MSVCR80.DLL!memcpy", "memcpy"),
    ("MSVCR80.DLL!memmove", "memmove"),
    ("MSVCR80.DLL!memcmp", "memcmp"),
    ("MSVCR80.DLL!strlen", "strlen"),
    ("MSVCR80.DLL!strcmp", "strcmp"),
    ("MSVCR80.DLL!_ftol2", "_ftol2"),
    ("MSVCR80.DLL!_ftol2_sse", "_ftol2_sse"),
];

/// An import's name as `blocks` shows it: the runtime's by name, Storm's
/// others by their names (`storm`: ordinal to name), `Storm#n` without.
fn import_name(i: &str, storm: &HashMap<u32, String>) -> String {
    if let Some((_, n)) = RUNTIME.iter().find(|(k, _)| *k == i) {
        return n.to_string();
    }
    match i.strip_prefix("STORM.DLL!Ordinal_").and_then(|o| o.parse::<u32>().ok()) {
        Some(o) => storm.get(&o).cloned().unwrap_or_else(|| format!("Storm#{o}")),
        None => i.replace(".DLL!", "!"),
    }
}
#[derive(Clone, Debug, Default)]
pub struct Function {
    pub at: u32,
    pub size: u32,
    pub instructions: u32,
    pub name: String,
    pub callees: Vec<u32>,
    pub indirect: u32,
    pub imports: Vec<String>,
    pub consts: u32,
    pub reads: u32,
    pub writes: u32,
    pub x87: u32,
    pub files: Vec<String>,
    pub thunk: bool,
}

/// `Inventory.java`'s lines.
pub fn parse(tsv: &str) -> Result<Vec<Function>, String> {
    let hex = |s: &str| u32::from_str_radix(s.trim_start_matches("0x"), 16).map_err(|e| format!("{s}: {e}"));
    let list = |s: &str| s.split(',').filter(|x| !x.is_empty()).map(str::to_string).collect::<Vec<_>>();
    let mut out = Vec::new();
    for (n, line) in tsv.lines().enumerate() {
        let c: Vec<&str> = line.split('\t').collect();
        if c.len() < 14 {
            return Err(format!("line {}: {} columns", n + 1, c.len()));
        }
        let num = |i: usize| c[i].parse::<u32>().map_err(|e| format!("line {}: {}: {e}", n + 1, c[i]));
        out.push(Function {
            at: hex(c[0])?,
            size: num(1)?,
            instructions: num(2)?,
            name: c[3].to_string(),
            callees: list(c[4]).iter().filter_map(|a| hex(a).ok()).collect(),
            indirect: num(5)?,
            imports: list(c[6]),
            consts: num(7)?,
            reads: num(8)?,
            writes: num(9)?,
            x87: num(10)?,
            files: list(c[11]),
            thunk: c[13] == "1",
        });
    }
    out.sort_by_key(|f| f.at);
    Ok(out)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    PureLeaf,
    Leaf,
    PureTree,
    Tree,
    RuntimeTree,
    Open,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::PureLeaf => "pure-leaf",
            Kind::Leaf => "leaf",
            Kind::PureTree => "pure-tree",
            Kind::Tree => "tree",
            Kind::RuntimeTree => "runtime-tree",
            Kind::Open => "open",
        }
    }
}

/// What's known of a function besides Ghidra's listing.
#[derive(Clone, Debug, Default)]
pub struct Known {
    pub name: String,
    /// `native` (a JASS native), `replaced`, `matched` (byte for byte),
    /// `matching` (written in C++ to match, not the same yet).
    pub status: Vec<&'static str>,
}

/// The marked functions.
pub struct Marked {
    pub functions: Vec<Function>,
    pub kind: Vec<Kind>,
    /// Functions reached (itself aside) and their bytes: closed trees only.
    pub reach: Vec<Option<(u32, u32)>>,
    pub callers: Vec<u32>,
    /// What makes an open one open (its own and its callees'): the first few.
    pub blocks: Vec<Vec<String>>,
    /// The source file: its own (strings) or between two of the same (`~`).
    pub file: Vec<Option<(String, bool)>>,
    pub known: Vec<Known>,
    /// The twins' group: its first's address, how many (1: none).
    pub twins: Vec<(u32, u32)>,
    /// What `wc3-run contract` finds against replacing it (by its entry):
    /// ENTRY (entered in its middle), EXIT (leaves by a jump), REGISTER
    /// (callers read ECX or EDX it leaves as they came). Set after `mark`.
    pub contract: HashMap<u32, Vec<&'static str>>,
    /// A short one's (16 bytes at most) code, its numbers `#`: a shape
    /// one handler can do for all (reading the numbers at its site).
    pub shape: HashMap<u32, String>,
    /// How a replaced (or matched) one is checked (see [`check`]). Set
    /// after `mark`.
    pub check: HashMap<u32, String>,
    /// The self-tests the log has: how many (a name each: a family's
    /// once), their inputs, how many differed.
    pub selftests: Option<(u32, u64, u32)>,
    /// A byte-matched one's similarity to the original, in percent
    /// (`matching/results.tsv`: reccmp's measure, the instructions).
    pub similar: HashMap<u32, f64>,
}

/// What a self-test's log says of each check (`WC3RUN_SELFTEST=1`): by
/// name, the inputs it was the same on, or `None` where it differed.
pub fn selftest_log(log: &str) -> HashMap<String, Option<u64>> {
    let mut out = HashMap::new();
    for l in log.lines() {
        let Some(at) = l.find(" wc3_run::game] ") else { continue };
        let l = &l[at + " wc3_run::game] ".len()..];
        if let Some((name, rest)) = l.split_once(": the same as the original on ") {
            if let Some(n) = rest.strip_suffix(" inputs").and_then(|n| n.parse().ok()) {
                out.insert(name.to_string(), Some(n));
            }
        } else if let Some((name, _)) = l.split_once(": differs from the original") {
            out.insert(name.to_string(), None);
        }
    }
    out
}

/// How a replacement is checked, a word each (`check`):
///
/// - `self N`: its self-test the same as the original on N inputs (the
///   log given), `differs` where it wasn't (left off), `self` with no log
///   of it;
/// - `family N`: one name for N sites, its check run once for them all;
/// - `shadow`: pure, so `WC3RUN_SHADOW=1` runs it beside the original on
///   every call a game makes; `loading`: on by default, shadowed over
///   whole loadings;
/// - `contract`: its contract isn't kept (`wc3-run contract`), so a
///   self-test leaves it out;
/// - `replay`: none of these: only replays (`WC3RUN_DESYNC`) and the
///   maps' tests check it;
/// - `matched`: byte for byte (`matching/`, `tests/matching.rs`).
pub fn check(c: Option<&crate::game::Checked>, log: Option<&HashMap<String, Option<u64>>>, broken: bool, matched: bool) -> String {
    let mut w: Vec<String> = Vec::new();
    if broken {
        w.push("contract".into());
    }
    if let Some(c) = c {
        if c.check {
            w.push(match log.map(|l| l.get(c.name)) {
                Some(Some(Some(n))) => format!("self {n}"),
                Some(Some(None)) => "differs".into(),
                _ => "self".into(),
            });
        }
        if c.sites > 1 {
            w.push(format!("family {}", c.sites));
        }
        if c.shadow {
            w.push("shadow".into());
        }
        if c.loading {
            w.push("loading".into());
        }
        if !c.check && !c.loading {
            w.push("replay".into());
        }
    }
    if matched {
        w.push("matched".into());
    }
    w.join(",")
}

/// Each short function's shape (see [`Marked::shape`]).
pub fn shapes(functions: &[Function], code: &crate::contract::Code) -> HashMap<u32, String> {
    use iced_x86::{Formatter, IntelFormatter};
    let mut f = IntelFormatter::new();
    f.options_mut().set_space_after_operand_separator(false);
    let mut out = HashMap::new();
    for func in functions.iter().filter(|x| x.size <= 16 && !x.thunk) {
        let mut parts = Vec::new();
        let mut covered = 0;
        for (_, i) in code.ins.range(func.at..func.at + func.size) {
            covered += i.len() as u32;
            let mut t = String::new();
            f.format(i, &mut t);
            // Numbers (hex with an h, or decimal) as #.
            let mut m = String::new();
            let mut it = t.chars().peekable();
            while let Some(c) = it.next() {
                if c.is_ascii_digit() && !m.ends_with(|p: char| p.is_ascii_alphanumeric()) {
                    while it.peek().is_some_and(|p| p.is_ascii_hexdigit()) {
                        it.next();
                    }
                    if it.peek() == Some(&'h') {
                        it.next();
                    }
                    m.push('#');
                } else {
                    m.push(c);
                }
            }
            parts.push(m);
        }
        if covered == func.size {
            out.insert(func.at, parts.join(";"));
        }
    }
    out
}

/// Each function's code with what an instance changes masked (globals:
/// the image's addresses; calls and jumps out of it): equal for twins. Its
/// bytes by its entry and size (Ghidra's body, taken as contiguous).
pub fn twins(functions: &[Function], code: &crate::contract::Code, image: (u32, u32)) -> Vec<(u32, u32)> {
    use iced_x86::{OpKind, Register};
    use std::hash::{Hash, Hasher};
    let in_image = |v: u64| v >= image.0 as u64 && v < image.1 as u64;
    let keys: Vec<Option<u64>> = functions
        .iter()
        .map(|f| {
            // Too small to tell apart (a `ret`, a getter of one field) or empty.
            if f.size < 8 || f.thunk {
                return None;
            }
            let end = f.at + f.size;
            let mut h = std::collections::hash_map::DefaultHasher::new();
            let mut covered = 0;
            for (&a, i) in code.ins.range(f.at..end) {
                covered += i.len() as u32;
                (a - f.at).hash(&mut h);
                (i.code() as u32).hash(&mut h);
                for k in 0..i.op_count() {
                    let kind = i.op_kind(k);
                    (kind as u32).hash(&mut h);
                    match kind {
                        OpKind::Register => (i.op_register(k) as u32).hash(&mut h),
                        OpKind::NearBranch32 | OpKind::NearBranch16 => {
                            let t = i.near_branch_target() as u32;
                            if (f.at..end).contains(&t) { (t - f.at).hash(&mut h) } else { 'F'.hash(&mut h) }
                        }
                        OpKind::Memory => {
                            (i.memory_base() as u32, i.memory_index() as u32, i.memory_index_scale(), i.memory_size() as u32).hash(&mut h);
                            let d = i.memory_displacement64();
                            if i.memory_base() == Register::None && in_image(d) || in_image(d) { 'G'.hash(&mut h) } else { d.hash(&mut h) }
                        }
                        OpKind::Immediate32 | OpKind::Immediate8to32 | OpKind::Immediate8 | OpKind::Immediate16 | OpKind::Immediate8to16 => {
                            let v = i.immediate(k);
                            if in_image(v) { 'G'.hash(&mut h) } else { v.hash(&mut h) }
                        }
                        _ => {}
                    }
                }
            }
            (covered == f.size).then(|| h.finish())
        })
        .collect();
    let mut groups: HashMap<u64, (u32, u32)> = HashMap::new();
    for (f, k) in functions.iter().zip(&keys) {
        if let Some(k) = k {
            let g = groups.entry(*k).or_insert((f.at, 0));
            g.1 += 1;
        }
    }
    functions.iter().zip(&keys).map(|(f, k)| k.and_then(|k| groups.get(&k).copied()).unwrap_or((f.at, 1))).collect()
}

/// `ours`: imports replaced in this build (`STORM.DLL!Ordinal_574` ...),
/// counted as the runtime is, not as what blocks.
pub fn mark(functions: Vec<Function>, known: &HashMap<u32, Known>, twins: Vec<(u32, u32)>, storm: &HashMap<u32, String>, ours: &HashSet<String>) -> Marked {
    let index: HashMap<u32, usize> = functions.iter().enumerate().map(|(i, f)| (f.at, i)).collect();
    let n = functions.len();
    // A callee not a function Ghidra knows (a jump into a middle): open.
    let callees: Vec<Vec<Option<usize>>> = functions.iter().map(|f| f.callees.iter().map(|c| index.get(c).copied()).collect()).collect();
    let runtime = |i: &String| RUNTIME.iter().any(|(k, _)| k == i) || ours.contains(i);
    let own_blocks: Vec<Vec<String>> = functions
        .iter()
        .zip(&callees)
        .map(|(f, c)| {
            let mut b: Vec<String> = Vec::new();
            if f.indirect > 0 {
                b.push("indirect".into());
            }
            if c.iter().any(Option::is_none) {
                b.push("jump".into());
            }
            b.extend(f.imports.iter().filter(|i| !runtime(i)).map(|i| import_name(i, storm)));
            b
        })
        .collect();
    let own_open: Vec<bool> = own_blocks.iter().map(|b| !b.is_empty()).collect();
    let own_runtime: Vec<bool> = functions.iter().map(|f| f.imports.iter().any(runtime)).collect();
    let own_global: Vec<bool> = functions.iter().map(|f| f.reads > 0 || f.writes > 0).collect();
    // Open, runtime and global spread from callees to callers (a fixpoint);
    // what blocks too, a few names each.
    let (mut open, mut global, mut rt, mut blocks) = (own_open.clone(), own_global.clone(), own_runtime.clone(), own_blocks.clone());
    loop {
        let mut changed = false;
        for i in 0..n {
            for c in callees[i].iter().flatten() {
                if rt[*c] && !rt[i] {
                    rt[i] = true;
                    changed = true;
                }
                if blocks[i].len() < 4 && *c != i {
                    let add: Vec<String> = blocks[*c].iter().filter(|b| !blocks[i].contains(b)).take(4 - blocks[i].len()).cloned().collect();
                    if !add.is_empty() {
                        blocks[i].extend(add);
                        changed = true;
                    }
                }
                if open[*c] && !open[i] {
                    open[i] = true;
                    changed = true;
                }
                if global[*c] && !global[i] {
                    global[i] = true;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    let kind: Vec<Kind> = (0..n)
        .map(|i| match (open[i], functions[i].callees.is_empty(), global[i]) {
            (true, _, _) => Kind::Open,
            _ if rt[i] => Kind::RuntimeTree,
            (false, true, false) => Kind::PureLeaf,
            (false, true, true) => Kind::Leaf,
            (false, false, false) => Kind::PureTree,
            (false, false, true) => Kind::Tree,
        })
        .collect();
    let reach: Vec<Option<(u32, u32)>> = (0..n)
        .map(|i| {
            (kind[i] != Kind::Open).then(|| {
                let mut seen = HashSet::new();
                let mut stack: Vec<usize> = callees[i].iter().flatten().copied().collect();
                while let Some(c) = stack.pop() {
                    if c != i && seen.insert(c) {
                        stack.extend(callees[c].iter().flatten().copied());
                    }
                }
                (seen.len() as u32, seen.iter().map(|&c| functions[c].size).sum())
            })
        })
        .collect();
    let mut callers = vec![0u32; n];
    for c in callees.iter() {
        let mut once = HashSet::new();
        for x in c.iter().flatten() {
            if once.insert(*x) {
                callers[*x] += 1;
            }
        }
    }
    // Files: a .cpp/.c a function's strings name; between two of the same, it.
    let own: Vec<Option<String>> = functions
        .iter()
        .map(|f| {
            let mut cpp: Vec<&String> = f.files.iter().filter(|s| s.ends_with(".cpp") || s.ends_with(".c")).collect();
            cpp.sort();
            cpp.dedup();
            (cpp.len() == 1).then(|| cpp[0].clone())
        })
        .collect();
    let mut file: Vec<Option<(String, bool)>> = own.iter().map(|o| o.clone().map(|s| (s, false))).collect();
    let mut last: Option<(usize, &String)> = None;
    for i in 0..n {
        if let Some(f) = &own[i] {
            if let Some((j, g)) = last
                && g == f
            {
                for item in file.iter_mut().take(i).skip(j + 1) {
                    *item = Some((f.clone(), true));
                }
            }
            last = Some((i, f));
        }
    }
    let known = functions.iter().map(|f| known.get(&f.at).cloned().unwrap_or_default()).collect();
    Marked { functions, kind, reach, callers, blocks, file, known, twins, contract: HashMap::new(), shape: HashMap::new(), check: HashMap::new(), selftests: None, similar: HashMap::new() }
}

impl Marked {
    /// A function's name: ours, else Ghidra's.
    pub fn name(&self, i: usize) -> &str {
        if self.known[i].name.is_empty() { &self.functions[i].name } else { &self.known[i].name }
    }

    /// The table: a function a line.
    pub fn tsv(&self) -> String {
        let mut s = String::from("# at\tsize\tkind\treach\treach_bytes\tcallers\tcallees\timports\tindirect\tglobals_read\tglobals_written\tx87\tfile\tstatus\tname\tblocks\ttwins\tcontract\tshape\tcheck\tsimilar\n");
        for (i, f) in self.functions.iter().enumerate() {
            let (r, rb) = self.reach[i].map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or(("-".into(), "-".into()));
            let file = self.file[i].as_ref().map(|(f, inferred)| format!("{}{}", if *inferred { "~" } else { "" }, short(f))).unwrap_or_default();
            s += &format!(
                "{:08x}\t{}\t{}\t{r}\t{rb}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{file}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                f.at,
                f.size,
                self.kind[i].name(),
                self.callers[i],
                f.callees.len(),
                f.imports.len(),
                f.indirect,
                f.reads,
                f.writes,
                f.x87,
                self.known[i].status.join(","),
                self.name(i),
                self.blocks[i].join(","),
                if self.twins[i].1 > 1 { format!("{:08x}x{}", self.twins[i].0, self.twins[i].1) } else { String::new() },
                self.contract.get(&f.at).map(|v| v.join(",")).unwrap_or_default(),
                self.shape.get(&f.at).map(String::as_str).unwrap_or_default(),
                self.check.get(&f.at).map(String::as_str).unwrap_or_default(),
                self.similar.get(&f.at).map(|p| format!("{p:.1}")).unwrap_or_default()
            );
        }
        s
    }

    /// The source files: their functions by kind, their bytes.
    pub fn files(&self) -> String {
        #[derive(Default)]
        struct F {
            first: u32,
            last: u32,
            count: [u32; 6],
            bytes: u32,
            closed_bytes: u32,
            done: u32,
        }
        let mut by: BTreeMap<String, F> = BTreeMap::new();
        for (i, f) in self.functions.iter().enumerate() {
            let Some((name, _)) = &self.file[i] else { continue };
            let e = by.entry(short(name)).or_insert(F { first: f.at, ..Default::default() });
            e.last = f.at;
            e.count[self.kind[i] as usize] += 1;
            e.bytes += f.size;
            if self.kind[i] != Kind::Open {
                e.closed_bytes += f.size;
            }
            if self.known[i].status.iter().any(|s| *s == "replaced" || *s == "matched") {
                e.done += 1;
            }
        }
        let mut rows: Vec<(&String, &F)> = by.iter().collect();
        rows.sort_by_key(|(_, f)| std::cmp::Reverse(f.closed_bytes));
        let mut s = String::from("# file\tfirst\tlast\tfunctions\tbytes\tclosed_bytes\tpure-leaf\tleaf\tpure-tree\ttree\truntime-tree\topen\treplaced_or_matched\n");
        for (name, f) in rows {
            let total: u32 = f.count.iter().sum();
            s += &format!("{name}\t{:08x}\t{:08x}\t{total}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", f.first, f.last, f.bytes, f.closed_bytes, f.count[0], f.count[1], f.count[2], f.count[3], f.count[4], f.count[5], f.done);
        }
        s
    }

    /// The twins' groups, the biggest first: code written once for each.
    pub fn twin_groups(&self) -> String {
        let mut by: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
        for (i, t) in self.twins.iter().enumerate() {
            if t.1 > 1 {
                by.entry(t.0).or_default().push(i);
            }
        }
        let mut rows: Vec<(u32, Vec<usize>)> = by.into_iter().collect();
        rows.sort_by_key(|(_, v)| (self.kind[v[0]] == Kind::Open, std::cmp::Reverse(v.len() as u32 * self.functions[v[0]].size)));
        let mut s = String::from("# first\tcount\tsize\tkind\tcallers\tnames\n");
        for (first, v) in rows {
            let callers: u32 = v.iter().map(|&i| self.callers[i]).sum();
            let mut names: Vec<&str> = v.iter().map(|&i| self.name(i)).filter(|n| !n.starts_with("FUN_")).take(4).collect();
            names.dedup();
            s += &format!("{first:08x}\t{}\t{}\t{}\t{callers}\t{}\n", v.len(), self.functions[v[0]].size, self.kind[v[0]].name(), names.join(","));
        }
        s
    }

    /// The JASS natives: each one's kind and what it reaches.
    pub fn natives(&self) -> String {
        let mut s = String::from("# at\tkind\treach\treach_bytes\tsize\tstatus\tname\tblocks\n");
        let mut rows: Vec<usize> = (0..self.functions.len()).filter(|&i| self.known[i].status.contains(&"native")).collect();
        rows.sort_by_key(|&i| (self.kind[i], self.reach[i].map(|r| r.1).unwrap_or(u32::MAX)));
        for i in rows {
            let (r, rb) = self.reach[i].map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or(("-".into(), "-".into()));
            s += &format!("{:08x}\t{}\t{r}\t{rb}\t{}\t{}\t{}\t{}\n", self.functions[i].at, self.kind[i].name(), self.functions[i].size, self.known[i].status.join(","), self.name(i), self.blocks[i].join(","));
        }
        s
    }

    /// Counts by kind (functions, bytes), the replaced and matched among them.
    pub fn summary(&self) -> String {
        let mut c: BTreeMap<Kind, (u32, u64, u32)> = BTreeMap::new();
        for (i, f) in self.functions.iter().enumerate() {
            let e = c.entry(self.kind[i]).or_default();
            e.0 += 1;
            e.1 += f.size as u64;
            e.2 += self.known[i].status.iter().any(|s| *s == "replaced" || *s == "matched") as u32;
        }
        let mut s = String::from("kind       functions      bytes  replaced/matched\n");
        for (k, (n, b, d)) in c {
            s += &format!("{:<10} {n:>9} {b:>10}  {d}\n", k.name());
        }
        // What blocks the open ones most (each counted once a function).
        let mut by: HashMap<&str, u32> = HashMap::new();
        for (i, b) in self.blocks.iter().enumerate() {
            if self.kind[i] == Kind::Open {
                for x in b {
                    *by.entry(x).or_default() += 1;
                }
            }
        }
        let mut top: Vec<(&str, u32)> = by.into_iter().collect();
        top.sort_by_key(|(n, c)| (std::cmp::Reverse(*c), *n));
        s += "open, blocked by (among their first four):";
        for (n, c) in top.iter().take(16) {
            s += &format!(" {n} {c};");
        }
        s += "\n";
        let groups: HashMap<u32, (u32, Kind)> = self.twins.iter().enumerate().filter(|(_, t)| t.1 > 1).map(|(i, t)| (t.0, (t.1, self.kind[i]))).collect();
        let closed_groups = groups.values().filter(|(_, k)| *k != Kind::Open).count();
        let in_closed: u32 = groups.values().filter(|(_, k)| *k != Kind::Open).map(|(n, _)| n).sum();
        s += &format!("twins: {} groups of {} functions; closed: {closed_groups} groups of {in_closed}\n", groups.len(), groups.values().map(|(n, _)| n).sum::<u32>());
        // How the replaced are checked (each counted once a word).
        let mut by: BTreeMap<&str, u32> = BTreeMap::new();
        for c in self.check.values() {
            for w in c.split(',') {
                *by.entry(w.split(' ').next().unwrap_or(w)).or_default() += 1;
            }
        }
        s += &format!("checked ({} replaced or matched):", self.check.len());
        for (w, n) in &by {
            s += &format!(" {w} {n};");
        }
        s += "\n";
        if !self.similar.is_empty() {
            let same = self.similar.values().filter(|p| **p >= 100.0).count();
            let mut near: Vec<(u32, f64)> = self.similar.iter().filter(|(_, p)| **p < 100.0).map(|(a, p)| (*a, *p)).collect();
            near.sort_by(|a, b| b.1.total_cmp(&a.1));
            let names: HashMap<u32, usize> = self.functions.iter().enumerate().map(|(i, f)| (f.at, i)).collect();
            s += &format!("byte-matched: {same} of {};", self.similar.len());
            for (a, p) in near {
                s += &format!(" {} {p:.1}%;", names.get(&a).map_or("?", |&i| self.name(i)));
            }
            s += "\n";
        }
        if let Some((n, inputs, differ)) = self.selftests {
            s += &format!("self-tests: {n} (a family's once), {inputs} inputs, {differ} differ\n");
        }
        let x87 = self.functions.iter().filter(|f| f.x87 > 0).count();
        let files = self.file.iter().flatten().map(|(f, _)| f).collect::<HashSet<_>>().len();
        let placed = self.file.iter().filter(|f| f.is_some()).count();
        s += &format!("x87 (hardware floats) in {x87} functions; {files} source files name {placed} functions\n");
        s
    }
}

/// A source path without the build machine's folders.
fn short(path: &str) -> String {
    let p = path.trim_start_matches(|c: char| !c.is_ascii_alphanumeric() && c != '.' && c != '\\');
    let lower = p.to_ascii_lowercase();
    for root in ["\\buildwar3x\\", ".\\"] {
        if let Some(i) = lower.find(root) {
            return p[i + root.len()..].replace('\\', "/");
        }
    }
    p.replace('\\', "/")
}
