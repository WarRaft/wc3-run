//! jvm: what wc3-run gives a map besides the game's `common.j`, said in
//! one place, `jvm.j` (this repository's): wc3-rs's editor and its build
//! for jvm read it; this test holds wc3-run to it (each native of it
//! registered with its signature, each registered one in it; its origin
//! frames' kinds those `frames` finds).

/// jvm.j's text.
pub const JVM_J: &str = include_str!("../../jvm.j");

#[cfg(test)]
#[path = "jvm.test.rs"]
mod tests;
