//! JASS run by wc3-run instead of by the game (a map's feature, `jass`):
//! the map's script compiled and run by jass-vm, the game's natives called
//! as its interpreter calls them ([`game`]). See docs/jass-vm.md.

pub mod angelscript;
pub mod debug;
pub mod game;
pub mod plain;
pub mod record;
pub mod times;
