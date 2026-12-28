//! A part of Game.dll's functions as Rust functions: each site of wc3-run's
//! op tables written out by `build.rs` (its comment says how), calling one
//! another with no emulator between. What they need of the outside is
//! `wc3_guest`'s.

#![allow(unused, static_mut_refs, unsafe_op_in_unsafe_fn, clippy::all)]

use wc3_guest::fast;
use wc3_guest::fpu::{self, Fpu};
use wc3_guest::{cc, div, fist, fst, go, idiv, low16, low8, movs, never, pair, real, slow, stos, way, wr, wr16, wr8, D, F, TABLE, W};

macro_rules! rd {
    ($a:expr) => {
        (*($a as usize as *const D)).0
    };
}
macro_rules! rd16 {
    ($a:expr) => {
        (*($a as usize as *const W)).0 as u32
    };
}
macro_rules! rd8 {
    ($a:expr) => {
        *($a as usize as *const u8) as u32
    };
}
/// A store on the stack (never code there).
macro_rules! st {
    ($a:expr, $v:expr) => {
        (*($a as usize as *mut D)).0 = $v
    };
}
macro_rules! regs {
    ($ac:ident, $db:ident, $sd:ident, $bs:ident => $a:ident $c:ident $d:ident $b:ident $s:ident $t:ident $p:ident $e:ident $x:ident $fa:ident $fb:ident $fs:ident $kc:ident $kd:ident $kb:ident $kp:ident $ks:ident $kt:ident) => {
        let (mut $a, mut $c, mut $d, mut $b) = ($ac as u32, ($ac >> 32) as u32, $db as u32, ($db >> 32) as u32);
        let (mut $s, mut $t, mut $p) = ($sd as u32, ($sd >> 32) as u32, $bs as u32);
        let $e = ($bs >> 32) as u32;
        let ($kc, $kd, $kb, $kp, $ks, $kt) = ($c, $d, $b, $p, $s, $t);
        let (mut $x, mut $fa, mut $fb, mut $fs) = (0u32, 0u32, 0u32, 0u32);
    };
}
macro_rules! ret {
    ($a:ident, $c:ident, $d:ident) => {
        (pair($a, $d), $c as u64)
    };
}

include!(concat!(env!("OUT_DIR"), "/all.rs"));
