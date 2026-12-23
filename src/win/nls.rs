//! kernel32's code pages, locales and strings by them (what a C runtime
//! asks as it starts, and `std::filesystem` for its names). The system is
//! the one the game is told of: English (United States), its text code
//! page 1252, its console's 437; UTF-8 is there for who names it.

use super::*;

const ERROR_INVALID_PARAMETER: u32 = 87;
const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
const ERROR_INVALID_FLAGS: u32 = 1004;
const ERROR_NO_UNICODE_TRANSLATION: u32 = 1113;
const EN_US: u32 = 0x409;

fn fail(e: u32) -> u64 {
    set_last_error(e);
    0
}

// Wide strings of the guest's

/// `len` units at `at`; to its NUL, that one too, when `len` is negative.
fn units(at: u32, len: i32) -> Vec<u16> {
    if len >= 0 {
        return (0..len as u32).map(|i| unsafe { mem::read_u16(at + 2 * i) }).collect();
    }
    let mut v = wide(at);
    v.push(0);
    v
}

/// The units of a wide string to its NUL; none for NULL.
pub fn wide(at: u32) -> Vec<u16> {
    if at == 0 {
        return Vec::new();
    }
    (0..).map(|i| unsafe { mem::read_u16(at + 2 * i) }).take_while(|&u| u != 0).collect()
}

/// A wide string as text ("" for NULL; half a surrogate pair: U+FFFD).
pub fn wstr(at: u32) -> String {
    String::from_utf16_lossy(&wide(at))
}

pub fn put_units(at: u32, v: &[u16]) {
    let b: Vec<u8> = v.iter().flat_map(|u| u.to_le_bytes()).collect();
    unsafe { mem::write(at, &b) };
}

/// A path or name given as Windows' functions with a size do it: its
/// length without the NUL, or, when `size` units don't hold it, nothing
/// written and the size needed, the NUL counted.
pub fn give_wide(at: u32, size: u32, s: &str) -> u64 {
    let mut v: Vec<u16> = s.encode_utf16().collect();
    v.push(0);
    if at == 0 || (size as usize) < v.len() {
        return v.len() as u64;
    }
    put_units(at, &v);
    v.len() as u64 - 1
}

// Code pages

/// 1252's 0x80..0xA0 (the rest is Latin-1's); its five holes the control
/// characters of the same number, as Windows maps them both ways.
const CP1252: [u16; 32] = [
    0x20AC, 0x81, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0x8D, 0x017D, 0x8F, 0x90, 0x2018, 0x2019, 0x201C,
    0x201D, 0x2022, 0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x9D, 0x017E, 0x0178,
];

/// 437's upper half.
const CP437: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{a0}";

#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Utf8,
    P1252,
    P437,
    Latin1,
    Ascii,
}

/// A code page by its number (0, 3: the system's; 1: the console's).
fn page(n: u32) -> Option<Page> {
    Some(match n {
        0 | 3 | 1252 => Page::P1252,
        1 | 437 => Page::P437,
        20127 => Page::Ascii,
        28591 => Page::Latin1,
        65001 => Page::Utf8,
        _ => return None,
    })
}

/// A byte of a page of single bytes.
fn unit_of(p: Page, b: u8) -> u16 {
    match p {
        _ if b < 0x80 => b as u16,
        Page::P1252 if b < 0xA0 => CP1252[b as usize - 0x80],
        Page::P437 => CP437.chars().nth(b as usize - 0x80).unwrap_or('?') as u16,
        Page::Ascii => (b & 0x7F) as u16,
        _ => b as u16,
    }
}

/// A character's byte in such a page.
fn byte_of(p: Page, u: u16) -> Option<u8> {
    match p {
        _ if u < 0x80 => Some(u as u8),
        Page::P1252 if (0xA0..0x100).contains(&u) => Some(u as u8),
        Page::P1252 => CP1252.iter().position(|&x| x == u).map(|i| 0x80 + i as u8),
        Page::P437 => CP437.chars().position(|c| c as u32 == u as u32).map(|i| 0x80 + i as u8),
        Page::Latin1 if u < 0x100 => Some(u as u8),
        _ => None,
    }
}

/// Bytes of a page as UTF-16, and whether all of them were characters.
fn decode(p: Page, b: &[u8]) -> (Vec<u16>, bool) {
    if p == Page::Utf8 {
        let s = String::from_utf8_lossy(b);
        return (s.encode_utf16().collect(), matches!(s, std::borrow::Cow::Borrowed(_)));
    }
    (b.iter().map(|&b| unit_of(p, b)).collect(), true)
}

/// UTF-16 in a page, `default` for what it hasn't, and whether it was used
/// (for UTF-8: whether half a surrogate pair was there).
fn encode(p: Page, u: &[u16], default: &[u8]) -> (Vec<u8>, bool) {
    let (mut out, mut used) = (Vec::with_capacity(u.len()), false);
    for c in char::decode_utf16(u.iter().copied()) {
        if p == Page::Utf8 {
            used |= c.is_err();
            out.extend_from_slice(c.unwrap_or('\u{FFFD}').encode_utf8(&mut [0; 4]).as_bytes());
            continue;
        }
        match c.ok().and_then(|c| u16::try_from(c as u32).ok()).and_then(|u| byte_of(p, u)) {
            Some(b) => out.push(b),
            None => {
                used = true;
                out.extend_from_slice(default);
            }
        }
    }
    (out, used)
}

// Characters

/// GetStringTypeW's CT_CTYPE1 bits of a character.
fn ctype1(u: u16) -> u16 {
    let Some(c) = char::from_u32(u as u32) else { return 0 };
    let mut t = 0x200; // C1_DEFINED
    if c.is_uppercase() { t |= 1 }
    if c.is_lowercase() { t |= 2 }
    if c.is_ascii_digit() { t |= 4 }
    if c.is_whitespace() { t |= 8 }
    if c.is_ascii_punctuation() || (0xA1..0xC0).contains(&u) && !c.is_alphanumeric() || u == 0xD7 || u == 0xF7 || (0x2010..0x2060).contains(&u) { t |= 0x10 }
    if c.is_control() { t |= 0x20 }
    if matches!(u, 9 | 0x20 | 0xA0 | 0x3000) { t |= 0x40 }
    if c.is_ascii_hexdigit() { t |= 0x80 }
    if c.is_alphabetic() { t |= 0x100 }
    t
}

/// CT_CTYPE2: which way it is written.
fn ctype2(u: u16) -> u16 {
    match char::from_u32(u as u32) {
        Some(c) if c.is_ascii_digit() => 3,
        Some(c) if (0x590..0x800).contains(&u) && c.is_alphabetic() => 2,
        Some(c) if c.is_alphabetic() => 1,
        Some('\n' | '\r' | '\u{1c}'..='\u{1e}') => 8,
        Some('\t' | '\u{b}' | '\u{1f}') => 9,
        Some(c) if c.is_whitespace() => 10,
        Some(c) if c.is_control() => 0,
        Some('/' | '+' | '-') => 4,
        Some('$' | '#' | '%') => 5,
        Some(',' | '.' | ':') => 7,
        _ => 11,
    }
}

/// CT_CTYPE3: for text's layout.
fn ctype3(u: u16) -> u16 {
    let Some(c) = char::from_u32(u as u32) else { return if u < 0xDC00 { 0x0800 } else { 0x1000 } };
    let mut t = 0;
    if c.is_alphabetic() { t |= 0x8000 }
    if c.is_ascii_punctuation() { t |= 8 }
    if (0x3040..0x30A0).contains(&u) { t |= 0x20 }
    if (0x30A0..0x3100).contains(&u) { t |= 0x10 }
    if (0x4E00..0xA000).contains(&u) { t |= 0x100 }
    t
}

/// A unit in the other case, if that's one unit too.
fn cased(u: u16, up: bool) -> u16 {
    let Some(c) = char::from_u32(u as u32) else { return u };
    let one = |mut i: Box<dyn Iterator<Item = char>>| i.next().filter(|_| i.next().is_none());
    let to = if up { one(Box::new(c.to_uppercase())) } else { one(Box::new(c.to_lowercase())) };
    to.and_then(|c| u16::try_from(c as u32).ok()).unwrap_or(u)
}

/// The order of a character: symbols, digits, letters; case left out.
fn weight(u: u16) -> (u8, u16) {
    let c = char::from_u32(u as u32).unwrap_or('\u{FFFD}');
    (if c.is_alphabetic() { 2 } else if c.is_numeric() { 1 } else { 0 }, cased(u, false))
}

/// CompareString: the words first with no case, then, unless the flags
/// leave case out, a small letter before its big one.
fn compare(a: &[u16], b: &[u16], flags: u32) -> std::cmp::Ordering {
    let by = |v: &[u16]| v.iter().map(|&u| weight(u)).collect::<Vec<_>>();
    by(a).cmp(&by(b)).then_with(|| {
        if flags & 0x11 != 0 {
            return std::cmp::Ordering::Equal;
        }
        let up = |v: &[u16]| v.iter().map(|&u| cased(u, false) != u).collect::<Vec<_>>();
        up(a).cmp(&up(b))
    })
}

/// LCMapString's sort key: bytes in the order [`compare`] has.
fn sort_key(v: &[u16], flags: u32) -> Vec<u8> {
    let mut k = Vec::new();
    for &u in v {
        let (class, u) = weight(u);
        k.push(class + 1);
        k.extend_from_slice(&u.to_be_bytes());
    }
    k.push(0);
    if flags & 0x11 == 0 {
        k.extend(v.iter().map(|&u| 1 + (cased(u, false) != u) as u8));
    }
    k.push(0);
    k
}

/// LCMapStringW and LCMapStringEx (whatever the locale: ours is one).
fn map_string(flags: u32, src: u32, len: i32, dst: u32, cap: u32) -> u64 {
    if src == 0 || len == 0 || (cap != 0 && dst == 0) {
        return fail(ERROR_INVALID_PARAMETER);
    }
    let s = units(src, len);
    if flags & 0x400 != 0 {
        // LCMAP_SORTKEY: bytes, `cap` too.
        let s = s.strip_suffix(&[0]).unwrap_or(&s);
        let k = sort_key(s, flags);
        if cap == 0 {
            return k.len() as u64;
        }
        if (cap as usize) < k.len() {
            return fail(ERROR_INSUFFICIENT_BUFFER);
        }
        unsafe { mem::write(dst, &k) };
        return k.len() as u64;
    }
    if cap == 0 {
        return s.len() as u64;
    }
    if (cap as usize) < s.len() {
        return fail(ERROR_INSUFFICIENT_BUFFER);
    }
    let v: Vec<u16> = s.iter().map(|&u| if flags & 0x200 != 0 { cased(u, true) } else if flags & 0x100 != 0 { cased(u, false) } else { u }).collect();
    put_units(dst, &v);
    v.len() as u64
}

fn compare_strings(flags: u32, a: u32, an: i32, b: u32, bn: i32) -> u64 {
    if a == 0 || b == 0 {
        return fail(ERROR_INVALID_PARAMETER);
    }
    let of = |at: u32, n: i32| if n < 0 { wide(at) } else { units(at, n) };
    2 + compare(&of(a, an), &of(b, bn), flags) as i64 as u64
}

// Locales

/// Whether a locale's name is the one we have: NULL the user's, "" the
/// invariant one (told as the same), the system's default.
fn known_name(at: u32) -> bool {
    at == 0 || matches!(wstr(at).to_ascii_lowercase().as_str(), "" | "en-us" | "en" | "!x-sys-default-locale")
}

/// And its number: the neutral, user's and system's default, invariant.
fn known_id(id: u32) -> bool {
    matches!(id, 0 | 0x400 | 0x800 | 0x7F | 9 | EN_US)
}

const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// What GetLocaleInfo says of English (United States).
fn info(kind: u32) -> Option<&'static str> {
    Some(match kind {
        0x01 | 0x09 => "0409",
        0x02 | 0x72 => "English (United States)",
        0x03 => "ENU",
        0x04 | 0x1001 => "English",
        0x05 | 0x0A => "1",
        0x06 | 0x08 | 0x1002 => "United States",
        0x07 => "USA",
        0x0B => "437",
        0x0C | 0x0F | 0x17 => ",",
        0x0D | 0x12 | 0x24 => "1",
        0x0E | 0x16 => ".",
        0x10 | 0x18 => "3;0",
        0x11 | 0x19 | 0x1A => "2",
        0x13 => "0123456789",
        0x14 => "$",
        0x15 => "USD",
        0x1B | 0x1C | 0x21 | 0x22 | 0x23 | 0x25 | 0x26 | 0x27 => "0",
        0x1D => "/",
        0x1E => ":",
        0x1F => "M/d/yyyy",
        0x20 => "dddd, MMMM d, yyyy",
        0x28 => "AM",
        0x29 => "PM",
        0x2A..=0x30 => DAYS[kind as usize - 0x2A],
        0x31..=0x37 => &DAYS[kind as usize - 0x31][..3],
        0x38..=0x43 => MONTHS[kind as usize - 0x38],
        0x44..=0x4F => &MONTHS[kind as usize - 0x44][..3],
        0x50 => "",
        0x51 => "-",
        0x52 => "3",
        0x53 | 0x55 | 0x57 => "0",
        0x54 | 0x56 => "1",
        0x59 => "en",
        0x5A => "US",
        0x5C => "en-US",
        0x1003 => "h:mm:ss tt",
        0x1004 => "1252",
        0x1005 | 0x100D => "0",
        0x1006 => "MMMM yyyy",
        0x1007 | 0x1008 => "US Dollar",
        0x1009 | 0x100A | 0x1010 => "1",
        0x100C => "6",
        0x1011 => "10000",
        _ => return None,
    })
}

fn locale_info(kind: u32, at: u32, size: u32) -> u64 {
    let k = kind & 0xFFFF;
    let Some(s) = info(k) else { return fail(ERROR_INVALID_FLAGS) };
    // LOCALE_RETURN_NUMBER: a DWORD in place of two units.
    if kind & 0x2000_0000 != 0 {
        let Ok(n) = u32::from_str_radix(s, if matches!(k, 1 | 9) { 16 } else { 10 }) else { return fail(ERROR_INVALID_FLAGS) };
        if size == 0 {
            return 2;
        }
        if size < 2 {
            return fail(ERROR_INSUFFICIENT_BUFFER);
        }
        unsafe { mem::write_u32(at, n) };
        return 2;
    }
    give_counted(at, size, s)
}

/// The locale functions' way with a size: the length with the NUL, or 0
/// and an error when it doesn't fit; asked with size 0, the size needed.
fn give_counted(at: u32, size: u32, s: &str) -> u64 {
    let n = s.encode_utf16().count() as u32 + 1;
    if size == 0 {
        return n as u64;
    }
    if size < n {
        return fail(ERROR_INSUFFICIENT_BUFFER);
    }
    give_wide(at, size, s);
    n as u64
}

pub fn get(name: &str) -> Imp {
    match name {
        // (code page, flags, text, its length, to, its size)
        "MultiByteToWideChar" => stdcall(6, |c| {
            let (src, len, dst, cap) = (c.arg(2), c.arg(3) as i32, c.arg(4), c.arg(5));
            let Some(p) = page(c.arg(0)).filter(|_| src != 0 && len != 0) else { return fail(ERROR_INVALID_PARAMETER) };
            let len = if len < 0 { unsafe { std::ffi::CStr::from_ptr(src as usize as *const libc::c_char) }.to_bytes_with_nul().len() as u32 } else { len as u32 };
            let (v, whole) = decode(p, unsafe { mem::slice(src, len) });
            if !whole && c.arg(1) & 8 != 0 {
                return fail(ERROR_NO_UNICODE_TRANSLATION); // MB_ERR_INVALID_CHARS
            }
            if cap == 0 {
                return v.len() as u64;
            }
            let n = v.len().min(cap as usize);
            put_units(dst, &v[..n]);
            if n < v.len() { fail(ERROR_INSUFFICIENT_BUFFER) } else { n as u64 }
        }),
        // (code page, flags, text, its length, to, its size, the character
        // for what the page hasn't, whether it was used)
        "WideCharToMultiByte" => stdcall(8, |c| {
            let (src, len, dst, cap) = (c.arg(2), c.arg(3) as i32, c.arg(4), c.arg(5));
            let Some(p) = page(c.arg(0)).filter(|_| src != 0 && len != 0) else { return fail(ERROR_INVALID_PARAMETER) };
            let default = if c.arg(6) != 0 { unsafe { mem::slice(c.arg(6), 1) }.to_vec() } else { vec![b'?'] };
            let (v, used) = encode(p, &units(src, len), &default);
            if p == Page::Utf8 {
                if used && c.arg(1) & 0x80 != 0 {
                    return fail(ERROR_NO_UNICODE_TRANSLATION); // WC_ERR_INVALID_CHARS
                }
            } else if c.arg(7) != 0 {
                unsafe { mem::write_u32(c.arg(7), used as u32) };
            }
            if cap == 0 {
                return v.len() as u64;
            }
            let n = v.len().min(cap as usize);
            unsafe { mem::write(dst, &v[..n]) };
            if n < v.len() { fail(ERROR_INSUFFICIENT_BUFFER) } else { n as u64 }
        }),
        "IsValidCodePage" => stdcall(1, |c| (c.arg(0) > 3 && page(c.arg(0)).is_some()) as u64),
        "GetCPInfo" => stdcall(2, |c| {
            let Some(p) = page(c.arg(0)) else { return fail(ERROR_INVALID_PARAMETER) };
            let mut b = [0u8; 20];
            b[0] = if p == Page::Utf8 { 4 } else { 1 };
            b[4] = b'?';
            unsafe { mem::write(c.arg(1), &b) };
            1
        }),
        // The ANSI functions' names are in the system's page.
        "AreFileApisANSI" => stdcall(0, |_| 1),
        "GetStringTypeW" => stdcall(4, |c| {
            let of = match c.arg(0) {
                1 => ctype1,
                2 => ctype2,
                4 => ctype3,
                _ => return fail(ERROR_INVALID_PARAMETER),
            };
            let v: Vec<u16> = units(c.arg(1), c.arg(2) as i32).into_iter().map(of).collect();
            put_units(c.arg(3), &v);
            1
        }),
        // (locale, flags, text, length, to, size); Ex: a name for the
        // locale, and three more (a version, two reserved).
        "LCMapStringW" => stdcall(6, |c| map_string(c.arg(1), c.arg(2), c.arg(3) as i32, c.arg(4), c.arg(5))),
        "LCMapStringEx" => stdcall(9, |c| if known_name(c.arg(0)) { map_string(c.arg(1), c.arg(2), c.arg(3) as i32, c.arg(4), c.arg(5)) } else { fail(ERROR_INVALID_PARAMETER) }),
        "CompareStringW" => stdcall(6, |c| compare_strings(c.arg(1), c.arg(2), c.arg(3) as i32, c.arg(4), c.arg(5) as i32)),
        "CompareStringEx" => stdcall(9, |c| if known_name(c.arg(0)) { compare_strings(c.arg(1), c.arg(2), c.arg(3) as i32, c.arg(4), c.arg(5) as i32) } else { fail(ERROR_INVALID_PARAMETER) }),
        "GetLocaleInfoW" => stdcall(4, |c| if known_id(c.arg(0)) { locale_info(c.arg(1), c.arg(2), c.arg(3)) } else { fail(ERROR_INVALID_PARAMETER) }),
        "GetLocaleInfoEx" => stdcall(4, |c| if known_name(c.arg(0)) { locale_info(c.arg(1), c.arg(2), c.arg(3)) } else { fail(ERROR_INVALID_PARAMETER) }),
        "IsValidLocale" => stdcall(2, |c| (known_id(c.arg(0)) && c.arg(0) != 0) as u64),
        "IsValidLocaleName" => stdcall(1, |c| (c.arg(0) != 0 && known_name(c.arg(0))) as u64),
        "LocaleNameToLCID" => stdcall(2, |c| match known_name(c.arg(0)) {
            true if c.arg(0) != 0 && wide(c.arg(0)).is_empty() => 0x7F,
            true => EN_US as u64,
            false => fail(ERROR_INVALID_PARAMETER),
        }),
        "LCIDToLocaleName" => stdcall(4, |c| match c.arg(0) {
            0x7F => give_counted(c.arg(1), c.arg(2), ""),
            id if known_id(id) => give_counted(c.arg(1), c.arg(2), "en-US"),
            _ => fail(ERROR_INVALID_PARAMETER),
        }),
        "GetUserDefaultLocaleName" | "GetSystemDefaultLocaleName" => stdcall(2, |c| give_counted(c.arg(0), c.arg(1), "en-US")),
        // The callback given the one locale: its number in hex, or its
        // name with its kind (LOCALE_WINDOWS | LOCALE_SPECIFICDATA).
        "EnumSystemLocalesW" => stdcall(2, |c| {
            let at = heap::alloc(20);
            give_wide(at, 10, "00000409");
            c.cpu.call(c.arg(0), &[at]);
            heap::free(at);
            1
        }),
        "EnumSystemLocalesEx" => stdcall(4, |c| {
            let at = heap::alloc(20);
            give_wide(at, 10, "en-US");
            c.cpu.call(c.arg(0), &[at, 0x21, c.arg(2)]);
            heap::free(at);
            1
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_pages_both_ways() {
        // Every byte of a page comes back as itself (names given from the
        // ANSI functions to the wide ones and back).
        let all: Vec<u8> = (0..=255).collect();
        for p in [Page::P1252, Page::P437, Page::Latin1] {
            assert_eq!(encode(p, &decode(p, &all).0, b"?"), (all.clone(), false), "{p:?}");
        }
        assert_eq!(decode(Page::P1252, &[0x80, 0xE9]).0, [0x20AC, 0xE9]);
        assert_eq!(decode(Page::P437, &[0x82, 0xE1]).0, [0xE9, 0xDF]);
        assert_eq!(encode(Page::P1252, &"Жa".encode_utf16().collect::<Vec<_>>(), b"_"), (b"_a".to_vec(), true));
        let s = "Карта 😀.w3x";
        let u: Vec<u16> = s.encode_utf16().collect();
        assert_eq!(encode(Page::Utf8, &u, b"?"), (s.as_bytes().to_vec(), false));
        assert_eq!(decode(Page::Utf8, s.as_bytes()), (u, true));
        assert!(!decode(Page::Utf8, b"a\xff").1);
        assert!(encode(Page::Utf8, &[0xD800], b"?").1);
    }

    #[test]
    fn characters_as_windows_has_them() {
        // Windows' own values (winnls.h's bits; ucrt's tables are these).
        for (c, t) in [('A', 0x381), ('g', 0x302), ('a', 0x382), ('0', 0x284), (' ', 0x248), ('\t', 0x268), ('\n', 0x228), ('!', 0x210), ('\0', 0x220), ('Ж', 0x301)] {
            assert_eq!(ctype1(c as u16), t, "{c:?}");
        }
        assert_eq!(cased('ж' as u16, true), 'Ж' as u16);
        assert_eq!(cased('ß' as u16, true), 'ß' as u16); // not two letters
    }

    #[test]
    fn strings_compared() {
        use std::cmp::Ordering::*;
        let u = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
        for (a, b, flags, r) in [("abc", "ABC", 1, Equal), ("abc", "ABC", 0, Less), ("a", "B", 0, Less), ("B", "a", 0, Greater), ("_a", "a", 0, Less), ("1", "a", 0, Less), ("ab", "a", 0, Greater)] {
            assert_eq!(compare(&u(a), &u(b), flags), r, "{a} {b}");
            assert_eq!(sort_key(&u(a), flags).cmp(&sort_key(&u(b), flags)), r, "the keys of {a} {b}");
        }
    }
}
