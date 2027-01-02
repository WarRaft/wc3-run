//! The game's rules a map may change, and what it may ask of them
//! (docs/extensions.md, "The game's rules"): the bounds of units' speed, of
//! attacks' and of sight; whom something may be aimed at; a building begun
//! with no builder; whether a widget is in others' way; the constants' texts.
//! All of it is the game's side, the same for all players, and goes with a
//! save. A bound out of reason is brought within it, one that's no number
//! changes nothing.

use super::buffs;
use super::features::Native;
use super::frames::{bytes, give_string, guest_cstr};
use super::handlelists::{UNIT, every, handle, is_a};
use super::reforged_abilities::{method, rd, with_word, wr};
use super::war3images::number;
use crate::cpu::{Call, Cpu};
use crate::win::heap;
use crate::{hook, mem};
use jass_vm::vm::saved;
use std::collections::BTreeMap;
use std::sync::Mutex;

/// A unit's speed when its type says none: the least, the most, of the map's
/// constants (MinUnitSpeed, MaxUnitSpeed).
const SLOWEST: u32 = 0x6FAB_444C;
const FASTEST: u32 = 0x6FAB_4450;
/// What no map's constant nor a type's own goes over; nor a unit the constants
/// don't hold.
const FASTEST_EVER: [u32; 2] = [0x6FAB_4440, 0x6FAB_3AD0];
const FASTEST_OF_GAME: f32 = 522.0;
/// How many times faster attacks get, the least and the most; how far anyone
/// sees.
const ATTACK_LEAST: u32 = 0x6FAB_0078;
const ATTACK_MOST: u32 = 0x6FAB_0074;
const SIGHT_MOST: u32 = 0x6FAB_44B8;

/// The bounds: where, the game's own (none: read from the constants as a game
/// begins), within what a script may set them.
struct Bound {
    at: u32,
    own: Option<f32>,
    within: [f32; 2],
}
const BOUNDS: [Bound; 5] = [
    Bound { at: SLOWEST, own: None, within: [1.0, 5000.0] },
    Bound { at: FASTEST, own: None, within: [1.0, 5000.0] },
    Bound { at: ATTACK_LEAST, own: Some(0.2), within: [0.01, 100.0] },
    Bound { at: ATTACK_MOST, own: Some(5.0), within: [0.01, 100.0] },
    Bound { at: SIGHT_MOST, own: Some(1800.0), within: [0.0, 10000.0] },
];
const B_SLOWEST: usize = 0;
const B_FASTEST: usize = 1;

/// (fastcall, nothing) the constants of units' speed read, as a game begins.
const READ_SPEEDS: u32 = 0x6F26_E080;
/// A unit's ability that moves it; its speed worked out again (fastcall).
const MOVES: u32 = 0x1EC;
const SPEED_ANEW: u32 = 0x6F20_1D50;

/// What a script has set, by the bound's number.
static SET: Mutex<BTreeMap<u32, f32>> = Mutex::new(BTreeMap::new());

fn put(n: usize, v: f32) {
    wr(BOUNDS[n].at, v.to_bits());
    if n == B_FASTEST {
        FASTEST_EVER.iter().for_each(|at| wr(*at, v.max(FASTEST_OF_GAME).to_bits()));
    }
}

fn bound<const N: usize>(_: &mut Call) -> u64 {
    rd(BOUNDS[N].at) as u64
}

fn set_bound<const N: usize>(c: &mut Call) -> u64 {
    let Some(v) = number(c, 0) else { return 0 };
    let [least, most] = BOUNDS[N].within;
    let v = v.clamp(least, most);
    put(N, v);
    SET.lock().unwrap().insert(N as u32, v);
    if N == B_SLOWEST || N == B_FASTEST {
        for u in every(c.cpu, UNIT) {
            let m = rd(u + MOVES);
            if m != 0 {
                hook::call_fast(c.cpu, SPEED_ANEW, m, 0, &[]);
            }
        }
    }
    0
}

fn on_read_speeds(c: &mut Call, original: u32) -> u64 {
    forget();
    hook::call_fast(c.cpu, original, c.ecx, c.edx, &[]) as u64
}

pub fn install(cpu: &mut dyn Cpu) {
    match buffs::before(cpu, READ_SPEEDS, 0, on_read_speeds) {
        Ok(s) => hook::set_switch(&s, true),
        Err(e) => log::error!("the game's rules: {e}"),
    }
}

/// The game's own again. Those read from the constants are by `READ_SPEEDS`.
pub fn forget() {
    for (n, _) in std::mem::take(&mut *SET.lock().unwrap()) {
        match BOUNDS[n as usize].own {
            Some(own) => put(n as usize, own),
            None => FASTEST_EVER.iter().for_each(|at| wr(*at, FASTEST_OF_GAME.to_bits())),
        }
    }
}

pub fn save(w: &mut Vec<u8>) {
    let set = SET.lock().unwrap();
    saved::u32(w, set.len() as u32);
    set.iter().for_each(|(n, v)| [*n, v.to_bits()].into_iter().for_each(|x| saved::u32(w, x)));
}

pub fn load(r: &mut saved::Reader) -> Result<(), String> {
    forget();
    for _ in 0..r.u32()? {
        let (n, v) = (r.u32()?, f32::from_bits(r.u32()?));
        if n as usize >= BOUNDS.len() {
            return Err(format!("the game's rules: no bound {n}"));
        }
        put(n as usize, v);
        SET.lock().unwrap().insert(n, v);
    }
    Ok(())
}

// Aims.

const WIDGET_OF: u32 = 0x6F3B_E5B0;
/// `GetSpellTargetUnit`, `-Item`, `-Destructable`.
const N_TARGETS: [u32; 3] = [0x6F3C_3A80, 0x6F3C_38F0, 0x6F3C_3760];
/// (fastcall: who aims or 0, unused; whom, the targets allowed) 0 or why not.
const WRONG: u32 = 0x6F26_D590;

fn widget(c: &mut Call, n: u32) -> Option<u32> {
    let handle = c.arg(n);
    Some(hook::call_fast(c.cpu, WIDGET_OF, handle, 0, &[])).filter(|w| *w != 0)
}

fn spell_target(c: &mut Call) -> u64 {
    N_TARGETS.iter().map(|n| c.cpu.call(*n, &[])).find(|h| *h != 0).unwrap_or(0) as u64
}

fn target_allowed(c: &mut Call) -> u64 {
    let Some(whom) = widget(c, 1) else { return 0 };
    // An item or a tree aims at no one: whose it is isn't asked then.
    let who = widget(c, 0).filter(|w| is_a(c.cpu, *w, UNIT)).unwrap_or(0);
    let allowed = c.arg(2);
    (hook::call_fast(c.cpu, WRONG, who, 0, &[whom, allowed]) == 0) as u64
}

// A building begun.

const PLAYER_OF: u32 = 0x6F3B_D4D0;
const PLAYER_NUMBER: u32 = 0x30;
/// `IsUnitIdType`, a building.
const N_IS_TYPE: u32 = 0x6F3B_7F60;
const T_STRUCTURE: u32 = 2;
/// (fastcall: the owner's number, the type; pointers to x, y, the facing, how,
/// 0, -1), how a building just begun is made; told to its owner's (thiscall);
/// its `ABnP`, made, begun (its method: the unit, the time's place, whether
/// what was paid is given back of one cancelled: here nothing was), given
/// (thiscall), stopped as its builder leaves it (fastcall), till one comes; a
/// type's time.
const MAKE: u32 = 0x6F29_F990;
const BEGUN: u32 = 0x2_0101;
const OWNER_OF: u32 = 0x6F28_34E0;
const TELL_OWNER: u32 = 0x6F41_D650;
const MAKE_PROGRESS: u32 = 0x6F10_6990;
const M_BEGIN: u32 = 0x350;
const GIVE: u32 = 0x6F07_9990;
const STOP: u32 = 0x6F04_53A0;
const TIME_OF: u32 = 0x6F29_B7A0;
/// Of its flags: no worker may help.
const FLAGS: u32 = 0x20;
const ALONE: u32 = 0x200;

fn begin_building(c: &mut Call, by_itself: bool, helped: bool) -> u64 {
    let (player, kind) = (c.arg(0), c.arg(1));
    let (Some(x), Some(y), Some(facing)) = (number(c, 2), number(c, 3), number(c, 4)) else { return 0 };
    let player = hook::call_fast(c.cpu, PLAYER_OF, player, 0, &[]);
    if player == 0 || c.cpu.call(N_IS_TYPE, &[kind, T_STRUCTURE]) == 0 {
        return 0;
    }
    let owner = rd(player + PLAYER_NUMBER) & 0xFF;
    let at = heap::alloc(12);
    [x, y, facing.to_radians()].iter().enumerate().for_each(|(i, v)| wr(at + 4 * i as u32, v.to_bits()));
    let u = hook::call_fast(c.cpu, MAKE, owner, kind, &[at, at + 4, at + 8, BEGUN, 0, u32::MAX]);
    heap::free(at);
    if u == 0 {
        return 0;
    }
    let owner = hook::call_fast(c.cpu, OWNER_OF, u, 0, &[]);
    hook::call_fast(c.cpu, TELL_OWNER, owner, 0, &[u]);
    let progress = hook::call_fast(c.cpu, MAKE_PROGRESS, 0, 0, &[]);
    let time = hook::call_fast(c.cpu, TIME_OF, kind, 0, &[]) as f32;
    with_word(time.to_bits(), |time| method(c.cpu, progress, M_BEGIN, &[u, time, 0]));
    hook::call_fast(c.cpu, GIVE, u, 0, &[progress]);
    if !by_itself {
        hook::call_fast(c.cpu, STOP, progress, 0, &[]);
    }
    let flags = rd(progress + FLAGS);
    wr(progress + FLAGS, if helped { flags & !ALONE } else { flags | ALONE });
    handle(c.cpu, Some(u))
}

fn create_building(c: &mut Call) -> u64 {
    begin_building(c, true, true)
}

fn create_building_ex(c: &mut Call) -> u64 {
    let (by_itself, helped) = (c.arg(5) != 0, c.arg(6) != 0);
    begin_building(c, by_itself, helped)
}

// In others' way.

/// A widget's methods: in the way (whether it's told of what bumps into it,
/// whether ways go round it, its footprint alive or dead), out of it (told,
/// alive or dead).
const M_IN_WAY: u32 = 0x148;
const M_OUT_OF_WAY: u32 = 0x14C;

fn flag(c: &mut Call, n: u32) -> u32 {
    (c.arg(n) != 0) as u32
}

fn collision_on(c: &mut Call) -> u64 {
    let Some(w) = widget(c, 0) else { return 0 };
    let args = [flag(c, 1), flag(c, 2), flag(c, 3)];
    method(c.cpu, w, M_IN_WAY, &args);
    0
}

fn collision_off(c: &mut Call) -> u64 {
    let Some(w) = widget(c, 0) else { return 0 };
    let args = [flag(c, 1), flag(c, 2)];
    method(c.cpu, w, M_OUT_OF_WAY, &args);
    0
}

// The constants.

/// (fastcall: a section, a key; where to, how much, which of the key's) a
/// constant's text, the map's own first; nothing for none.
const CONSTANT: u32 = 0x6F00_A040;
const LONGEST: u32 = 1024;

fn constant(c: &mut Call) -> u64 {
    let (section, key, which) = (c.arg(0), c.arg(1), c.arg(2));
    let [section, key] = [section, key].map(|s| bytes(c.cpu, s));
    let mut found = Vec::new();
    if !section.is_empty() && !key.is_empty() && which as i32 >= 0 {
        let (s, k, to) = (guest_cstr(section), guest_cstr(key), heap::alloc(LONGEST));
        wr(to, 0);
        hook::call_fast(c.cpu, CONSTANT, s, k, &[to, LONGEST, which]);
        found = unsafe { mem::read_bytes(to) };
        [s, k, to].into_iter().for_each(|a| _ = heap::free(a));
    }
    give_string(c.cpu, found)
}

pub const NATIVES: &[Native] = &[
    Native { name: "GetMoveSpeedMinAllowed", signature: "()R", handler: bound::<0> },
    Native { name: "SetMoveSpeedMinAllowed", signature: "(R)V", handler: set_bound::<0> },
    Native { name: "GetMoveSpeedMaxAllowed", signature: "()R", handler: bound::<1> },
    Native { name: "SetMoveSpeedMaxAllowed", signature: "(R)V", handler: set_bound::<1> },
    Native { name: "GetAttackSpeedMinBonus", signature: "()R", handler: bound::<2> },
    Native { name: "SetAttackSpeedMinBonus", signature: "(R)V", handler: set_bound::<2> },
    Native { name: "GetAttackSpeedMaxBonus", signature: "()R", handler: bound::<3> },
    Native { name: "SetAttackSpeedMaxBonus", signature: "(R)V", handler: set_bound::<3> },
    Native { name: "GetVisionMax", signature: "()R", handler: bound::<4> },
    Native { name: "SetVisionMax", signature: "(R)V", handler: set_bound::<4> },
    Native { name: "GetSpellTargetWidget", signature: "()Hwidget;", handler: spell_target },
    Native { name: "IsWidgetTargetAllowed", signature: "(Hwidget;Hwidget;Htargetflag;)B", handler: target_allowed },
    Native { name: "CreateBuilding", signature: "(Hplayer;IRRR)Hunit;", handler: create_building },
    Native { name: "CreateBuildingEx", signature: "(Hplayer;IRRRBB)Hunit;", handler: create_building_ex },
    Native { name: "ActivateWidgetCollision", signature: "(Hwidget;BBB)V", handler: collision_on },
    Native { name: "DeactivateWidgetCollision", signature: "(Hwidget;BB)V", handler: collision_off },
    Native { name: "GetMiscDataString", signature: "(SSI)S", handler: constant },
];
