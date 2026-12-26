//! The game's reading of its `.txt` tables (`UI\*.txt`, `Units\*.txt`, a
//! map's `war3mapMisc.txt` and `war3mapSkin.txt` ...) is ours: bni-rs's
//! (`bni_rs::game`, the one reading of BNI, which reads as Game.dll 1.26a
//! does: checked against it by `wc3-run ini`, `bni-rs/test/game`).
//!
//! Game.dll's parser (+0x4d23e0: EAX the text's length, the stack the table
//! and the text; pops 8) copies the text, reads it a byte at a time (six
//! states) and puts each field in the table through +0x4d2230 (EAX the
//! section, the stack the table, the key, the field, 0, 1; pops 20), which
//! copies its strings into the table's own. Ours reads the text with bni-rs
//! and puts the same fields in the same order through the same +0x4d2230:
//! the table is the one the game makes. A text not UTF-8 is left to the
//! original. Not shadowed: it fills a table, and `WC3RUN_SHADOW`'s undoing
//! knows writes, not a heap.

use super::Replacement;
use crate::cpu::{Call, Cpu};
use crate::hook::{self, Regs32};
use crate::{mem, win};

/// Game.dll's: a table made (no arguments; it in EAX).
const NEW_TABLE: u32 = 0x6F4D_18D0;
/// Game.dll's: a field put in a table (EAX the section; the table, the
/// key, the field, 0, 1).
const INSERT: u32 = 0x6F4D_2230;
/// Game.dll's: a field got (ECX the table, EAX the key, ESI the index; the
/// section).
const GET: u32 = 0x6F4D_1EB0;

/// Strings in the guest: each NUL-ended, in one block (freed after: the
/// table copies them).
fn guest_strings(strings: &[&str]) -> (u32, Vec<u32>) {
    let total: u32 = strings.iter().map(|s| s.len() as u32 + 1).sum();
    let block = win::heap::alloc(total.max(1));
    let mut at = block;
    let mut out = Vec::new();
    for s in strings {
        unsafe {
            mem::write(at, s.as_bytes());
            mem::write(at + s.len() as u32, &[0]);
        }
        out.push(at);
        at += s.len() as u32 + 1;
    }
    (block, out)
}

/// `t`'s fields put in the game's table `table`, as its parser would.
fn fill(cpu: &mut dyn Cpu, table: u32, t: &bni_rs::game::Table) {
    for s in &t.sections {
        for k in &s.keys {
            let mut strings = vec![s.name.as_str(), k.name.as_str()];
            strings.extend(k.values.iter().map(String::as_str));
            let (block, at) = guest_strings(&strings);
            for v in &at[2..] {
                hook::call_regs_eax(cpu, INSERT, at[0], Regs32 { ecx: 0, edx: 0, ebx: 0, esi: 0, edi: 0 }, &[table, at[1], *v, 0, 1]);
            }
            win::heap::free(block);
        }
    }
}

fn text_of(size: u32, data: u32) -> Vec<u8> {
    unsafe { mem::slice(data, size) }.to_vec()
}

fn parse_h(c: &mut Call) -> u64 {
    let (size, table, data) = (c.arg(0), c.arg(1), c.arg(2));
    let text = text_of(size, data);
    // Read up to its first NUL, as the game does: that part must be UTF-8.
    let upto = text.iter().position(|&b| b == 0).unwrap_or(text.len());
    if std::str::from_utf8(&text[..upto]).is_err() {
        let Some(original) = super::original_of("Table_Parse") else { return 0 };
        return hook::call_regs_eax(c.cpu, original, size, Regs32 { ecx: 0, edx: 0, ebx: 0, esi: 0, edi: 0 }, &[table, data]) as u64;
    }
    fill(c.cpu, table, &bni_rs::game::read(&text));
    1
}

/// Every field of `key` in `section` the game's getter gives, from `table`.
fn values(cpu: &mut dyn Cpu, table: u32, section: &str, key: &str) -> Vec<String> {
    let (block, at) = guest_strings(&[section, key]);
    let mut out = Vec::new();
    for i in 0..256 {
        let v = hook::call_regs_eax(cpu, GET, at[1], Regs32 { ecx: table, edx: 0, ebx: 0, esi: i, edi: 0 }, &[at[0]]);
        if v == 0 {
            break;
        }
        let mut n = 0;
        while unsafe { *((v + n) as usize as *const u8) } != 0 {
            n += 1;
        }
        out.push(String::from_utf8_lossy(unsafe { mem::slice(v, n) }).into_owned());
    }
    win::heap::free(block);
    out
}

/// Ours against the original on texts of every kind the game's reading
/// has a rule for: each key the text could name (and in other cases), its
/// fields the same in both tables.
fn check(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of("Table_Parse").ok_or("no original")?;
    let texts = [
        "[s]\r\nk=v\r\nk2=a,,b,\r\n",
        "\u{feff}k0=v0\n[S]\nKey=1\nKEY=2,3\n[s]\nkey=4\n",
        "[s] x\n  [t]\n  // c=1\n[u\nk=\"a,b\",c\n q=\"e\"f\nx=1 // c\n==y\n=z\nempty=\n",
        "[s]\nk=a\"b, c\"d\nn=\"open\n[]\nk=v",
    ];
    let mut n = 0;
    for text in texts {
        let table = |cpu: &mut dyn Cpu| hook::call_regs_eax(cpu, NEW_TABLE, 0, Regs32 { ecx: 0, edx: 0, ebx: 0, esi: 0, edi: 0 }, &[]);
        let (theirs, ours) = (table(cpu), table(cpu));
        let (block, at) = guest_strings(&[text]);
        hook::call_regs_eax(cpu, original, text.len() as u32, Regs32 { ecx: 0, edx: 0, ebx: 0, esi: 0, edi: 0 }, &[theirs, at[0]]);
        win::heap::free(block);
        fill(cpu, ours, &bni_rs::game::read(text.as_bytes()));
        // What the text could name: every line's start to its `=`, every
        // bracketed name; each also in upper case.
        let mut names: Vec<(String, String)> = Vec::new();
        let sections: Vec<&str> = text.lines().filter_map(|l| l.trim_start().strip_prefix('[')).map(|l| l.split(']').next().unwrap_or("")).collect();
        let keys: Vec<&str> = text.lines().filter_map(|l| l.split_once('=').map(|(k, _)| k)).collect();
        for s in &sections {
            for k in &keys {
                names.push((s.to_string(), k.to_string()));
                names.push((s.to_uppercase(), k.to_uppercase()));
            }
        }
        for (s, k) in names {
            let (a, b) = (values(cpu, theirs, &s, &k), values(cpu, ours, &s, &k));
            if a != b {
                return Err(format!("{text:?} [{s}] {k:?}: the original {a:?}, ours {b:?}"));
            }
            n += 1;
        }
    }
    Ok(n)
}

pub const PARSE: Replacement = Replacement {
    name: "Table_Parse",
    at: 0x6F4D_23E0,
    starts: &[0x83, 0xEC, 0x08, 0x53, 0x55, 0x56, 0x8B, 0xD8],
    pop: 8,
    handler: parse_h,
    check: Some(check),
    eax: true,
};
