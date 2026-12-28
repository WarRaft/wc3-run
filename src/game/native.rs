//! The sites of straight x86 (`native_calls`) as Rust functions of the
//! host's (`--features native`: `native/`, made of the same op tables):
//! one calls another with no emulator between, and the guest comes to one
//! through its switch's thunk (`emu::native`). `WC3RUN_NATIVE=0`: their
//! ops interpreted, as without the feature; so too with what looks at each
//! call (`WC3RUN_COUNTS`, `WC3RUN_CALLERS`, `WC3RUN_SHADOW`,
//! `WC3RUN_LIVE`).
//! Without the ops' tables (`tables`, a default feature: some 62 MB of a
//! program) they're the only way of these sites: the few the generator
//! leaves out are the original's, and there's no self-test of them.

use wc3_guest::{F, TABLE};

use std::collections::HashMap;
use std::sync::LazyLock;

/// The sites by address: a site's number, the bytes it pops, its function;
/// none when they aren't to be used.
static SITES: LazyLock<HashMap<u32, (usize, u16, F)>> = LazyLock::new(|| {
    #[cfg(feature = "native")]
    {
        let set = |n: &str| std::env::var_os(n).is_some();
        if std::env::var("WC3RUN_NATIVE").is_ok_and(|v| v == "0") || ["WC3RUN_COUNTS", "WC3RUN_CALLERS", "WC3RUN_SHADOW", "WC3RUN_LIVE"].into_iter().any(set) || !crate::cpu::emulated() {
            return HashMap::new();
        }
        // WC3RUN_NATIVE_OFF=<file>: those at its addresses (hex, one a line)
        // done by their ops, as all are without: finding which goes wrong.
        let off: std::collections::HashSet<u32> = std::env::var_os("WC3RUN_NATIVE_OFF")
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|t| t.lines().filter_map(|l| u32::from_str_radix(l.trim(), 16).ok()).collect())
            .unwrap_or_default();
        wc3_native::sites().enumerate().filter(|(_, (at, ..))| !off.contains(at)).map(|(i, (at, pop, f))| (at, (i, pop, f))).collect()
    }
    #[cfg(not(feature = "native"))]
    HashMap::new()
});

/// They're Rust functions in this program, and to be used.
pub fn on() -> bool {
    !SITES.is_empty()
}

/// A site's number and function, when they're to be used.
pub fn of(at: u32) -> Option<(usize, F)> {
    SITES.get(&at).map(|&(i, _, f)| (i, f))
}

/// Whether the site at `at` can be its function alone: it's one, and the
/// bytes it pops are known.
pub fn takes(at: u32) -> bool {
    SITES.get(&at).is_some_and(|&(_, pop, _)| pop != super::native_calls::TAIL_ONLY)
}

/// The sites there are and the bytes each pops, by address.
#[cfg(not(feature = "tables"))]
pub fn all() -> Vec<(u32, u16)> {
    let mut v: Vec<(u32, u16)> = SITES.iter().map(|(&at, &(_, pop, _))| (at, pop)).collect();
    v.sort_unstable();
    v
}

/// The other natives' calls of site `i`: its function, or by its address
/// (off, or hooked).
pub fn table(i: usize, at: u32, f: Option<F>) {
    TABLE.set(i, at, f);
}

/// The natives' way to any address (`wc3_guest::go`).
#[unsafe(no_mangle)]
fn wc3_go(regs: [u32; 8], at: u32) -> [u32; 8] {
    crate::cpu::emu::enter(super::native_calls::stands_for(at), regs)
}

/// The natives' stores by a page with code.
#[unsafe(no_mangle)]
fn wc3_written(at: u32, len: u32) {
    crate::cpu::emu::written(at, len);
}
