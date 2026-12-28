//! Game.dll's functions as Rust functions, all the parts of them (`parts/`,
//! a crate each: one alone takes the compiler 15 GB and one core for most
//! of its time; `CARGO_BUILD_JOBS` says how many at once).

use wc3_guest::F;

/// The sites by address, over all, the bytes each pops: a site's place is its number in
/// `wc3_guest::TABLE`.
pub fn sites() -> impl Iterator<Item = (u32, u16, F)> {
    [
        wc3_native_0::PARTS,
        wc3_native_1::PARTS,
        wc3_native_2::PARTS,
        wc3_native_3::PARTS,
        wc3_native_4::PARTS,
        wc3_native_5::PARTS,
        wc3_native_6::PARTS,
        wc3_native_7::PARTS,
    ]
    .into_iter()
    .flatten()
    .flat_map(|p| p.iter().copied())
}
