//! What's known of Game.dll and Storm.dll: their functions and data by
//! address, for this project and to share with others reversing them
//! (IDA, Ghidra, JSON).
//!
//! Two sources: `symbols/<file>-<version>.toml`, written by hand as things
//! are found (an address, a name, how it's called, what it does), and the
//! JASS natives, read from the binary itself (the game registers each with
//! the same instructions: `push signature; mov edx, name; mov ecx,
//! function; call register`). A function replaced in Rust (`game`) is
//! marked so: the coverage.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Module {
    pub file: String,
    pub version: String,
    #[serde(serialize_with = "hex")]
    pub base: u32,
}

fn hex<S: serde::Serializer>(v: &u32, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&format!("{v:#010X}").replace("0X", "0x"))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Symbol {
    #[serde(serialize_with = "hex")]
    pub at: u32,
    pub name: String,
    /// How it's called: thiscall, fastcall, stdcall, cdecl; a JASS native's
    /// signature (`(II)I`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub conv: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub about: String,
    /// known, replaced (in Rust, checked against the original).
    #[serde(default = "known")]
    pub status: String,
    /// manual, native (read from the binary); an export's name: checked,
    /// lists, devilution, ours, export (`symbols/storm.dll-1.26a.toml`).
    #[serde(default = "manual")]
    pub source: String,
    /// An export's ordinal (Storm.dll exports by ordinal only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ordinal: Option<u32>,
    /// Game.dll imports it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub imported: bool,
}

fn known() -> String {
    "known".into()
}
fn manual() -> String {
    "manual".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Symbols {
    pub module: Module,
    #[serde(default, rename = "function")]
    pub functions: Vec<Symbol>,
    #[serde(default, rename = "global")]
    pub globals: Vec<Symbol>,
}

/// The natives a Game.dll registers: name, function, signature; the table
/// (common.j's, common.ai's). The validation table (every native at one
/// stub) is left out.
pub fn natives(pe_bytes: &[u8], pe: &crate::pe::Pe) -> Vec<Symbol> {
    let base = pe.image_base;
    let va_of = |off: usize| -> Option<u32> {
        pe.sections.iter().find(|s| (s.raw as usize..(s.raw + s.raw_size) as usize).contains(&off)).map(|s| base + s.va + (off as u32 - s.raw))
    };
    let read = |va: u32, n: usize| -> Option<&[u8]> {
        let rva = va.checked_sub(base)?;
        let s = pe.sections.iter().find(|s| (s.va..s.va + s.virtual_size.max(s.raw_size)).contains(&rva))?;
        let o = (s.raw + rva - s.va) as usize;
        pe_bytes.get(o..o + n)
    };
    let cstr = |va: u32| -> Option<String> {
        let b = read(va, 1)?;
        let rva = va - base;
        let s = pe.sections.iter().find(|s| (s.va..s.va + s.raw_size).contains(&rva))?;
        let o = (s.raw + rva - s.va) as usize;
        let n = pe_bytes[o..].iter().position(|&c| c == 0)?;
        let _ = b;
        Some(String::from_utf8_lossy(&pe_bytes[o..o + n]).into_owned())
    };
    // push imm32 (68), mov edx, imm32 (BA), mov ecx, imm32 (B9), call rel32 (E8)
    let mut hits: Vec<(u32, u32, u32, u32, u32)> = Vec::new(); // site, sig, name, func, target
    let b = pe_bytes;
    let u = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    let mut i = 0;
    while i + 20 <= b.len() {
        if b[i] == 0x68 && b[i + 5] == 0xBA && b[i + 10] == 0xB9 && b[i + 15] == 0xE8
            && let Some(site) = va_of(i) {
                let target = site.wrapping_add(20).wrapping_add(u(i + 16));
                hits.push((site, u(i + 1), u(i + 6), u(i + 11), target));
            }
        i += 1;
    }
    // The register function: the call the most of these go to.
    let mut by_target: BTreeMap<u32, usize> = BTreeMap::new();
    for h in &hits {
        *by_target.entry(h.4).or_default() += 1;
    }
    let Some((&register, _)) = by_target.iter().max_by_key(|(_, n)| **n) else { return Vec::new() };
    let hits: Vec<_> = hits.into_iter().filter(|h| h.4 == register).collect();
    // The validation table's stub: the function most of them name.
    let mut by_func: BTreeMap<u32, usize> = BTreeMap::new();
    for h in &hits {
        *by_func.entry(h.3).or_default() += 1;
    }
    let stub = by_func.iter().max_by_key(|(_, n)| **n).map(|(f, _)| *f);
    let mut out = Vec::new();
    for (_, sig, name, func, _) in hits {
        if Some(func) == stub {
            continue;
        }
        let (Some(name), Some(sig)) = (cstr(name), cstr(sig)) else { continue };
        out.push(Symbol { at: func, name, conv: sig, about: String::new(), status: known(), source: "native".into(), ordinal: None, imported: false });
    }
    out.sort_by_key(|s| s.at);
    out
}

/// The hand-written file and (Game.dll's) the natives, the replaced ones
/// marked.
pub fn gather(manual_toml: &str, pe_bytes: &[u8], replaced: &[(u32, &str)]) -> Result<Symbols, String> {
    let mut s: Symbols = toml::from_str(manual_toml).map_err(|e| e.to_string())?;
    let pe = crate::pe::parse(pe_bytes)?;
    let known: std::collections::HashSet<u32> = s.functions.iter().map(|f| f.at).collect();
    let natives = if s.module.file == "game.dll" { natives(pe_bytes, &pe) } else { Vec::new() };
    for n in natives {
        if !known.contains(&n.at) {
            s.functions.push(n);
        }
    }
    for f in s.functions.iter_mut() {
        if replaced.iter().any(|(at, _)| *at == f.at) {
            f.status = "replaced".into();
        }
    }
    s.functions.sort_by_key(|f| f.at);
    s.globals.sort_by_key(|g| g.at);
    Ok(s)
}

fn idc_str(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n")
}

/// An IDA script naming and commenting everything.
pub fn idc(s: &Symbols) -> String {
    let mut o = format!("// {} {}: what's known (wc3-run, symbols/). Run in IDA: File > Script file.\n#include <idc.idc>\nstatic main() {{\n", s.module.file, s.module.version);
    for f in first_at(s) {
        let name = if f.source == "native" { format!("jass_{}", f.name) } else { f.name.clone() };
        o += &format!("  set_name({:#010x}, \"{}\", SN_NOWARN | SN_FORCE);\n", f.at, idc_str(&name));
        let mut c = String::new();
        if !f.conv.is_empty() {
            c += &f.conv;
        }
        if !f.about.is_empty() {
            c += &format!("{}{}", if c.is_empty() { "" } else { ": " }, f.about);
        }
        if let Some(o) = f.ordinal {
            c += &format!("{}#{o} ({})", if c.is_empty() { "" } else { " " }, f.source);
        }
        if f.status == "replaced" {
            c += " [replaced in wc3-run]";
        }
        if !c.is_empty() {
            o += &format!("  set_func_cmt({:#010x}, \"{}\", 1);\n", f.at, idc_str(&c));
        }
    }
    for g in &s.globals {
        o += &format!("  set_name({:#010x}, \"{}\", SN_NOWARN | SN_FORCE);\n", g.at, idc_str(&g.name));
        if !g.about.is_empty() {
            o += &format!("  set_cmt({:#010x}, \"{}\", 1);\n", g.at, idc_str(&g.about));
        }
    }
    o + "}\n"
}

/// Ghidra's ImportSymbolsScript: `name address f|l` a line.
pub fn ghidra(s: &Symbols) -> String {
    let mut o = String::new();
    for f in first_at(s) {
        let name = if f.source == "native" { format!("jass_{}", f.name) } else { f.name.clone() };
        o += &format!("{} {:#010x} f\n", name, f.at);
    }
    for g in &s.globals {
        o += &format!("{} {:#010x} l\n", g.name, g.at);
    }
    o
}

/// Counts: functions known, natives, replaced.
pub fn coverage(s: &Symbols) -> String {
    let natives = s.functions.iter().filter(|f| f.source == "native").count();
    let manual = s.functions.len() - natives;
    let replaced = s.functions.iter().filter(|f| f.status == "replaced").count();
    let natives_replaced = s.functions.iter().filter(|f| f.source == "native" && f.status == "replaced").count();
    let mut out = format!(
        "{} {}: {} functions known ({manual} found by hand, {natives} JASS natives), {} globals; replaced in Rust: {replaced} ({natives_replaced} of the natives)",
        s.module.file,
        s.module.version,
        s.functions.len(),
        s.globals.len()
    );
    // Exports: their names by source, all and Game.dll's.
    if s.functions.iter().any(|f| f.ordinal.is_some()) {
        let mut by: BTreeMap<&str, (u32, u32)> = BTreeMap::new();
        for f in s.functions.iter().filter(|f| f.ordinal.is_some()) {
            let e = by.entry(f.source.as_str()).or_default();
            e.0 += 1;
            e.1 += f.imported as u32;
        }
        out += "; names by source (all, Game.dll's):";
        for (k, (a, g)) in by {
            out += &format!(" {k} {a}, {g};");
        }
    }
    out
}

/// One symbol an address (two ordinals of one function: the first).
fn first_at(s: &Symbols) -> impl Iterator<Item = &Symbol> {
    let mut seen = std::collections::HashSet::new();
    s.functions.iter().filter(move |f| seen.insert(f.at))
}
