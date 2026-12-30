//! Miles Sound System 6.1d (`mss32.dll`) in Rust: the 110 functions
//! Game.dll imports, as Game.dll uses them (seen by tracing its calls into
//! the real one), mixed by our own mixer to the host's output (cpal: one
//! way on every system). `WC3RUN_MILES=1` loads the real one instead.
//!
//! - Streams (`AIL_open_stream`: music, ambient loops) are files read by
//!   the game's file callbacks (Storm's, so MPQs and the map), decoded as
//!   they play (symphonia: mp3, wav, ogg/vorbis, flac).
//! - 2D samples (`AIL_set_named_sample_file`) are file images, decoded
//!   whole; 3D samples (`AIL_set_3D_sample_info`) are the game's PCM.
//! - 3D: volume by distance (no change within the minimum distance, then
//!   inverse to it, none past the maximum; Miles' and DirectSound's
//!   rolloff of 1), pan by where the source is from the listener (the
//!   right a left-handed system's up × forward). No Doppler, no EAX.
//! - Volumes and pans are Miles' 0..127 (pan 64 the middle); a playback
//!   rate is the frames a second the sample is played at.
//! - The end of a sample or stream (its loops done) calls its callback
//!   from a guest thread of ours, as Miles' timer thread did; ending one
//!   (`AIL_end_*`) calls it on the caller's.
//! - Sequences: MIDI played by DLS banks (`win/midi.rs`): the tilesets'
//!   ambient day and night sounds (`UI\SoundInfo\MIDISounds.slk`). The
//!   game converts a MIDI file to XMIDI first (`AIL_MIDI_to_XMI`): here the
//!   MIDI file is kept as it is, and that's what a sequence plays.

use super::midi;
use super::*;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::io::Cursor;
use std::sync::{mpsc, OnceLock};
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error as DecodeError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

const SMP_DONE: u32 = 2;
const SMP_PLAYING: u32 = 4;
const SMP_STOPPED: u32 = 8;

/// The one 3D provider.
const PROVIDER: u32 = 1;
const PROVIDER_NAME: &str = "Miles Fast 2D Positional Audio";

/// Decoded audio as it plays: the file's bytes, read a packet at a time.
struct Decoding {
    bytes: Arc<[u8]>,
    ext: String,
    reader: Box<dyn FormatReader>,
    decoder: Box<dyn symphonia::core::codecs::audio::AudioDecoder>,
    track: u32,
    channels: usize,
    rate: u32,
    frames: Option<u64>,
    /// Decoded frames from `base` on.
    buf: VecDeque<[f32; 2]>,
    base: u64,
    scratch: Vec<f32>,
}

impl Decoding {
    fn open(bytes: Arc<[u8]>, ext: &str) -> Result<Self, String> {
        let mss = MediaSourceStream::new(Box::new(Cursor::new(bytes.clone())), Default::default());
        let mut hint = Hint::new();
        hint.with_extension(ext);
        let reader = symphonia::default::get_probe().probe(&hint, mss, FormatOptions::default(), MetadataOptions::default()).map_err(|e| e.to_string())?;
        let track = reader.default_track(TrackType::Audio).ok_or("no audio")?;
        let params = track.codec_params.as_ref().and_then(|p| p.audio()).ok_or("no audio parameters")?;
        let decoder = symphonia::default::get_codecs().make_audio_decoder(params, &AudioDecoderOptions::default()).map_err(|e| e.to_string())?;
        let rate = params.sample_rate.ok_or("no sample rate")?;
        let channels = params.channels.as_ref().map_or(2, |c| c.count()).max(1);
        let (id, frames) = (track.id, track.num_frames);
        Ok(Self { bytes, ext: ext.to_string(), reader, decoder, track: id, channels, rate, frames, buf: VecDeque::new(), base: 0, scratch: Vec::new() })
    }

    /// Decodes a packet more; false at the end.
    fn more(&mut self) -> bool {
        loop {
            let packet = match self.reader.next_packet() {
                Ok(Some(p)) => p,
                _ => return false,
            };
            if packet.track_id != self.track {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(b) => {
                    let ch = b.spec().channels().count().max(1);
                    self.channels = ch;
                    self.scratch.resize(b.samples_interleaved(), 0.0);
                    b.copy_to_slice_interleaved(&mut self.scratch);
                    for f in self.scratch.chunks_exact(ch) {
                        self.buf.push_back(if ch == 1 { [f[0], f[0]] } else { [f[0], f[1]] });
                    }
                    return true;
                }
                Err(DecodeError::DecodeError(_)) => continue,
                Err(_) => return false,
            }
        }
    }

    /// Frame `i` (none past the end); frames before `i - 1` dropped (the
    /// mixer asks for `i` and `i + 1`, then `i` again).
    fn frame(&mut self, i: u64) -> Option<[f32; 2]> {
        if i < self.base {
            *self = Self::open(self.bytes.clone(), &self.ext.clone()).ok()?;
        }
        while i >= self.base + self.buf.len() as u64 {
            if !self.more() {
                return None;
            }
        }
        while self.base + 1 < i && self.buf.len() > 2 {
            self.buf.pop_front();
            self.base += 1;
        }
        self.buf.get((i - self.base) as usize).copied()
    }
}

/// A file image decoded whole: its rate and frames.
fn decode_all(bytes: &[u8], ext: &str) -> Result<(u32, Vec<[f32; 2]>), String> {
    let mut d = Decoding::open(bytes.into(), ext)?;
    while d.more() {}
    Ok((d.rate, d.buf.into_iter().collect()))
}

enum Source {
    Memory { rate: u32, frames: Arc<Vec<[f32; 2]>> },
    Stream(Box<Decoding>),
}

impl Source {
    fn rate(&self) -> u32 {
        match self {
            Source::Memory { rate, .. } => *rate,
            Source::Stream(d) => d.rate,
        }
    }

    fn frames(&self) -> Option<u64> {
        match self {
            Source::Memory { frames, .. } => Some(frames.len() as u64),
            Source::Stream(d) => d.frames,
        }
    }

    fn frame(&mut self, i: u64) -> Option<[f32; 2]> {
        match self {
            Source::Memory { frames, .. } => frames.get(i as usize).copied(),
            Source::Stream(d) => d.frame(i),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Sample,
    Sample3D,
    Stream,
    Listener,
    Sequence,
}

/// A sample, 3D sample, stream, the listener or a sequence: by its handle.
struct Voice {
    kind: Kind,
    source: Option<Source>,
    /// Where it plays, in its frames.
    pos: f64,
    status: u32,
    /// Plays left (0: for ever).
    loops: u32,
    volume: u32,
    pan: u32,
    /// Frames a second (0: the source's).
    rate: u32,
    user: [u32; 8],
    eos: u32,
    /// Changed by every new source: a callback for an old one is dropped.
    serial: u32,
    at: [f32; 3],
    forward: [f32; 3],
    up: [f32; 3],
    min: f32,
    max: f32,
    /// A sequence's song as it plays.
    player: Option<midi::Player>,
    /// The PCM's bytes a frame and in all (3D samples' offsets).
    frame_bytes: u32,
    bytes: u32,
}

impl Voice {
    fn new(kind: Kind) -> Self {
        Voice {
            kind,
            source: None,
            pos: 0.0,
            status: SMP_DONE,
            loops: 1,
            volume: 127,
            pan: 64,
            rate: 0,
            user: [0; 8],
            eos: 0,
            serial: 0,
            at: [0.0; 3],
            forward: [0.0, 0.0, 1.0],
            up: [0.0, 1.0, 0.0],
            min: 1.0,
            max: 1e9,
            player: None,
            frame_bytes: 4,
            bytes: 0,
        }
    }

    fn ms(&self) -> (u32, u32) {
        let rate = self.source.as_ref().map_or(1, |s| s.rate()).max(1) as f64;
        let total = self.source.as_ref().and_then(|s| s.frames()).unwrap_or(0) as f64;
        ((total * 1000.0 / rate) as u32, (self.pos * 1000.0 / rate) as u32)
    }
}

/// What a voice played, faded by the mixer itself (`take_over`).
struct Fading {
    /// The voice, and its source's number.
    of: (u32, u32),
    source: Option<Source>,
    player: Option<midi::Player>,
    pos: f64,
    /// Its frames an output one.
    step: f64,
    loops: u32,
    gains: (f32, f32),
    /// What's left of it, 1 to 0.
    left: f32,
}

/// A fade's seconds: the game's, 5 of 127 each 25 ms.
const FADE: f64 = 127.0 / 5.0 * 0.025;

struct Miles {
    voices: HashMap<u32, Voice>,
    fading: Vec<Fading>,
    listener: u32,
    /// The game's open, close, seek and read callbacks.
    files: [u32; 4],
    /// Ends to tell: callback, handle, serial.
    ends: Option<mpsc::Sender<(u32, u32, u32)>>,
    out_rate: f64,
    /// DLS banks loaded, by handle, the last loaded last.
    banks: Vec<(u32, Arc<midi::Bank>)>,
    /// The XMIDI driver's master volume, 0..127.
    midi_volume: u32,
    /// The voice standing still ([`HELD`]).
    held: u32,
}

static MILES: Mutex<Option<Miles>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Miles) -> R) -> R {
    let mut m = MILES.lock().unwrap();
    f(m.get_or_insert_with(|| Miles { voices: HashMap::new(), fading: Vec::new(), listener: 0, files: [0; 4], ends: None, out_rate: 48000.0, banks: Vec::new(), midi_volume: 127, held: 0 }))
}

fn voice<R>(h: u32, f: impl FnOnce(&mut Voice) -> R) -> Option<R> {
    with(|m| m.voices.get_mut(&h).map(f))
}

/// A handle: zeroed guest memory (nothing of the game reads it, but an
/// address is what a Miles handle is).
fn handle(kind: Kind) -> u32 {
    let h = heap::alloc(0x40);
    with(|m| m.voices.insert(h, Voice::new(kind)));
    h
}

fn release(h: u32) -> u64 {
    if with(|m| m.voices.remove(&h)).is_some() {
        heap::free(h);
    }
    0
}

/// `(l, r)` gains of a 2D pan 0..127.
fn balance(pan: u32) -> (f32, f32) {
    let p = ((pan as f32 - 64.0) / 63.0).clamp(-1.0, 1.0);
    ((1.0 - p).min(1.0), (1.0 + p).min(1.0))
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// A voice's `(l, r)` gains now.
fn gains(v: &Voice, listener: Option<&Voice>) -> (f32, f32) {
    let vol = v.volume.min(127) as f32 / 127.0;
    match (v.kind, listener) {
        (Kind::Sample3D, Some(l)) => {
            let d = sub(v.at, l.at);
            let dist = dot(d, d).sqrt();
            let (min, max) = (v.min.min(v.max).max(1e-3), v.min.max(v.max));
            let g = min / dist.clamp(min, max);
            let right = cross(l.up, l.forward);
            let rl = dot(right, right).sqrt();
            let p = if dist > 1e-3 && rl > 1e-6 { (dot(d, right) / (dist * rl)) * (dist / min).min(1.0) } else { 0.0 };
            let p = p.clamp(-1.0, 1.0);
            (vol * g * (1.0 - p).min(1.0), vol * g * (1.0 + p).min(1.0))
        }
        _ => {
            let (l, r) = balance(v.pan);
            (vol * l, vol * r)
        }
    }
}

/// What plays now goes on by itself, fading: the game may stop its voices
/// at once (`game/silence.rs`).
pub fn take_over() {
    with(|m| {
        let listener = m.voices.get(&m.listener).map(ears);
        for (&h, v) in m.voices.iter_mut().filter(|(_, v)| v.status == SMP_PLAYING) {
            let gains = gains(v, listener.as_ref());
            let step = v.source.as_ref().map_or(0.0, |s| if v.rate != 0 { v.rate as f64 } else { s.rate() as f64 }) / m.out_rate;
            let (source, player) = (v.source.take(), v.player.take());
            if source.is_some() || player.is_some() {
                m.fading.push(Fading { of: (h, v.serial), source, player, pos: v.pos, step, loops: v.loops, gains, left: 1.0 });
            }
        }
    })
}

/// The voices the game left playing have back what was taken.
pub fn give_back() {
    with(|m| {
        for i in (0..m.fading.len()).rev() {
            let (h, serial) = m.fading[i].of;
            if let Some(v) = m.voices.get_mut(&h).filter(|v| v.status == SMP_PLAYING && v.serial == serial && v.source.is_none() && v.player.is_none()) {
                let f = m.fading.swap_remove(i);
                (v.source, v.player, v.pos, v.loops) = (f.source, f.player, f.pos, f.loops);
            }
        }
    })
}

/// A listener as `gains` takes it.
fn ears(l: &Voice) -> Voice {
    Voice { kind: Kind::Listener, at: l.at, forward: l.forward, up: l.up, ..Voice::new(Kind::Listener) }
}

impl Fading {
    /// Added to `out`; whether there's more of it.
    fn mix(&mut self, out: &mut [f32], channels: usize, out_rate: f64, midi_gain: f32, banks: &[Arc<midi::Bank>]) -> bool {
        let less = (1.0 / (FADE * out_rate)) as f32;
        if let Some(p) = &mut self.player {
            // (A buffer at a time, a hundredth of a second.)
            let ended = p.render(out, channels, out_rate, self.gains.0.max(self.gains.1) * self.left * midi_gain, banks);
            self.left -= less * (out.len() / channels) as f32;
            return !ended && self.left > 0.0;
        }
        let Some(src) = &mut self.source else { return false };
        for f in out.chunks_mut(channels) {
            if self.left <= 0.0 {
                return false;
            }
            let a = match src.frame(self.pos as u64) {
                Some(a) => a,
                None if self.loops == 1 => return false,
                None => {
                    self.loops = self.loops.saturating_sub(1);
                    self.pos = 0.0;
                    let Some(a) = src.frame(0) else { return false };
                    a
                }
            };
            let i = self.pos as u64;
            let b = src.frame(i + 1).unwrap_or(a);
            let t = (self.pos - i as f64) as f32;
            let l = (a[0] + (b[0] - a[0]) * t) * self.gains.0 * self.left;
            let r = (a[1] + (b[1] - a[1]) * t) * self.gains.1 * self.left;
            if channels == 1 {
                f[0] += (l + r) / 2.0;
            } else {
                f[0] += l;
                f[1] += r;
            }
            self.pos += self.step;
            self.left -= less;
        }
        true
    }
}

/// Nothing heard (the game mixes on): a host's (`host::set_muted`).
pub static MUTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The voice that stands still while the window is in the background (0:
/// none): the thematic music's, a map having asked (`game/reforged_sounds.rs`).
pub static HELD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// What a voice is told, for a look at what's played with nothing heard
/// (`RUST_LOG=wc3_run::win::mss32=debug`).
fn told(h: u32, what: &str, value: u32) {
    if log::log_enabled!(log::Level::Debug) {
        log::debug!("voice {h:#x}: {what} {value}");
    }
}

/// Fills `out` (`channels` interleaved): every voice playing, mixed.
fn mix(m: &mut Miles, out: &mut [f32], channels: usize) {
    out.fill(0.0);
    let held = if super::host::active() { 0 } else { HELD.load(std::sync::atomic::Ordering::Relaxed) };
    let was = std::mem::replace(&mut m.held, held);
    for (h, what) in [(was, "goes on at"), (held, "held at")] {
        if was != held && let Some(v) = m.voices.get(&h) {
            told(h, what, v.pos as u32);
        }
    }
    let listener = m.voices.get(&m.listener).map(ears);
    let out_rate = m.out_rate;
    let mut ends = Vec::new();
    // The banks a program is looked for in: the last loaded first.
    let banks: Vec<Arc<midi::Bank>> = m.banks.iter().rev().map(|b| b.1.clone()).collect();
    let midi_gain = m.midi_volume.min(127) as f32 / 127.0;
    m.fading.retain_mut(|f| f.mix(out, channels, out_rate, midi_gain, &banks));
    for (&h, v) in m.voices.iter_mut() {
        if v.status != SMP_PLAYING || h == held {
            continue;
        }
        if let Some(p) = v.player.as_mut() {
            let gain = v.volume.min(127) as f32 / 127.0 * midi_gain;
            if p.render(out, channels, out_rate, gain, &banks) {
                if v.loops == 1 {
                    v.status = SMP_DONE;
                    ends.push((v.eos, h, v.serial));
                } else {
                    if v.loops > 1 {
                        v.loops -= 1;
                    }
                    p.restart();
                }
            }
            continue;
        }
        if v.source.is_none() {
            continue;
        }
        let (gl, gr) = gains(v, listener.as_ref());
        let src = v.source.as_mut().unwrap();
        let step = if v.rate != 0 { v.rate as f64 } else { src.rate() as f64 } / out_rate;
        for f in out.chunks_mut(channels) {
            let i = v.pos as u64;
            let a = match src.frame(i) {
                Some(a) => a,
                None => {
                    // The end: again, or done.
                    if v.loops == 1 {
                        v.status = SMP_DONE;
                        v.pos = 0.0;
                        ends.push((v.eos, h, v.serial));
                        break;
                    }
                    if v.loops > 1 {
                        v.loops -= 1;
                    }
                    v.pos = 0.0;
                    match src.frame(0) {
                        Some(a) => a,
                        None => {
                            v.status = SMP_DONE;
                            break;
                        }
                    }
                }
            };
            let i = v.pos as u64;
            let b = src.frame(i + 1).unwrap_or(a);
            let t = (v.pos - i as f64) as f32;
            let (l, r) = (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
            if channels == 1 {
                f[0] += (l * gl + r * gr) / 2.0;
            } else {
                f[0] += l * gl;
                f[1] += r * gr;
            }
            v.pos += step;
        }
    }
    for s in out.iter_mut() {
        *s = s.clamp(-1.0, 1.0);
    }
    if let Some(tx) = &m.ends {
        for e in ends {
            if e.0 != 0 {
                let _ = tx.send(e);
            }
        }
    }
}

/// The output and the ends' guest thread, once.
fn open_output() -> bool {
    static OPEN: OnceLock<bool> = OnceLock::new();
    *OPEN.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<(u32, u32, u32)>();
        let r = thread::host("mss32 callbacks".into(), move |cpu| {
            while let Ok((cb, h, serial)) = rx.recv() {
                // Still the source it ended for, and still done.
                if voice(h, |v| v.serial == serial && v.eos == cb && v.status == SMP_DONE) == Some(true) {
                    cpu.call(cb, &[h]);
                }
            }
        });
        if r.is_err() {
            return false;
        }
        with(|m| m.ends = Some(tx));
        let (ok_tx, ok_rx) = mpsc::channel();
        let spawned = std::thread::Builder::new().name("mss32 output".into()).spawn(move || {
            let run = || -> Result<cpal::Stream, String> {
                let out = cpal::default_host().default_output_device().ok_or("no audio output")?;
                let cfg = out.default_output_config().map_err(|e| e.to_string())?;
                let channels = cfg.channels() as usize;
                with(|m| m.out_rate = cfg.sample_rate().0 as f64);
                log::info!("mss32: mixing to {} Hz, {channels} channels", cfg.sample_rate().0);
                let stream = out
                    .build_output_stream(&cfg.config(), move |buf: &mut [f32], _| {
                        with(|m| mix(m, buf, channels));
                        if MUTED.load(std::sync::atomic::Ordering::Relaxed) || super::host::background() {
                            buf.fill(0.0);
                        }
                    }, |e| log::warn!("mss32: {e}"), None)
                    .map_err(|e| e.to_string())?;
                stream.play().map_err(|e| e.to_string())?;
                Ok(stream)
            };
            match run() {
                Ok(stream) => {
                    let _ = ok_tx.send(Ok(()));
                    loop {
                        std::thread::park();
                        let _ = &stream;
                    }
                }
                Err(e) => {
                    let _ = ok_tx.send(Err(e));
                }
            }
        });
        if spawned.is_err() {
            return false;
        }
        match ok_rx.recv() {
            Ok(Ok(())) => true,
            Ok(Err(e)) => {
                log::warn!("mss32: {e}");
                false
            }
            Err(_) => false,
        }
    })
}

/// A file by the game's callbacks (Storm's: MPQs, the map).
pub fn read_file(cpu: &mut dyn Cpu, name: u32) -> Option<Vec<u8>> {
    let [open, close, seek, read] = with(|m| m.files);
    if open == 0 {
        return std::fs::read(fs::host(&unsafe { mem::read_cstr(name) })).ok();
    }
    let hp = heap::alloc(4);
    let file = (cpu.call(open, &[name, hp]) != 0).then(|| unsafe { mem::read_u32(hp) });
    heap::free(hp);
    let file = file?;
    let size = cpu.call(seek, &[file, 0, 2]);
    cpu.call(seek, &[file, 0, 0]);
    let buf = heap::alloc(size.max(1));
    let got = cpu.call(read, &[file, buf, size]);
    let bytes = unsafe { std::slice::from_raw_parts(buf as usize as *const u8, got.min(size) as usize) }.to_vec();
    heap::free(buf);
    cpu.call(close, &[file]);
    Some(bytes)
}

fn ext(name: &str) -> String {
    name.rsplit('.').next().unwrap_or("").trim_start_matches('.').to_ascii_lowercase()
}

/// A RIFF WAVE's format and data chunks: (fmt, data offset, data length).
fn wave(b: &[u8]) -> Option<(&[u8], usize, usize)> {
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return None;
    }
    let (mut at, mut fmt, mut data) = (12, None, None);
    while at + 8 <= b.len() {
        let len = u32::from_le_bytes(b[at + 4..at + 8].try_into().unwrap()) as usize;
        let body = at + 8;
        match &b[at..at + 4] {
            b"fmt " => fmt = b.get(body..body + len),
            b"data" => data = Some((body, len.min(b.len() - body))),
            _ => {}
        }
        at = body + len + (len & 1);
    }
    let (off, len) = data?;
    Some((fmt?, off, len))
}

/// `AIL_file_type`'s kinds: 1 a WAV of 8- or 16-bit PCM, 2 of IMA ADPCM
/// (what the game reads itself, `AIL_WAV_info`), 5 MIDI, 6 XMIDI, 9 DLS;
/// 13 (Miles' "MPEG layer 3", which the game has decoded by
/// `AIL_decompress_ASI` or `AIL_set_named_sample_file`) whatever else
/// symphonia decodes: mp3, Ogg, FLAC, other WAVs (`game/sounds.rs`).
fn file_type(b: &[u8]) -> u32 {
    if let Some((fmt, ..)) = wave(b) {
        let bits = if fmt.len() >= 16 { u16::from_le_bytes([fmt[14], fmt[15]]) } else { 0 };
        return match (u16::from_le_bytes([fmt[0], fmt[1]]), bits) {
            (1, 8 | 16) => 1,
            (0x11, 4) => 2,
            _ => 13,
        };
    }
    match b.get(..4) {
        Some(b"MThd") => 5,
        Some(b"FORM") => 6,
        Some(b"RIFF") if b.get(8..12) == Some(b"DLS ") => 9,
        Some(b"ID3\x03" | b"ID3\x04" | b"ID3\x02" | b"OggS" | b"fLaC") => 13,
        Some(&[0xFF, x, ..]) if x & 0xE0 == 0xE0 => 13,
        _ => 0,
    }
}

/// A 16-bit PCM WAVE file image of `frames` (in the guest's memory, for
/// `AIL_mem_free_lock`): its address and size.
fn wave_image(rate: u32, channels: u16, samples: &[i16]) -> (u32, u32) {
    let data = samples.len() as u32 * 2;
    let mut b = Vec::with_capacity(44 + data as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&channels.to_le_bytes());
    b.extend_from_slice(&rate.to_le_bytes());
    b.extend_from_slice(&(rate * channels as u32 * 2).to_le_bytes());
    b.extend_from_slice(&(channels * 2).to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data.to_le_bytes());
    for s in samples {
        b.extend_from_slice(&s.to_le_bytes());
    }
    let a = heap::alloc(b.len() as u32);
    unsafe { mem::write(a, &b) };
    (a, b.len() as u32)
}

/// IMA ADPCM (Microsoft's blocks) to 16-bit samples, interleaved.
fn ima_adpcm(data: &[u8], channels: usize, block: usize) -> Vec<i16> {
    const STEPS: [i32; 89] = [
        7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598,
        658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635, 13899, 15289,
        16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
    ];
    const INDEX: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];
    let mut out = Vec::new();
    if channels == 0 || block < 4 * channels {
        return out;
    }
    for b in data.chunks(block) {
        if b.len() < 4 * channels {
            break;
        }
        let mut st: Vec<(i32, i32)> = (0..channels).map(|c| (i16::from_le_bytes([b[4 * c], b[4 * c + 1]]) as i32, (b[4 * c + 2] as i32).clamp(0, 88))).collect();
        out.extend(st.iter().map(|s| s.0 as i16));
        let body = &b[4 * channels..];
        let groups = body.len() / (4 * channels);
        let mut decoded = vec![Vec::with_capacity(groups * 8); channels];
        for g in 0..groups {
            for (c, d) in decoded.iter_mut().enumerate() {
                for byte in &body[(g * channels + c) * 4..][..4] {
                    for nib in [byte & 0xF, byte >> 4] {
                        let (p, i) = &mut st[c];
                        let step = STEPS[*i as usize];
                        let mut diff = step >> 3;
                        if nib & 1 != 0 {
                            diff += step >> 2;
                        }
                        if nib & 2 != 0 {
                            diff += step >> 1;
                        }
                        if nib & 4 != 0 {
                            diff += step;
                        }
                        *p = if nib & 8 != 0 { *p - diff } else { *p + diff }.clamp(-32768, 32767);
                        *i = (*i + INDEX[(nib & 7) as usize]).clamp(0, 88);
                        d.push(*p as i16);
                    }
                }
            }
        }
        let n = decoded[0].len();
        for k in 0..n {
            for d in &decoded {
                out.push(d[k]);
            }
        }
    }
    out
}

/// The 9 words of an `AILSOUNDINFO`.
fn sound_info(b: &[u8], base: u32) -> Option<[u32; 9]> {
    let (fmt, off, len) = wave(b)?;
    let r16 = |o: usize| u16::from_le_bytes([fmt[o], fmt[o + 1]]) as u32;
    let r32 = |o: usize| u32::from_le_bytes(fmt[o..o + 4].try_into().unwrap());
    let (format, channels, rate, block, bits) = (r16(0), r16(2), r32(4), r16(12), r16(14));
    let samples = match format {
        0x11 if fmt.len() >= 20 && block > 0 => {
            let per = r16(18);
            (len as u32 / block) * per
        }
        _ if block > 0 => len as u32 / block,
        _ => 0,
    };
    let ptr = base + off as u32;
    Some([format, ptr, len as u32, rate, bits, channels, samples, block, ptr])
}

/// A guest string made once.
fn cstr(s: &'static str) -> u32 {
    static MADE: Mutex<Option<HashMap<&'static str, u32>>> = Mutex::new(None);
    *MADE.lock().unwrap().get_or_insert_default().entry(s).or_insert_with(|| new_cstr(s))
}

/// The end of a voice (`AIL_end_*`): done, its callback called now.
fn end(c: &mut Call, h: u32) -> u64 {
    let cb = voice(h, |v| {
        let was = v.status;
        v.status = SMP_DONE;
        v.pos = 0.0;
        v.serial += 1;
        (was != SMP_DONE).then_some(v.eos).filter(|&cb| cb != 0)
    })
    .flatten();
    if let Some(cb) = cb {
        c.cpu.call(cb, &[h]);
    }
    1
}

fn f32_arg(c: &Call, i: u32) -> f32 {
    f32::from_bits(c.arg(i))
}

pub fn get(decorated: &str) -> Imp {
    let name = decorated.trim_start_matches('_');
    let (name, bytes) = name.split_once('@').unwrap_or((name, "0"));
    let n: u16 = bytes.parse::<u16>().unwrap_or(0) / 4;
    let f = |h: fn(&mut Call) -> u64| stdcall(n, h);
    match name {
        // Start, files, memory
        "AIL_startup" => f(|_| 1),
        "AIL_shutdown" => f(|_| 0),
        "AIL_mem_use_malloc" | "AIL_mem_use_free" => f(|_| 0),
        "AIL_set_redist_directory" => f(|_| cstr("") as u64),
        "AIL_last_error" => f(|_| cstr("") as u64),
        "AIL_mem_free_lock" => f(|c| {
            heap::free(c.arg(0));
            0
        }),
        "AIL_set_file_callbacks" => f(|c| {
            let files = [c.arg(0), c.arg(1), c.arg(2), c.arg(3)];
            with(|m| m.files = files);
            0
        }),
        "AIL_open_digital_driver" => f(|_| {
            if open_output() {
                handle(Kind::Listener) as u64
            } else {
                0
            }
        }),
        "AIL_close_digital_driver" => f(|_| 0),
        "AIL_digital_CPU_percent" => f(|_| 0),
        "AIL_file_type" => f(|c| file_type(unsafe { std::slice::from_raw_parts(c.arg(0) as usize as *const u8, c.arg(1) as usize) }) as u64),
        "AIL_WAV_info" => f(|c| {
            let data = c.arg(0);
            // The WAVE's chunks are within its RIFF length.
            let len = unsafe { mem::read_u32(data + 4) }.saturating_add(8);
            let b = unsafe { std::slice::from_raw_parts(data as usize as *const u8, len as usize) };
            match sound_info(b, data) {
                Some(info) => {
                    for (i, w) in info.iter().enumerate() {
                        unsafe { mem::write_u32(c.arg(1) + 4 * i as u32, *w) };
                    }
                    1
                }
                None => 0,
            }
        }),
        "AIL_decompress_ADPCM" => f(|c| {
            let info = c.arg(0);
            let w = |i: u32| unsafe { mem::read_u32(info + 4 * i) };
            let (ptr, len, rate, channels, block) = (w(1), w(2), w(3), w(5), w(7));
            let data = unsafe { std::slice::from_raw_parts(ptr as usize as *const u8, len as usize) };
            let pcm = ima_adpcm(data, channels as usize, block as usize);
            let (a, size) = wave_image(rate, channels as u16, &pcm);
            unsafe {
                mem::write_u32(c.arg(1), a);
                mem::write_u32(c.arg(2), size);
            }
            1
        }),
        "AIL_decompress_ASI" => f(|c| {
            let data = unsafe { std::slice::from_raw_parts(c.arg(0) as usize as *const u8, c.arg(1) as usize) };
            let e = ext(&unsafe { mem::read_cstr(c.arg(2)) });
            match decode_all(data, &e) {
                Ok((rate, frames)) => {
                    let pcm: Vec<i16> = frames.iter().flat_map(|f| f.map(|s| (s.clamp(-1.0, 1.0) * 32767.0) as i16)).collect();
                    let (a, size) = wave_image(rate, 2, &pcm);
                    unsafe {
                        mem::write_u32(c.arg(3), a);
                        mem::write_u32(c.arg(4), size);
                    }
                    1
                }
                Err(e) => {
                    log::warn!("mss32: AIL_decompress_ASI: {e}");
                    0
                }
            }
        }),

        // 2D samples
        "AIL_allocate_sample_handle" => f(|_| handle(Kind::Sample) as u64),
        "AIL_release_sample_handle" => f(|c| release(c.arg(0))),
        "AIL_init_sample" => f(|c| {
            voice(c.arg(0), |v| {
                let serial = v.serial + 1;
                *v = Voice { serial, ..Voice::new(Kind::Sample) };
            });
            0
        }),
        "AIL_set_named_sample_file" => f(|c| {
            let name = unsafe { mem::read_cstr(c.arg(1)) };
            log::debug!("voice {:#x}: the file {name}", c.arg(0));
            let e = ext(&name);
            let data = unsafe { std::slice::from_raw_parts(c.arg(2) as usize as *const u8, c.arg(3) as usize) };
            match decode_all(data, &e) {
                Ok((rate, frames)) => {
                    let n = frames.len() as u32;
                    voice(c.arg(0), |v| {
                        v.source = Some(Source::Memory { rate, frames: Arc::new(frames) });
                        v.pos = 0.0;
                        v.status = SMP_DONE;
                        v.serial += 1;
                        (v.frame_bytes, v.bytes) = (4, 4 * n);
                    });
                    1
                }
                Err(err) => {
                    log::warn!("mss32: AIL_set_named_sample_file ({e}): {err}");
                    0
                }
            }
        }),
        "AIL_start_sample" | "AIL_start_3D_sample" => f(|c| {
            told(c.arg(0), "started", 0);
            voice(c.arg(0), |v| {
                v.pos = 0.0;
                v.status = SMP_PLAYING;
            });
            0
        }),
        "AIL_stop_sample" | "AIL_stop_3D_sample" => f(|c| {
            voice(c.arg(0), |v| {
                if v.status == SMP_PLAYING {
                    v.status = SMP_STOPPED;
                }
            });
            0
        }),
        "AIL_resume_sample" | "AIL_resume_3D_sample" => f(|c| {
            voice(c.arg(0), |v| {
                if v.source.is_some() {
                    v.status = SMP_PLAYING;
                }
            });
            1
        }),
        "AIL_end_sample" | "AIL_end_3D_sample" => f(|c| {
            let h = c.arg(0);
            end(c, h)
        }),
        "AIL_set_sample_playback_rate" | "AIL_set_3D_sample_playback_rate" | "AIL_set_stream_playback_rate" => f(|c| {
            let r = c.arg(1);
            voice(c.arg(0), |v| v.rate = r);
            0
        }),
        "AIL_sample_playback_rate" | "AIL_3D_sample_playback_rate" | "AIL_stream_playback_rate" => {
            f(|c| voice(c.arg(0), |v| if v.rate != 0 { v.rate } else { v.source.as_ref().map_or(0, |s| s.rate()) }).unwrap_or(0) as u64)
        }
        "AIL_set_sample_volume" | "AIL_set_3D_sample_volume" | "AIL_set_stream_volume" => f(|c| {
            let vol = c.arg(1);
            told(c.arg(0), "volume", vol);
            voice(c.arg(0), |v| v.volume = vol);
            0
        }),
        "AIL_set_sample_pan" | "AIL_set_stream_pan" => f(|c| {
            let p = c.arg(1);
            voice(c.arg(0), |v| v.pan = p);
            0
        }),
        "AIL_set_sample_loop_count" | "AIL_set_3D_sample_loop_count" | "AIL_set_stream_loop_count" => f(|c| {
            let n = c.arg(1);
            voice(c.arg(0), |v| v.loops = n);
            0
        }),
        "AIL_sample_status" | "AIL_3D_sample_status" | "AIL_stream_status" => f(|c| voice(c.arg(0), |v| v.status).unwrap_or(SMP_DONE) as u64),
        "AIL_sample_position" | "AIL_3D_sample_offset" | "AIL_stream_position" => f(|c| voice(c.arg(0), |v| v.pos as u32 * v.frame_bytes).unwrap_or(0) as u64),
        "AIL_3D_sample_length" => f(|c| voice(c.arg(0), |v| v.bytes).unwrap_or(0) as u64),
        "AIL_sample_ms_position" | "AIL_stream_ms_position" => f(|c| {
            let (total, now) = voice(c.arg(0), |v| v.ms()).unwrap_or((0, 0));
            unsafe {
                if c.arg(1) != 0 {
                    mem::write_u32(c.arg(1), total);
                }
                if c.arg(2) != 0 {
                    mem::write_u32(c.arg(2), now);
                }
            }
            0
        }),
        "AIL_set_sample_ms_position" | "AIL_set_stream_ms_position" => f(|c| {
            let ms = c.arg(1) as f64;
            voice(c.arg(0), |v| v.pos = ms * v.source.as_ref().map_or(0, |s| s.rate()) as f64 / 1000.0);
            1
        }),
        "AIL_set_sample_user_data" | "AIL_set_3D_user_data" | "AIL_set_stream_user_data" | "AIL_set_sequence_user_data" => f(|c| {
            let (i, x) = (c.arg(1) as usize & 7, c.arg(2));
            voice(c.arg(0), |v| v.user[i] = x);
            0
        }),
        "AIL_sample_user_data" | "AIL_3D_user_data" | "AIL_stream_user_data" | "AIL_sequence_user_data" => {
            f(|c| voice(c.arg(0), |v| v.user[c.arg(1) as usize & 7]).unwrap_or(0) as u64)
        }
        "AIL_register_EOS_callback" | "AIL_register_3D_EOS_callback" | "AIL_register_stream_callback" | "AIL_register_sequence_callback" => f(|c| {
            let cb = c.arg(1);
            voice(c.arg(0), |v| std::mem::replace(&mut v.eos, cb)).unwrap_or(0) as u64
        }),

        // Streams
        "AIL_open_stream" => f(|c| {
            let name = unsafe { mem::read_cstr(c.arg(1)) };
            let file = c.arg(1);
            let Some(bytes) = read_file(c.cpu, file) else {
                log::warn!("mss32: AIL_open_stream: no {name}");
                return 0;
            };
            match Decoding::open(bytes.into(), &ext(&name)) {
                Ok(d) => {
                    let h = handle(Kind::Stream);
                    voice(h, |v| {
                        v.frame_bytes = 4;
                        v.status = SMP_STOPPED;
                        v.source = Some(Source::Stream(Box::new(d)));
                    });
                    log::debug!("voice {h:#x}: the stream {name}");
                    h as u64
                }
                Err(e) => {
                    log::warn!("mss32: AIL_open_stream {name}: {e}");
                    0
                }
            }
        }),
        "AIL_close_stream" => f(|c| release(c.arg(0))),
        "AIL_pause_stream" => f(|c| {
            let pause = c.arg(1) != 0;
            told(c.arg(0), "paused", pause as u32);
            voice(c.arg(0), |v| {
                v.status = if pause {
                    SMP_STOPPED
                } else if v.status == SMP_DONE {
                    v.pos = 0.0;
                    SMP_PLAYING
                } else {
                    SMP_PLAYING
                }
            });
            0
        }),

        // 3D
        "AIL_enumerate_3D_providers" => f(|c| {
            let next = unsafe { mem::read_u32(c.arg(0)) };
            if next != 0 {
                return 0;
            }
            unsafe {
                mem::write_u32(c.arg(0), 1);
                mem::write_u32(c.arg(1), PROVIDER);
                mem::write_u32(c.arg(2), cstr(PROVIDER_NAME));
            }
            1
        }),
        "AIL_open_3D_provider" => f(|_| 0),
        "AIL_close_3D_provider" => f(|_| 0),
        "AIL_set_3D_provider_preference" | "AIL_set_3D_sample_preference" => f(|_| 1),
        "AIL_3D_sample_attribute" => f(|_| 0),
        "AIL_open_3D_listener" => f(|_| {
            let h = handle(Kind::Listener);
            with(|m| m.listener = h);
            h as u64
        }),
        "AIL_close_3D_listener" => f(|c| {
            with(|m| {
                if m.listener == c.arg(0) {
                    m.listener = 0
                }
            });
            release(c.arg(0))
        }),
        "AIL_set_3D_position" => f(|c| {
            let at = [f32_arg(c, 1), f32_arg(c, 2), f32_arg(c, 3)];
            voice(c.arg(0), |v| v.at = at);
            0
        }),
        "AIL_set_3D_orientation" => f(|c| {
            let fw = [f32_arg(c, 1), f32_arg(c, 2), f32_arg(c, 3)];
            let up = [f32_arg(c, 4), f32_arg(c, 5), f32_arg(c, 6)];
            voice(c.arg(0), |v| (v.forward, v.up) = (fw, up));
            0
        }),
        "AIL_set_3D_velocity" | "AIL_set_3D_speaker_type" | "AIL_set_3D_room_type" | "AIL_set_3D_distance_factor" => f(|_| 0),
        "AIL_set_3D_sample_cone" | "AIL_set_3D_sample_obstruction" | "AIL_set_3D_sample_occlusion" | "AIL_set_3D_sample_effects_level" => f(|_| 0),
        "AIL_allocate_3D_sample_handle" => f(|_| handle(Kind::Sample3D) as u64),
        "AIL_release_3D_sample_handle" => f(|c| release(c.arg(0))),
        "AIL_set_3D_sample_info" => f(|c| {
            let info = c.arg(1);
            let w = |i: u32| unsafe { mem::read_u32(info + 4 * i) };
            let (format, ptr, len, rate, bits, channels) = (w(0), w(1), w(2), w(3), w(4), w(5).max(1));
            let data = unsafe { std::slice::from_raw_parts(ptr as usize as *const u8, len as usize) };
            let pcm: Vec<i16> = match (format, bits) {
                (1, 16) => data.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect(),
                (1, 8) => data.iter().map(|&b| ((b as i16) - 128) << 8).collect(),
                (0x11, _) => ima_adpcm(data, channels as usize, w(7) as usize),
                _ => {
                    log::warn!("mss32: AIL_set_3D_sample_info: format {format:#x}, {bits} bits");
                    return 0;
                }
            };
            let frames: Vec<[f32; 2]> = pcm
                .chunks_exact(channels as usize)
                .map(|f| {
                    let l = f[0] as f32 / 32768.0;
                    [l, f.get(1).map_or(l, |&r| r as f32 / 32768.0)]
                })
                .collect();
            let fb = if format == 1 { channels * bits / 8 } else { 2 * channels };
            voice(c.arg(0), |v| {
                v.bytes = if format == 1 { len } else { frames.len() as u32 * fb };
                v.frame_bytes = fb.max(1);
                v.source = Some(Source::Memory { rate, frames: Arc::new(frames) });
                v.pos = 0.0;
                v.rate = 0;
                v.status = SMP_DONE;
                v.serial += 1;
            });
            1
        }),
        "AIL_set_3D_sample_distances" => f(|c| {
            let (a, b) = (f32_arg(c, 1), f32_arg(c, 2));
            voice(c.arg(0), |v| (v.min, v.max) = (a.min(b), a.max(b)));
            0
        }),

        // Sequences: MIDI by DLS banks
        "AIL_open_XMIDI_driver" => f(|_| handle(Kind::Sequence) as u64),
        "AIL_close_XMIDI_driver" => f(|c| release(c.arg(0))),
        "AIL_set_XMIDI_master_volume" => f(|c| {
            let v = c.arg(1);
            with(|m| m.midi_volume = v);
            0
        }),
        "AIL_DLS_open" => f(|_| handle(Kind::Sequence) as u64),
        "AIL_DLS_close" => f(|c| release(c.arg(0))),
        "AIL_DLS_load_memory" => f(|c| {
            let data = unsafe { std::slice::from_raw_parts(c.arg(1) as usize as *const u8, c.arg(2) as usize) };
            match midi::Bank::parse(data) {
                Ok(bank) => {
                    let h = heap::alloc(0x10);
                    with(|m| m.banks.push((h, Arc::new(bank))));
                    h as u64
                }
                Err(e) => {
                    log::warn!("mss32: AIL_DLS_load_memory: {e}");
                    0
                }
            }
        }),
        "AIL_DLS_unload" => f(|c| {
            let h = c.arg(1);
            with(|m| m.banks.retain(|b| b.0 != h));
            heap::free(h);
            0
        }),
        "AIL_DLS_compact" => f(|_| 0),
        // Banks from inside other files: Game.dll imports them, never
        // seen called.
        "AIL_find_DLS" | "AIL_extract_DLS" => f(|_| {
            log::error!("mss32: AIL_find_DLS/AIL_extract_DLS called: not made");
            0
        }),
        "AIL_MIDI_to_XMI" => f(|c| {
            // The MIDI file kept as it is (what `AIL_init_sequence` reads).
            let size = c.arg(1);
            let a = heap::alloc(size.max(1));
            unsafe {
                std::ptr::copy_nonoverlapping(c.arg(0) as usize as *const u8, a as usize as *mut u8, size as usize);
                mem::write_u32(c.arg(2), a);
                mem::write_u32(c.arg(3), size);
            }
            1
        }),
        "AIL_allocate_sequence_handle" => f(|_| handle(Kind::Sequence) as u64),
        "AIL_release_sequence_handle" => f(|c| release(c.arg(0))),
        "AIL_init_sequence" => f(|c| {
            // Its size: the MIDI's own (`AIL_MIDI_to_XMI` made the block).
            let data = c.arg(1);
            let size = heap::size(data).unwrap_or(0);
            let bytes = unsafe { std::slice::from_raw_parts(data as usize as *const u8, size as usize) };
            match midi::Song::parse(bytes) {
                Ok(song) => {
                    voice(c.arg(0), |v| {
                        v.player = Some(midi::Player::new(Arc::new(song)));
                        v.status = SMP_DONE;
                        v.serial += 1;
                    });
                    1
                }
                Err(e) => {
                    log::warn!("mss32: AIL_init_sequence: {e}");
                    0
                }
            }
        }),
        "AIL_start_sequence" => f(|c| {
            voice(c.arg(0), |v| {
                if let Some(p) = v.player.as_mut() {
                    p.restart();
                    v.status = SMP_PLAYING;
                }
            });
            0
        }),
        "AIL_resume_sequence" => f(|c| {
            voice(c.arg(0), |v| {
                if v.player.is_some() {
                    v.status = SMP_PLAYING;
                }
            });
            0
        }),
        "AIL_end_sequence" => f(|c| {
            let h = c.arg(0);
            end(c, h)
        }),
        "AIL_sequence_status" => f(|c| voice(c.arg(0), |v| v.status).unwrap_or(SMP_DONE) as u64),
        "AIL_sequence_ms_position" => f(|c| {
            let (total, now) = voice(c.arg(0), |v| v.player.as_ref().map_or((0, 0), |p| (p.length_ms(), p.position_ms()))).unwrap_or((0, 0));
            unsafe {
                if c.arg(1) != 0 {
                    mem::write_u32(c.arg(1), total);
                }
                if c.arg(2) != 0 {
                    mem::write_u32(c.arg(2), now);
                }
            }
            0
        }),
        "AIL_set_sequence_volume" => f(|c| {
            let vol = c.arg(1);
            voice(c.arg(0), |v| v.volume = vol);
            0
        }),
        "AIL_set_sequence_loop_count" => f(|c| {
            let n = c.arg(1);
            voice(c.arg(0), |v| v.loops = n);
            0
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The voice held stands still with the window in the background, the
    /// others play on.
    #[test]
    fn held_unfocused() {
        let voice = || Voice { source: Some(Source::Memory { rate: 1000, frames: Arc::new(vec![[0.5, 0.5]; 100]) }), status: SMP_PLAYING, ..Voice::new(Kind::Sample) };
        let mut m = Miles { voices: HashMap::from([(1, voice()), (2, voice())]), fading: Vec::new(), listener: 0, files: [0; 4], ends: None, out_rate: 1000.0, banks: Vec::new(), midi_volume: 127, held: 0 };
        let mut out = vec![0f32; 2 * 10];
        HELD.store(1, std::sync::atomic::Ordering::Relaxed);
        super::super::host::ACTIVE.store(false, std::sync::atomic::Ordering::Relaxed);
        mix(&mut m, &mut out, 2);
        super::super::host::ACTIVE.store(true, std::sync::atomic::Ordering::Relaxed);
        assert_eq!((m.voices[&1].pos, m.voices[&2].pos), (0.0, 10.0));
        mix(&mut m, &mut out, 2);
        HELD.store(0, std::sync::atomic::Ordering::Relaxed);
        assert_eq!((m.voices[&1].pos, m.voices[&2].pos), (10.0, 20.0));
    }

    /// A voice taken over and ended by the game fades to nothing in the
    /// game's time; one it left playing goes on where it was.
    #[test]
    fn taken_over() {
        let voice = || Voice {
            source: Some(Source::Memory { rate: 1000, frames: Arc::new(vec![[0.5, 0.5]; 100]) }),
            status: SMP_PLAYING,
            loops: 0,
            pos: 40.0,
            ..Voice::new(Kind::Sample)
        };
        with(|m| {
            m.out_rate = 1000.0;
            m.voices.insert(1, voice());
            m.voices.insert(2, voice());
        });
        take_over();
        with(|m| m.voices.remove(&1));
        give_back();
        with(|m| {
            assert_eq!(m.fading.len(), 1);
            assert!(m.voices[&2].source.is_some() && m.voices[&2].pos == 40.0);
            m.voices.remove(&2);
            let mut out = vec![0f32; 2 * 1000];
            mix(m, &mut out, 2);
            let left: Vec<f32> = out.iter().step_by(2).copied().collect();
            assert!((left[0] - 0.5).abs() < 1e-3);
            assert!(left.windows(2).all(|w| w[1] <= w[0]));
            assert!((left[317] - 0.25).abs() < 0.01);
            assert!(left[640..].iter().all(|&x| x == 0.0) && m.fading.is_empty());
        });
    }
}
