//! Runs the original Warcraft III 1.26 (`Game.dll`, 32-bit x86) in a Rust
//! host, replacing it a function at a time. See the README.

pub mod contract;
pub mod cpu;
pub mod crash;
pub mod fonts;
pub mod game;
pub mod gl;
pub mod hook;
pub mod loader;
pub mod mem;
pub mod os;
pub mod pe;
pub mod storm;
pub mod symbols;
pub mod win;
