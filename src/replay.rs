//! Replays (.w3g): the game's actions turn by turn, and the checksum of
//! the game's state the recording client computed each turn (block 0x22).
//! Played back by another build or machine, a checksum that differs is
//! where its game went another way (a desync).
//!
//! Format: a header (28 bytes of magic, then sizes and the game's version),
//! zlib blocks, and in their data the game's setup then its blocks.

use std::io::Read;

#[derive(Debug)]
pub struct Replay {
    pub expansion: bool,
    pub version: u32,
    pub build: u16,
    pub length_ms: u32,
    pub host: String,
    pub game_name: String,
    pub players: Vec<(u8, String)>,
    pub seed: u32,
    /// The turns: when (ms of game time), the actions' bytes, the
    /// checksum the recorder computed after it (if it wrote one).
    pub turns: Vec<Turn>,
}

#[derive(Debug, Clone)]
pub struct Turn {
    pub time_ms: u32,
    pub actions: usize,
    pub checksum: Option<u32>,
}

const MAGIC: &[u8] = b"Warcraft III recorded game\x1A\0";

fn u16_at(b: &[u8], at: usize) -> Result<u16, String> {
    b.get(at..at + 2).map(|s| u16::from_le_bytes([s[0], s[1]])).ok_or_else(|| format!("short at {at:#x}"))
}

fn u32_at(b: &[u8], at: usize) -> Result<u32, String> {
    b.get(at..at + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]])).ok_or_else(|| format!("short at {at:#x}"))
}

fn cstr(b: &[u8], at: &mut usize) -> Result<String, String> {
    let n = b.get(*at..).and_then(|r| r.iter().position(|&c| c == 0)).ok_or("unterminated string")?;
    let s = String::from_utf8_lossy(&b[*at..*at + n]).into_owned();
    *at += n + 1;
    Ok(s)
}

/// The decompressed data of a replay file.
pub fn data(file: &[u8]) -> Result<(Vec<u8>, [u32; 4]), String> {
    if !file.starts_with(MAGIC) {
        return Err("not a replay".into());
    }
    let header = u32_at(file, 28)? as usize;
    let version = u32_at(file, 36)?;
    if version != 1 {
        return Err(format!("header version {version} (only 1: the classic game's)"));
    }
    let blocks = u32_at(file, 44)?;
    let sub = [u32_at(file, 48)?, u32_at(file, 52)?, u16_at(file, 56)? as u32 | (u16_at(file, 58)? as u32) << 16, u32_at(file, 60)?];
    let mut out = Vec::new();
    let mut at = header;
    for _ in 0..blocks {
        let size = u16_at(file, at)? as usize;
        let block = file.get(at + 8..at + 8 + size).ok_or("short block")?;
        let mut z = flate2::read::ZlibDecoder::new(block);
        let mut d = Vec::new();
        // A block's zlib stream may end short of its stated size; take
        // what it gives.
        let _ = z.read_to_end(&mut d);
        out.extend(d);
        at += 8 + size;
    }
    Ok((out, sub))
}

pub fn parse(file: &[u8]) -> Result<Replay, String> {
    let (d, sub) = data(file)?;
    let expansion = sub[0] == u32::from_le_bytes(*b"PX3W");
    let mut at = 4;
    // The host's player record.
    if d.get(at) != Some(&0) {
        return Err("no host record".into());
    }
    let mut players = Vec::new();
    let id = d[at + 1];
    at += 2;
    let host = cstr(&d, &mut at)?;
    players.push((id, host.clone()));
    at += 1 + d[at] as usize;
    let game_name = cstr(&d, &mut at)?;
    at += 1; // a null
    let _settings = cstr(&d, &mut at)?;
    at += 12; // player count, game type, language
    while d.get(at) == Some(&0x16) {
        let id = d[at + 1];
        at += 2;
        let name = cstr(&d, &mut at)?;
        players.push((id, name));
        at += 1 + d[at] as usize + 4;
    }
    // Possibly a 0x19 game start record.
    if d.get(at) != Some(&0x19) {
        return Err(format!("no game start record at {at:#x}"));
    }
    let n = u16_at(&d, at + 1)? as usize;
    let slots = d[at + 3] as usize;
    let seed = u32_at(&d, at + 4 + slots * 9)?;
    at += 3 + n;
    let mut turns: Vec<Turn> = Vec::new();
    let mut time = 0u32;
    while at < d.len() {
        let id = d[at];
        match id {
            0x1A | 0x1B | 0x1C => at += 5,
            0x17 => at += 14,
            0x1E | 0x1F => {
                let n = u16_at(&d, at + 1)? as usize;
                let inc = u16_at(&d, at + 3)? as u32;
                time += inc;
                turns.push(Turn { time_ms: time, actions: n.saturating_sub(2), checksum: None });
                at += 3 + n;
            }
            0x20 => {
                let n = u16_at(&d, at + 2)? as usize;
                at += 4 + n;
            }
            0x22 => {
                let n = d[at + 1] as usize;
                if n >= 4 {
                    let c = u32_at(&d, at + 2)?;
                    if let Some(t) = turns.last_mut() {
                        t.checksum = Some(c);
                    }
                }
                at += 2 + n;
            }
            0x23 => at += 11,
            0x2F => at += 9,
            0 => break, // the padding of the last block
            x => return Err(format!("block {x:#x} at {at:#x}")),
        }
    }
    Ok(Replay { expansion, version: sub[1], build: sub[2] as u16, length_ms: sub[3], host, game_name, players, seed, turns })
}
