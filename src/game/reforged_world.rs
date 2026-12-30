//! Reforged's natives of the terrain's fog, saving at a checkpoint, the rest
//! (docs/reforged-api.md).
//!
//! The fog: 1.26a's five values are the game's own (its fog object, that its
//! save keeps), each set by its own functions; what it has no place for (the
//! layer, the second fog, the styles past its three, the sky) is kept here,
//! saved, and drawn by our shaders (`d3d8::terrain_fog`). Drawing alone: a
//! player's own.
//!
//! A checkpoint is the game's `SaveGame` with its once-a-game mark lifted.
//! Which files are these natives' is written beside them (`LIST`): only
//! those, unchanged since, are ever deleted.
//!
//! What 1.26a has nothing for does nothing, said in the log once.

use crate::cpu::{Call, Cpu, Handler};
use crate::game::features::Native;
use crate::game::{features, frames, reforged_texts};
use crate::win::d3d8::terrain_fog::{self, Game, More};
use crate::win::{fs, heap};
use crate::{hook, mem};
use jass_vm::vm::saved;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

/// The interface (ECX 1: made if there's none; EDX 0), its world's frame,
/// that one's fog.
const INTERFACE: u32 = 0x6F30_0710;
const GAME_UI: u32 = 0x6FAB_4F80;
const WORLD: u32 = 0x3BC;
const FOG: u32 = 0x334;
/// A fog's values by their numbers (fastcall: the fog, which; the value, a
/// colour's address): a colour, a byte, a real; where they're kept.
const COLOR: u32 = 0;
const STYLE: u32 = 1;
const DENSITY: u32 = 2;
const START: u32 = 3;
const END: u32 = 4;
const SET_COLOR: u32 = 0x6F4E_82B0;
const SET_BYTE: u32 = 0x6F4E_8370;
const SET_REAL: u32 = 0x6F4E_8380;
const VALUES: u32 = 0x10;
const VALUE: u32 = 0x1C;
/// 1.26a's natives of it.
const SET_FOG: u32 = 0x6F3B_81B0;
const RESET_FOG: u32 = 0x6F3B_3860;

/// Whether what's of a pathing type is off at a place (fastcall: x's and y's
/// addresses; the type's bit, a unit left out): the ground, and buildings,
/// units, destructables there. `IsTerrainPathable` asks the ground alone.
const PATHING_OFF: u32 = 0x6F46_8F60;

/// 1.26a's `SaveGame`; the script's game, its mark that it was called; a
/// game of one, not a replay; a save's path (fastcall: the name, where to;
/// its size, 0, 0, whether it's to be there).
const SAVE_GAME: u32 = 0x6F3B_BEE0;
const GAME: u32 = 0x6FAB_65F4;
const SAVED: u32 = 0x3E4;
const MAY_SAVE: u32 = 0x6F3B_28C0;
const SAVE_PATH: u32 = 0x6F3B_BC70;
const LONGEST: u32 = 0x104;
/// 1.26a's natives the words on the screen are by.
const LOCAL_PLAYER: u32 = 0x6F3B_BB60;
const SHOW_TEXT: u32 = 0x6F3C_B900;
/// A text of the interface's (fastcall: its name, where to; its size).
const LOCALIZED: u32 = 0x6F5C_9650;

/// Reforged's `bj_MAX_CHECKPOINTS`.
const CHECKPOINTS: u32 = 5;
/// The list of a folder's checkpoints, the oldest first.
const LIST: &str = "checkpoints.txt";

#[derive(Clone, Copy, Debug, PartialEq)]
struct Kept {
    fog: More,
    checkpoints: u32,
    /// How many point lights at least are to cast shadows.
    lamps: u32,
}

impl Kept {
    const NEW: Self = Self { fog: More { style: 0, height: [0.0; 2], linear: [0.0; 2], most: 0.0, sky: false }, checkpoints: CHECKPOINTS, lamps: 0 };
}

static KEPT: Mutex<Kept> = Mutex::new(Kept::NEW);

fn kept<R>(f: impl FnOnce(&mut Kept) -> R) -> R {
    f(&mut KEPT.lock().unwrap())
}

fn rd(at: u32) -> u32 {
    if at < 0x1_0000 || !mem::readable(at, 4) { 0 } else { unsafe { mem::read_u32(at) } }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

/// A real argument; 0 for none.
fn real(c: &Call, n: u32) -> f32 {
    Some(f32::from_bits(rd(c.arg(n)))).filter(|v| v.is_finite()).unwrap_or(0.0)
}

// The fog.

fn fog_of(ui: u32) -> Option<u32> {
    Some(rd(rd(ui + WORLD) + FOG)).filter(|f| ui != 0 && *f != 0)
}

/// The fog's object, the interface made if there's none yet.
fn fog(cpu: &mut dyn Cpu) -> Option<u32> {
    let ui = hook::call_fast(cpu, INTERFACE, 1, 0, &[]);
    fog_of(ui)
}

/// The game's own values, as they're now.
pub fn game_fog() -> Option<Game> {
    let fog = fog_of(rd(GAME_UI))?;
    let v = |which: u32| rd(rd(rd(fog + VALUES) + 4 * which) + VALUE);
    let f = |which| f32::from_bits(v(which));
    Some(Game { style: v(STYLE) & 0xFF, start: f(START), end: f(END), density: f(DENSITY), color: v(COLOR) })
}

fn change(f: impl FnOnce(&mut More)) {
    let more = kept(|k| {
        f(&mut k.fog);
        k.fog
    });
    terrain_fog::set(more);
}

fn put_real(cpu: &mut dyn Cpu, which: u32, v: f32) {
    if let Some(fog) = fog(cpu) {
        hook::call_fast(cpu, SET_REAL, fog, which, &[v.to_bits()]);
    }
}

fn put_style(cpu: &mut dyn Cpu, style: u32) {
    if style > terrain_fog::LAST {
        return;
    }
    let ours = style >= terrain_fog::LAYER;
    if let Some(fog) = fog(cpu) {
        hook::call_fast(cpu, SET_BYTE, fog, STYLE, &[if ours { terrain_fog::STYLE_FOR_GAME } else { style }]);
    }
    change(|m| m.style = if ours { style } else { 0 });
}

fn put_color(cpu: &mut dyn Cpu, rgb: [f32; 3]) {
    if let Some(fog) = fog(cpu) {
        let color = rgb.iter().fold(0xFF, |c: u32, v| c << 8 | (v.clamp(0.0, 1.0) * 255.0).round() as u32);
        let at = heap::alloc(4);
        wr(at, color);
        hook::call_fast(cpu, SET_COLOR, fog, COLOR, &[at]);
        heap::free(at);
    }
}

fn set_style(c: &mut Call) -> u64 {
    let style = c.arg(0);
    put_style(c.cpu, style);
    0
}

fn set_start(c: &mut Call) -> u64 {
    let v = real(c, 0);
    put_real(c.cpu, START, v);
    0
}

fn set_end(c: &mut Call) -> u64 {
    let v = real(c, 0);
    put_real(c.cpu, END, v);
    0
}

fn set_density(c: &mut Call) -> u64 {
    let v = real(c, 0).max(0.0);
    put_real(c.cpu, DENSITY, v);
    0
}

fn set_color(c: &mut Call) -> u64 {
    let rgb = [real(c, 0), real(c, 1), real(c, 2)];
    put_color(c.cpu, rgb);
    0
}

fn set_height_start(c: &mut Call) -> u64 {
    let v = real(c, 0);
    change(|m| m.height[0] = v);
    0
}

fn set_height_end(c: &mut Call) -> u64 {
    let v = real(c, 0);
    change(|m| m.height[1] = v);
    0
}

fn set_linear_start(c: &mut Call) -> u64 {
    let v = real(c, 0);
    change(|m| m.linear[0] = v);
    0
}

fn set_linear_end(c: &mut Call) -> u64 {
    let v = real(c, 0);
    change(|m| m.linear[1] = v);
    0
}

fn set_most(c: &mut Call) -> u64 {
    let v = real(c, 0).clamp(0.0, 1.0);
    change(|m| m.most = v);
    0
}

fn set_over_sky(c: &mut Call) -> u64 {
    let on = c.arg(0) != 0;
    change(|m| m.sky = on);
    0
}

fn set_all(c: &mut Call) -> u64 {
    let style = c.arg(0);
    let v: [f32; 11] = std::array::from_fn(|n| if n == 0 { 0.0 } else { real(c, n as u32) });
    put_style(c.cpu, style);
    for (which, v) in [(START, v[1]), (END, v[2]), (DENSITY, v[3].max(0.0))] {
        put_real(c.cpu, which, v);
    }
    put_color(c.cpu, [v[8], v[9], v[10]]);
    change(|m| {
        m.height = [v[4], v[5]];
        m.linear = [v[6], v[7]];
    });
    0
}

/// 1.26a's `SetTerrainFogEx`: Reforged's styles by it too, in a map built
/// for jvm.
fn on_set(c: &mut Call, original: u32) -> u32 {
    let mut args: [u32; 7] = std::array::from_fn(|n| c.arg(n as u32));
    let ours = (terrain_fog::LAYER..=terrain_fog::LAST).contains(&args[0]) && features::program().is_some();
    if kept(|k| k.fog.style) != 0 || ours {
        change(|m| m.style = if ours { args[0] } else { 0 });
    }
    if ours {
        args[0] = terrain_fog::STYLE_FOR_GAME;
    }
    c.cpu.call(original, &args)
}

/// 1.26a's `ResetTerrainFog`: nothing of ours left.
fn on_reset(c: &mut Call, original: u32) -> u32 {
    change(|m| *m = Kept::NEW.fog);
    c.cpu.call(original, &[])
}

// Pathing.

fn pathing_off(c: &mut Call) -> u64 {
    // (As the game's: every type for 0, none past the last, that's on
    // wherever there's a cell.)
    let bits = match c.arg(2) {
        0 => 0xFF,
        n @ 1..=7 => 1 << n,
        _ => 0,
    };
    let (x, y) = (c.arg(0), c.arg(1));
    hook::call_fast(c.cpu, PATHING_OFF, x, y, &[bits, 0]) as u64
}

// Checkpoints.

/// A file of the list: its name, its size and when it was written.
#[derive(Clone, Debug, PartialEq)]
struct Made {
    name: String,
    size: u64,
    at: u128,
}

impl Made {
    fn of(folder: &Path, name: &str) -> Option<Self> {
        let m = std::fs::symlink_metadata(folder.join(name)).ok().filter(|m| m.is_file())?;
        let at = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
        Some(Self { name: name.to_string(), size: m.len(), at })
    }

    /// The list's line; a name that's a save's in this folder alone.
    fn read(line: &str) -> Option<Self> {
        let mut p = line.splitn(3, ' ');
        let (size, at, name) = (p.next()?.parse().ok()?, p.next()?.parse().ok()?, p.next()?);
        let plain = !name.contains(['/', '\\', ':']) && name.to_ascii_lowercase().ends_with(".w3z");
        plain.then(|| Self { name: name.to_string(), size, at })
    }
}

/// A checkpoint just written put in its folder's list, the oldest past
/// `most` deleted: those that are still as they were written.
fn note(folder: &Path, name: &str, most: usize) {
    let list = folder.join(LIST);
    let text = std::fs::read_to_string(&list).unwrap_or_default();
    let mut all: Vec<Made> = text.lines().filter_map(Made::read).filter(|m| !m.name.eq_ignore_ascii_case(name) && Made::of(folder, &m.name).as_ref() == Some(m)).collect();
    all.extend(Made::of(folder, name));
    while all.len() > most.max(1) {
        let old = all.remove(0);
        match std::fs::remove_file(folder.join(&old.name)) {
            Ok(()) => log::info!("checkpoint {}: deleted, past the {most} kept", old.name),
            Err(e) => log::warn!("checkpoint {}: not deleted: {e}", old.name),
        }
    }
    let text: String = all.iter().map(|m| format!("{} {} {}\n", m.size, m.at, m.name)).collect();
    if let Err(e) = std::fs::write(&list, text) {
        log::warn!("the list of checkpoints: {e}");
    }
}

/// A string's object as a native of the game's takes it, for one call: its
/// node at +8, the characters at the node's +0x1C.
fn with_string<R>(cpu: &mut dyn Cpu, text: &[u8], f: impl FnOnce(&mut dyn Cpu, u32) -> R) -> R {
    let (chars, object) = (frames::guest_cstr(text), heap::alloc(0x30));
    (0..12).for_each(|n| wr(object + 4 * n, 0));
    wr(object + 8, object + 0x10);
    wr(object + 0x10 + 0x1C, chars);
    let r = f(cpu, object);
    heap::free(object);
    heap::free(chars);
    r
}

/// The game's "Saving Game..." among its messages.
fn say_saving(cpu: &mut dyn Cpu) {
    let (key, to) = (frames::guest_cstr("SAVING_GAME"), heap::alloc(0x200));
    wr(to, 0);
    hook::call_fast(cpu, LOCALIZED, key, to, &[0x200]);
    let text = unsafe { mem::read_bytes(to) };
    heap::free(key);
    heap::free(to);
    if text.is_empty() {
        return;
    }
    let player = cpu.call(LOCAL_PLAYER, &[]);
    let zero = heap::alloc(4);
    wr(zero, 0);
    with_string(cpu, &text, |cpu, text| cpu.call(SHOW_TEXT, &[player, zero, zero, text]));
    heap::free(zero);
}

fn checkpoint(c: &mut Call) -> u64 {
    let (id, show) = (c.arg(0), c.arg(1) != 0);
    // (A game of one, not a replay: as `SaveGame`.)
    if id == 0 || rd(GAME) == 0 || c.cpu.call(MAY_SAVE, &[]) == 0 {
        return 0;
    }
    let mut name = frames::bytes(c.cpu, id);
    if name.is_empty() {
        return 0;
    }
    if !name.to_ascii_lowercase().ends_with(b".w3z") {
        name.extend_from_slice(b".w3z");
    }
    let (from, to) = (frames::guest_cstr(&name), heap::alloc(LONGEST));
    wr(to, 0);
    let ok = hook::call_fast(c.cpu, SAVE_PATH, from, to, &[LONGEST, 0, 0, 0]) != 0;
    let path = String::from_utf8_lossy(&unsafe { mem::read_bytes(to) }).into_owned();
    heap::free(from);
    heap::free(to);
    let file = Some(path).filter(|p| ok && !p.is_empty()).and_then(|p| fs::to_write(&p));
    let Some((folder, file_name)) = file.as_ref().and_then(|f| Some((f.parent()?, f.file_name()?.to_str()?))) else {
        log::warn!("SaveGameCheckpoint: {:?}: no name of a save", String::from_utf8_lossy(&name));
        return 0;
    };
    if show {
        say_saving(c.cpu);
    }
    let before = Made::of(folder, file_name);
    // (The mark's as it was after: `SaveGame` itself still saves once.)
    let mark = rd(GAME) + SAVED;
    let was = rd(mark);
    wr(mark, 0);
    with_string(c.cpu, &name, |cpu, name| cpu.call(SAVE_GAME, &[name]));
    wr(mark, was);
    let now = Made::of(folder, file_name);
    if now.is_none() || now == before {
        log::warn!("SaveGameCheckpoint: {file_name}: not written");
        return 0;
    }
    note(folder, file_name, kept(|k| k.checkpoints) as usize);
    0
}

fn max_checkpoints(c: &mut Call) -> u64 {
    let most = (c.arg(0) as i32).max(1) as u32;
    kept(|k| k.checkpoints = most);
    0
}

// The rest.

fn parse_tags(c: &mut Call) -> u64 {
    let id = c.arg(0);
    if id == 0 {
        return 0;
    }
    let text = frames::bytes(c.cpu, id);
    let out = reforged_texts::worked_out(c.cpu, &text);
    frames::give_string(c.cpu, out)
}

fn set_lamps(c: &mut Call) -> u64 {
    let least = (c.arg(0) as i32).max(0) as u32;
    kept(|k| k.lamps = least);
    0
}

fn lamps(_: &mut Call) -> u64 {
    kept(|k| k.lamps) as u64
}

fn nothing(_: &mut Call) -> u64 {
    static SAID: std::sync::Once = std::sync::Once::new();
    SAID.call_once(|| log::info!("a native of Reforged's that does nothing here was called (docs/extensions.md, \"The fog, checkpoints, the rest\")"));
    0
}

/// Nothing of the last game's carried into the next.
pub fn forget() {
    kept(|k| *k = Kept::NEW);
    terrain_fog::set(Kept::NEW.fog);
}

pub fn install(cpu: &mut dyn Cpu) {
    for (at, f) in [(SET_FOG, on_set as fn(&mut Call, u32) -> u32), (RESET_FOG, on_reset)] {
        let original = Arc::new(AtomicU32::new(0));
        let o = original.clone();
        let handler: Handler = Arc::new(move |c: &mut Call| f(c, o.load(Ordering::Relaxed)) as u64);
        match hook::switchable(cpu, at, 0, handler, true) {
            Ok(s) => original.store(s.original, Ordering::Relaxed),
            Err(e) => log::error!("the fog's native at {at:#x}: {e}"),
        }
    }
}

pub fn save(w: &mut Vec<u8>) {
    let Kept { fog: f, checkpoints, lamps } = kept(|k| *k);
    for v in [f.style, f.height[0].to_bits(), f.height[1].to_bits(), f.linear[0].to_bits(), f.linear[1].to_bits(), f.most.to_bits(), f.sky as u32, checkpoints, lamps] {
        saved::u32(w, v);
    }
}

pub fn load(_cpu: &mut dyn Cpu, r: &mut saved::Reader) -> Result<(), String> {
    forget();
    let mut v = [0; 9];
    for v in &mut v {
        *v = r.u32()?;
    }
    let f = f32::from_bits;
    let fog = More { style: v[0], height: [f(v[1]), f(v[2])], linear: [f(v[3]), f(v[4])], most: f(v[5]), sky: v[6] != 0 };
    kept(|k| *k = Kept { fog, checkpoints: v[7], lamps: v[8] });
    terrain_fog::set(fog);
    Ok(())
}

pub const NATIVES: &[Native] = &[
    Native { name: "BlzSetTerrainFogStyle", signature: "(Hfogstyle;)V", handler: set_style },
    Native { name: "BlzSetTerrainFogZStart", signature: "(R)V", handler: set_start },
    Native { name: "BlzSetTerrainFogZEnd", signature: "(R)V", handler: set_end },
    Native { name: "BlzSetTerrainFogDensity", signature: "(R)V", handler: set_density },
    Native { name: "BlzSetTerrainFogColor", signature: "(RRR)V", handler: set_color },
    Native { name: "BlzSetTerrainFogHeightStart", signature: "(R)V", handler: set_height_start },
    Native { name: "BlzSetTerrainFogHeightEnd", signature: "(R)V", handler: set_height_end },
    Native { name: "BlzSetTerrainFogLinearStart", signature: "(R)V", handler: set_linear_start },
    Native { name: "BlzSetTerrainFogLinearEnd", signature: "(R)V", handler: set_linear_end },
    Native { name: "BlzSetTerrainFogMaxLinearDensity", signature: "(R)V", handler: set_most },
    Native { name: "BlzSetTerrainFogDrawOverSky", signature: "(B)V", handler: set_over_sky },
    Native { name: "SetTerrainFogExV", signature: "(IRRRRRRRRRR)V", handler: set_all },
    Native { name: "BlzIsTerrainPathableEx", signature: "(RRHpathingtype;)B", handler: pathing_off },
    Native { name: "SaveGameCheckpoint", signature: "(SB)V", handler: checkpoint },
    Native { name: "SetMaxCheckpointSaves", signature: "(I)V", handler: max_checkpoints },
    Native { name: "ParseTags", signature: "(S)S", handler: parse_tags },
    Native { name: "BlzSetMinShadowCastingPointLightCount", signature: "(I)V", handler: set_lamps },
    Native { name: "BlzGetMinShadowCastingPointLightCount", signature: "()I", handler: lamps },
    Native { name: "SetEnemyStartLocPrio", signature: "(IIIHstartlocprio;)V", handler: nothing },
    Native { name: "SetEnemyStartLocPrioCount", signature: "(II)V", handler: nothing },
    Native { name: "SetCinematicAudio", signature: "(B)V", handler: nothing },
    Native { name: "BlzSetCinematicEnabledDE", signature: "(B)V", handler: nothing },
    Native { name: "BlzResetUnitTalents", signature: "(Hunit;)V", handler: nothing },
    Native { name: "BlzStartRecording", signature: "(I)V", handler: nothing },
    Native { name: "BlzEndRecording", signature: "()V", handler: nothing },
    Native { name: "AutomationSetTestType", signature: "(S)V", handler: nothing },
    Native { name: "AutomationTestStart", signature: "(S)V", handler: nothing },
    Native { name: "AutomationTestEnd", signature: "()V", handler: nothing },
    Native { name: "AutomationTestingFinished", signature: "()V", handler: nothing },
];

#[cfg(test)]
#[path = "reforged_world.test.rs"]
mod tests;
