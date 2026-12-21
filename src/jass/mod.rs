//! JASS run by wc3-run instead of by the game (a map's feature, `jass`):
//! the map's script compiled and run by jass-vm, the game's natives called
//! as its interpreter calls them ([`game`]). See the README's "Our JASS
//! VM".

pub mod debug;
pub mod game;
pub mod record;
