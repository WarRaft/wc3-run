//! UjAPI's natives of how a unit's shown and to whom: its portrait, its
//! images on the ground (circles, shadows, the splat under a building), its
//! standing by the slope, its being ghosted, revealed, hidden from a
//! player, not detected, not to be selected or aimed at; what it's given
//! by its attributes and items; what's under the mouse (docs/ujapi.md).
//! What the game has no place for (whom a unit's revealed to, hidden from,
//! detected by; portraits) is kept here by the unit's number and goes with
//! a save. A null unit or one removed: 0, nothing.
//!
//! Where ours isn't UjAPI's: a unit's revealed to the players of the mask
//! (its: falls), hidden from one and not detected by one (its: nothing
//! seen); a ghost ended is the one the script began, not the unit's own; a
//! bonus as an integer is the number (its: the real's bits).

use crate::cpu::{Call, Cpu};
use crate::game::features::Native;
use crate::hook::Switch;
use crate::{hook, mem};
use jass_vm::vm::saved;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};

use super::handlelists::{DESTRUCTABLE, ITEM, UNIT, WIDGET, handle, is_a, object};
use super::reforged_abilities::{agent, id_of, with_word};
use super::reforged_interface::{GAME_UI, PORTRAIT, WORLD};
use super::reforged_unit_fields as fields;
use super::reforged_units::unit;
use super::{frames, unit_ways};

type Id = (u32, u32);

const TYPE: u32 = 0x30;
/// A widget's bits: it may be selected.
const BITS: u32 = 0x20;
const SELECTABLE: u32 = 2;

/// Its images on the ground, -1 none: the circle before it's selected, the
/// selected one's, an ally's; its shadow (-2: a building's, of the ground's
/// own), the one on water, what's seen of it behind something.
const IMAGES: [u32; 6] = [0x44, 0x48, 0x278, 0x25C, 0x260, 0x274];
const NONE: u32 = u32::MAX;
const IMAGE_OFF: u32 = 0x6F00_D970;
/// The splat under it, and off (fastcall: the unit).
const SPLAT: u32 = 0x2D0;
const SPLAT_OFF: u32 = 0x6F28_59F0;

/// How many times it's been made invisible; once more, once less (thiscall:
/// the unit; how long it fades, a real's place); its transparency by it.
const GHOSTS: u32 = 0x114;
const GHOST: u32 = 0x6F28_D7D0;
const NO_GHOST: u32 = 0x6F28_D9C0;
const FADE: u32 = 0x6F28_4830;

/// Who sees by a unit (thiscall: the unit; the player); whether it's seen by
/// a player (the player, how, by what), by this machine's; whether a
/// player's detectors reach it (the player; which kinds), who all do (which).
const SHARES: u32 = 0x6F26_F9E0;
const SEEN: u32 = 0x6F28_5080;
const DRAWN: u32 = 0x6F28_5110;
const DETECTED: u32 = 0x6F27_A320;
const DETECTORS: u32 = 0x6F27_A380;
/// A player by its handle (fastcall), its number.
const PLAYER_OF: u32 = 0x6F3B_D4D0;
const PLAYER_NUMBER: u32 = 0x30;
/// This machine's player, in the game.
const GAME: u32 = 0x6FAB_65F4;
const LOCAL: u32 = 0x28;

/// A type's portrait (fastcall: the type), the portrait's unit (thiscall:
/// the frame; the unit, whether anew).
const PORTRAIT_OF: u32 = 0x6F32_CFF0;
const SHOW: u32 = 0x6F36_25F0;
const SHOWN: u32 = 0x238;

/// What's under the mouse in the world's frame.
const UNDER: u32 = 0x244;

/// UjAPI's numbers of what's added (`BONUS_ATTRIBUTE_*`), those it gives,
/// and their places in the game's record of it: the damage, the attack's
/// speed, the armour, the walk's speed, the life, the mana.
const ADDED: [(u32, u32); 6] = [(1, unit_ways::R_DAMAGE), (3, 0x1C), (4, unit_ways::R_ARMOUR), (5, 0x28), (7, 0x30), (8, 0x34)];

/// What's kept of one unit: players' bits.
#[derive(Clone, Debug, Default, PartialEq)]
struct Look {
    revealed: u32,
    hidden: u32,
    undetected: u32,
    immune: bool,
    ghost: bool,
    /// What it was aimed at as.
    aimed: Option<u32>,
    /// Not by the slope: what it had of its own of it.
    level: Option<[Option<u32>; 2]>,
    portrait: String,
}

static LOOKS: Mutex<BTreeMap<Id, Look>> = Mutex::new(BTreeMap::new());
/// Whose portrait's being put.
static SHOWING: Mutex<Option<Id>> = Mutex::new(None);

struct Hooks {
    shares: Switch,
    seen: Switch,
    drawn: Switch,
    detected: Switch,
    detectors: Switch,
    portrait: Switch,
    show: Switch,
}
static HOOKS: OnceLock<Hooks> = OnceLock::new();

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

fn look<R>(u: u32, f: impl FnOnce(&Look) -> R) -> R {
    let looks = LOOKS.lock().unwrap();
    f(looks.get(&id_of(u)).unwrap_or(&Look::default()))
}

fn change<R>(u: u32, f: impl FnOnce(&mut Look) -> R) -> R {
    let id = id_of(u);
    let r = {
        let mut looks = LOOKS.lock().unwrap();
        let l = looks.entry(id).or_default();
        let r = f(l);
        if *l == Look::default() {
            looks.remove(&id);
        }
        r
    };
    watch();
    r
}

/// The hooks there's something for.
fn watch() {
    let Some(h) = HOOKS.get() else { return };
    let looks = LOOKS.lock().unwrap();
    let any = |f: fn(&Look) -> bool| looks.values().any(f);
    let (revealed, hidden, undetected, portrait) = (any(|l| l.revealed != 0), any(|l| l.hidden != 0), any(|l| l.undetected != 0 || l.immune), any(|l| !l.portrait.is_empty()));
    let all = [(&h.shares, revealed), (&h.seen, hidden), (&h.drawn, hidden), (&h.detected, undetected), (&h.detectors, undetected), (&h.portrait, portrait), (&h.show, portrait)];
    all.into_iter().for_each(|(s, on)| hook::set_switch(s, on));
}

// The game's questions.

fn on_shares(c: &mut Call) -> u64 {
    let (u, player) = (c.ecx, c.arg(0) & 0xFF);
    if look(u, |l| l.revealed) >> (player & 31) & 1 != 0 {
        return 1;
    }
    hook::call_fast(c.cpu, HOOKS.get().expect("hooked").shares.original, u, c.edx, &[player]) as u64
}

fn on_seen(c: &mut Call) -> u64 {
    let (u, args) = (c.ecx, [c.arg(0), c.arg(1), c.arg(2)]);
    if look(u, |l| l.hidden) >> (args[0] & 31) & 1 != 0 {
        return 0;
    }
    hook::call_fast(c.cpu, HOOKS.get().expect("hooked").seen.original, u, c.edx, &args) as u64
}

fn on_drawn(c: &mut Call) -> u64 {
    let (u, args) = (c.ecx, [c.arg(0), c.arg(1)]);
    let game = rd(GAME);
    if game != 0 && look(u, |l| l.hidden) >> (rd(game + LOCAL) & 31) & 1 != 0 {
        return 0;
    }
    hook::call_fast(c.cpu, HOOKS.get().expect("hooked").drawn.original, u, c.edx, &args) as u64
}

/// The players whose detectors don't reach it.
fn undetected(u: u32) -> u32 {
    look(u, |l| if l.immune { u32::MAX } else { l.undetected })
}

fn on_detected(c: &mut Call) -> u64 {
    let (u, args) = (c.ecx, [c.arg(0), c.arg(1)]);
    if undetected(u) >> (args[0] & 31) & 1 != 0 {
        return 0;
    }
    hook::call_fast(c.cpu, HOOKS.get().expect("hooked").detected.original, u, c.edx, &args) as u64
}

fn on_detectors(c: &mut Call) -> u64 {
    let (u, which) = (c.ecx, c.arg(0));
    let all = hook::call_fast(c.cpu, HOOKS.get().expect("hooked").detectors.original, u, c.edx, &[which]);
    (all & !undetected(u)) as u64
}

/// The portrait of the unit it's asked for, for as long as the game runs.
fn on_portrait(c: &mut Call) -> u64 {
    let showing = *SHOWING.lock().unwrap();
    let ours = showing.and_then(|id| LOOKS.lock().unwrap().get(&id).map(|l| l.portrait.clone())).filter(|p| !p.is_empty());
    if let Some(file) = ours {
        return super::type_fields::given(file.as_bytes()) as u64;
    }
    hook::call_fast(c.cpu, HOOKS.get().expect("hooked").portrait.original, c.ecx, c.edx, &[]) as u64
}

fn on_show(c: &mut Call) -> u64 {
    let args = [c.arg(0), c.arg(1)];
    *SHOWING.lock().unwrap() = (args[0] != 0).then(|| id_of(args[0]));
    let r = hook::call_fast(c.cpu, HOOKS.get().expect("hooked").show.original, c.ecx, c.edx, &args);
    *SHOWING.lock().unwrap() = None;
    r as u64
}

// Portraits.

/// A widget's by its handle, of a class.
fn of_class<const CLASS: u32>(c: &mut Call) -> Option<u32> {
    let h = c.arg(0);
    let o = object(c.cpu, h)?;
    is_a(c.cpu, o, CLASS).then_some(o)
}

fn portrait<const CLASS: u32>(c: &mut Call) -> u64 {
    let Some(w) = of_class::<CLASS>(c) else { return frames::give_string(c.cpu, "") };
    let ours = look(w, |l| l.portrait.clone());
    if !ours.is_empty() {
        return frames::give_string(c.cpu, ours);
    }
    // (A destructable's look isn't of these tables: it has none.)
    let file = if is_a(c.cpu, w, DESTRUCTABLE) { 0 } else { hook::call_fast(c.cpu, PORTRAIT_OF, rd(w + TYPE), 0, &[]) };
    let file = if file == 0 { Vec::new() } else { unsafe { mem::read_bytes(file) } };
    frames::give_string(c.cpu, file)
}

fn set_portrait<const CLASS: u32>(c: &mut Call) -> u64 {
    let Some(w) = of_class::<CLASS>(c) else { return 0 };
    let file = c.arg(1);
    let file = frames::text(c.cpu, file);
    change(w, |l| l.portrait = file);
    show_portrait(c.cpu, w);
    0
}

/// Put again if it's the one shown.
fn show_portrait(cpu: &mut dyn Cpu, w: u32) {
    let ui = if frames::no_ui() { 0 } else { rd(GAME_UI) };
    let shown = if ui == 0 { 0 } else { rd(ui + PORTRAIT) };
    if shown != 0 && rd(shown + SHOWN) == w {
        hook::call_fast(cpu, SHOW, shown, 0, &[w, 1]);
    }
}

// Images.

fn image(c: &mut Call) -> u64 {
    let i = c.arg(1) as usize;
    let Some(u) = unit(c) else { return NONE as u64 };
    IMAGES.get(i).map(|at| rd(u + at)).filter(|v| *v as i32 >= 0).unwrap_or(NONE) as u64
}

/// The one there was is removed; null (the first image's number: none can
/// be told from it) and what's below take it off.
fn set_image(c: &mut Call) -> u64 {
    let (i, to) = (c.arg(1) as usize, c.arg(2));
    let (Some(u), Some(at)) = (unit(c), IMAGES.get(i)) else { return 0 };
    let old = rd(u + at);
    if old == to {
        return 0;
    }
    if old as i32 >= 0 {
        hook::call_fast(c.cpu, IMAGE_OFF, old, 0, &[]);
    }
    wr(u + at, if to as i32 > 0 { to } else { NONE });
    0
}

fn splat(c: &mut Call) -> u64 {
    unit(c).map_or(NONE, |u| rd(u + SPLAT)) as u64
}

fn set_splat(c: &mut Call) -> u64 {
    let to = c.arg(1);
    let Some(u) = unit(c) else { return 0 };
    if rd(u + SPLAT) != to {
        hook::call_fast(c.cpu, SPLAT_OFF, u, 0, &[]);
        wr(u + SPLAT, if to as i32 > 0 { to } else { NONE });
    }
    0
}

// By the slope.

fn is_sloped(c: &mut Call) -> u64 {
    unit(c).is_some_and(|u| look(u, |l| l.level.is_none())) as u64
}

fn set_sloped(c: &mut Call) -> u64 {
    let on = c.arg(1) != 0;
    let Some(u) = unit(c) else { return 0 };
    let had = look(u, |l| l.level);
    if had.is_none() != on {
        let was = fields::level(u, on, had.unwrap_or_default());
        change(u, |l| l.level = (!on).then_some(was));
    }
    0
}

// Who sees it.

fn is_ghost(c: &mut Call) -> u64 {
    unit(c).is_some_and(|u| rd(u + GHOSTS) as i32 > 0) as u64
}

fn set_ghost(c: &mut Call) -> u64 {
    let (on, time) = (c.arg(1) != 0, rd(c.arg(2)));
    let time = if f32::from_bits(time) > 0.0 { time } else { 0 };
    if let Some(u) = unit(c).filter(|&u| look(u, |l| l.ghost) != on) {
        change(u, |l| l.ghost = on);
        with_word(time, |t| hook::call_fast(c.cpu, if on { GHOST } else { NO_GHOST }, u, 0, &[t]));
    }
    0
}

fn fade(c: &mut Call) -> u64 {
    if let Some(u) = unit(c) {
        hook::call_fast(c.cpu, FADE, u, 0, &[]);
    }
    0
}

fn revealed_to(c: &mut Call) -> u64 {
    unit(c).map_or(0, |u| look(u, |l| l.revealed)) as u64
}

fn is_revealed(c: &mut Call) -> u64 {
    (revealed_to(c) != 0) as u64
}

fn reveal(c: &mut Call) -> u64 {
    let to = c.arg(1);
    if let Some(u) = unit(c) {
        change(u, |l| l.revealed = to);
    }
    0
}

fn unreveal(c: &mut Call) -> u64 {
    if let Some(u) = unit(c) {
        change(u, |l| l.revealed = 0);
    }
    0
}

fn is_immune(c: &mut Call) -> u64 {
    unit(c).is_some_and(|u| look(u, |l| l.immune)) as u64
}

fn set_immune(c: &mut Call) -> u64 {
    let on = c.arg(1) != 0;
    if let Some(u) = unit(c) {
        change(u, |l| l.immune = on);
    }
    0
}

/// A player's bit put to what's not so.
fn by_player(c: &mut Call, of: fn(&mut Look) -> &mut u32) -> u64 {
    let (player, yes) = (c.arg(1), c.arg(2) != 0);
    let player = hook::call_fast(c.cpu, PLAYER_OF, player, 0, &[]);
    if let Some(u) = unit(c).filter(|_| player != 0) {
        let n = rd(player + PLAYER_NUMBER) & 31;
        change(u, |l| {
            let bits = of(l);
            *bits = *bits & !(1 << n) | (!yes as u32) << n;
        });
    }
    0
}

fn set_visible(c: &mut Call) -> u64 {
    by_player(c, |l| &mut l.hidden)
}

fn set_detectable(c: &mut Call) -> u64 {
    by_player(c, |l| &mut l.undetected)
}

fn set_selectable(c: &mut Call) -> u64 {
    let on = c.arg(1) != 0;
    if let Some(u) = unit(c) {
        wr(u + BITS, rd(u + BITS) & !SELECTABLE | if on { SELECTABLE } else { 0 });
    }
    0
}

/// Aimed at as nothing at all: no order, attack or spell takes it.
fn set_aimed(c: &mut Call) -> u64 {
    let on = c.arg(1) != 0;
    let Some(u) = unit(c) else { return 0 };
    let had = look(u, |l| l.aimed);
    if had.is_none() != on {
        let was = fields::aimed_as(c.cpu, u, Some(had.unwrap_or(0)));
        change(u, |l| l.aimed = (!on).then_some(was));
    }
    0
}

// What's added.

/// (By either weapon the same.)
fn added(c: &mut Call) -> f32 {
    let (which, fake, weapon) = (c.arg(1), c.arg(2) != 0, c.arg(3));
    let Some(u) = unit(c).filter(|_| !fake && weapon < 2) else { return 0.0 };
    let at = ADDED.iter().find(|a| a.0 == which).map(|a| a.1);
    at.map_or(0.0, |at| unit_ways::added(c.cpu, u, at))
}

fn added_real(c: &mut Call) -> u64 {
    added(c).to_bits() as u64
}

fn added_number(c: &mut Call) -> u64 {
    added(c) as i32 as u32 as u64
}

// Under the mouse.

fn under_mouse<const CLASS: u32>(c: &mut Call) -> u64 {
    let ui = if frames::no_ui() { 0 } else { rd(GAME_UI) };
    let world = if ui == 0 { 0 } else { rd(ui + WORLD) };
    let o = if world == 0 { 0 } else { rd(world + UNDER) };
    let there = o != 0 && agent(c.cpu, id_of(o)) == Some(o) && is_a(c.cpu, o, CLASS);
    handle(c.cpu, there.then_some(o))
}

// Handles' kinds.

fn to_unit(c: &mut Call) -> u64 {
    if of_class::<UNIT>(c).is_some() { c.arg(0) as u64 } else { 0 }
}

/// Of kinds that are numbers.
fn to_number(c: &mut Call) -> u64 {
    c.arg(0) as u64
}

pub fn install(cpu: &mut dyn Cpu) {
    let mut switch = |at: u32, pop: u16, f: fn(&mut Call) -> u64| hook::switchable(cpu, at, pop, Arc::new(f), false).map_err(|e| log::error!("unit looks: {at:#x}: {e}")).ok();
    let hooks = (|| {
        Some(Hooks {
            shares: switch(SHARES, 4, on_shares)?,
            seen: switch(SEEN, 12, on_seen)?,
            drawn: switch(DRAWN, 8, on_drawn)?,
            detected: switch(DETECTED, 8, on_detected)?,
            detectors: switch(DETECTORS, 4, on_detectors)?,
            portrait: switch(PORTRAIT_OF, 0, on_portrait)?,
            show: switch(SHOW, 8, on_show)?,
        })
    })();
    if let Some(h) = hooks {
        _ = HOOKS.set(h);
    }
}

pub fn forget() {
    LOOKS.lock().unwrap().clear();
    watch();
}

fn write(looks: &BTreeMap<Id, Look>, w: &mut Vec<u8>) {
    saved::u32(w, looks.len() as u32);
    for (id, l) in looks {
        [id.0, id.1, l.revealed, l.hidden, l.undetected, l.immune as u32, l.ghost as u32].into_iter().for_each(|v| saved::u32(w, v));
        let slope = l.level.unwrap_or_default();
        let maybe = [l.aimed, l.level.map(|_| 0), slope[0], slope[1]];
        maybe.into_iter().for_each(|v| [v.is_some() as u32, v.unwrap_or(0)].into_iter().for_each(|v| saved::u32(w, v)));
        saved::bytes(w, l.portrait.as_bytes());
    }
}

fn read(r: &mut saved::Reader) -> Result<BTreeMap<Id, Look>, String> {
    let mut looks = BTreeMap::new();
    for _ in 0..r.u32()? {
        let id = (r.u32()?, r.u32()?);
        let (revealed, hidden, undetected, immune, ghost) = (r.u32()?, r.u32()?, r.u32()?, r.u32()? != 0, r.u32()? != 0);
        let mut maybe = [None; 4];
        for m in &mut maybe {
            let (there, v) = (r.u32()? != 0, r.u32()?);
            *m = there.then_some(v);
        }
        let [aimed, level, pitch, roll] = maybe;
        let portrait = String::from_utf8_lossy(r.bytes()?).into_owned();
        looks.insert(id, Look { revealed, hidden, undetected, immune, ghost, aimed, level: level.map(|_| [pitch, roll]), portrait });
    }
    Ok(looks)
}

pub fn save(w: &mut Vec<u8>) {
    write(&LOOKS.lock().unwrap(), w);
}

pub fn load(cpu: &mut dyn Cpu, r: &mut saved::Reader) -> Result<(), String> {
    let mut looks = read(r)?;
    // (One removed before the save.)
    looks.retain(|id, _| agent(cpu, *id).is_some());
    *LOOKS.lock().unwrap() = looks;
    watch();
    Ok(())
}

pub const NATIVES: &[Native] = &[
    Native { name: "GetUnitPortrait", signature: "(Hunit;)S", handler: portrait::<UNIT> },
    Native { name: "SetUnitPortrait", signature: "(Hunit;S)V", handler: set_portrait::<UNIT> },
    Native { name: "GetItemPortrait", signature: "(Hitem;)S", handler: portrait::<ITEM> },
    Native { name: "SetItemPortrait", signature: "(Hitem;S)V", handler: set_portrait::<ITEM> },
    Native { name: "GetDestructablePortrait", signature: "(Hdestructable;)S", handler: portrait::<DESTRUCTABLE> },
    Native { name: "SetDestructablePortrait", signature: "(Hdestructable;S)V", handler: set_portrait::<DESTRUCTABLE> },
    Native { name: "GetWidgetPortrait", signature: "(Hwidget;)S", handler: portrait::<WIDGET> },
    Native { name: "SetWidgetPortrait", signature: "(Hwidget;S)V", handler: set_portrait::<WIDGET> },
    Native { name: "GetUnitImage", signature: "(Hunit;I)Himage;", handler: image },
    Native { name: "SetUnitImage", signature: "(Hunit;IHimage;)V", handler: set_image },
    Native { name: "GetUnitUbersplat", signature: "(Hunit;)Hubersplat;", handler: splat },
    Native { name: "SetUnitUbersplat", signature: "(Hunit;Hubersplat;)V", handler: set_splat },
    Native { name: "IsUnitAutoOrientationEnabled", signature: "(Hunit;)B", handler: is_sloped },
    Native { name: "UnitEnableAutoOrientation", signature: "(Hunit;B)V", handler: set_sloped },
    Native { name: "IsUnitGhosted", signature: "(Hunit;)B", handler: is_ghost },
    Native { name: "SetUnitGhosted", signature: "(Hunit;BR)V", handler: set_ghost },
    Native { name: "UpdateUnitInvisibilityAlpha", signature: "(Hunit;)V", handler: fade },
    Native { name: "IsUnitRevealed", signature: "(Hunit;)B", handler: is_revealed },
    Native { name: "GetUnitRevealedTo", signature: "(Hunit;)I", handler: revealed_to },
    Native { name: "RevealUnit", signature: "(Hunit;I)V", handler: reveal },
    Native { name: "UnrevealUnit", signature: "(Hunit;)V", handler: unreveal },
    Native { name: "IsUnitTruesightImmune", signature: "(Hunit;)B", handler: is_immune },
    Native { name: "SetUnitTruesightImmuneState", signature: "(Hunit;B)V", handler: set_immune },
    Native { name: "SetUnitVisibleByPlayer", signature: "(Hunit;Hplayer;B)V", handler: set_visible },
    Native { name: "SetUnitDetectableByPlayer", signature: "(Hunit;Hplayer;B)V", handler: set_detectable },
    Native { name: "SetUnitSelectable", signature: "(Hunit;B)V", handler: set_selectable },
    Native { name: "SetUnitTargetable", signature: "(Hunit;B)V", handler: set_aimed },
    Native { name: "ConvertBonusAttribute", signature: "(I)Hbonusattribute;", handler: to_number },
    Native { name: "GetUnitBonusRealAttribute", signature: "(Hunit;Hbonusattribute;BI)R", handler: added_real },
    Native { name: "GetUnitBonusIntegerAttribute", signature: "(Hunit;Hbonusattribute;BI)I", handler: added_number },
    Native { name: "GetWidgetUnderCursor", signature: "()Hwidget;", handler: under_mouse::<WIDGET> },
    Native { name: "GetUnitUnderCursor", signature: "()Hunit;", handler: under_mouse::<UNIT> },
    Native { name: "GetItemUnderCursor", signature: "()Hitem;", handler: under_mouse::<ITEM> },
    Native { name: "GetDestructableUnderCursor", signature: "()Hdestructable;", handler: under_mouse::<DESTRUCTABLE> },
    Native { name: "HandleToUnit", signature: "(Hhandle;)Hunit;", handler: to_unit },
    Native { name: "HandleToUnitstate", signature: "(Hhandle;)Hunitstate;", handler: to_number },
    Native { name: "HandleToUnitevent", signature: "(Hhandle;)Hunitevent;", handler: to_number },
    Native { name: "HandleToUnittype", signature: "(Hhandle;)Hunittype;", handler: to_number },
];

#[cfg(test)]
#[path = "unit_looks.test.rs"]
mod tests;
