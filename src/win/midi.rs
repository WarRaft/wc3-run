//! MIDI played by DLS banks, for Miles' sequences (`win/mss32.rs`): the
//! tilesets' ambient day and night sounds (`UI\SoundInfo\MIDISounds.slk`:
//! a MIDI file and a DLS bank a tileset).
//!
//! - MIDI: standard files (format 0 or 1), the tempo map followed. Notes,
//!   program changes, pitch bend (±2 semitones, RPN 0 not used by the
//!   game's files), controllers 7 (volume), 10 (pan), 11 (expression),
//!   120/123 (all sounds/notes off); others (channel pressure, 2, 22, 23)
//!   change nothing, as DLS level 1's default connections have them.
//! - DLS level 1: instruments by program (bank 0; every channel melodic:
//!   the game's banks have no drum kit), their regions by key and
//!   velocity, a region's sample (its own `wsmp` or its wave's): unity
//!   note, fine tune, gain, a forward loop. Articulation: EG1's attack,
//!   decay, sustain and release; velocity and volume as DLS's concave
//!   curve (the square of the value).
//! - Waves: PCM, 8 or 16 bits (the first channel of a stereo one).

use std::collections::HashMap;
use std::sync::Arc;

struct Wave {
    rate: u32,
    data: Vec<f32>,
    sample: Option<Sample>,
}

#[derive(Clone, Copy)]
struct Sample {
    unity: u8,
    fine: i16,
    /// Linear gain.
    gain: f32,
    /// Start and length, in frames.
    looped: Option<(u32, u32)>,
}

#[derive(Clone, Copy)]
struct Envelope {
    attack: f32,
    decay: f32,
    /// 0..1.
    sustain: f32,
    release: f32,
}

const NO_ENVELOPE: Envelope = Envelope { attack: 0.0, decay: 0.0, sustain: 1.0, release: 0.0 };

struct Region {
    keys: (u8, u8),
    velocities: (u8, u8),
    sample: Option<Sample>,
    wave: usize,
    envelope: Option<Envelope>,
}

struct Instrument {
    regions: Vec<Region>,
    envelope: Envelope,
}

/// A DLS bank.
pub struct Bank {
    instruments: HashMap<u8, Instrument>,
    waves: Vec<Wave>,
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
}

/// A RIFF chunk: its id, its list type if a list, its body.
type Chunk = ([u8; 4], Option<[u8; 4]>, std::ops::Range<usize>);

/// RIFF chunks in `b[s..e]`.
fn chunks(b: &[u8], mut s: usize, e: usize) -> Vec<Chunk> {
    let mut v = Vec::new();
    while s + 8 <= e.min(b.len()) {
        let id: [u8; 4] = b[s..s + 4].try_into().unwrap();
        let len = u32_at(b, s + 4) as usize;
        let end = (s + 8 + len).min(e);
        if &id == b"LIST" || &id == b"RIFF" {
            if s + 12 <= end {
                v.push((id, Some(b[s + 8..s + 12].try_into().unwrap()), s + 12..end));
            }
        } else {
            v.push((id, None, s + 8..end));
        }
        s += 8 + len + (len & 1);
    }
    v
}

fn find<'a>(c: &'a [Chunk], id: &[u8; 4]) -> Option<&'a std::ops::Range<usize>> {
    c.iter().find(|x| &x.0 == id).map(|x| &x.2)
}

fn list<'a>(c: &'a [Chunk], kind: &[u8; 4]) -> impl Iterator<Item = &'a std::ops::Range<usize>> {
    c.iter().filter(move |x| x.1.as_ref() == Some(kind)).map(|x| &x.2)
}

fn wsmp(b: &[u8], r: &std::ops::Range<usize>) -> Option<Sample> {
    if r.len() < 20 {
        return None;
    }
    let s = r.start;
    let size = u32_at(b, s) as usize;
    let gain = u32_at(b, s + 8) as i32 as f32 / 655_360.0;
    let loops = u32_at(b, s + 16);
    let looped = (loops > 0 && s + size + 16 <= r.end).then(|| (u32_at(b, s + size + 8), u32_at(b, s + size + 12)));
    Some(Sample { unity: u16_at(b, s + 4) as u8, fine: u16_at(b, s + 6) as i16, gain: 10f32.powf(gain / 20.0), looped })
}

/// Absolute time cents to seconds (0x80000000: none).
fn seconds(tc: i32) -> f32 {
    if tc == i32::MIN { 0.0 } else { 2f32.powf(tc as f32 / (1200.0 * 65536.0)) }
}

/// EG1 from an `art1` (over `base`).
fn envelope(b: &[u8], r: &std::ops::Range<usize>, base: Envelope) -> Envelope {
    let mut e = base;
    if r.len() < 8 {
        return e;
    }
    let (size, n) = (u32_at(b, r.start) as usize, u32_at(b, r.start + 4) as usize);
    for k in 0..n {
        let c = r.start + size + 12 * k;
        if c + 12 > r.end {
            break;
        }
        let (src, ctl, dst, scale) = (u16_at(b, c), u16_at(b, c + 2), u16_at(b, c + 4), u32_at(b, c + 8) as i32);
        if src != 0 || ctl != 0 {
            continue;
        }
        match dst {
            0x206 => e.attack = seconds(scale),
            0x207 => e.decay = seconds(scale),
            0x209 => e.release = seconds(scale),
            // 0.1% units, as 16.16.
            0x20A => e.sustain = (scale as f32 / 65536.0 / 1000.0).clamp(0.0, 1.0),
            _ => {}
        }
    }
    e
}

impl Bank {
    pub fn parse(b: &[u8]) -> Result<Bank, String> {
        if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"DLS " {
            return Err("not a DLS bank".into());
        }
        let top = chunks(b, 12, b.len());
        // The wave pool: each wave at its offset from the pool's start.
        let pool = list(&top, b"wvpl").next().ok_or("no wave pool")?;
        let mut at = HashMap::new();
        let mut waves = Vec::new();
        for (id, kind, r) in chunks(b, pool.start, pool.end) {
            if &id != b"LIST" || kind != Some(*b"wave") {
                continue;
            }
            at.insert((r.start - 12 - pool.start) as u32, waves.len());
            let c = chunks(b, r.start, r.end);
            let fmt = find(&c, b"fmt ").ok_or("a wave without fmt")?;
            let data = find(&c, b"data").ok_or("a wave without data")?;
            let (tag, channels, rate, bits) = (u16_at(b, fmt.start), u16_at(b, fmt.start + 2).max(1) as usize, u32_at(b, fmt.start + 4), u16_at(b, fmt.start + 14));
            if tag != 1 {
                return Err(format!("a wave of format {tag:#x}"));
            }
            let d = &b[data.clone()];
            let samples: Vec<f32> = match bits {
                8 => d.iter().step_by(channels).map(|&x| (x as f32 - 128.0) / 128.0).collect(),
                _ => d.chunks_exact(2 * channels).map(|x| i16::from_le_bytes([x[0], x[1]]) as f32 / 32768.0).collect(),
            };
            waves.push(Wave { rate, data: samples, sample: find(&c, b"wsmp").and_then(|r| wsmp(b, r)) });
        }
        let cues: Vec<usize> = match find(&top, b"ptbl") {
            Some(p) => {
                let (size, n) = (u32_at(b, p.start) as usize, u32_at(b, p.start + 4) as usize);
                (0..n).filter_map(|i| at.get(&u32_at(b, p.start + size + 4 * i)).copied()).collect()
            }
            None => (0..waves.len()).collect(),
        };
        let mut instruments = HashMap::new();
        let lins = list(&top, b"lins").next().ok_or("no instruments")?;
        for ins in list(&chunks(b, lins.start, lins.end), b"ins ") {
            let c = chunks(b, ins.start, ins.end);
            let Some(h) = find(&c, b"insh") else { continue };
            let program = (u32_at(b, h.start + 8) & 0x7F) as u8;
            let mut envelope_ = NO_ENVELOPE;
            for lart in list(&c, b"lart") {
                if let Some(a) = find(&chunks(b, lart.start, lart.end), b"art1") {
                    envelope_ = envelope(b, a, envelope_);
                }
            }
            let mut regions = Vec::new();
            for lrgn in list(&c, b"lrgn") {
                for rgn in list(&chunks(b, lrgn.start, lrgn.end), b"rgn ") {
                    let rc = chunks(b, rgn.start, rgn.end);
                    let (Some(rh), Some(wl)) = (find(&rc, b"rgnh"), find(&rc, b"wlnk")) else { continue };
                    let Some(&wave) = cues.get(u32_at(b, wl.start + 8) as usize) else { continue };
                    let env = list(&rc, b"lart").find_map(|l| find(&chunks(b, l.start, l.end), b"art1").map(|a| envelope(b, a, envelope_)));
                    regions.push(Region {
                        keys: (u16_at(b, rh.start) as u8, u16_at(b, rh.start + 2) as u8),
                        velocities: (u16_at(b, rh.start + 4) as u8, u16_at(b, rh.start + 6) as u8),
                        sample: find(&rc, b"wsmp").and_then(|r| wsmp(b, r)),
                        wave,
                        envelope: env,
                    });
                }
            }
            instruments.insert(program, Instrument { regions, envelope: envelope_ });
        }
        Ok(Bank { instruments, waves })
    }
}

#[derive(Clone, Copy)]
enum Ev {
    On(u8, u8),
    Off(u8),
    Program(u8),
    Bend(i16),
    Control(u8, u8),
}

/// A MIDI file: its events, in seconds, and its length.
pub struct Song {
    events: Vec<(f64, u8, Ev)>,
    pub length: f64,
}

fn vlq(b: &[u8], i: &mut usize) -> u32 {
    let mut v = 0u32;
    while *i < b.len() {
        let c = b[*i];
        *i += 1;
        v = v << 7 | (c & 0x7F) as u32;
        if c & 0x80 == 0 {
            break;
        }
    }
    v
}

impl Song {
    pub fn parse(b: &[u8]) -> Result<Song, String> {
        if b.len() < 14 || &b[0..4] != b"MThd" {
            return Err("not a MIDI file".into());
        }
        let tracks = u16::from_be_bytes([b[10], b[11]]);
        let division = u16::from_be_bytes([b[12], b[13]]);
        if division & 0x8000 != 0 || division == 0 {
            return Err("SMPTE time".into());
        }
        // (tick, order, channel, event); tempos (tick, µs a beat).
        let mut raw = Vec::new();
        let mut tempos = vec![(0u64, 500_000u32)];
        let mut i = 8 + u32::from_be_bytes(b[4..8].try_into().unwrap()) as usize;
        for _ in 0..tracks {
            if i + 8 > b.len() || &b[i..i + 4] != b"MTrk" {
                break;
            }
            let end = (i + 8 + u32::from_be_bytes(b[i + 4..i + 8].try_into().unwrap()) as usize).min(b.len());
            let (mut j, mut tick, mut status) = (i + 8, 0u64, 0u8);
            while j < end {
                tick += vlq(b, &mut j) as u64;
                let Some(&s) = b.get(j) else { break };
                if s == 0xFF {
                    let kind = b.get(j + 1).copied().unwrap_or(0);
                    j += 2;
                    let len = vlq(b, &mut j) as usize;
                    if kind == 0x51 && len == 3 && j + 3 <= end {
                        tempos.push((tick, u32::from_be_bytes([0, b[j], b[j + 1], b[j + 2]])));
                    }
                    if kind == 0x2F {
                        break;
                    }
                    j += len;
                    continue;
                }
                if s == 0xF0 || s == 0xF7 {
                    j += 1;
                    let len = vlq(b, &mut j) as usize;
                    j += len;
                    continue;
                }
                if s & 0x80 != 0 {
                    status = s;
                    j += 1;
                }
                let n = if matches!(status >> 4, 0xC | 0xD) { 1 } else { 2 };
                if j + n > end {
                    break;
                }
                let (d0, d1) = (b[j], if n == 2 { b[j + 1] } else { 0 });
                j += n;
                let ch = status & 15;
                let ev = match status >> 4 {
                    0x9 if d1 > 0 => Some(Ev::On(d0, d1)),
                    0x8 | 0x9 => Some(Ev::Off(d0)),
                    0xB => Some(Ev::Control(d0, d1)),
                    0xC => Some(Ev::Program(d0)),
                    0xE => Some(Ev::Bend(((d1 as i16) << 7 | d0 as i16) - 8192)),
                    _ => None,
                };
                if let Some(ev) = ev {
                    raw.push((tick, raw.len(), ch, ev));
                }
            }
            i = end;
        }
        raw.sort_by_key(|e| (e.0, e.1));
        tempos.sort_by_key(|t| t.0);
        // Ticks to seconds through the tempo map.
        let secs = |tick: u64| {
            let (mut t, mut last, mut tempo) = (0f64, 0u64, 500_000u32);
            for &(at, tp) in &tempos {
                if at >= tick {
                    break;
                }
                t += (at - last) as f64 * tempo as f64 / 1e6 / division as f64;
                (last, tempo) = (at, tp);
            }
            t + (tick - last) as f64 * tempo as f64 / 1e6 / division as f64
        };
        let events: Vec<(f64, u8, Ev)> = raw.iter().map(|&(tick, _, ch, ev)| (secs(tick), ch, ev)).collect();
        let length = events.last().map_or(0.0, |e| e.0);
        Ok(Song { events, length })
    }
}

#[derive(Clone, Copy)]
struct Channel {
    program: u8,
    bend: f32,
    volume: f32,
    expression: f32,
    pan: f32,
}

const CHANNEL: Channel = Channel { program: 0, bend: 0.0, volume: 100.0 / 127.0, expression: 1.0, pan: 0.0 };

struct Note {
    channel: u8,
    key: u8,
    bank: Arc<Bank>,
    wave: usize,
    sample: Sample,
    envelope: Envelope,
    gain: f32,
    pos: f64,
    /// Seconds since on; since off.
    age: f32,
    off: Option<f32>,
    /// The level when released.
    level_at_off: f32,
}

impl Note {
    /// The envelope's level now; none when it has ended.
    fn level(&self) -> Option<f32> {
        let e = &self.envelope;
        let held = |age: f32| {
            if age < e.attack {
                age / e.attack
            } else if age < e.attack + e.decay {
                1.0 - (1.0 - e.sustain) * (age - e.attack) / e.decay
            } else {
                e.sustain
            }
        };
        match self.off {
            None => Some(held(self.age)),
            Some(t) => {
                // Release: from its level to -96 dB in the release time, in dB.
                let r = e.release.max(0.005);
                (t < r).then(|| self.level_at_off * 10f32.powf(-96.0 * t / r / 20.0))
            }
        }
    }
}

/// A sequence playing.
pub struct Player {
    song: Arc<Song>,
    t: f64,
    next: usize,
    channels: [Channel; 16],
    notes: Vec<Note>,
}

impl Player {
    pub fn new(song: Arc<Song>) -> Self {
        Player { song, t: 0.0, next: 0, channels: [CHANNEL; 16], notes: Vec::new() }
    }

    pub fn length_ms(&self) -> u32 {
        (self.song.length * 1000.0) as u32
    }

    pub fn position_ms(&self) -> u32 {
        (self.t * 1000.0) as u32
    }

    /// From the start again (its notes released).
    pub fn restart(&mut self) {
        (self.t, self.next, self.channels) = (0.0, 0, [CHANNEL; 16]);
        self.release_all();
    }

    fn release_all(&mut self) {
        for n in &mut self.notes {
            if n.off.is_none() {
                n.level_at_off = n.level().unwrap_or(0.0);
                n.off = Some(0.0);
            }
        }
    }

    fn event(&mut self, ch: u8, ev: Ev, banks: &[Arc<Bank>]) {
        let c = &mut self.channels[ch as usize];
        match ev {
            Ev::Program(p) => c.program = p,
            Ev::Bend(b) => c.bend = b as f32 / 8192.0 * 2.0,
            Ev::Control(7, v) => c.volume = v as f32 / 127.0,
            Ev::Control(11, v) => c.expression = v as f32 / 127.0,
            Ev::Control(10, v) => c.pan = ((v as f32 - 64.0) / 63.0).clamp(-1.0, 1.0),
            Ev::Control(120 | 123, _) => {
                for n in self.notes.iter_mut().filter(|n| n.channel == ch && n.off.is_none()) {
                    n.level_at_off = n.level().unwrap_or(0.0);
                    n.off = Some(0.0);
                }
            }
            Ev::Control(..) => {}
            Ev::Off(key) => {
                for n in self.notes.iter_mut().filter(|n| n.channel == ch && n.key == key && n.off.is_none()) {
                    n.level_at_off = n.level().unwrap_or(0.0);
                    n.off = Some(0.0);
                }
            }
            Ev::On(key, vel) => {
                let program = c.program;
                let Some((bank, ins)) = banks.iter().find_map(|b| b.instruments.get(&program).map(|i| (b, i))) else { return };
                let Some(r) = ins.regions.iter().find(|r| (r.keys.0..=r.keys.1).contains(&key) && (r.velocities.0..=r.velocities.1).contains(&vel)) else { return };
                let wave = &bank.waves[r.wave];
                let Some(sample) = r.sample.or(wave.sample) else { return };
                let v = vel as f32 / 127.0;
                self.notes.push(Note {
                    channel: ch,
                    key,
                    bank: bank.clone(),
                    wave: r.wave,
                    sample,
                    envelope: r.envelope.unwrap_or(ins.envelope),
                    gain: v * v * sample.gain,
                    pos: 0.0,
                    age: 0.0,
                    off: None,
                    level_at_off: 0.0,
                });
            }
        }
    }

    /// Adds `out`'s frames (`channels` interleaved) at `gain`; true once
    /// the song has ended (its last notes still sound on).
    pub fn render(&mut self, out: &mut [f32], channels: usize, rate: f64, gain: f32, banks: &[Arc<Bank>]) -> bool {
        let dt = 1.0 / rate;
        for f in out.chunks_mut(channels) {
            while let Some(&(at, ch, ev)) = self.song.events.get(self.next) {
                if at > self.t {
                    break;
                }
                self.next += 1;
                self.event(ch, ev, banks);
            }
            let (mut l, mut r) = (0f32, 0f32);
            for n in &mut self.notes {
                let Some(level) = n.level() else { continue };
                let w = &n.bank.waves[n.wave];
                let c = &self.channels[n.channel as usize];
                let i = n.pos as usize;
                let Some(&a) = w.data.get(i) else { continue };
                let b = w.data.get(i + 1).copied().unwrap_or(a);
                let s = a + (b - a) * (n.pos - i as f64) as f32;
                let amp = s * level * n.gain * c.volume * c.volume * c.expression * c.expression;
                l += amp * (1.0 - c.pan).min(1.0);
                r += amp * (1.0 + c.pan).min(1.0);
                let semis = n.key as f32 - n.sample.unity as f32 + n.sample.fine as f32 / 100.0 + c.bend;
                n.pos += w.rate as f64 / rate * 2f64.powf(semis as f64 / 12.0);
                if let Some((start, len)) = n.sample.looped.filter(|l| l.1 > 0) {
                    let end = (start + len) as f64;
                    while n.pos >= end {
                        n.pos -= len as f64;
                    }
                }
                n.age += dt as f32;
                if let Some(t) = &mut n.off {
                    *t += dt as f32;
                }
            }
            self.notes.retain(|n| n.level().is_some() && (n.sample.looped.is_some_and(|l| l.1 > 0) || (n.pos as usize) < n.bank.waves[n.wave].data.len()));
            if channels == 1 {
                f[0] += (l + r) / 2.0 * gain;
            } else {
                f[0] += l * gain;
                f[1] += r * gain;
            }
            self.t += dt;
        }
        self.next >= self.song.events.len() && self.t >= self.song.length
    }
}
