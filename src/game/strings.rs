//! JASS's strings: the natives converting them (S2I, S2R, I2S, R2S, R2SW),
//! cutting them (SubString), measuring and changing them (StringLength,
//! StringCase, StringHash), and the software floats' reading and writing
//! of numbers under them.
//!
//! A native takes a string as a pointer to the game's string object
//! ([obj+8] its body, the body's +0x1c the characters) and gives one back
//! as its number in the JASS machine's table (Jass_MakeString: the same
//! characters, the same number). What Storm.dll does for them (SStrLen,
//! SStrHashHT, SStrUpper ...) is done here, checked against Storm.dll.

use super::softfloat::{self as sf, add, div, from_int, mul, rd, sar, to_int, Floats};
use super::softmath::{fcom, negative_nonzero, parity_even, powi};
use super::Replacement;
use crate::cpu::{Call, Cpu};
use crate::{hook, loader, mem};

const ZERO: u32 = 0x6FAA_E470;
const MINUS_ONE: u32 = 0x6FAA_E464;
const HALF: u32 = 0x6FAA_E4D0;
/// Past this a real is written "inf" (set as Game.dll starts).
const INF_LIMIT: u32 = 0x6FAA_E624;
const TEN: u32 = 0x4120_0000;
/// The machine whose table strings are made in.
const JASS_VM: u32 = 0x6FAB_65F4;
/// fastcall (ECX the characters): the string's number (0 for none).
const MAKE_STRING: u32 = 0x6F3B_AA20;
/// stdcall (an object): its characters, a TRIGSTR_ one looked up.
const LOCALIZED: u32 = 0x6F3B_AA40;

// Software floats.

/// The integer power (SoftFloat's, of integers): wrapping.
pub fn ipow(mut b: u32, mut e: u32) -> u32 {
    let mut r = 1u32;
    while e != 0 {
        if e & 1 != 0 {
            r = r.wrapping_mul(b);
        }
        b = b.wrapping_mul(b);
        e >>= 1;
    }
    r
}

/// Towards minus infinity.
pub fn floor(x: u32) -> u32 {
    let e = (x >> 23 & 0xFF) as i32 - 0x7F;
    if e < 0 {
        return if negative_nonzero(x) { rd(MINUS_ONE) } else { rd(ZERO) };
    }
    if e >= 23 {
        return x;
    }
    let mask = sar(0x8000_0000, (e + 8) as u32);
    if (x << 1) & !sar(x, 31) != 0 {
        return x & mask;
    }
    let m = (x & 0x7F_FFFF).wrapping_add(!mask) & mask;
    let e2 = (e as u32).wrapping_add(m >> 23).wrapping_add(0x7F);
    e2 << 23 | (m & 0x7F_FFFF) | 0x8000_0000
}

/// The fraction: x less its integer part (0 from 2^23).
pub fn frac(x: u32) -> u32 {
    let e = (x >> 23 & 0xFF) as i32 - 0x7F;
    if e < 0 {
        x
    } else if e >= 23 {
        0
    } else {
        sf::sub(x, x & sar(0x8000_0000, (e + 8) as u32))
    }
}

/// To the nearest: floor(x + 0.5).
pub fn round(x: u32) -> u32 {
    floor(add(x, rd(HALF)))
}

/// A real written (R2S: width 0, precision 3; R2SW's own). From 2^31 the
/// integer is divided by ten until it fits, zeros put back, its fraction
/// all zeros; past INF_LIMIT "inf"; a negative precision is six places
/// less the trailing zeros; nine at most.
pub fn format_real(x: u32, width: i32, precision: i32) -> Vec<u8> {
    let mut out = Vec::new();
    if negative_nonzero(x) {
        out.push(b'-');
    }
    let mut a = x & 0x7FFF_FFFF;
    if a & 0x7F80_0000 >= 0x4F00_0000 {
        if !parity_even(fcom(rd(INF_LIMIT), a) & 0x41) {
            out.extend(b"inf");
            return out;
        }
        let mut zeros = 0;
        loop {
            zeros += 1;
            a = div(a, TEN);
            if a < 0x4F00_0000 {
                break;
            }
        }
        out.extend(format!("{}", to_int(a) as i32).bytes());
        out.extend(std::iter::repeat_n(b'0', zeros));
        out.push(b'.');
        out.extend(std::iter::repeat_n(b'0', if precision > 0 { precision as usize } else { 1 }));
        return out;
    }
    let (mut p, trim) = if precision < 0 { (6, true) } else { (precision, false) };
    let mut ip = to_int(a) as i32;
    if p > 9 {
        p = 9;
    }
    let scale = ipow(10, p as u32) as i32;
    let g = mul(frac(a), from_int(scale as u32));
    let mut fp = to_int(round(g)) as i32;
    if fp >= scale {
        ip = ip.wrapping_add(1);
        fp -= scale;
    }
    if trim {
        while p > 1 {
            if fp % 10 != 0 {
                break;
            }
            p -= 1;
            fp /= 10;
        }
    }
    let w = (width.wrapping_sub(p)).max(1) as usize;
    out.extend(format!("{ip:>w$}.{fp:0p$}", p = p as usize).bytes());
    out
}

/// MSVCR80's isdigit as the game calls it (a signed char).
fn is_digit(c: u8) -> bool {
    c.is_ascii_digit()
}

/// A real read (S2R and the game's data): a sign, nine significant digits
/// (the rest only scale), one point; it stops at a space, ';', a tab or
/// anything else.
pub fn parse_real(s: &[u8]) -> u32 {
    let at = |i: usize| s.get(i).copied().unwrap_or(0);
    let mut i = 0;
    let mut sign = 1i32;
    match at(0) {
        b'-' => {
            sign = -1;
            i = 1;
        }
        b'+' => i = 1,
        _ => {}
    }
    let (mut m, mut digits, mut exp, mut step, mut dot, mut significant) = (0i32, 0i32, 0i32, 0i32, false, 0i32);
    let mut c = at(i);
    i += 1;
    while c != 0 && c != b' ' && c != b';' && c != b'\t' {
        if is_digit(c) {
            if significant != 0 || c != b'0' {
                significant = 1;
            }
            digits += significant;
            if digits <= 9 {
                exp += step;
                m = m.wrapping_mul(10).wrapping_add(c as i32 - 0x30);
            } else {
                if digits == 10 {
                    step -= 1;
                }
                exp += step;
            }
        } else if c == b'.' && !dot {
            step += 1;
            dot = true;
        } else {
            break;
        }
        c = at(i);
        i += 1;
    }
    let v = from_int(m.wrapping_mul(sign) as u32);
    if exp >= 0 { div(v, powi(TEN, exp as u32)) } else { mul(v, powi(TEN, exp.wrapping_neg() as u32)) }
}

// Storm's strings.

/// Bob Jenkins' lookup2 (Storm's string hash): 12 bytes a round.
pub fn lookup2(k: &[u8], init: u32) -> u32 {
    fn mix(a: &mut u32, b: &mut u32, c: &mut u32) {
        macro_rules! step {
            ($x:ident, $y:ident, $z:ident, $op:tt, $n:literal) => {
                *$x = $x.wrapping_sub(*$y).wrapping_sub(*$z) ^ (*$z $op $n);
            };
        }
        step!(a, b, c, >>, 13);
        step!(b, c, a, <<, 8);
        step!(c, a, b, >>, 13);
        step!(a, b, c, >>, 12);
        step!(b, c, a, <<, 16);
        step!(c, a, b, >>, 5);
        step!(a, b, c, >>, 3);
        step!(b, c, a, <<, 10);
        step!(c, a, b, >>, 15);
    }
    let w = |s: &[u8]| u32::from_le_bytes([s[0], s[1], s[2], s[3]]);
    let (mut a, mut b, mut c) = (0x9E37_79B9u32, 0x9E37_79B9u32, init);
    let mut r = k;
    while r.len() >= 12 {
        a = a.wrapping_add(w(&r[0..]));
        b = b.wrapping_add(w(&r[4..]));
        c = c.wrapping_add(w(&r[8..]));
        mix(&mut a, &mut b, &mut c);
        r = &r[12..];
    }
    c = c.wrapping_add(k.len() as u32);
    for (i, &x) in r.iter().enumerate() {
        let x = x as u32;
        match i {
            0..=3 => a = a.wrapping_add(x << (8 * i)),
            4..=7 => b = b.wrapping_add(x << (8 * (i - 4))),
            // c's low byte is the length's.
            _ => c = c.wrapping_add(x << (8 * (i - 7))),
        }
    }
    mix(&mut a, &mut b, &mut c);
    c
}

/// SStrHashHT (StringHash): the first 1023 characters, a-z upper and '/'
/// a backslash, by lookup2.
pub fn str_hash(s: &[u8]) -> u32 {
    let k: Vec<u8> = s
        .iter()
        .take(0x3FF)
        .map(|&c| match c {
            b'a'..=b'z' => c - 0x20,
            b'/' => b'\\',
            _ => c,
        })
        .collect();
    lookup2(&k, 0)
}

fn upper(c: u8) -> u8 {
    c.to_ascii_uppercase()
}
fn lower(c: u8) -> u8 {
    c.to_ascii_lowercase()
}

// The game's strings.

fn cstr_bytes(mut p: u32) -> Vec<u8> {
    let mut v = Vec::new();
    loop {
        let b = unsafe { mem::slice(p, 1)[0] };
        if b == 0 {
            return v;
        }
        v.push(b);
        p += 1;
    }
}

/// An object's characters (0: none).
fn chars(obj: u32) -> u32 {
    let body = rd(obj + 8);
    if body == 0 { 0 } else { rd(body + 0x1c) }
}

/// A page of this thread's for strings made.
fn scratch() -> u32 {
    thread_local! {
        static PAGE: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    }
    PAGE.with(|p| {
        if p.get() == 0 {
            p.set(mem::map(0, 0x2000, false).expect("a page"));
        }
        p.get()
    })
}

/// The JASS machine's string of these characters.
fn make(cpu: &mut dyn Cpu, s: &[u8]) -> u32 {
    let at = scratch();
    let n = s.len().min(0x1FFF);
    unsafe {
        mem::write(at, &s[..n]);
        mem::write(at + n as u32, &[0]);
    }
    hook::call_fast(cpu, MAKE_STRING, at, 0, &[])
}

fn localized(cpu: &mut dyn Cpu, obj: u32) -> u32 {
    cpu.call(LOCALIZED, &[obj])
}

// The natives.

pub fn s2i(s: &[u8]) -> u32 {
    if s.is_empty() { 0 } else { crate::win::msvcr80::strtol(s, 10, false).0 as i32 as u32 }
}

fn s2i_n(c: &mut Call) -> u64 {
    let p = chars(c.arg(0));
    if p == 0 { 0 } else { s2i(&cstr_bytes(p)) as u64 }
}
fn string_hash_n(c: &mut Call) -> u64 {
    let p = chars(c.arg(0));
    let s = if p == 0 { Vec::new() } else { cstr_bytes(p) };
    if s.is_empty() { 0 } else { str_hash(&s) as u64 }
}
fn s2r_n(c: &mut Call) -> u64 {
    let p = chars(c.arg(0));
    let s = if p == 0 { Vec::new() } else { cstr_bytes(p) };
    if s.is_empty() { rd(ZERO) as u64 } else { parse_real(&s) as u64 }
}
fn i2s_n(c: &mut Call) -> u64 {
    let s = format!("{}", c.arg(0) as i32);
    make(c.cpu, s.as_bytes()) as u64
}
fn r2s_n(c: &mut Call) -> u64 {
    let s = format_real(rd(c.arg(0)), 0, 3);
    make(c.cpu, &s) as u64
}
fn r2sw_n(c: &mut Call) -> u64 {
    let s = format_real(rd(c.arg(0)), c.arg(1) as i32, c.arg(2) as i32);
    make(c.cpu, &s) as u64
}

/// SubString(s, start, end): the bounds as 16-bit numbers; past the end
/// "" (made, as every result); the end no further than the length; from start up to the end
/// (or the string's end first). A negative start reads before the string,
/// as the original does.
fn sub_string_n(c: &mut Call) -> u64 {
    let (obj, start, end) = (c.arg(0), c.arg(1) as u16 as i16, c.arg(2) as u16 as i16);
    let p = chars(obj);
    // The original makes its result of a string object's characters
    // (String_Sub, String_Chars, Jass_MakeString): none is "", never 0.
    let empty = |c: &mut Call| make(c.cpu, b"") as u64;
    if p == 0 {
        return empty(c);
    }
    let len = cstr_bytes(p).len() as u32;
    if len == 0 || start > len as u16 as i16 {
        return empty(c);
    }
    let end = if end < len as u16 as i16 { end } else { len as u16 as i16 };
    let stop = p.wrapping_add(end as i32 as u32);
    let mut q = p.wrapping_add(start as i32 as u32);
    let mut out = Vec::new();
    while q != stop {
        let b = unsafe { mem::slice(q, 1)[0] };
        if b == 0 {
            break;
        }
        out.push(b);
        q = q.wrapping_add(1);
    }
    make(c.cpu, &out) as u64
}

fn string_length_n(c: &mut Call) -> u64 {
    let obj = c.arg(0);
    let p = localized(c.cpu, obj);
    if p == 0 { 0 } else { cstr_bytes(p).len() as u64 }
}

/// StringCase(s, upper): ASCII letters only, the first 1023 characters.
fn string_case_n(c: &mut Call) -> u64 {
    let obj = c.arg(0);
    let p = localized(c.cpu, obj);
    if p == 0 {
        return 0;
    }
    let mut s = cstr_bytes(p);
    if s.is_empty() {
        return 0;
    }
    s.truncate(0x3FF);
    let f = if c.arg(1) != 0 { upper } else { lower };
    for b in s.iter_mut() {
        *b = f(*b);
    }
    make(c.cpu, &s) as u64
}

// The software floats' functions replaced.

fn floor_h(c: &mut Call) -> u64 {
    unsafe { mem::write_u32(c.ecx, floor(rd(c.edx))) };
    c.ecx as u64
}
fn frac_h(c: &mut Call) -> u64 {
    unsafe { mem::write_u32(c.ecx, frac(rd(c.edx))) };
    c.ecx as u64
}
fn round_h(c: &mut Call) -> u64 {
    unsafe { mem::write_u32(c.ecx, round(rd(c.edx))) };
    c.ecx as u64
}
fn ipow_h(c: &mut Call) -> u64 {
    ipow(c.ecx, c.edx) as u64
}
/// (ECX the real, EDX the buffer, width, precision): pops 8.
fn format_h(c: &mut Call) -> u64 {
    let mut s = format_real(rd(c.ecx), c.arg(0) as i32, c.arg(1) as i32);
    s.push(0);
    unsafe { mem::write(c.edx, &s) };
    // EAX as the original leaves it is nothing the callers read.
    0
}
/// (ECX out, EDX the characters).
fn parse_h(c: &mut Call) -> u64 {
    unsafe { mem::write_u32(c.ecx, parse_real(&cstr_bytes(c.edx))) };
    c.ecx as u64
}

// Checks.

fn real(fl: &mut Floats, i: usize) -> u32 {
    match i % 5 {
        0 => fl.bits(),
        1 => sf::from_int(fl.bits() >> (fl.bits() % 32)),
        2 => fl.near(0x9E),
        _ => fl.near(0x7F),
    }
}

/// Characters a game's script has: numbers (signs, points, spaces,
/// leading zeros, too many digits), letters, slashes, anything.
fn text(fl: &mut Floats, i: usize) -> Vec<u8> {
    let n = (fl.bits() % 24) as usize;
    let pick: &[u8] = match i % 4 {
        0 => b"0123456789",
        1 => b"0123456789.-+ ;\t",
        2 => b"abcXYZ/\\_09 .",
        _ => b"",
    };
    (0..n)
        .map(|_| {
            if pick.is_empty() {
                (fl.bits() % 255 + 1) as u8
            } else {
                pick[(fl.bits() as usize) % pick.len()]
            }
        })
        .collect()
}

fn check_ptr_unary(cpu: &mut dyn Cpu, at: u32, ours: fn(u32) -> u32) -> Result<usize, String> {
    sf::with_sine_scale(|| {
        let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
        let mut fl = Floats(0x5EED_0000_ABCD_0001 ^ at as u64);
        let n = 200_000;
        for i in 0..n {
            let x = real(&mut fl, i);
            unsafe { mem::write_u32(page + 4, x) };
            hook::call_fast(cpu, at, page, page + 4, &[]);
            if rd(page) != ours(x) {
                let r = Err(format!("{x:#010x}: the original {:#010x}, ours {:#010x}", rd(page), ours(x)));
                mem::unmap(page);
                return r;
            }
        }
        mem::unmap(page);
        Ok(n)
    })
}

fn check_floor(c: &mut dyn Cpu) -> Result<usize, String> {
    check_ptr_unary(c, FLOOR.at, floor)
}
fn check_frac(c: &mut dyn Cpu) -> Result<usize, String> {
    check_ptr_unary(c, FRAC.at, frac)
}
fn check_round(c: &mut dyn Cpu) -> Result<usize, String> {
    check_ptr_unary(c, ROUND.at, round)
}
fn check_ipow(c: &mut dyn Cpu) -> Result<usize, String> {
    let mut fl = Floats(0x1234_0000_0000_9876);
    for _ in 0..200_000 {
        let (b, e) = (fl.bits() % 50, fl.bits() % 40);
        let theirs = hook::call_fast(c, IPOW.at, b, e, &[]);
        if theirs != ipow(b, e) {
            return Err(format!("{b}^{e}: the original {theirs}, ours {}", ipow(b, e)));
        }
    }
    Ok(200_000)
}
fn check_format(c: &mut dyn Cpu) -> Result<usize, String> {
    sf::with_sine_scale(|| {
        let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
        let mut fl = Floats(0xF0F0_1234_5678_0F0F);
        let n = 200_000;
        for i in 0..n {
            let x = real(&mut fl, i);
            let (w, p) = match i % 3 {
                0 => (0, 3),
                1 => ((fl.bits() % 30) as i32 - 5, (fl.bits() % 14) as i32 - 2),
                _ => (fl.bits() as i32 >> 20, fl.bits() as i32 >> 24),
            };
            let w = w.clamp(-40, 200);
            unsafe {
                mem::write_u32(page, x);
                mem::write(page + 4, &[0xEE; 0x400]);
            }
            hook::call_fast(c, FORMAT.at, page, page + 4, &[w as u32, p as u32]);
            let theirs = cstr_bytes(page + 4);
            let ours = format_real(x, w, p);
            if theirs != ours {
                let r = Err(format!(
                    "{x:#010x} ({}) width {w} precision {p}: the original {:?}, ours {:?}",
                    f32::from_bits(x),
                    String::from_utf8_lossy(&theirs),
                    String::from_utf8_lossy(&ours)
                ));
                mem::unmap(page);
                return r;
            }
        }
        mem::unmap(page);
        Ok(n)
    })
}
fn check_parse(c: &mut dyn Cpu) -> Result<usize, String> {
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let mut fl = Floats(0xDEAD_0000_BEEF_0000);
    let n = 200_000;
    for i in 0..n {
        let mut s = text(&mut fl, i);
        if i % 7 == 0 {
            s = format!("{}", f32::from_bits(real(&mut fl, i))).into_bytes();
        }
        unsafe {
            mem::write(page + 0x10, &s);
            mem::write(page + 0x10 + s.len() as u32, &[0]);
        }
        hook::call_fast(c, PARSE.at, page, page + 0x10, &[]);
        if rd(page) != parse_real(&s) {
            let r = Err(format!("{:?}: the original {:#010x}, ours {:#010x}", String::from_utf8_lossy(&s), rd(page), parse_real(&s)));
            mem::unmap(page);
            return r;
        }
    }
    mem::unmap(page);
    Ok(n)
}

/// Ours against Storm.dll's: SStrHashHT, SStrUpper, SStrLower, SStrLen.
pub fn check_storm(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let storm = loader::find("storm.dll").ok_or("no Storm.dll")?;
    let f = |o: &str| loader::export(storm, o).ok_or(format!("Storm.dll {o}"));
    let (hash, up, low, len) = (f("#590")?, f("#510")?, f("#579")?, f("#506")?);
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let mut fl = Floats(0x5707_0000_0000_0001);
    let n = 100_000;
    let mut r = Ok(n);
    for i in 0..n {
        let mut s = text(&mut fl, i);
        if i % 50 == 0 {
            s = s.repeat(1 + (fl.bits() % 120) as usize);
        }
        let put = |s: &[u8]| unsafe {
            mem::write(page, s);
            mem::write(page + s.len() as u32, &[0]);
        };
        put(&s);
        let h = cpu.call(hash, &[page]);
        let l = cpu.call(len, &[page]);
        cpu.call(up, &[page]);
        let u = cstr_bytes(page);
        put(&s);
        cpu.call(low, &[page]);
        let lo = cstr_bytes(page);
        let ours_u: Vec<u8> = s.iter().map(|&b| upper(b)).collect();
        let ours_l: Vec<u8> = s.iter().map(|&b| lower(b)).collect();
        if h != str_hash(&s) || l as usize != s.len() || u != ours_u || lo != ours_l {
            r = Err(format!(
                "{:?}: Storm's hash {h:#x} len {l} upper {:?} lower {:?}, ours {:#x} {} {:?} {:?}",
                String::from_utf8_lossy(&s),
                String::from_utf8_lossy(&u),
                String::from_utf8_lossy(&lo),
                str_hash(&s),
                s.len(),
                String::from_utf8_lossy(&ours_u),
                String::from_utf8_lossy(&ours_l)
            ));
            break;
        }
    }
    mem::unmap(page);
    r
}

// The natives' checks. They run as Game.dll loads, before the JASS
// machine is made: Jass_MakeString and the TRIGSTR_ lookup are stand-ins
// for both (their first bytes a jump to one, put back after), the one
// noting the characters made and giving a number of its own. A string
// argument is an object of ours ([obj+8] a body, its +0x1c the
// characters, filler before and after them: SubString reads before a
// negative start); a body or characters of 0 too.

thread_local! {
    /// The strings the stand-in made, in order.
    static MADE: std::cell::RefCell<Vec<Vec<u8>>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The check's page: the object, its body, a real, our call's frame,
/// then the characters (a long string fits).
struct Page(u32);

impl Page {
    const OBJ: u32 = 0;
    const BODY: u32 = 0x40;
    const REAL: u32 = 0x100;
    const FRAME: u32 = 0x200;
    const CHARS: u32 = 0x1040;
    const SIZE: u32 = 0x4000;

    /// `s` as the string argument (`how` 0: a body of 0, 1: characters
    /// of 0, else the characters).
    fn string(&self, s: &[u8], how: u32) -> u32 {
        let p = self.0;
        unsafe {
            mem::write(p + 0x1000, &[b'#'; 0x40]);
            mem::write(p + Self::CHARS, s);
            mem::write(p + Self::CHARS + s.len() as u32, &[0]);
            mem::write(p + Self::CHARS + s.len() as u32 + 1, &[b'#'; 0x20]);
            mem::write_u32(p + Self::OBJ + 8, if how == 0 { 0 } else { p + Self::BODY });
            mem::write_u32(p + Self::BODY + 0x1c, if how == 1 { 0 } else { p + Self::CHARS });
        }
        p + Self::OBJ
    }

    fn real(&self, x: u32) -> u32 {
        unsafe { mem::write_u32(self.0 + Self::REAL, x) };
        self.0 + Self::REAL
    }
}

/// A native's check: `input` sets an input up (its arguments), the
/// original and `ours` (cdecl, its frame in the page) on it; EAX and the
/// strings made compared.
fn check_native(cpu: &mut dyn Cpu, at: u32, ours: fn(&mut Call) -> u64, n: usize, input: fn(&mut Floats, usize, &Page) -> Vec<u32>) -> Result<usize, String> {
    sf::with_sine_scale(|| {
        let made = cpu
            .thunk(
                0,
                std::sync::Arc::new(|c: &mut Call| {
                    let s = if c.ecx == 0 { Vec::new() } else { cstr_bytes(c.ecx) };
                    MADE.with(|m| {
                        let mut m = m.borrow_mut();
                        m.push(s);
                        0x5EE0_0000 + m.len() as u64
                    })
                }),
            )
            .map_err(|e| e.to_string())?;
        let local = cpu.thunk(4, std::sync::Arc::new(|c: &mut Call| chars(c.arg(0)) as u64)).map_err(|e| e.to_string())?;
        let page = Page(mem::map(0, Page::SIZE, false).map_err(|e| e.to_string())?);
        let jump = |from: u32, to: u32| {
            let mut j = [0xE9, 0, 0, 0, 0];
            j[1..].copy_from_slice(&to.wrapping_sub(from + 5).to_le_bytes());
            let mut kept = [0u8; 5];
            unsafe {
                kept.copy_from_slice(mem::slice(from, 5));
                mem::write(from, &j);
            }
            kept
        };
        let kept = [(MAKE_STRING, jump(MAKE_STRING, made)), (LOCALIZED, jump(LOCALIZED, local))];
        let mut fl = Floats(0x5717_0000_0000_0001 ^ at as u64);
        let mut r = Ok(n);
        for i in 0..n {
            let args = input(&mut fl, i, &page);
            let t = hook::call_regs(cpu, at, hook::Regs32::default(), &args);
            let theirs = MADE.with(|m| std::mem::take(&mut *m.borrow_mut()));
            let frame = page.0 + Page::FRAME;
            unsafe {
                mem::write_u32(frame, 0);
                for (k, a) in args.iter().enumerate() {
                    mem::write_u32(frame + 4 + 4 * k as u32, *a);
                }
            }
            let mut call = Call { esp: frame, eax: 0, ecx: 0, edx: 0, ebx: 0, esi: 0, edi: 0, ebp: 0, cpu: &mut *cpu };
            let o = ours(&mut call) as u32;
            let mine = MADE.with(|m| std::mem::take(&mut *m.borrow_mut()));
            if t != o || theirs != mine {
                let text = |v: &[Vec<u8>]| v.iter().map(|s| format!("{:?}", String::from_utf8_lossy(s))).collect::<Vec<_>>().join(", ");
                let s = cstr_bytes(page.0 + Page::CHARS);
                r = Err(format!("input {i} {args:x?} ({:?}): the original {t:#x} made [{}], ours {o:#x} made [{}]", String::from_utf8_lossy(&s), text(&theirs), text(&mine)));
                break;
            }
        }
        for (at, k) in kept {
            unsafe { mem::write(at, &k) };
        }
        mem::unmap(page.0);
        r
    })
}

/// A string argument: `text`'s, sometimes long (past StringCase's 1023),
/// sometimes a number written, a body or characters of 0.
fn string_arg(fl: &mut Floats, i: usize, page: &Page) -> u32 {
    let mut s = text(fl, i);
    if i % 50 == 7 {
        s = s.repeat(1 + (fl.bits() % 200) as usize);
        s.truncate(0x1800);
    } else if i % 5 == 4 {
        s = match fl.bits() % 3 {
            0 => format!("{}", fl.bits() as i32),
            1 => format!("{}", f32::from_bits(real(fl, i))),
            _ => format!("{:x}", fl.bits()),
        }
        .into_bytes();
    }
    // `text` makes no 0 of its own but its last pick: none in the middle.
    s.retain(|&b| b != 0);
    let how = if i % 29 == 0 { 0 } else if i % 31 == 0 { 1 } else { 2 };
    page.string(&s, how)
}

fn check_s2i(c: &mut dyn Cpu) -> Result<usize, String> {
    check_native(c, S2I_N.at, s2i_n, 100_000, |fl, i, p| vec![string_arg(fl, i, p)])
}
fn check_s2r(c: &mut dyn Cpu) -> Result<usize, String> {
    check_native(c, S2R_N.at, s2r_n, 100_000, |fl, i, p| vec![string_arg(fl, i, p)])
}
fn check_string_length(c: &mut dyn Cpu) -> Result<usize, String> {
    check_native(c, STRING_LENGTH_N.at, string_length_n, 100_000, |fl, i, p| vec![string_arg(fl, i, p)])
}
fn check_string_case(c: &mut dyn Cpu) -> Result<usize, String> {
    check_native(c, STRING_CASE_N.at, string_case_n, 100_000, |fl, i, p| {
        let s = string_arg(fl, i, p);
        vec![s, if i % 3 == 2 { fl.bits() } else { fl.bits() & 1 }]
    })
}
fn check_sub_string(c: &mut dyn Cpu) -> Result<usize, String> {
    check_native(c, SUB_STRING_N.at, sub_string_n, 100_000, |fl, i, p| {
        let s = string_arg(fl, i, p);
        // Bounds about the length, a few before the string, 16 bits' wraps.
        let bound = |fl: &mut Floats| match fl.bits() % 4 {
            0 => fl.bits() % 30,
            1 => (fl.bits() % 40).wrapping_sub(8),
            2 => (fl.bits() % 30) | 0x1_0000 << (fl.bits() % 16),
            _ => fl.bits() % 0x1900,
        };
        let start = bound(fl);
        let start = if (start as u16 as i16) < -0x40 { start & 0xF } else { start };
        vec![s, start, bound(fl)]
    })
}
fn check_i2s(c: &mut dyn Cpu) -> Result<usize, String> {
    check_native(c, I2S_N.at, i2s_n, 100_000, |fl, i, _| {
        vec![match i % 3 {
            0 => fl.bits() % 1000,
            1 => 1 << (fl.bits() % 32),
            _ => fl.bits(),
        }]
    })
}
fn check_r2s(c: &mut dyn Cpu) -> Result<usize, String> {
    check_native(c, R2S_N.at, r2s_n, 100_000, |fl, i, p| vec![p.real(real(fl, i))])
}
fn check_r2sw(c: &mut dyn Cpu) -> Result<usize, String> {
    check_native(c, R2SW_N.at, r2sw_n, 100_000, |fl, i, p| {
        let x = p.real(real(fl, i));
        let (w, pr) = match i % 3 {
            0 => (0, 3),
            1 => ((fl.bits() % 30) as i32 - 5, (fl.bits() % 14) as i32 - 2),
            _ => (fl.bits() as i32 >> 20, fl.bits() as i32 >> 24),
        };
        vec![x, w.clamp(-40, 200) as u32, pr as u32]
    })
}

macro_rules! replacement {
    ($konst:ident, $name:literal, $at:literal, $starts:expr, $pop:literal, $handler:ident, $check:expr) => {
        pub const $konst: Replacement = Replacement { name: $name, at: $at, starts: $starts, pop: $pop, handler: $handler, check: $check, eax: false };
    };
}

replacement!(IPOW, "SoftFloat_IntPow", 0x6F6E_ECE0, &[0x85, 0xD2, 0xB8, 0x01, 0x00, 0x00, 0x00], 0, ipow_h, Some(check_ipow));
replacement!(FLOOR, "SoftFloat_Floor", 0x6F6E_F170, &[0x8B, 0x12, 0x56, 0x8B, 0xF2, 0xC1, 0xEE, 0x17], 0, floor_h, Some(check_floor));
replacement!(FRAC, "SoftFloat_Frac", 0x6F6E_F2D0, &[0x51, 0x56, 0x57, 0x8B, 0x3A, 0x8B, 0xC7, 0xC1, 0xE8, 0x17], 0, frac_h, Some(check_frac));
replacement!(ROUND, "SoftFloat_Round", 0x6F6E_F330, &[0x51, 0x56, 0x8B, 0xF1, 0x68, 0xD0, 0xE4, 0xAA, 0x6F], 0, round_h, Some(check_round));
replacement!(FORMAT, "SoftFloat_Format", 0x6F6F_0360, &[0x8B, 0x01, 0x83, 0xEC, 0x0C, 0x53, 0x8B, 0xDA], 8, format_h, Some(check_format));
replacement!(PARSE, "SoftFloat_Parse", 0x6F6F_0520, &[0x83, 0xEC, 0x20, 0x56, 0x8B, 0xF2, 0x8A, 0x06, 0x3C, 0x2D], 0, parse_h, Some(check_parse));

// The natives: checked against the original ([`check_native`]) and by a
// map (tests/maps/strings).
replacement!(S2I_N, "S2I", 0x6F3B_2D10, &[0x8B, 0x4C, 0x24, 0x04, 0xE8, 0x17, 0x19, 0x11, 0x00], 0, s2i_n, Some(check_s2i));
/// Storm.dll's SStrHashHT (#590, stdcall: the characters): the hash every
/// table of names in Game.dll keys by (files, fields ...). Emulated, its
/// byte loop was a second or more of a big map's loading.
fn storm_hash_h(c: &mut Call) -> u64 {
    storm_hash_at(c.arg(0)) as u64
}

/// SStrHashHT of the C string at `p` (none: 0's), read in place and kept
/// on the stack (no heap: called for every name looked up).
pub fn storm_hash_at(p: u32) -> u32 {
    let s = if p == 0 { &[][..] } else { unsafe { std::ffi::CStr::from_ptr(p as usize as *const std::ffi::c_char) }.to_bytes() };
    storm_hash(s)
}

/// SStrHashHT of `s` (its first 0x3ff bytes).
pub fn storm_hash(s: &[u8]) -> u32 {
    let mut k = [std::mem::MaybeUninit::<u8>::uninit(); 0x3FF];
    let n = s.len().min(0x3FF);
    for (d, &c) in k.iter_mut().zip(&s[..n]) {
        d.write(match c {
            b'a'..=b'z' => c - 0x20,
            b'/' => b'\\',
            _ => c,
        });
    }
    // SAFETY: the first n written.
    lookup2(unsafe { std::slice::from_raw_parts(k.as_ptr() as *const u8, n) }, 0)
}
replacement!(STORM_HASH, "SStrHashHT", 0x1503_48A0, &[0x81, 0xEC, 0x04, 0x04, 0x00, 0x00, 0xA1, 0xF8], 4, storm_hash_h, Some(check_storm));
replacement!(STRING_HASH_N, "StringHash", 0x6F3B_2D30, &[0x8B, 0x4C, 0x24, 0x04, 0xE8, 0xF7, 0x18, 0x11, 0x00], 0, string_hash_n, Some(check_storm));
replacement!(S2R_N, "S2R", 0x6F3B_2D50, &[0x51, 0x8B, 0x4C, 0x24, 0x08, 0xE8, 0xD6, 0x18, 0x11, 0x00], 0, s2r_n, Some(check_s2r));
replacement!(I2S_N, "I2S", 0x6F3B_AAA0, &[0x81, 0xEC, 0x04, 0x01, 0x00, 0x00, 0xA1, 0x40, 0xE1, 0xAA, 0x6F], 0, i2s_n, Some(check_i2s));
replacement!(R2S_N, "R2S", 0x6F3B_AAF0, &[0x81, 0xEC, 0x04, 0x01, 0x00, 0x00, 0xA1, 0x40, 0xE1, 0xAA, 0x6F], 0, r2s_n, Some(check_r2s));
replacement!(R2SW_N, "R2SW", 0x6F3B_AB40, &[0x81, 0xEC, 0x04, 0x01, 0x00, 0x00, 0xA1, 0x40, 0xE1, 0xAA, 0x6F], 0, r2sw_n, Some(check_r2sw));
replacement!(SUB_STRING_N, "SubString", 0x6F3B_ABA0, &[0x6A, 0xFF, 0x68, 0x68, 0x50, 0x82, 0x6F], 0, sub_string_n, Some(check_sub_string));
replacement!(STRING_LENGTH_N, "StringLength", 0x6F3B_AC20, &[0x8B, 0x44, 0x24, 0x04, 0x50, 0xE8, 0x16, 0xFE, 0xFF, 0xFF], 0, string_length_n, Some(check_string_length));
replacement!(STRING_CASE_N, "StringCase", 0x6F3B_AC40, &[0x81, 0xEC, 0x04, 0x04, 0x00, 0x00, 0xA1, 0x40, 0xE1, 0xAA, 0x6F], 0, string_case_n, Some(check_string_case));

/// Whether the JASS machine is there (the natives' strings are made in it).
pub fn vm_ready() -> bool {
    rd(JASS_VM) != 0
}
