//! Natives of strings (docs/extensions.md, "Strings"): two sets, never mixed.
//!
//! - `String...` (UjAPI's names, but StringOccurrences for its StringCount,
//!   which reads as a length) is of **bytes**, as 1.26a's StringLength and
//!   SubString: places, what's compared, turned round; the case is the Latin
//!   letters' alone.
//! - `StringChar...` (ours) is of **characters** (UTF-8's code points): places,
//!   what's compared; the case is any alphabet's. A byte of no character is
//!   one by itself.
//!
//! They do what such functions do in common languages (Python, Go, Rust),
//! not what UjAPI's do where those differ. `caseSensitive` false finds a
//! letter in either case; what's given keeps its own.

use super::features::Native;
use super::frames::{bytes, give_string};
use crate::cpu::Call;

/// What a string is made of.
#[derive(Clone, Copy, PartialEq, Debug)]
enum By {
    Bytes,
    Characters,
}
use By::{Bytes, Characters};

/// Past a character's numbers: a byte that's of none.
const NO_CHARACTER: u32 = 0x11_0000;

/// One of a string's, its bytes, its number: what's compared, its small
/// letter's if the case is nothing (a sigma at a word's end: any's).
struct Letter<'a> {
    is: &'a [u8],
    number: u32,
}

fn letters(s: &[u8], by: By, case: bool) -> Vec<Letter<'_>> {
    if by == Bytes {
        return s.chunks(1).map(|is| Letter { is, number: if case { is[0] } else { is[0].to_ascii_lowercase() } as u32 }).collect();
    }
    let small = |c: char| Some(c.to_lowercase().next().unwrap_or(c)).filter(|c| *c != 'ς').unwrap_or('σ');
    let mut all = Vec::with_capacity(s.len());
    let mut at = 0;
    for part in s.utf8_chunks() {
        for c in part.valid().chars() {
            let to = at + c.len_utf8();
            all.push(Letter { is: &s[at..to], number: if case { c } else { small(c) } as u32 });
            at = to;
        }
        for b in part.invalid() {
            all.push(Letter { is: &s[at..at + 1], number: NO_CHARACTER + *b as u32 });
            at += 1;
        }
    }
    all
}

fn joined(all: &[Letter]) -> Vec<u8> {
    all.iter().flat_map(|l| l.is).copied().collect()
}

/// Where `what` begins in `s`, each after the one before; an empty one is
/// before each letter and at the end.
fn found(s: &[Letter], what: &[Letter]) -> Vec<usize> {
    if what.is_empty() {
        return (0..=s.len()).collect();
    }
    let mut all = Vec::new();
    let mut i = 0;
    while i + what.len() <= s.len() {
        if s[i..].iter().zip(what).all(|(a, b)| a.number == b.number) {
            all.push(i);
            i += what.len();
        } else {
            i += 1;
        }
    }
    all
}

/// A place, -1 none.
fn place(at: Option<usize>) -> i32 {
    at.map_or(-1, |i| i as i32)
}

fn find(s: &[Letter], what: &[Letter]) -> i32 {
    place(found(s, what).first().copied())
}

fn count(s: &[Letter], what: &[Letter]) -> i32 {
    found(s, what).len() as i32
}

/// The first (the last) that's one of `of`, or none of them.
fn one_of<const IS: bool, const LAST: bool>(s: &[Letter], of: &[Letter]) -> i32 {
    let fits = |l: &Letter| of.iter().any(|o| o.number == l.number) == IS;
    place(if LAST { s.iter().rposition(fits) } else { s.iter().position(fits) })
}

fn replace(s: &[u8], what: &[u8], with: &[u8], by: By, case: bool) -> Vec<u8> {
    let (all, what) = (letters(s, by, case), letters(what, by, case));
    let mut to = Vec::with_capacity(s.len());
    let mut from = 0;
    for i in found(&all, &what) {
        to.extend(joined(&all[from..i]));
        to.extend(with);
        from = i + what.len();
    }
    to.extend(joined(&all[from..]));
    to
}

fn reverse(s: &[u8], by: By) -> Vec<u8> {
    letters(s, by, true).iter().rev().flat_map(|l| l.is).copied().collect()
}

/// Put in at a place from 0 to the end; at none of `s` it stays as it is.
fn insert(s: &[u8], what: &[u8], at: i32, by: By) -> Vec<u8> {
    let all = letters(s, by, true);
    if at < 0 || at as usize > all.len() {
        return s.to_vec();
    }
    let (a, b) = all.split_at(at as usize);
    [&joined(a), what, &joined(b)].concat()
}

/// From `start` up to `end`, each put to the nearest there is.
fn part(s: &[u8], start: i32, end: i32) -> Vec<u8> {
    let all = letters(s, Characters, true);
    let end = end.clamp(0, all.len() as i32) as usize;
    joined(&all[(start.max(0) as usize).min(end)..end])
}

/// Blanks: of ASCII by bytes, Unicode's by characters.
fn trim(s: &[u8], left: bool, right: bool, by: By) -> Vec<u8> {
    let all = letters(s, by, true);
    let ink = |l: &Letter| !match by {
        Bytes => matches!(l.number, 9..=13 | 32),
        Characters => char::from_u32(l.number).is_some_and(char::is_whitespace),
    };
    let from = if left { all.iter().position(ink).unwrap_or(all.len()) } else { 0 };
    let to = if right { all.iter().rposition(ink).map_or(from, |i| i + 1) } else { all.len() };
    joined(&all[from..to])
}

fn cased(s: &[u8], upper: bool) -> Vec<u8> {
    let mut to = Vec::with_capacity(s.len());
    for part in s.utf8_chunks() {
        let s = part.valid();
        to.extend(if upper { s.to_uppercase() } else { s.to_lowercase() }.bytes());
        to.extend(part.invalid());
    }
    to
}

/// The byte a character begins at (the string's end: its length), -1 none.
fn byte_of(s: &[u8], at: i32) -> i32 {
    let all = letters(s, Characters, true);
    if at < 0 || at as usize > all.len() { -1 } else { all[..at as usize].iter().map(|l| l.is.len() as i32).sum() }
}

/// The character a byte is of (the string's end: how many there are), -1 none.
fn character_of(s: &[u8], at: i32) -> i32 {
    if at < 0 || at as usize > s.len() {
        return -1;
    }
    let mut end = 0;
    let of = |l: &Letter| {
        end += l.is.len();
        end > at as usize
    };
    let all = letters(s, Characters, true);
    all.iter().position(of).unwrap_or(all.len()) as i32
}

fn code_at(s: &[u8], at: i32) -> i32 {
    let code = usize::try_from(at).ok().and_then(|at| letters(s, Characters, true).get(at).map(|l| l.number));
    code.filter(|n| *n < NO_CHARACTER).map_or(-1, |n| n as i32)
}

fn arg(c: &mut Call, n: u32) -> Vec<u8> {
    let s = c.arg(n);
    bytes(c.cpu, s)
}

/// Of a string, another and the case.
fn two(c: &mut Call, by: By, f: fn(&[Letter], &[Letter]) -> i32) -> i32 {
    let (s, what, case) = (arg(c, 0), arg(c, 1), c.arg(2) != 0);
    f(&letters(&s, by, case), &letters(&what, by, case))
}

fn number(v: i32) -> u64 {
    v as u32 as u64
}

/// A string made of the first argument.
fn made(c: &mut Call, f: impl FnOnce(&mut Call, &[u8]) -> Vec<u8>) -> u64 {
    let s = arg(c, 0);
    let s = f(c, &s);
    give_string(c.cpu, s)
}

fn replaced(c: &mut Call, by: By) -> u64 {
    made(c, |c, s| replace(s, &arg(c, 1), &arg(c, 2), by, c.arg(3) != 0))
}

fn inserted(c: &mut Call, by: By) -> u64 {
    made(c, |c, s| insert(s, &arg(c, 1), c.arg(2) as i32, by))
}

/// A number about a place of the first argument.
fn at(c: &mut Call, f: fn(&[u8], i32) -> i32) -> u64 {
    let s = arg(c, 0);
    number(f(&s, c.arg(1) as i32))
}

/// None of 0, of what's no character.
fn of_code(c: &mut Call) -> u64 {
    let s = char::from_u32(c.arg(0)).filter(|c| *c != '\0').map_or(String::new(), |c| c.to_string());
    give_string(c.cpu, s)
}

pub const NATIVES: &[Native] = &[
    Native { name: "StringContains", signature: "(SSB)B", handler: |c| (two(c, Bytes, find) >= 0) as u64 },
    Native { name: "StringFind", signature: "(SSB)I", handler: |c| number(two(c, Bytes, find)) },
    Native { name: "StringFindFirstOf", signature: "(SSB)I", handler: |c| number(two(c, Bytes, one_of::<true, false>)) },
    Native { name: "StringFindFirstNotOf", signature: "(SSB)I", handler: |c| number(two(c, Bytes, one_of::<false, false>)) },
    Native { name: "StringFindLastOf", signature: "(SSB)I", handler: |c| number(two(c, Bytes, one_of::<true, true>)) },
    Native { name: "StringFindLastNotOf", signature: "(SSB)I", handler: |c| number(two(c, Bytes, one_of::<false, true>)) },
    Native { name: "StringOccurrences", signature: "(SSB)I", handler: |c| number(two(c, Bytes, count)) },
    Native { name: "StringTrimLeft", signature: "(SB)S", handler: |c| made(c, |_, s| trim(s, true, false, Bytes)) },
    Native { name: "StringTrimRight", signature: "(SB)S", handler: |c| made(c, |_, s| trim(s, false, true, Bytes)) },
    Native { name: "StringTrim", signature: "(SB)S", handler: |c| made(c, |_, s| trim(s, true, true, Bytes)) },
    Native { name: "StringReverse", signature: "(SB)S", handler: |c| made(c, |_, s| reverse(s, Bytes)) },
    Native { name: "StringReplace", signature: "(SSSB)S", handler: |c| replaced(c, Bytes) },
    Native { name: "StringInsert", signature: "(SSIB)S", handler: |c| inserted(c, Bytes) },
    // Ours, by characters.
    Native { name: "StringCharLength", signature: "(S)I", handler: |c| letters(&arg(c, 0), Characters, true).len() as u64 },
    Native { name: "StringCharAt", signature: "(SI)S", handler: |c| made(c, |c, s| { let at = c.arg(1) as i32; part(s, at, at.saturating_add(1)) }) },
    Native { name: "StringCharSubstring", signature: "(SII)S", handler: |c| made(c, |c, s| part(s, c.arg(1) as i32, c.arg(2) as i32)) },
    Native { name: "StringCharContains", signature: "(SSB)B", handler: |c| (two(c, Characters, find) >= 0) as u64 },
    Native { name: "StringCharFind", signature: "(SSB)I", handler: |c| number(two(c, Characters, find)) },
    Native { name: "StringCharFindFirstOf", signature: "(SSB)I", handler: |c| number(two(c, Characters, one_of::<true, false>)) },
    Native { name: "StringCharFindFirstNotOf", signature: "(SSB)I", handler: |c| number(two(c, Characters, one_of::<false, false>)) },
    Native { name: "StringCharFindLastOf", signature: "(SSB)I", handler: |c| number(two(c, Characters, one_of::<true, true>)) },
    Native { name: "StringCharFindLastNotOf", signature: "(SSB)I", handler: |c| number(two(c, Characters, one_of::<false, true>)) },
    Native { name: "StringCharOccurrences", signature: "(SSB)I", handler: |c| number(two(c, Characters, count)) },
    Native { name: "StringCharTrimLeft", signature: "(S)S", handler: |c| made(c, |_, s| trim(s, true, false, Characters)) },
    Native { name: "StringCharTrimRight", signature: "(S)S", handler: |c| made(c, |_, s| trim(s, false, true, Characters)) },
    Native { name: "StringCharTrim", signature: "(S)S", handler: |c| made(c, |_, s| trim(s, true, true, Characters)) },
    Native { name: "StringCharReverse", signature: "(S)S", handler: |c| made(c, |_, s| reverse(s, Characters)) },
    Native { name: "StringCharReplace", signature: "(SSSB)S", handler: |c| replaced(c, Characters) },
    Native { name: "StringCharInsert", signature: "(SSI)S", handler: |c| inserted(c, Characters) },
    Native { name: "StringCharCase", signature: "(SB)S", handler: |c| made(c, |c, s| cased(s, c.arg(1) != 0)) },
    Native { name: "StringCharCodeAt", signature: "(SI)I", handler: |c| at(c, code_at) },
    Native { name: "StringFromCharCode", signature: "(I)S", handler: of_code },
    Native { name: "StringCharToByte", signature: "(SI)I", handler: |c| at(c, byte_of) },
    Native { name: "StringByteToChar", signature: "(SI)I", handler: |c| at(c, character_of) },
];

#[cfg(test)]
#[path = "texts.test.rs"]
mod tests;
