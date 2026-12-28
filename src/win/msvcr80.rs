//! msvcr80, the C runtime (`cdecl`). In the host; the hot ones
//! (`toupper`, `memcpy` ...) are called straight from compiled code.
//!
//! Floating point: a `double` comes on the stack (two words) and goes back
//! in the x87's ST(0); the `_CI*` functions take theirs in ST(0) (and
//! ST(1)). The math is the x87's own instructions on the guest's stack, in
//! its precision (`x87`).

use super::*;
use super::kernel32;
use super::x87;
use std::sync::OnceLock;

fn arg_f64(c: &Call, i: u32) -> f64 {
    f64::from_bits(c.arg(i) as u64 | (c.arg(i + 1) as u64) << 32)
}

/// A `double` function of `n` stack doubles (pushed in order), its result
/// in ST(0): the x87's operation, as msvcr80's.
fn math(n: u32, op: &'static str) -> Imp {
    cdecl(move |c| {
        for i in 0..n {
            x87::push(arg_f64(c, 2 * i));
        }
        if op == "pow" { x87::pow() } else { x87::op(op) }
        0
    })
}

/// An `_CI*` function: its arguments already on the guest's x87 stack.
fn ci(op: &'static str) -> Imp {
    cdecl(move |_| {
        if op == "pow" { x87::pow() } else { x87::op(op) }
        0
    })
}

/// A guest int of its own, the same for every call (`__p__fmode` ...).
fn global(cell: &'static OnceLock<u32>, size: u32) -> u32 {
    *cell.get_or_init(|| heap::alloc(size))
}

/// A guest's C string, where it is (not copied: the string functions are
/// called millions of times as a map loads, and a copy each was most of
/// their time). Empty for a null pointer.
pub(crate) fn bytes(at: u32) -> &'static [u8] {
    if at == 0 {
        return &[];
    }
    unsafe { std::ffi::CStr::from_ptr(at as usize as *const libc::c_char) }.to_bytes()
}

pub(crate) fn put_bytes(at: u32, b: &[u8]) {
    // From where it goes to (a string moved within its buffer): copied first.
    let (src, dst) = (b.as_ptr() as usize, at as usize);
    if src <= dst + b.len() && dst <= src + b.len() {
        let b = b.to_vec();
        return put_bytes_apart(at, &b);
    }
    put_bytes_apart(at, b)
}

fn put_bytes_apart(at: u32, b: &[u8]) {
    unsafe {
        mem::write(at, b);
        mem::write(at + b.len() as u32, &[0]);
    }
}

fn upper(b: u8) -> u8 {
    b.to_ascii_uppercase()
}

/// `strncmp` (or `_strnicmp`, `fold`) on the guest's strings where they
/// are: no more read than compared (a length each first was most of their
/// time: they're called millions of times as a map loads). A null pointer
/// as an empty string.
pub(crate) fn cmp_at(a: u32, b: u32, n: usize, fold: bool) -> i32 {
    let at = |p: u32, i: usize| if p == 0 { 0 } else { unsafe { *((p as usize + i) as *const u8) } };
    for i in 0..n {
        let (mut x, mut y) = (at(a, i), at(b, i));
        if fold {
            (x, y) = (x.to_ascii_lowercase(), y.to_ascii_lowercase());
        }
        if x != y {
            return x as i32 - y as i32;
        }
        if x == 0 {
            break;
        }
    }
    0
}

/// `strtol`/`strtoul`: the value and the bytes read (0: none).
/// The C locale's isspace: \t \n \v \f \r and the space (Rust's
/// is_ascii_whitespace leaves out \v).
fn crt_space(c: u8) -> bool {
    matches!(c, 9..=13 | 32)
}

/// `strtol`: the value (clamped, as MSVCR80's) and the bytes read. `atoi`
/// is it in base 10 (VC8's atox calls strtol: clamped, not wrapped).
pub fn strtol(s: &[u8], base: u32, unsigned: bool) -> (i64, usize) {
    let mut i = 0;
    while i < s.len() && crt_space(s[i]) {
        i += 1;
    }
    let neg = match s.get(i) {
        Some(b'-') => {
            i += 1;
            true
        }
        Some(b'+') => {
            i += 1;
            false
        }
        _ => false,
    };
    let mut base = base;
    if (base == 0 || base == 16) && s.get(i) == Some(&b'0') && matches!(s.get(i + 1), Some(b'x' | b'X')) {
        i += 2;
        base = 16;
    } else if base == 0 {
        base = if s.get(i) == Some(&b'0') { 8 } else { 10 };
    }
    let start = i;
    let mut v: i64 = 0;
    while let Some(d) = s.get(i).and_then(|&c| (c as char).to_digit(base)) {
        v = v.saturating_mul(base as i64).saturating_add(d as i64);
        i += 1;
    }
    if i == start {
        return (0, 0);
    }
    let v = if neg { -v } else { v };
    let v = if unsigned { v.clamp(-(u32::MAX as i64), u32::MAX as i64) } else { v.clamp(i32::MIN as i64, i32::MAX as i64) };
    (v, i)
}

/// `strtod`: the value and the bytes read.
fn strtod(s: &[u8]) -> (f64, usize) {
    let mut i = 0;
    while i < s.len() && crt_space(s[i]) {
        i += 1;
    }
    let start = i;
    let mut end = i;
    let mut j = i;
    if matches!(s.get(j), Some(b'+' | b'-')) {
        j += 1;
    }
    let mut digits = false;
    while s.get(j).is_some_and(|c| c.is_ascii_digit()) {
        j += 1;
        digits = true;
    }
    if s.get(j) == Some(&b'.') {
        j += 1;
        while s.get(j).is_some_and(|c| c.is_ascii_digit()) {
            j += 1;
            digits = true;
        }
    }
    if digits {
        end = j;
        if matches!(s.get(j), Some(b'e' | b'E')) {
            let mut k = j + 1;
            if matches!(s.get(k), Some(b'+' | b'-')) {
                k += 1;
            }
            if s.get(k).is_some_and(|c| c.is_ascii_digit()) {
                while s.get(k).is_some_and(|c| c.is_ascii_digit()) {
                    k += 1;
                }
                end = k;
            }
        }
    }
    let text = std::str::from_utf8(&s[start..end]).unwrap_or("0");
    (text.parse().unwrap_or(0.0), if end == start { 0 } else { end })
}

fn itoa(v: u64, neg: bool, radix: u32) -> Vec<u8> {
    let mut d = Vec::new();
    let mut v = v;
    loop {
        d.push(std::char::from_digit((v % radix as u64) as u32, radix).unwrap() as u8);
        v /= radix as u64;
        if v == 0 {
            break;
        }
    }
    if neg {
        d.push(b'-');
    }
    d.reverse();
    d
}

/// `atoi`.
pub(crate) fn atoi(s: &[u8]) -> u32 {
    strtol(s, 10, false).0 as u32
}

/// Reads `printf`'s arguments one after another from guest memory.
struct Args(u32);

impl Args {
    fn u32(&mut self) -> u32 {
        let v = unsafe { mem::read_u32(self.0) };
        self.0 += 4;
        v
    }
    fn u64(&mut self) -> u64 {
        let lo = self.u32() as u64;
        lo | (self.u32() as u64) << 32
    }
}

/// `%e` as MSVC writes it (three exponent digits).
fn fmt_e(v: f64, prec: usize, upper: bool) -> String {
    let s = format!("{v:.prec$e}");
    let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
    let e: i32 = e.parse().unwrap_or(0);
    let r = format!("{m}e{}{:03}", if e < 0 { '-' } else { '+' }, e.abs());
    if upper { r.to_uppercase() } else { r }
}

fn fmt_g(v: f64, prec: usize, alt: bool, upper: bool) -> String {
    let p = if prec == 0 { 1 } else { prec };
    if v == 0.0 {
        return if alt { format!("{:.*}", p - 1, 0.0) } else { "0".into() };
    }
    let x = v.abs().log10().floor() as i32;
    let s = if x < -4 || x >= p as i32 { fmt_e(v, p - 1, upper) } else { format!("{v:.*}", (p as i32 - 1 - x).max(0) as usize) };
    if alt {
        return s;
    }
    let (m, e) = match s.find(['e', 'E']) {
        Some(i) => (&s[..i], &s[i..]),
        None => (&s[..], ""),
    };
    let m = if m.contains('.') { m.trim_end_matches('0').trim_end_matches('.') } else { m };
    format!("{m}{e}")
}

/// `printf`'s formatting, the arguments from `args`.
pub fn format(fmt: &[u8], args: u32) -> Vec<u8> {
    let mut out = Vec::new();
    format_into(fmt, args, &mut out);
    out
}

/// [`format`] into this thread's buffer, `f` given the result: no heap
/// (the game formats hundreds of thousands of names a second as a map
/// loads).
pub fn with_format<R>(fmt: &[u8], args: u32, f: impl FnOnce(&[u8]) -> R) -> R {
    thread_local! {
        static OUT: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    OUT.with(|o| match o.try_borrow_mut() {
        Ok(mut out) => {
            out.clear();
            format_into(fmt, args, &mut out);
            f(&out)
        }
        // Formatting while formatting (a handler calling back): a buffer
        // of its own.
        Err(_) => f(&format(fmt, args)),
    })
}

/// An integer's digits in `radix` (upper case hex if `upper`), at least
/// `prec` of them (none for 0 at precision 0): written at the end of
/// `buf`, the part written returned.
fn digits(v: u64, radix: u64, upper: bool, prec: Option<usize>, buf: &mut [u8; 96]) -> &[u8] {
    let mut at = buf.len();
    if !(v == 0 && prec == Some(0)) {
        let mut v = v;
        loop {
            let d = (v % radix) as u8;
            at -= 1;
            buf[at] = match d {
                0..=9 => b'0' + d,
                _ if upper => b'A' + d - 10,
                _ => b'a' + d - 10,
            };
            v /= radix;
            if v == 0 {
                break;
            }
        }
    }
    let want = prec.unwrap_or(0).min(buf.len());
    while buf.len() - at < want {
        at -= 1;
        buf[at] = b'0';
    }
    &buf[at..]
}

fn format_into(fmt: &[u8], args: u32, out: &mut Vec<u8>) {
    let mut a = Args(args);
    let mut num = [0u8; 96];
    let mut i = 0;
    while i < fmt.len() {
        let c = fmt[i];
        i += 1;
        if c != b'%' {
            out.push(c);
            continue;
        }
        let (mut left, mut plus, mut space, mut alt, mut zero) = (false, false, false, false, false);
        while let Some(&f) = fmt.get(i) {
            match f {
                b'-' => left = true,
                b'+' => plus = true,
                b' ' => space = true,
                b'#' => alt = true,
                b'0' => zero = true,
                _ => break,
            }
            i += 1;
        }
        let mut width = 0usize;
        if fmt.get(i) == Some(&b'*') {
            let w = a.u32() as i32;
            if w < 0 {
                left = true;
            }
            width = w.unsigned_abs() as usize;
            i += 1;
        } else {
            while let Some(d) = fmt.get(i).filter(|c| c.is_ascii_digit()) {
                width = width * 10 + (d - b'0') as usize;
                i += 1;
            }
        }
        let mut prec: Option<usize> = None;
        if fmt.get(i) == Some(&b'.') {
            i += 1;
            if fmt.get(i) == Some(&b'*') {
                prec = Some(a.u32() as i32).filter(|p| *p >= 0).map(|p| p as usize);
                i += 1;
            } else {
                let mut p = 0;
                while let Some(d) = fmt.get(i).filter(|c| c.is_ascii_digit()) {
                    p = p * 10 + (d - b'0') as usize;
                    i += 1;
                }
                prec = Some(p);
            }
        }
        let mut wide = false;
        loop {
            match fmt.get(i) {
                Some(b'h' | b'l' | b'L' | b'w') => {
                    if fmt.get(i) == Some(&b'l') && fmt.get(i + 1) == Some(&b'l') {
                        wide = true;
                        i += 1;
                    }
                    i += 1;
                }
                Some(b'I') if fmt.get(i + 1..i + 3) == Some(b"64") => {
                    wide = true;
                    i += 3;
                }
                Some(b'I') if fmt.get(i + 1..i + 3) == Some(b"32") => i += 3,
                _ => break,
            }
        }
        let Some(&conv) = fmt.get(i) else { break };
        i += 1;
        let mut sign: &[u8] = b"";
        let one = [0u8; 2];
        let mut pair = one;
        let float: String;
        let body: &[u8] = match conv {
            b'd' | b'i' => {
                let v = if wide { a.u64() as i64 } else { a.u32() as i32 as i64 };
                if v < 0 {
                    sign = b"-";
                } else if plus {
                    sign = b"+";
                } else if space {
                    sign = b" ";
                }
                digits(v.unsigned_abs(), 10, false, prec, &mut num)
            }
            b'u' | b'x' | b'X' | b'o' => {
                let v = if wide { a.u64() } else { a.u32() as u64 };
                let radix = match conv {
                    b'u' => 10,
                    b'o' => 8,
                    _ => 16,
                };
                if alt && v != 0 && radix == 16 {
                    sign = if conv == b'X' { b"0X" } else { b"0x" };
                }
                digits(v, radix, conv == b'X', prec, &mut num)
            }
            b'p' => {
                
                (digits(a.u32() as u64, 16, true, Some(8), &mut num)) as _
            }
            b'c' => {
                pair[0] = a.u32() as u8;
                &pair[..1]
            }
            b's' | b'S' => {
                let p = a.u32();
                let s = if p == 0 { &b"(null)"[..] } else { bytes(p) };
                match prec {
                    Some(n) if n < s.len() => &s[..n],
                    _ => s,
                }
            }
            b'f' | b'F' | b'e' | b'E' | b'g' | b'G' => {
                let v = f64::from_bits(a.u64());
                let p = prec.unwrap_or(6);
                if v.is_sign_negative() {
                    sign = b"-";
                } else if plus {
                    sign = b"+";
                } else if space {
                    sign = b" ";
                }
                let v = v.abs();
                float = match conv {
                    b'f' | b'F' => format!("{v:.p$}"),
                    b'e' | b'E' => fmt_e(v, p, conv == b'E'),
                    _ => fmt_g(v, p, alt, conv == b'G'),
                };
                float.as_bytes()
            }
            b'n' => {
                let p = a.u32();
                unsafe { mem::write_u32(p, out.len() as u32) };
                continue;
            }
            b'%' => b"%",
            other => {
                pair = [b'%', other];
                &pair[..]
            }
        };
        let len = sign.len() + body.len();
        let numeric = !matches!(conv, b's' | b'S' | b'c' | b'%');
        if len < width && !left {
            if zero && numeric && prec.is_none_or(|_| matches!(conv, b'f' | b'F' | b'e' | b'E' | b'g' | b'G')) {
                out.extend_from_slice(sign);
                out.extend(std::iter::repeat_n(b'0', width - len));
            } else {
                out.extend(std::iter::repeat_n(b' ', width - len));
                out.extend_from_slice(sign);
            }
        } else {
            out.extend_from_slice(sign);
        }
        out.extend_from_slice(body);
        if len < width && left {
            out.extend(std::iter::repeat_n(b' ', width - len));
        }
    }
}

/// `sscanf`: reads `s` by `fmt`, storing through the pointers from
/// `args`; the fields stored (-1 if the input ended before the first).
pub fn scan(s: &[u8], fmt: &[u8], args: u32) -> i32 {
    let mut a = Args(args);
    let (mut i, mut k, mut n) = (0usize, 0usize, 0i32);
    let ws = |b: u8| b.is_ascii_whitespace();
    while k < fmt.len() {
        let f = fmt[k];
        if ws(f) {
            while i < s.len() && ws(s[i]) {
                i += 1;
            }
            k += 1;
            continue;
        }
        if f != b'%' {
            if s.get(i) != Some(&f) {
                break;
            }
            i += 1;
            k += 1;
            continue;
        }
        k += 1;
        let skip = fmt.get(k) == Some(&b'*');
        if skip {
            k += 1;
        }
        let mut width = 0usize;
        while let Some(d) = fmt.get(k).filter(|c| c.is_ascii_digit()) {
            width = width * 10 + (d - b'0') as usize;
            k += 1;
        }
        let width = if width == 0 { usize::MAX } else { width };
        let mut long = false;
        while let Some(&m) = fmt.get(k).filter(|c| matches!(c, b'h' | b'l' | b'L' | b'I')) {
            if m == b'l' || m == b'L' {
                long = true;
            }
            k += 1;
        }
        let Some(&conv) = fmt.get(k) else { break };
        k += 1;
        if conv != b'c' && conv != b'[' && conv != b'n' {
            while i < s.len() && ws(s[i]) {
                i += 1;
            }
        }
        if i >= s.len() && conv != b'n' {
            return if n == 0 { -1 } else { n };
        }
        let rest = &s[i..s.len().min(i.saturating_add(width))];
        match conv {
            b'd' | b'i' | b'u' | b'x' | b'X' | b'o' => {
                let base = match conv {
                    b'x' | b'X' => 16,
                    b'o' => 8,
                    b'i' => 0,
                    _ => 10,
                };
                let (v, used) = strtol(rest, base, conv != b'd' && conv != b'i');
                if used == 0 {
                    break;
                }
                i += used;
                if !skip {
                    unsafe { mem::write_u32(a.u32(), v as u32) };
                    n += 1;
                }
            }
            b'f' | b'e' | b'g' | b'E' | b'G' => {
                let (v, used) = strtod(rest);
                if used == 0 {
                    break;
                }
                i += used;
                if !skip {
                    let p = a.u32();
                    unsafe {
                        if long { mem::write(p, &v.to_le_bytes()) } else { mem::write(p, &(v as f32).to_le_bytes()) }
                    }
                    n += 1;
                }
            }
            b's' => {
                let len = rest.iter().position(|&b| ws(b)).unwrap_or(rest.len());
                if !skip {
                    put_bytes(a.u32(), &rest[..len]);
                    n += 1;
                }
                i += len;
            }
            b'c' => {
                let len = if width == usize::MAX { 1 } else { width }.min(rest.len());
                if !skip {
                    unsafe { mem::write(a.u32(), &rest[..len]) };
                    n += 1;
                }
                i += len;
            }
            b'[' => {
                let neg = fmt.get(k) == Some(&b'^');
                if neg {
                    k += 1;
                }
                let start = k;
                if fmt.get(k) == Some(&b']') {
                    k += 1;
                }
                while k < fmt.len() && fmt[k] != b']' {
                    k += 1;
                }
                let set = &fmt[start..k];
                k += 1;
                let len = rest.iter().position(|b| set.contains(b) == neg).unwrap_or(rest.len());
                if len == 0 {
                    break;
                }
                if !skip {
                    put_bytes(a.u32(), &rest[..len]);
                    n += 1;
                }
                i += len;
            }
            b'n' => {
                if !skip {
                    unsafe { mem::write_u32(a.u32(), i as u32) };
                }
            }
            _ => break,
        }
    }
    n
}


/// Writes a formatted result to a buffer of `cap` bytes as `_snprintf`
/// does: -1 if it doesn't fit (then no NUL).
fn snprintf(dst: u32, cap: u32, s: &[u8]) -> u64 {
    if s.len() < cap as usize {
        put_bytes(dst, s);
        s.len() as u64
    } else {
        unsafe { mem::write(dst, &s[..cap as usize]) };
        INVALID
    }
}

thread_local! {
    static SEED: std::cell::Cell<u32> = const { std::cell::Cell::new(1) };
}

/// A stable merge sort of indices with the guest's comparison.
fn merge_sort(idx: &mut Vec<u32>, less_eq: &mut dyn FnMut(u32, u32) -> bool) {
    if idx.len() < 2 {
        return;
    }
    let mut right = idx.split_off(idx.len() / 2);
    merge_sort(idx, less_eq);
    merge_sort(&mut right, less_eq);
    let left = std::mem::take(idx);
    let (mut i, mut j) = (0, 0);
    while i < left.len() && j < right.len() {
        if less_eq(left[i], right[j]) {
            idx.push(left[i]);
            i += 1;
        } else {
            idx.push(right[j]);
            j += 1;
        }
    }
    idx.extend(&left[i..]);
    idx.extend(&right[j..]);
}

/// The C runtime's variables (exported as data, not functions): where
/// each is, made the first time.
pub fn variable(name: &str) -> Option<u32> {
    let (size, value): (u32, Vec<u8>) = match name {
        // char *_acmdln: the command line.
        "_acmdln" => (4, super::kernel32::command_line_a().to_le_bytes().to_vec()),
        // int _adjust_fdiv: 0, no Pentium FDIV bug to work around.
        "_adjust_fdiv" => (4, vec![0; 4]),
        // double _HUGE: HUGE_VAL.
        "_HUGE" => (8, f64::INFINITY.to_le_bytes().to_vec()),
        _ => return None,
    };
    let a = super::heap::alloc(size);
    unsafe { mem::write(a, &value) };
    Some(a)
}

pub fn get(name: &str) -> Imp {
    match name {
        // Start-up
        "_initterm" | "_initterm_e" => {
            let e = name == "_initterm_e";
            cdecl(move |c| {
                let (mut a, end) = (c.arg(0), c.arg(1));
                while a < end {
                    let f = unsafe { mem::read_u32(a) };
                    if f != 0 {
                        let r = c.cpu.call(f, &[]);
                        if e && r != 0 {
                            return r as u64;
                        }
                    }
                    a += 4;
                }
                0
            })
        }
        "__getmainargs" => cdecl(|c| {
            let args: Vec<&str> = kernel32::command_line().split(' ').filter(|s| !s.is_empty()).collect();
            let argv = heap::alloc(4 * (args.len() as u32 + 1));
            for (i, a) in args.iter().enumerate() {
                unsafe { mem::write_u32(argv + 4 * i as u32, new_cstr(a.trim_matches('"'))) };
            }
            let envp = heap::alloc(4);
            unsafe {
                mem::write_u32(c.arg(0), args.len() as u32);
                mem::write_u32(c.arg(1), argv);
                mem::write_u32(c.arg(2), envp);
            }
            0
        }),
        "__set_app_type" | "__setusermatherr" | "_configthreadlocale" => cdecl(|_| 0),
        // Files (`stdio`)
        "fopen" => cdecl(|c| stdio::open(&cstr(c.arg(0)), &cstr(c.arg(1))) as u64),
        "fclose" => cdecl(|c| stdio::close(c.arg(0)) as u32 as u64),
        "fflush" | "setvbuf" => cdecl(|_| 0), // nothing kept back
        "fread" => cdecl(|c| {
            let (size, n) = (c.arg(1), c.arg(2));
            let Some(len) = size.checked_mul(n).filter(|l| *l != 0) else { return 0 };
            crate::mem::journal(c.arg(0), len as usize);
            let buf = unsafe { std::slice::from_raw_parts_mut(c.arg(0) as usize as *mut u8, len as usize) };
            stdio::read(c.arg(3), buf) as u64 / size as u64
        }),
        "fwrite" => cdecl(|c| {
            let (size, n) = (c.arg(1), c.arg(2));
            let Some(len) = size.checked_mul(n).filter(|l| *l != 0) else { return 0 };
            if stdio::write(c.arg(3), unsafe { mem::slice(c.arg(0), len) }) { n as u64 } else { 0 }
        }),
        "fseek" => cdecl(|c| stdio::seek(c.arg(0), c.arg(1) as i32 as i64, c.arg(2)) as u32 as u64),
        "ftell" => cdecl(|c| stdio::tell(c.arg(0)).map_or(INVALID, |p| p as u32 as u64)),
        "feof" => cdecl(|c| stdio::with(c.arg(0), |f| f.eof).unwrap_or(false) as u64),
        "ferror" => cdecl(|c| stdio::with(c.arg(0), |f| f.error).unwrap_or(false) as u64 * 0x20),
        "fputs" => cdecl(|c| if stdio::write(c.arg(1), bytes(c.arg(0))) { 0 } else { INVALID }),
        "fputc" | "putc" => cdecl(|c| {
            let b = c.arg(0) as u8;
            if stdio::write(c.arg(1), &[b]) { b as u64 } else { INVALID }
        }),
        "fprintf" => cdecl(|c| with_format(bytes(c.arg(1)), c.esp + 12, |s| if stdio::write(c.arg(0), s) { s.len() as u64 } else { INVALID })),
        "vfprintf" => cdecl(|c| with_format(bytes(c.arg(1)), c.arg(2), |s| if stdio::write(c.arg(0), s) { s.len() as u64 } else { INVALID })),
        "_fileno" => cdecl(|c| stdio::fileno(c.arg(0)) as u32 as u64),
        "_fstat64i32" => cdecl(|c| stdio::stat(c.arg(1), stdio::metadata(c.arg(0) as i32)) as u32 as u64),
        "_stat64i32" => cdecl(|c| stdio::stat(c.arg(1), std::fs::metadata(fs::host(&cstr(c.arg(0)))).ok()) as u32 as u64),
        "__p__fmode" => cdecl(|_| {
            static C: OnceLock<u32> = OnceLock::new();
            global(&C, 4) as u64
        }),
        "__p__commode" => cdecl(|_| {
            static C: OnceLock<u32> = OnceLock::new();
            global(&C, 4) as u64
        }),
        "_errno" => cdecl(|_| {
            static C: OnceLock<u32> = OnceLock::new();
            global(&C, 4) as u64
        }),
        "__iob_func" => cdecl(|_| stdio::iob() as u64),
        // The x87's control word itself (the abstract _MCW_* bits); denormal
        // control only through _control87, as MSVC's.
        "_control87" => cdecl(|c| x87::control87(c.arg(0), c.arg(1)) as u64),
        "_controlfp" => cdecl(|c| x87::control87(c.arg(0), c.arg(1) & !0x80000) as u64),
        "_controlfp_s" => cdecl(|c| {
            let v = x87::control87(c.arg(1), c.arg(2) & !0x80000);
            if c.arg(0) != 0 {
                unsafe { mem::write_u32(c.arg(0), v) };
            }
            0
        }),
        "_clearfp" => cdecl(|_| x87::clear() as u64),
        "_statusfp" => cdecl(|_| x87::status() as u64),
        "_fpreset" => cdecl(|_| {
            x87::windows_defaults();
            0
        }),
        "__dllonexit" | "_onexit" => cdecl(|c| c.arg(0) as u64),
        "atexit" => cdecl(|_| 0),
        "_lock" => cdecl(|c| {
            sync::enter(crt_lock(c.arg(0)), false);
            0
        }),
        "_unlock" => cdecl(|c| {
            sync::leave(crt_lock(c.arg(0)));
            0
        }),
        "_encode_pointer" | "_decode_pointer" => cdecl(|c| c.arg(0) as u64),
        "_encoded_null" => cdecl(|_| 0),
        "__clean_type_info_names_internal" | "?_type_info_dtor_internal_method@type_info@@QAEXXZ" => cdecl(|_| 0),
        "exit" | "_exit" => cdecl(|c| {
            log::info!("exit({:#x})", c.arg(0));
            super::exit(c.arg(0) as i32)
        }),
        "_cexit" | "_c_exit" => cdecl(|_| 0),
        "_crt_debugger_hook" => cdecl(|_| 0),
        // An `__except (_XcptFilter(...))`: not one of the runtime's own
        // (EXCEPTION_CONTINUE_SEARCH).
        "_XcptFilter" | "__CppXcptFilter" => cdecl(|_| 0),
        // The handlers of the guest's exceptions.
        "_except_handler4_common" | "__CxxFrameHandler3" => super::seh::frame_handler(name),
        "_amsg_exit" | "abort" | "_purecall" | "_invoke_watson" | "?terminate@@YAXXZ" => {
            let n = name.to_string();
            cdecl(move |c| {
                eprintln!("{n}({:#x}) from {}", c.arg(0), super::caller(c));
                std::process::exit(3)
            })
        }
        "_beginthreadex" => cdecl(|c| match thread::spawn(c.arg(2), c.arg(3), c.arg(1), c.arg(4) & 4 != 0) {
            Ok((h, id)) => {
                if c.arg(5) != 0 {
                    unsafe { mem::write_u32(c.arg(5), id) };
                }
                h as u64
            }
            Err(_) => 0,
        }),

        // Memory
        "malloc" | "_malloc_crt" | "??2@YAPAXI@Z" | "??_U@YAPAXI@Z" => cdecl(|c| heap::alloc(c.arg(0)) as u64),
        "calloc" | "_calloc_crt" => cdecl(|c| heap::alloc(c.arg(0).saturating_mul(c.arg(1))) as u64),
        "realloc" | "_realloc_crt" => cdecl(|c| {
            if c.arg(1) == 0 {
                heap::free(c.arg(0));
                return 0;
            }
            heap::realloc(c.arg(0), c.arg(1)) as u64
        }),
        "free" | "??3@YAXPAX@Z" | "??_V@YAXPAX@Z" => cdecl(|c| {
            if c.arg(0) != 0 && !heap::free(c.arg(0)) {
                log::warn!("free({:#x}): not a block, from {}", c.arg(0), super::caller(c));
            }
            0
        }),
        "_msize" => cdecl(|c| heap::size(c.arg(0)).unwrap_or(0) as u64),
        "memcpy" | "memmove" => cdecl(|c| {
            crate::mem::journal(c.arg(0), c.arg(2) as usize);
            unsafe { std::ptr::copy(c.arg(1) as usize as *const u8, c.arg(0) as usize as *mut u8, c.arg(2) as usize) };
            c.arg(0) as u64
        }),
        "memset" => cdecl(|c| {
            crate::mem::journal(c.arg(0), c.arg(2) as usize);
            unsafe { std::ptr::write_bytes(c.arg(0) as usize as *mut u8, c.arg(1) as u8, c.arg(2) as usize) };
            c.arg(0) as u64
        }),
        "memcmp" => cdecl(|c| {
            let (a, b) = unsafe { (mem::slice(c.arg(0), c.arg(2)), mem::slice(c.arg(1), c.arg(2))) };
            a.iter().zip(b).find(|(x, y)| x != y).map_or(0, |(x, y)| (*x as i32 - *y as i32) as u32) as u64
        }),
        "memchr" => cdecl(|c| {
            let s = unsafe { mem::slice(c.arg(0), c.arg(2)) };
            s.iter().position(|&b| b == c.arg(1) as u8).map_or(0, |i| c.arg(0) + i as u32) as u64
        }),

        // Strings
        "strlen" => cdecl(|c| bytes(c.arg(0)).len() as u64),
        "strcpy" => cdecl(|c| {
            put_bytes(c.arg(0), bytes(c.arg(1)));
            c.arg(0) as u64
        }),
        "strcpy_s" => cdecl(|c| {
            let s = bytes(c.arg(2));
            if s.len() >= c.arg(1) as usize {
                if c.arg(1) > 0 {
                    unsafe { mem::write(c.arg(0), &[0]) };
                }
                return 34;
            }
            put_bytes(c.arg(0), s);
            0
        }),
        "strncpy" => cdecl(|c| {
            let mut s = bytes(c.arg(1)).to_vec();
            s.resize(c.arg(2) as usize, 0);
            unsafe { mem::write(c.arg(0), &s) };
            c.arg(0) as u64
        }),
        "strcat" => cdecl(|c| {
            let d = bytes(c.arg(0)).len() as u32;
            put_bytes(c.arg(0) + d, bytes(c.arg(1)));
            c.arg(0) as u64
        }),
        "strcat_s" => cdecl(|c| {
            let d = bytes(c.arg(0)).len() as u32;
            let s = bytes(c.arg(2));
            if d + s.len() as u32 >= c.arg(1) {
                return 34;
            }
            put_bytes(c.arg(0) + d, s);
            0
        }),
        "strncat" => cdecl(|c| {
            let d = bytes(c.arg(0)).len() as u32;
            let mut s = bytes(c.arg(1)).to_vec();
            s.truncate(c.arg(2) as usize);
            put_bytes(c.arg(0) + d, &s);
            c.arg(0) as u64
        }),
        "strcmp" => cdecl(|c| cmp_at(c.arg(0), c.arg(1), usize::MAX, false) as u32 as u64),
        "strncmp" => cdecl(|c| cmp_at(c.arg(0), c.arg(1), c.arg(2) as usize, false) as u32 as u64),
        "_stricmp" | "_strcmpi" | "_mbsicmp" => cdecl(|c| cmp_at(c.arg(0), c.arg(1), usize::MAX, true) as u32 as u64),
        "_strnicmp" | "_mbsnicmp" => cdecl(|c| cmp_at(c.arg(0), c.arg(1), c.arg(2) as usize, true) as u32 as u64),
        "strchr" | "_mbschr" => cdecl(|c| {
            let s = bytes(c.arg(0));
            let ch = c.arg(1) as u8;
            if ch == 0 {
                return (c.arg(0) + s.len() as u32) as u64;
            }
            s.iter().position(|&b| b == ch).map_or(0, |i| c.arg(0) + i as u32) as u64
        }),
        "strrchr" | "_mbsrchr" => cdecl(|c| {
            let s = bytes(c.arg(0));
            let ch = c.arg(1) as u8;
            if ch == 0 {
                return (c.arg(0) + s.len() as u32) as u64;
            }
            s.iter().rposition(|&b| b == ch).map_or(0, |i| c.arg(0) + i as u32) as u64
        }),
        "strstr" | "_mbsstr" => cdecl(|c| {
            let (s, n) = (bytes(c.arg(0)), bytes(c.arg(1)));
            if n.is_empty() {
                return c.arg(0) as u64;
            }
            s.windows(n.len()).position(|w| w == n).map_or(0, |i| c.arg(0) + i as u32) as u64
        }),
        "strpbrk" => cdecl(|c| {
            let (s, set) = (bytes(c.arg(0)), bytes(c.arg(1)));
            s.iter().position(|b| set.contains(b)).map_or(0, |i| c.arg(0) + i as u32) as u64
        }),
        "strspn" | "strcspn" => {
            let inside = name == "strspn";
            cdecl(move |c| {
                let (s, set) = (bytes(c.arg(0)), bytes(c.arg(1)));
                s.iter().position(|b| set.contains(b) != inside).unwrap_or(s.len()) as u64
            })
        }
        "_strupr" | "_strlwr" | "_mbsupr" | "_mbslwr" => {
            let up = name.ends_with("upr");
            cdecl(move |c| {
                let mut s = bytes(c.arg(0)).to_vec();
                if up { s.make_ascii_uppercase() } else { s.make_ascii_lowercase() }
                put_bytes(c.arg(0), &s);
                c.arg(0) as u64
            })
        }
        "_strdup" => cdecl(|c| {
            let s = bytes(c.arg(0));
            let a = heap::alloc(s.len() as u32 + 1);
            put_bytes(a, s);
            a as u64
        }),
        "toupper" | "_toupper" => cdecl(|c| {
            let v = c.arg(0);
            if v < 256 { upper(v as u8) as u64 } else { v as u64 }
        }),
        "tolower" | "_tolower" => cdecl(|c| {
            let v = c.arg(0);
            if v < 256 { (v as u8).to_ascii_lowercase() as u64 } else { v as u64 }
        }),
        "isdigit" => cdecl(|c| ((c.arg(0) as u8 as char).is_ascii_digit() && c.arg(0) < 256) as u64 * 4),
        "isxdigit" => cdecl(|c| ((c.arg(0) as u8 as char).is_ascii_hexdigit() && c.arg(0) < 256) as u64 * 0x80),
        "isspace" | "iswspace" | "_ismbcspace" => cdecl(|c| matches!(c.arg(0), 9..=13 | 32) as u64 * 8),
        "isalpha" => cdecl(|c| ((c.arg(0) as u8).is_ascii_alphabetic() && c.arg(0) < 256) as u64 * 0x103),
        "isalnum" => cdecl(|c| ((c.arg(0) as u8).is_ascii_alphanumeric() && c.arg(0) < 256) as u64 * 0x107),
        "isupper" => cdecl(|c| ((c.arg(0) as u8).is_ascii_uppercase() && c.arg(0) < 256) as u64),
        "islower" => cdecl(|c| ((c.arg(0) as u8).is_ascii_lowercase() && c.arg(0) < 256) as u64 * 2),
        "ispunct" => cdecl(|c| ((c.arg(0) as u8).is_ascii_punctuation() && c.arg(0) < 256) as u64 * 0x10),
        "isprint" => cdecl(|c| (0x20..0x7F).contains(&c.arg(0)) as u64),
        "iscntrl" => cdecl(|c| (c.arg(0) < 0x20 || c.arg(0) == 0x7F) as u64 * 0x20),
        "_ismbblead" | "_ismbslead" => cdecl(|_| 0),
        "atoi" | "atol" => cdecl(|c| atoi(bytes(c.arg(0))) as u64),
        "strtol" | "strtoul" => {
            let unsigned = name == "strtoul";
            cdecl(move |c| {
                let s = bytes(c.arg(0));
                let (v, n) = strtol(s, c.arg(2), unsigned);
                if c.arg(1) != 0 {
                    unsafe { mem::write_u32(c.arg(1), c.arg(0) + n as u32) };
                }
                v as u32 as u64
            })
        }
        "atof" => cdecl(|c| {
            x87::push(strtod(bytes(c.arg(0))).0);
            0
        }),
        "strtod" => cdecl(|c| {
            let (v, n) = strtod(bytes(c.arg(0)));
            if c.arg(1) != 0 {
                unsafe { mem::write_u32(c.arg(1), c.arg(0) + n as u32) };
            }
            x87::push(v);
            0
        }),
        "_itoa" | "_ltoa" | "_ultoa" => {
            let unsigned = name == "_ultoa";
            cdecl(move |c| {
                let (v, radix) = (c.arg(0), c.arg(2));
                let neg = !unsigned && radix == 10 && (v as i32) < 0;
                let d = itoa(if neg { (v as i32).unsigned_abs() as u64 } else { v as u64 }, neg, radix);
                put_bytes(c.arg(1), &d);
                c.arg(1) as u64
            })
        }
        "sprintf" => cdecl(|c| {
            with_format(bytes(c.arg(1)), c.esp + 12, |s| {
                put_bytes(c.arg(0), s);
                s.len() as u64
            })
        }),
        "vsprintf" => cdecl(|c| {
            with_format(bytes(c.arg(1)), c.arg(2), |s| {
                put_bytes(c.arg(0), s);
                s.len() as u64
            })
        }),
        "_snprintf" => cdecl(|c| with_format(bytes(c.arg(2)), c.esp + 16, |s| snprintf(c.arg(0), c.arg(1), s))),
        "_vsnprintf" => cdecl(|c| with_format(bytes(c.arg(2)), c.arg(3), |s| snprintf(c.arg(0), c.arg(1), s))),
        "sprintf_s" => cdecl(|c| with_format(bytes(c.arg(2)), c.esp + 16, |s| snprintf(c.arg(0), c.arg(1), s))),
        "sscanf" => cdecl(|c| scan(bytes(c.arg(0)), bytes(c.arg(1)), c.esp + 12) as u32 as u64),
        "printf" => cdecl(|c| {
            let s = format(bytes(c.arg(0)), c.esp + 8);
            log::info!("guest: {}", String::from_utf8_lossy(&s).trim_end());
            s.len() as u64
        }),

        // Math: the x87's instructions in the guest's precision.
        "floor" => math(1, "floor"),
        "ceil" => math(1, "ceil"),
        "fabs" => math(1, "abs"),
        "sqrt" => math(1, "sqrt"),
        "sin" => math(1, "sin"),
        "cos" => math(1, "cos"),
        "tan" => math(1, "tan"),
        "atan" => math(1, "atan"),
        "exp" => math(1, "exp"),
        "log" => math(1, "log"),
        "log10" => math(1, "log10"),
        "atan2" => math(2, "atan2"),
        "pow" => math(2, "pow"),
        "fmod" => math(2, "fmod"),
        "_CIsqrt" => ci("sqrt"),
        "_CIsin" => ci("sin"),
        "_CIcos" => ci("cos"),
        "_CItan" => ci("tan"),
        "_CIasin" => ci("asin"),
        "_CIacos" => ci("acos"),
        "_CIatan" => ci("atan"),
        "_CIexp" => ci("exp"),
        "_CIlog" => ci("log"),
        "_CIlog10" => ci("log10"),
        "_CIatan2" => ci("atan2"),
        "_CIpow" => ci("pow"),
        "_CIfmod" => ci("fmod"),
        "_ftol" | "_ftol2" | "_ftol2_sse" => cdecl(|_| x87::ftol()),
        // Per thread, as msvcr80's (its _tiddata), from 1.
        "rand" => cdecl(|_| {
            let s = SEED.get().wrapping_mul(214_013).wrapping_add(2_531_011);
            SEED.set(s);
            (s >> 16 & 0x7FFF) as u64
        }),
        "srand" => cdecl(|c| {
            SEED.set(c.arg(0));
            0
        }),
        "_time64" | "_time32" | "time" => {
            let size = if name == "_time64" { 8 } else { 4 };
            cdecl(move |c| {
                let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
                if c.arg(0) != 0 {
                    unsafe { mem::write(c.arg(0), &t.to_le_bytes()[..size]) };
                }
                t
            })
        }
        // "Mon Dec 14 11:35:04 2026\n", in the runtime's own buffer; the time
        // zone none, as GetTimeZoneInformation's.
        "_ctime64" => cdecl(|c| {
            static C: OnceLock<u32> = OnceLock::new();
            if c.arg(0) == 0 {
                return 0;
            }
            let t = unsafe { (c.arg(0) as usize as *const i64).read_unaligned() };
            if t < 0 {
                return 0;
            }
            let at = global(&C, 32);
            put_bytes(at, ctime(t).as_bytes());
            at as u64
        }),
        // The C locale alone; "" (the system's) taken as it: the strings'
        // functions here are the C locale's.
        "setlocale" => cdecl(|c| {
            static C: OnceLock<u32> = OnceLock::new();
            if !matches!(cstr(c.arg(1)).as_str(), "" | "C") {
                return 0;
            }
            let at = global(&C, 4);
            put_bytes(at, b"C");
            at as u64
        }),
        // In the C locale: a character a byte, one past 255 an error.
        "wcstombs" => cdecl(|c| {
            let (dst, src, cap) = (c.arg(0), c.arg(1), c.arg(2));
            let mut n = 0;
            loop {
                if dst != 0 && n == cap {
                    return n as u64;
                }
                let w = unsafe { (src as usize as *const u16).add(n as usize).read_unaligned() };
                if w > 255 {
                    return INVALID;
                }
                if dst != 0 {
                    unsafe { mem::write(dst + n, &[w as u8]) };
                }
                if w == 0 {
                    return n as u64;
                }
                n += 1;
            }
        }),
        "qsort" => cdecl(|c| {
            let (base, n, w, f) = (c.arg(0), c.arg(1), c.arg(2), c.arg(3));
            let mut idx: Vec<u32> = (0..n).collect();
            merge_sort(&mut idx, &mut |a, b| (c.cpu.call(f, &[base + a * w, base + b * w]) as i32) <= 0);
            let data = unsafe { mem::slice(base, n * w) }.to_vec();
            for (to, from) in idx.iter().enumerate() {
                unsafe { mem::write(base + to as u32 * w, &data[(*from * w) as usize..][..w as usize]) };
            }
            0
        }),
        "_fullpath" => cdecl(|c| {
            let f = fs::full(&cstr(c.arg(1)));
            let (dst, cap) = if c.arg(0) == 0 { (heap::alloc(f.len() as u32 + 1), f.len() as u32 + 1) } else { (c.arg(0), c.arg(2)) };
            if f.len() as u32 >= cap {
                return 0;
            }
            put_cstr(dst, cap, &f);
            dst as u64
        }),
        _ => None,
    }
}


/// `ctime`'s text of a Unix time, in UTC.
fn ctime(t: i64) -> String {
    let (days, s) = (t / 86400, t % 86400);
    // Days to a date (Howard Hinnant's civil_from_days).
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    format!("{} {} {day:02} {:02}:{:02}:{:02} {year}\n", DAYS[(days % 7) as usize], MONTHS[month as usize - 1], s / 3600, s / 60 % 60, s % 60)
}

/// The C runtime's files (`FILE *`): 32 bytes of the guest's each, never
/// looked into by it (the runtime's macros are functions in a program with
/// threads), what's behind one kept here. Every write goes to the system at
/// once. stdout and stderr go to the log.
mod stdio {
    use super::{fs, heap, mem};
    use std::collections::HashMap;
    use std::io::{Read, Seek, SeekFrom, Write};
    use std::sync::{Mutex, OnceLock};

    pub struct Stream {
        f: std::fs::File,
        fileno: i32,
        /// Opened without `b`: a line's end is \r\n in the file, and \x1A
        /// its end.
        text: bool,
        /// A byte read past a \r, not given yet.
        ahead: Option<u8>,
        pub eof: bool,
        pub error: bool,
    }

    static OPEN: Mutex<Option<HashMap<u32, Stream>>> = Mutex::new(None);

    /// stdin, stdout and stderr.
    pub fn iob() -> u32 {
        static C: OnceLock<u32> = OnceLock::new();
        super::global(&C, 3 * 32)
    }

    fn std_stream(at: u32) -> Option<u32> {
        let i = at.wrapping_sub(iob()) / 32;
        (at >= iob() && i < 3).then_some(i)
    }

    pub fn with<R>(at: u32, f: impl FnOnce(&mut Stream) -> R) -> Option<R> {
        OPEN.lock().unwrap().get_or_insert_default().get_mut(&at).map(f)
    }

    pub fn open(name: &str, mode: &str) -> u32 {
        let (kind, plus) = (mode.chars().next().unwrap_or(' '), mode.contains('+'));
        let mut o = std::fs::OpenOptions::new();
        match kind {
            'r' => o.read(true).write(plus),
            'w' => o.read(plus).write(true).create(true).truncate(true),
            'a' => o.read(plus).append(true).create(true),
            _ => return 0,
        };
        // (A folder opens on Unix, not on Windows.)
        let path = if kind == 'r' && !plus { Some(fs::host(name)) } else { fs::to_write(name) };
        let Some(path) = path else { return 0 };
        let f = match o.open(path) {
            Ok(f) if f.metadata().is_ok_and(|m| !m.is_dir()) => f,
            r => {
                log::debug!("fopen({name}, {mode}): {:?}", r.err());
                return 0;
            }
        };
        log::debug!("fopen({name}, {mode})");
        let at = heap::alloc(32);
        let mut all = OPEN.lock().unwrap();
        let all = all.get_or_insert_default();
        let fileno = (3..).find(|n| all.values().all(|s| s.fileno != *n)).unwrap_or(3);
        all.insert(at, Stream { f, fileno, text: !mode.contains('b'), ahead: None, eof: false, error: false });
        at
    }

    pub fn close(at: u32) -> i32 {
        if OPEN.lock().unwrap().get_or_insert_default().remove(&at).is_none() {
            return if std_stream(at).is_some() { 0 } else { -1 };
        }
        heap::free(at);
        0
    }

    impl Stream {
        fn fill(&mut self, buf: &mut [u8]) -> usize {
            let mut n = 0;
            if let (Some(b), false) = (self.ahead, buf.is_empty()) {
                buf[0] = b;
                self.ahead = None;
                n = 1;
            }
            while n < buf.len() {
                match self.f.read(&mut buf[n..]) {
                    Ok(0) => {
                        self.eof = true;
                        break;
                    }
                    Ok(k) => n += k,
                    Err(_) => {
                        self.error = true;
                        break;
                    }
                }
            }
            n
        }

        pub fn read(&mut self, buf: &mut [u8]) -> usize {
            if !self.text {
                return self.fill(buf);
            }
            let mut n = 0;
            while n < buf.len() && !self.eof && !self.error {
                let got = self.fill(&mut buf[n..]);
                let end = n + got;
                let mut to = n;
                let mut i = n;
                while i < end {
                    let b = buf[i];
                    i += 1;
                    if b == 0x1A {
                        self.eof = true;
                        break;
                    }
                    if b == b'\r' {
                        let next = if i < end {
                            Some(buf[i])
                        } else {
                            let (mut one, eof) = ([0u8], self.eof);
                            let k = self.fill(&mut one);
                            self.eof = eof; // seen at the next read
                            self.ahead = (k == 1).then_some(one[0]);
                            self.ahead
                        };
                        if next == Some(b'\n') {
                            continue;
                        }
                    }
                    buf[to] = b;
                    to += 1;
                }
                n = to;
            }
            n
        }

        pub fn write(&mut self, b: &[u8]) -> bool {
            let r = if self.text && b.contains(&b'\n') {
                let mut out = Vec::with_capacity(b.len() + 16);
                for &x in b {
                    if x == b'\n' {
                        out.push(b'\r');
                    }
                    out.push(x);
                }
                self.f.write_all(&out)
            } else {
                self.f.write_all(b)
            };
            self.error |= r.is_err();
            r.is_ok()
        }
    }

    pub fn read(at: u32, buf: &mut [u8]) -> usize {
        with(at, |f| f.read(buf)).unwrap_or(0)
    }

    pub fn write(at: u32, b: &[u8]) -> bool {
        if let Some(i) = std_stream(at) {
            log::info!("{}: {}", ["stdin", "stdout", "stderr"][i as usize], String::from_utf8_lossy(b).trim_end());
            return true;
        }
        with(at, |f| f.write(b)).unwrap_or(false)
    }

    pub fn seek(at: u32, off: i64, from: u32) -> i32 {
        let ok = with(at, |f| {
            let back = i64::from(f.ahead.take().is_some());
            let to = match from {
                0 if off >= 0 => SeekFrom::Start(off as u64),
                1 => SeekFrom::Current(off - back),
                2 => SeekFrom::End(off),
                _ => return false,
            };
            f.eof = false;
            f.f.seek(to).is_ok()
        });
        if ok == Some(true) { 0 } else { -1 }
    }

    pub fn tell(at: u32) -> Option<u64> {
        with(at, |f| {
            f.f.stream_position().ok().map(|p| p - u64::from(f.ahead.is_some()))
        })
        .flatten()
    }

    pub fn fileno(at: u32) -> i32 {
        std_stream(at).map(|i| i as i32).or_else(|| with(at, |f| f.fileno)).unwrap_or(-1)
    }

    pub fn metadata(fileno: i32) -> Option<std::fs::Metadata> {
        OPEN.lock().unwrap().get_or_insert_default().values().find(|s| s.fileno == fileno)?.f.metadata().ok()
    }

    /// `struct _stat64i32`: the mode at 6, the links at 8, the size at 20,
    /// the times (read, written, made) at 24, 32, 40.
    pub fn stat(at: u32, m: Option<std::fs::Metadata>) -> i32 {
        let Some(m) = m else { return -1 };
        let secs = |t: std::io::Result<std::time::SystemTime>| t.ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
        let read_only = m.permissions().readonly();
        let mode: u16 = if m.is_dir() { 0x41FF } else if read_only { 0x8124 } else { 0x81B6 };
        let mut b = [0u8; 48];
        b[6..8].copy_from_slice(&mode.to_le_bytes());
        b[8..10].copy_from_slice(&1u16.to_le_bytes());
        b[20..24].copy_from_slice(&(m.len() as u32).to_le_bytes());
        for (i, t) in [m.accessed(), m.modified(), m.created()].into_iter().enumerate() {
            b[24 + 8 * i..32 + 8 * i].copy_from_slice(&secs(t).to_le_bytes());
        }
        unsafe { mem::write(at, &b) };
        0
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn text_and_bytes() {
            assert_eq!(super::super::ctime(1_797_248_104), "Mon Dec 14 11:35:04 2026\n");
            assert_eq!(super::super::ctime(951_782_400), "Tue Feb 29 00:00:00 2000\n");
            let p = std::env::temp_dir().join(format!("wc3run-stdio-{}", std::process::id()));
            let stream = |text| Stream { f: std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&p).unwrap(), fileno: 3, text, ahead: None, eof: false, error: false };
            assert!(stream(true).write(b"a\nbc\rd\n"));
            assert_eq!(std::fs::read(&p).unwrap(), b"a\r\nbc\rd\r\n");
            let mut all = [0u8; 20];
            let mut f = stream(true);
            assert_eq!(f.read(&mut all), 7);
            assert_eq!(&all[..7], b"a\nbc\rd\n");
            assert!(f.eof);
            // By a byte: a line's end cut in two.
            let (mut f, mut out, mut one) = (stream(true), Vec::new(), [0u8]);
            while f.read(&mut one) == 1 {
                out.push(one[0]);
            }
            assert_eq!(out, b"a\nbc\rd\n");
            assert_eq!(stream(false).read(&mut all), 9);
            std::fs::remove_file(&p).unwrap();
        }
    }
}

/// The C runtime's own locks (`_lock(n)`, n below 64; MSVCR80 has 36):
/// critical sections of ours in guest memory, made on first use.
fn crt_lock(n: u32) -> u32 {
    static BASE: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    const SIZE: u32 = 24;
    let base = *BASE.get_or_init(|| {
        let b = super::heap::alloc(64 * SIZE);
        for i in 0..64 {
            sync::init_section(b + i * SIZE, 0);
        }
        b
    });
    base + (n % 64) * SIZE
}
