//! `WC3RUN_STATE=<file.json>`: the map's script as the game runs it, its
//! state written there (jass-state's `State`, the same as `jass_state`
//! gives of a script with no game), `WC3RUN_STATE_SECONDS` (0 by default)
//! of the game's time after `main`; then wc3-run ends.
//!
//! Each native the map's script calls on our VM is told a recorder
//! (jass-state's `Recorder`): the objects the game's handles are, named by
//! the globals holding them or the calls that made them, the calls on
//! them, the calls on nothing; the globals' values at the end. The time
//! is the game's own: the map's script gets two functions of ours
//! (`STATE`, `WAIT`), and after `main` the second starts a timer of the
//! seconds whose function is the first. A map with only its
//! `war3map.jvm` has no text to add them to: its state isn't written.

use std::path::PathBuf;

/// The function whose run writes the state.
pub const STATE: &str = "wc3run__state";
/// The function run after `main`: the timer to `STATE`.
pub const WAIT: &str = "wc3run__wait";

/// Where the state goes, if it's asked for.
pub fn path() -> Option<PathBuf> {
    std::env::var_os("WC3RUN_STATE").filter(|p| !p.is_empty()).map(PathBuf::from)
}

/// The game's seconds after `main`.
pub fn seconds() -> f64 {
    std::env::var("WC3RUN_STATE_SECONDS").ok().and_then(|s| s.parse().ok()).filter(|s: &f64| *s >= 0.0).unwrap_or(0.0)
}

/// The map's `war3map.j` with the two functions after it.
pub fn appended(text: &[u8]) -> Vec<u8> {
    let mut t = text.to_vec();
    t.extend_from_slice(format!("\nfunction {STATE} takes nothing returns nothing\nendfunction\nfunction {WAIT} takes nothing returns nothing\n    call TimerStart(CreateTimer(), {:.3}, false, function {STATE})\nendfunction\n", seconds()).as_bytes());
    t
}

/// The state written; wc3-run ends (1 if it couldn't be written).
pub fn write(state: &jass_state::State) -> ! {
    let Some(p) = path() else { std::process::exit(1) };
    match std::fs::write(&p, state.to_json()) {
        Ok(()) => {
            log::info!("jass: the state ({} objects, {} globals) written to {}", state.objects.len(), state.globals.len(), p.display());
            std::process::exit(0)
        }
        Err(e) => {
            log::error!("jass: the state not written to {}: {e}", p.display());
            std::process::exit(1)
        }
    }
}
