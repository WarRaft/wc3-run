//! The game's movies (`Movies\<name>.mpq`, video the original plays with
//! DirectShow in a window of its own): not played.

use super::Replacement;

/// `GxMovie_Play` (+0x526f10, `fastcall`: -, the file; its captions, two
/// more): told as of a file that isn't there, so the game goes on at once
/// (the intro's asked for at each start: `seenintromovie` 0).
pub const PLAY: Replacement = Replacement {
    eax: false,
    name: "GxMovie_Play",
    at: 0x6F52_6F10,
    starts: &[0x56, 0x6A, 0x01, 0x8B, 0xF2, 0x56, 0x6A, 0x00, 0xE8],
    pop: 12,
    handler: |_| 0,
    check: None,
};
