//! Game.dll's functions in Rust, one at a time (step 7).
//!
//! Each replaces the original at its address (a jump to a thunk), only if
//! the bytes there are the ones known (game.dll 1.26a; another build is left
//! alone). `WC3RUN_ORIGINAL=1` runs the original. `WC3RUN_SELFTEST=1` runs
//! each one's differential check first: the original and ours on the same
//! inputs, compared. A replay with `WC3RUN_DESYNC=1` checks them in a
//! whole game.

pub mod natives;
pub mod random;
pub mod softfloat;

use crate::cpu::Cpu;
use crate::{hook, loader, mem};

/// A function replaced: where, the bytes it starts with, how many bytes of
/// arguments it pops, and (optionally) a check against the original.
pub struct Replacement {
    pub name: &'static str,
    pub at: u32,
    pub starts: &'static [u8],
    pub pop: u16,
    pub handler: fn(&mut crate::cpu::Call) -> u64,
    pub check: Option<fn(&mut dyn Cpu) -> Result<usize, String>>,
}

fn all() -> Vec<Replacement> {
    vec![
        random::NEXT,
        natives::GET_RANDOM_INT,
        softfloat::ADD,
        softfloat::SUB,
        softfloat::MUL,
        softfloat::DIV,
        softfloat::RECIPROCAL,
        softfloat::FROM_INT,
        softfloat::TO_INT,
        softfloat::TO_INT_SATURATED,
        softfloat::ISQRT,
        softfloat::SQRT,
        softfloat::SIN,
        softfloat::COS,
        softfloat::SIN_COS,
        softfloat::TAN,
        natives::DEG2RAD_N,
        natives::RAD2DEG_N,
        natives::SIN_N,
        natives::COS_N,
        natives::TAN_N,
        natives::SQUARE_ROOT_N,
        natives::I2R_N,
        natives::R2I_N,
        natives::GET_RANDOM_REAL_N,
    ]
}

/// What's replaced (where, the name): the coverage in `symbols`.
pub fn replaced() -> Vec<(u32, &'static str)> {
    all().iter().map(|r| (r.at, r.name)).collect()
}

/// The replacements put in once Game.dll is loaded (called after loads).
pub fn install_once(cpu: &mut dyn Cpu) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static DONE: AtomicBool = AtomicBool::new(false);
    if DONE.load(Ordering::Relaxed) || loader::find("game.dll").is_none() {
        return;
    }
    DONE.store(true, Ordering::Relaxed);
    if std::env::var_os("WC3RUN_ORIGINAL").is_some() {
        log::info!("Game.dll as it is (WC3RUN_ORIGINAL)");
        return;
    }
    for r in all() {
        let here = unsafe { mem::slice(r.at, r.starts.len() as u32) };
        if here != r.starts {
            log::warn!("{}: not the bytes known at {} (another build?): left as it is", r.name, loader::describe(r.at));
            continue;
        }
        if std::env::var_os("WC3RUN_SELFTEST").is_some() {
            if let Some(check) = r.check {
                match check(cpu) {
                    Ok(n) => log::info!("{}: the same as the original on {n} inputs", r.name),
                    Err(e) => {
                        log::error!("{}: differs from the original: {e}; left as it is", r.name);
                        continue;
                    }
                }
            }
        }
        let h = r.handler;
        match hook::replace(cpu, r.at, r.pop, std::sync::Arc::new(move |c| h(c))) {
            Ok(()) => log::info!("{} replaced ({})", r.name, loader::describe(r.at)),
            Err(e) => log::error!("{}: {e}", r.name),
        }
    }
}
