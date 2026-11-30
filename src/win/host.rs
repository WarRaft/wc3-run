//! The host's side of the windows: events of the host's window pumped
//! into the guest's queues (later), the clock.

use std::sync::OnceLock;
use std::time::Instant;

static START: OnceLock<Instant> = OnceLock::new();

pub fn ticks() -> u64 {
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// Takes the host window's events (none yet).
pub fn pump() {}

/// The cursor on the screen.
pub fn cursor() -> (i32, i32) {
    (0, 0)
}
