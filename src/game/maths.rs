//! UjAPI's natives of numbers, bits, rawcodes (docs/ujapi.md): what it gives,
//! by tests/maps/maths. Its reals are the C library's, to the nearest, not
//! the game's own (`Sin` and `MathSinDeg` differ in the last digits); made by
//! `libm` here, the same on every machine. A result that's no number (a
//! logarithm of zero, a division by it) is 0.

use super::reforged_camera::text;
use crate::cpu::Call;
use crate::game::features::Native;
use crate::mem;

const N_LOCATION_X: u32 = 0x6F3C_0E10;
const N_LOCATION_Y: u32 = 0x6F3C_0E30;
/// A degree in radians, as a real.
const DEGREE: f32 = std::f32::consts::PI / 180.0;

fn real(c: &mut Call, n: u32) -> f32 {
    f32::from_bits(unsafe { mem::read_u32(c.arg(n)) })
}

fn int(c: &mut Call, n: u32) -> i32 {
    c.arg(n) as i32
}

fn give(r: f32) -> u64 {
    if r.is_finite() { r.to_bits() as u64 } else { 0 }
}

fn give_int(n: i32) -> u64 {
    n as u32 as u64
}

/// By `f` in twice the digits, then to the nearest real.
fn wide(f: fn(f64) -> f64, r: f32) -> f32 {
    f(r as f64) as f32
}

macro_rules! ints {
    ($($name:ident($($a:ident),+) $e:expr;)+) => { $(fn $name(c: &mut Call) -> u64 {
        let mut n = 0;
        $(let $a = int(c, n); n += 1;)+
        let _ = n;
        give_int($e)
    })+ };
}

macro_rules! reals {
    ($($name:ident($($a:ident),+) $e:expr;)+) => { $(fn $name(c: &mut Call) -> u64 {
        let mut n = 0;
        $(let $a = real(c, n); n += 1;)+
        let _ = n;
        give($e)
    })+ };
}

// Bits. A shift by more than 31 is none, one by less than 0
// by its five lowest bits; a bit or byte there isn't is 0, set: all of
// it 0 (all UjAPI's; its BitwiseSetByte turns the number's bytes about
// besides: not ours).
ints! {
    and(a, b) a & b;
    or(a, b) a | b;
    xor(a, b) a ^ b;
    not(a) !a;
    shift_left(a, by) if by > 31 { a } else { a.wrapping_shl(by as u32) };
    shift_right(a, by) if by > 31 { a } else { a.wrapping_shr(by as u32) };
    shift_right_logical(a, by) if by > 31 { a } else { (a as u32).wrapping_shr(by as u32) as i32 };
    get_bit(a, i) if (0..32).contains(&i) { a >> i & 1 } else { 0 };
    get_byte(a, i) if i < 4 { a.wrapping_shr(i.wrapping_mul(8) as u32) & 0xFF } else { 0 };
    set_bit(a, i, v) if (0..32).contains(&i) { a & !(1 << i) | ((v != 0) as i32) << i } else { 0 };
    set_byte(a, i, v) if (0..4).contains(&i) { a & !(0xFF << (i * 8)) | (v & 0xFF) << (i * 8) } else { 0 };
    of_bytes(a, b, c, d) a << 24 | b << 16 | c << 8 | d;
    int_abs(a) a.wrapping_abs();
    int_sign(a) a.signum();
    int_max(a, b) a.max(b);
    int_min(a, b) a.min(b);
    int_modulo(a, b) if b == 0 { 0 } else { a.wrapping_rem(b) };
    int_clamp(a, low, high) if a > high { high } else if a < low { low } else { a };
}

fn log(r: f32, base: i32) -> f32 {
    (libm::log(r as f64) / libm::log(base as f64)) as f32
}

fn int_ln(c: &mut Call) -> u64 {
    give(wide(libm::log, int(c, 0) as f32))
}

fn int_log(c: &mut Call) -> u64 {
    give(log(int(c, 0) as f32, int(c, 1)))
}

fn real_log(c: &mut Call) -> u64 {
    give(log(real(c, 0), int(c, 1)))
}

fn real_sign(c: &mut Call) -> u64 {
    let r = real(c, 0);
    give_int((r > 0.0) as i32 - (r < 0.0) as i32)
}

fn angle(dx: f32, dy: f32) -> f32 {
    libm::atan2(dy as f64, dx as f64).to_degrees() as f32
}

fn distance(dx: f32, dy: f32) -> f32 {
    (dx * dx + dy * dy).sqrt()
}

reals! {
    sin(r) wide(libm::sin, r * DEGREE);
    cos(r) wide(libm::cos, r * DEGREE);
    tan(r) wide(libm::tan, r * DEGREE);
    real_abs(r) r.abs();
    ceil(r) r.ceil();
    floor(r) r.floor();
    round(r) r.round();
    ln(r) wide(libm::log, r);
    real_max(a, b) if a > b { a } else { b };
    real_min(a, b) if a < b { a } else { b };
    real_modulo(a, b) a % b;
    real_clamp(a, low, high) if a > high { high } else if a < low { low } else { a };
    lerp(a, b, t) a + (b - a) * t;
    angle_between(x, y, to_x, to_y) angle(to_x - x, to_y - y);
    distance_between(x, y, to_x, to_y) distance(to_x - x, to_y - y);
    projection_x(x, by, far) x + far * wide(libm::cos, by * DEGREE);
    projection_y(y, by, far) y + far * wide(libm::sin, by * DEGREE);
}

/// Two locations' difference, the first's less the second's.
fn apart(c: &mut Call) -> (f32, f32) {
    let (from, to) = (c.arg(0), c.arg(1));
    let mut at = |l: u32, f: u32| f32::from_bits(if l == 0 { 0 } else { c.cpu.call(f, &[l]) });
    (at(from, N_LOCATION_X) - at(to, N_LOCATION_X), at(from, N_LOCATION_Y) - at(to, N_LOCATION_Y))
}

/// The angle to the first from the second: UjAPI's, against its names.
fn angle_between_locations(c: &mut Call) -> u64 {
    let (dx, dy) = apart(c);
    give(angle(dx, dy))
}

fn distance_between_locations(c: &mut Call) -> u64 {
    let (dx, dy) = apart(c);
    give(distance(dx, dy))
}

// Texts of numbers.

/// A rawcode: its characters the highest byte first, a shorter one's low
/// bytes 0; one longer than four 0, and `0000` too.
pub(super) fn code(s: &str) -> u32 {
    if s.len() > 4 || s == "0000" { 0 } else { s.bytes().chain([0; 4]).take(4).fold(0, |n, b| n << 8 | b as u32) }
}

pub(super) fn code_text(n: u32) -> Vec<u8> {
    if n == 0 { b"0000".to_vec() } else { n.to_be_bytes().into_iter().filter(|b| *b != 0).collect() }
}

/// What's a hexadecimal number at the text's start (after `0x`, `$`); none,
/// or one too long, 0.
fn from_hex(s: &str) -> u32 {
    let s = s.trim_start();
    let (minus, s) = s.strip_prefix('-').map_or((false, s), |s| (true, s));
    let s = s.strip_prefix("0x").or(s.strip_prefix("0X")).or(s.strip_prefix('$')).unwrap_or(s);
    let digits = &s[..s.bytes().take_while(u8::is_ascii_hexdigit).count()];
    let n = u32::from_str_radix(digits, 16).unwrap_or(0);
    if minus { n.wrapping_neg() } else { n }
}

/// Past 3999 more thousands; none for zero and less. (A map's own mistake
/// doesn't fill the memory: a million's the end.)
fn roman(mut n: i32) -> String {
    const OF: [(i32, &str); 13] = [(1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"), (90, "XC"), (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")];
    let mut out = String::new();
    n = n.min(1_000_000);
    for (v, s) in OF {
        while n >= v {
            out += s;
            n -= v;
        }
    }
    out
}

fn string_to_id(c: &mut Call) -> u64 {
    let s = c.arg(0);
    code(&text(c.cpu, s)) as u64
}

fn hex_to_int(c: &mut Call) -> u64 {
    let s = c.arg(0);
    from_hex(&text(c.cpu, s)) as u64
}

fn said(c: &mut Call, s: impl AsRef<[u8]>) -> u64 {
    super::frames::give_string(c.cpu, s)
}

fn id_to_string(c: &mut Call) -> u64 {
    let s = code_text(c.arg(0));
    said(c, s)
}

fn int_to_hex(c: &mut Call) -> u64 {
    let s = format!("{:08X}", c.arg(0));
    said(c, s)
}

fn int_to_roman(c: &mut Call) -> u64 {
    let s = roman(int(c, 0));
    said(c, s)
}

/// The byte itself, one of a letter's of several too: none for 0.
fn int_to_char(c: &mut Call) -> u64 {
    let b = int(c, 0);
    said(c, if (1..256).contains(&b) { vec![b as u8] } else { vec![] })
}

pub const NATIVES: &[Native] = &[
    Native { name: "BitwiseAND", signature: "(II)I", handler: and },
    Native { name: "BitwiseOR", signature: "(II)I", handler: or },
    Native { name: "BitwiseXOR", signature: "(II)I", handler: xor },
    Native { name: "BitwiseNOT", signature: "(I)I", handler: not },
    Native { name: "BitwiseShiftLeft", signature: "(II)I", handler: shift_left },
    Native { name: "BitwiseShiftLeftLogical", signature: "(II)I", handler: shift_left },
    Native { name: "BitwiseShiftRight", signature: "(II)I", handler: shift_right },
    Native { name: "BitwiseShiftRightLogical", signature: "(II)I", handler: shift_right_logical },
    Native { name: "BitwiseGetBit", signature: "(II)I", handler: get_bit },
    Native { name: "BitwiseGetByte", signature: "(II)I", handler: get_byte },
    Native { name: "BitwiseSetBit", signature: "(III)I", handler: set_bit },
    Native { name: "BitwiseSetByte", signature: "(III)I", handler: set_byte },
    Native { name: "BitwiseToInteger", signature: "(IIII)I", handler: of_bytes },
    Native { name: "MathIntegerAbs", signature: "(I)I", handler: int_abs },
    Native { name: "MathIntegerSign", signature: "(I)I", handler: int_sign },
    Native { name: "MathIntegerMax", signature: "(II)I", handler: int_max },
    Native { name: "MathIntegerMin", signature: "(II)I", handler: int_min },
    Native { name: "MathIntegerModulo", signature: "(II)I", handler: int_modulo },
    Native { name: "MathIntegerClamp", signature: "(III)I", handler: int_clamp },
    Native { name: "MathIntegerLn", signature: "(I)R", handler: int_ln },
    Native { name: "MathIntegerLog", signature: "(II)R", handler: int_log },
    Native { name: "MathRealAbs", signature: "(R)R", handler: real_abs },
    Native { name: "MathRealSign", signature: "(R)I", handler: real_sign },
    Native { name: "MathRealMax", signature: "(RR)R", handler: real_max },
    Native { name: "MathRealMin", signature: "(RR)R", handler: real_min },
    Native { name: "MathRealModulo", signature: "(RR)R", handler: real_modulo },
    Native { name: "MathRealClamp", signature: "(RRR)R", handler: real_clamp },
    Native { name: "MathRealLerp", signature: "(RRR)R", handler: lerp },
    Native { name: "MathRealCeil", signature: "(R)R", handler: ceil },
    Native { name: "MathRealFloor", signature: "(R)R", handler: floor },
    Native { name: "MathRealRound", signature: "(R)R", handler: round },
    Native { name: "MathRealLn", signature: "(R)R", handler: ln },
    Native { name: "MathRealLog", signature: "(RI)R", handler: real_log },
    Native { name: "MathSinDeg", signature: "(R)R", handler: sin },
    Native { name: "MathCosDeg", signature: "(R)R", handler: cos },
    Native { name: "MathTanDeg", signature: "(R)R", handler: tan },
    Native { name: "MathAngleBetweenPoints", signature: "(RRRR)R", handler: angle_between },
    Native { name: "MathDistanceBetweenPoints", signature: "(RRRR)R", handler: distance_between },
    Native { name: "MathPointProjectionX", signature: "(RRR)R", handler: projection_x },
    Native { name: "MathPointProjectionY", signature: "(RRR)R", handler: projection_y },
    Native { name: "MathAngleBetweenLocations", signature: "(Hlocation;Hlocation;)R", handler: angle_between_locations },
    Native { name: "MathDistanceBetweenLocations", signature: "(Hlocation;Hlocation;)R", handler: distance_between_locations },
    Native { name: "String2Id", signature: "(S)I", handler: string_to_id },
    Native { name: "Id2String", signature: "(I)S", handler: id_to_string },
    Native { name: "HexToInt", signature: "(S)I", handler: hex_to_int },
    Native { name: "IntToHex", signature: "(I)S", handler: int_to_hex },
    Native { name: "IntToRoman", signature: "(I)S", handler: int_to_roman },
    Native { name: "IntToChar", signature: "(I)S", handler: int_to_char },
];
