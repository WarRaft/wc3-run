//! JASS run by wc3-run instead of by the game (a map's feature, `jass`):
//! the map's script compiled by us ([`compile`]) and run by our VM
//! ([`vm`]), the game's natives called as its interpreter calls them
//! ([`game`]). See the README's "Our JASS VM".

pub mod compile;
pub mod game;
pub mod vm;

#[cfg(test)]
mod tests;
