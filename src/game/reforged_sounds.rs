//! Reforged's natives of sounds, music, dialogue (docs/reforged-api.md).
//!
//! What a sound says and who says it (its dialogue's keys, the labels of a
//! face's animation) the game has no place for: kept here by the sound's
//! numbers, that a save keeps, and saved. The thematic music is the game's
//! own sound: its volume is given to each one as it starts. What's heard is
//! the player's own, nothing of the game's state.

use crate::cpu::{Call, Cpu};
use crate::game::features::Native;
use crate::{hook, mem, win::mss32};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

/// Game.dll's: a sound by its handle, 0 for none (fastcall); its numbers
/// as an agent.
const SOUND_OF: u32 = 0x6F3B_E910;
const NUMBERS: u32 = 0xC;
/// A script's string's body, its characters.
const STRING_BODY: u32 = 8;
const BODY_CHARS: u32 = 0x1C;
/// `StartSound`; a sound's playing begun (fastcall: the playing; whether it
/// fades in).
const N_START: u32 = 0x6F3C_CE80;
const START: u32 = 0x6F31_80F0;

/// The thematic music (0: none), what plays it; a new one played (fastcall:
/// the file, from which millisecond).
const THEMATIC: u32 = 0x6FAB_5324;
const PLAY_THEMATIC: u32 = 0x6F33_10A0;
/// A playing's volume (0..127, -1: as it is), pitch (where a real is, 0: as
/// it is), place (fastcall; the pitch and the place on the stack).
const SET_PLAYING: u32 = 0x6F30_F4D0;
/// A playing's sound of the engine; that one's file, its volume, its stream
/// or sample of Miles, its channel.
const ENGINE: u32 = 8;
const FILE: u32 = 0x34;
const SAMPLE: u32 = 0x160;
const STREAM: u32 = 0x164;
const CHANNEL: u32 = 0x178;
/// The engine's sound told its volume (thiscall: it; the volume, 2 more):
/// Miles gets it times its channel's.
const SET_VOLUME: u32 = 0x6F6C_FB90;
/// The channels (20 bytes each), the volume of one: the player's option (a
/// real a channel, here) times the volume group's.
const CHANNELS: u32 = 0x6FAD_1668;
const CHANNEL_VOLUME: u32 = 0xC;
const OPTIONS: u32 = 0x6FAB_5088;
const MUSIC: u32 = 7;
/// The sounds seen to, some times a second.
const TICK: u32 = 0x6F33_1C30;

/// A volume group's volume changed (fastcall: the group, in how many
/// milliseconds; the volume): the game has 8, and writes past them for
/// another. All put back to 1.
const SET_GROUP: u32 = 0x6F30_A8F0;
const RESET_GROUPS: u32 = 0x6F30_A940;
const GROUPS: u32 = 8;
const NEW_GROUPS: usize = 7;

const LOUDEST: i32 = 127;

/// A sound's texts.
const TEXTS: usize = 5;
const SPEAKER: usize = 0;
const TEXT: usize = 1;
const FACE: usize = 2;
const FACE_GROUP: usize = 3;
const FACE_FILE: usize = 4;

struct Kept {
    /// By the sound's numbers.
    texts: BTreeMap<(u32, u32), [Option<String>; TEXTS]>,
    /// The thematic music's, and whether the volume groups leave it alone.
    volume: Option<u32>,
    absolute: bool,
    pause: bool,
    /// The volumes of the groups the game hasn't.
    groups: [f32; NEW_GROUPS],
    /// The music played by an absolute volume: the engine's sounds and their
    /// files (one fades out when it's the thematic one no more).
    heard: BTreeMap<u32, String>,
}

impl Kept {
    const NONE: Kept = Kept { texts: BTreeMap::new(), volume: None, absolute: false, pause: false, groups: [1.0; NEW_GROUPS], heard: BTreeMap::new() };
}

static KEPT: Mutex<Kept> = Mutex::new(Kept::NONE);

/// The hooks that are off till a native asks: a new thematic music's, a
/// volume's, the look at the sounds, a sound started to fade in.
static HOOKS: Mutex<Vec<(u32, hook::Switch)>> = Mutex::new(Vec::new());

fn kept<R>(f: impl FnOnce(&mut Kept) -> R) -> R {
    f(&mut KEPT.lock().unwrap())
}

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

fn switch(at: u32, on: bool) {
    HOOKS.lock().unwrap().iter().filter(|h| h.0 == at).for_each(|h| hook::set_switch(&h.1, on));
}

/// The hooks on as what's kept needs them.
fn switches() {
    let (volume, absolute, pause) = kept(|k| (k.volume.is_some(), k.absolute || !k.heard.is_empty(), k.pause));
    switch(PLAY_THEMATIC, volume);
    switch(SET_VOLUME, absolute);
    switch(TICK, pause);
    if !pause {
        mss32::HELD.store(0, Ordering::Relaxed);
    }
}

// A sound's texts.

fn sound(c: &mut Call) -> Option<(u32, u32)> {
    let handle = c.arg(0);
    let s = hook::call_fast(c.cpu, SOUND_OF, handle, 0, &[]);
    (s != 0).then(|| (rd(s + NUMBERS), rd(s + NUMBERS + 4)))
}

/// A script's string as it's written: a `TRIGSTR_` one is a key too, looked
/// up when it's shown.
fn as_given(string: u32) -> String {
    let body = if string == 0 { 0 } else { rd(string + STRING_BODY) };
    let at = if body == 0 { 0 } else { rd(body + BODY_CHARS) };
    if at == 0 { String::new() } else { unsafe { mem::read_text(at) } }
}

fn set_text<const W: usize>(c: &mut Call) -> u64 {
    let Some(id) = sound(c) else { return 0 };
    let s = c.arg(1);
    let text = as_given(s);
    kept(|k| k.texts.entry(id).or_default()[W] = Some(text));
    1
}

fn get_text<const W: usize>(c: &mut Call) -> u64 {
    let text = sound(c).and_then(|id| kept(|k| k.texts.get(&id)?[W].clone()));
    super::frames::give_string(c.cpu, &text.unwrap_or_default())
}

fn start(c: &mut Call) -> u64 {
    let (handle, fade) = (c.arg(0), c.arg(1) != 0);
    switch(START, fade);
    c.cpu.call(N_START, &[handle]);
    switch(START, false);
    0
}

/// (On only within [`start`].)
fn on_start(c: &mut Call, original: u32) -> u32 {
    let playing = c.ecx;
    hook::call_fast(c.cpu, original, playing, 1, &[])
}

// The thematic music.

/// The music there is given what's kept.
fn turn(cpu: &mut dyn Cpu) {
    let playing = rd(THEMATIC);
    let (volume, absolute) = kept(|k| (k.volume, k.absolute));
    let Some(volume) = volume.filter(|_| playing != 0) else { return };
    let engine = rd(playing + ENGINE);
    if engine != 0 {
        kept(|k| if absolute { k.heard.insert(engine, unsafe { mem::read_cstr(engine + FILE) }) } else { k.heard.remove(&engine) });
        hook::call_fast(cpu, SET_PLAYING, playing, volume, &[0, u32::MAX]);
    }
}

fn set_volume(c: &mut Call, absolute: bool) -> u64 {
    let volume = (c.arg(0) as i32).clamp(0, LOUDEST) as u32;
    kept(|k| (k.volume, k.absolute) = (Some(volume), absolute));
    switches();
    turn(c.cpu);
    0
}

fn music_volume(c: &mut Call) -> u64 {
    set_volume(c, false)
}

fn music_absolute(c: &mut Call) -> u64 {
    set_volume(c, true)
}

fn on_play(c: &mut Call, original: u32) -> u32 {
    let (file, from) = (c.ecx, c.edx);
    let r = hook::call_fast(c.cpu, original, file, from, &[]);
    turn(c.cpu);
    r
}

/// The absolute one's: its channel's volume is the player's option alone.
fn on_volume(c: &mut Call, original: u32) -> u32 {
    let (engine, args) = (c.ecx, [c.arg(0), c.arg(1), c.arg(2)]);
    let channel = rd(engine + CHANNEL);
    let absolute = channel == MUSIC && kept(|k| k.heard.get(&engine).is_some_and(|f| *f == unsafe { mem::read_cstr(engine + FILE) }));
    let at = rd(CHANNELS) + MUSIC * 20 + CHANNEL_VOLUME;
    let was = rd(at);
    if absolute {
        wr(at, rd(OPTIONS + MUSIC * 4));
    }
    let r = hook::call_fast(c.cpu, original, engine, 0, &args);
    if absolute {
        wr(at, was);
    }
    r
}

fn pause_unfocused(c: &mut Call) -> u64 {
    let pause = c.arg(0) != 0;
    kept(|k| k.pause = pause);
    switches();
    0
}

/// The mixer told which one is held while the window is in the background.
fn on_tick(c: &mut Call, original: u32) -> u32 {
    let r = hook::call_fast(c.cpu, original, 0, 0, &[]);
    let playing = rd(THEMATIC);
    let engine = if playing == 0 { 0 } else { rd(playing + ENGINE) };
    let voice = if engine == 0 { 0 } else { Some(rd(engine + STREAM)).filter(|s| *s != 0).unwrap_or_else(|| rd(engine + SAMPLE)) };
    mss32::HELD.store(voice, Ordering::Relaxed);
    r
}

// The volume groups.

fn on_group(c: &mut Call, original: u32) -> u32 {
    let (group, time, volume) = (c.ecx, c.edx, c.arg(0));
    if group < GROUPS {
        return hook::call_fast(c.cpu, original, group, time, &[volume]);
    }
    // (None of the game's channels is of these: nothing to be heard.)
    kept(|k| k.groups.get_mut((group - GROUPS) as usize).map(|g| *g = f32::from_bits(volume)));
    0
}

fn on_groups_reset(c: &mut Call, original: u32) -> u32 {
    kept(|k| k.groups = [1.0; NEW_GROUPS]);
    hook::call_fast(c.cpu, original, 0, 0, &[])
}

type Around = fn(&mut Call, u32) -> u32;

/// The hooks: how many bytes of arguments, whether always on.
const AROUND: &[(u32, u16, Around, bool)] = &[
    (SET_GROUP, 4, on_group, true),
    (RESET_GROUPS, 0, on_groups_reset, true),
    (PLAY_THEMATIC, 0, on_play, false),
    (SET_VOLUME, 12, on_volume, false),
    (TICK, 0, on_tick, false),
    (START, 0, on_start, false),
];

pub fn install(cpu: &mut dyn Cpu) {
    for &(at, pop, f, on) in AROUND {
        let original = std::sync::Arc::new(AtomicU32::new(0));
        let o = original.clone();
        let handler: crate::cpu::Handler = std::sync::Arc::new(move |c: &mut Call| f(c, o.load(Ordering::Relaxed)) as u64);
        match hook::switchable(cpu, at, pop, handler, on) {
            Ok(sw) => {
                original.store(sw.original, Ordering::Relaxed);
                HOOKS.lock().unwrap().push((at, sw));
            }
            Err(e) => log::error!("sounds: the hook at {at:#x}: {e}"),
        }
    }
}

/// Nothing of the last game's carried into the next.
pub fn forget() {
    kept(|k| *k = Kept::NONE);
    switches();
}

pub fn save(w: &mut Vec<u8>) {
    use jass_vm::vm::saved;
    kept(|k| {
        saved::u32(w, k.texts.len() as u32);
        for (id, texts) in &k.texts {
            saved::u32(w, id.0);
            saved::u32(w, id.1);
            for t in texts {
                saved::u32(w, t.is_some() as u32);
                if let Some(t) = t {
                    saved::bytes(w, t.as_bytes());
                }
            }
        }
        saved::u32(w, k.volume.unwrap_or(u32::MAX));
        saved::u32(w, k.absolute as u32);
        saved::u32(w, k.pause as u32);
        k.groups.iter().for_each(|g| saved::u32(w, g.to_bits()));
    })
}

pub fn load(cpu: &mut dyn Cpu, r: &mut jass_vm::vm::saved::Reader) -> Result<(), String> {
    forget();
    let mut n = Kept::NONE;
    for _ in 0..r.u32()? {
        let id = (r.u32()?, r.u32()?);
        let mut texts: [Option<String>; TEXTS] = Default::default();
        for t in &mut texts {
            if r.u32()? != 0 {
                *t = Some(String::from_utf8_lossy(r.bytes()?).into_owned());
            }
        }
        n.texts.insert(id, texts);
    }
    n.volume = Some(r.u32()?).filter(|v| *v <= LOUDEST as u32);
    n.absolute = r.u32()? != 0;
    n.pause = r.u32()? != 0;
    for g in &mut n.groups {
        *g = f32::from_bits(r.u32()?);
    }
    kept(|k| *k = n);
    switches();
    turn(cpu);
    Ok(())
}

pub const NATIVES: &[Native] = &[
    Native { name: "BlzPauseThematicMusicOnFocusLost", signature: "(B)V", handler: pause_unfocused },
    Native { name: "BlzSetThematicMusicAbsoluteVolume", signature: "(I)V", handler: music_absolute },
    Native { name: "GetDialogueSpeakerNameKey", signature: "(Hsound;)S", handler: get_text::<SPEAKER> },
    Native { name: "GetDialogueTextKey", signature: "(Hsound;)S", handler: get_text::<TEXT> },
    Native { name: "SetDialogueSpeakerNameKey", signature: "(Hsound;S)B", handler: set_text::<SPEAKER> },
    Native { name: "SetDialogueTextKey", signature: "(Hsound;S)B", handler: set_text::<TEXT> },
    Native { name: "SetSoundFacialAnimationGroupLabel", signature: "(Hsound;S)B", handler: set_text::<FACE_GROUP> },
    Native { name: "SetSoundFacialAnimationLabel", signature: "(Hsound;S)B", handler: set_text::<FACE> },
    Native { name: "SetSoundFacialAnimationSetFilepath", signature: "(Hsound;S)B", handler: set_text::<FACE_FILE> },
    Native { name: "SetThematicMusicVolume", signature: "(I)V", handler: music_volume },
    Native { name: "StartSoundEx", signature: "(Hsound;B)V", handler: start },
];
