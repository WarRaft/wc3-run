//! UjAPI's natives of illusions (docs/reforged-api.md): one made of a unit or
//! of a type, how much damage it deals and takes.
//!
//! An illusion is made as the game's Wand of Illusion does it: the unit's
//! copy, then a buff on it that keeps both shares and ends the illusion with
//! its time. The buff is the game's, and in its saves.

use super::buffs::{self, M_OWNER};
use super::reforged_abilities::{UNIT_OF, first, handle, is, method, of_unit, rd, real, wr};
use crate::cpu::{Call, Cpu};
use crate::game::features::Native;
use crate::{hook, win::heap};

/// A unit's copy (EAX the unit; the owner's number, where it's put, whether
/// it's shown, 0).
const COPY: u32 = 0x6F12_7E00;
const M_IS_SHOWN: u32 = 0xD4;
/// A unit made (fastcall: the owner's number, the type; where x, y, the
/// facing are, the flags, 1, 0), what of an illusion's is made anew
/// (thiscall: the unit; what's done to each of its abilities, 0; 1, 1, 0, 0),
/// then its own method.
const MAKE_UNIT: u32 = 0x6F29_F990;
const AN_ILLUSION: u32 = 0x1_0000;
const EACH_ABILITY: u32 = 0x6F07_6700;
const OF_AN_ILLUSION: u32 = 0x6F12_7DB0;
const UNCONTROLLED: u32 = 0x6F07_67F0;
const M_SET_UP: u32 = 0xB4;
/// A unit's flag that it's an illusion.
const UNIT_FLAGS: u32 = 0x5C;
const IS_ILLUSION: u32 = 0x4000_0000;

/// The buff's class, the one of them all (Mirror Image's); begun (thiscall;
/// the unit, where the time, the damage dealt, taken are, whose), the two
/// shares; an ability turned on (thiscall: the ability; 1, 1); a buff given.
const BUFF: u32 = u32::from_be_bytes(*b"BIil");
const ANY_BUFF: u32 = u32::from_be_bytes(*b"BOmi");
const M_BEGUN: u32 = 0x364;
const DEALT: u32 = 0xD4;
const TAKEN: u32 = 0xDC;
const TURN_ON: u32 = 0x6F05_2BC0;
const GIVE: u32 = 0x6F07_9CA0;
/// As long as UjAPI's lasts.
const TIME: f32 = 9999.0;

/// The game's natives: a unit's place, a player's number, a location's.
const GET_UNIT_X: u32 = 0x6F3C_5510;
const GET_UNIT_Y: u32 = 0x6F3C_5550;
const GET_PLAYER_ID: u32 = 0x6F3C_9640;
const GET_LOCATION_X: u32 = 0x6F3C_0E10;
const GET_LOCATION_Y: u32 = 0x6F3C_0E30;

/// These reals for `f`, one after another.
fn with_reals<R>(v: &[f32], f: impl FnOnce(u32) -> R) -> R {
    let at = heap::alloc(4 * v.len() as u32);
    v.iter().enumerate().for_each(|(i, v)| wr(at + 4 * i as u32, v.to_bits()));
    let r = f(at);
    heap::free(at);
    r
}

/// The illusion given its buff; the damage it deals and takes none till set.
fn illusion(cpu: &mut dyn Cpu, unit: u32, of: u32) -> u64 {
    if unit == 0 {
        return 0;
    }
    if let Some(b) = buffs::made(cpu, BUFF) {
        buffs::told(cpu, b, BUFF, [TIME.to_bits(); 2]);
        with_reals(&[TIME, 0.0, 0.0], |at| method(cpu, b, M_BEGUN, &[unit, at, at + 4, at + 8, of]));
        hook::call_fast(cpu, GIVE, unit, 0, &[b]);
        hook::call_fast(cpu, TURN_ON, b, 0, &[1, 1]);
    }
    handle(cpu, unit)
}

/// (`copyPassives` of the longer one changes nothing in UjAPI either: an
/// illusion has the passives of its type and of its learnt skills.)
fn of_a_unit(c: &mut Call) -> u64 {
    let Some(u) = first(c, UNIT_OF) else { return 0 };
    let h = c.arg(0);
    let place = [GET_UNIT_X, GET_UNIT_Y].map(|f| f32::from_bits(c.cpu.call(f, &[h])));
    let owner = method(c.cpu, u, M_OWNER, &[]);
    let shown = method(c.cpu, u, M_IS_SHOWN, &[0]);
    let made = with_reals(&[place[0], place[1], 0.0], |at| hook::call_regs_eax(c.cpu, COPY, u, hook::Regs32::default(), &[owner, at, shown, 0]));
    illusion(c.cpu, made, u)
}

fn made(c: &mut Call, x: f32, y: f32, facing: f32) -> u64 {
    let (player, id) = (c.arg(0), c.arg(1));
    if player == 0 || id == 0 {
        return 0;
    }
    let owner = c.cpu.call(GET_PLAYER_ID, &[player]);
    let u = with_reals(&[x, y, facing.to_radians()], |at| hook::call_fast(c.cpu, MAKE_UNIT, owner, id, &[at, at + 4, at + 8, AN_ILLUSION, 1, 0]));
    if u == 0 {
        return 0;
    }
    hook::call_fast(c.cpu, EACH_ABILITY, u, 0, &[OF_AN_ILLUSION, 0]);
    hook::call_fast(c.cpu, UNCONTROLLED, u, 0, &[1, 1, 0, 0]);
    method(c.cpu, u, M_SET_UP, &[]);
    illusion(c.cpu, u, u)
}

fn of_a_type(c: &mut Call) -> u64 {
    let [x, y, facing] = [2, 3, 4].map(|n| real(c.arg(n)));
    made(c, x, y, facing)
}

fn of_a_type_at(c: &mut Call) -> u64 {
    let (at, facing) = (c.arg(2), real(c.arg(3)));
    if at == 0 {
        return 0;
    }
    let [x, y] = [GET_LOCATION_X, GET_LOCATION_Y].map(|f| f32::from_bits(c.cpu.call(f, &[at])));
    made(c, x, y, facing)
}

/// The buff of an illusion, the game's own illusions' too.
fn buff(c: &mut Call) -> Option<u32> {
    let u = first(c, UNIT_OF)?;
    if rd(u + UNIT_FLAGS) & IS_ILLUSION == 0 {
        return None;
    }
    of_unit(c, true).into_iter().find(|b| is(c.cpu, *b, ANY_BUFF))
}

fn get<const AT: u32>(c: &mut Call) -> u64 {
    buff(c).map_or(0, |b| rd(b + AT + 4)) as u64
}

fn set<const AT: u32>(c: &mut Call) -> u64 {
    if let Some(b) = buff(c) {
        let v = c.arg(1);
        with_reals(&[real(v)], |at| method(c.cpu, b + AT, 0, &[at, 1]));
    }
    0
}

pub const NATIVES: &[Native] = &[
    Native { name: "CreateIllusion", signature: "(Hplayer;IRRR)Hunit;", handler: of_a_type },
    Native { name: "CreateIllusionAtLoc", signature: "(Hplayer;IHlocation;R)Hunit;", handler: of_a_type_at },
    Native { name: "CreateIllusionFromUnit", signature: "(Hunit;)Hunit;", handler: of_a_unit },
    Native { name: "CreateIllusionFromUnitEx", signature: "(Hunit;B)Hunit;", handler: of_a_unit },
    Native { name: "GetIllusionDamageDealt", signature: "(Hunit;)R", handler: get::<DEALT> },
    Native { name: "SetIllusionDamageDealt", signature: "(Hunit;R)V", handler: set::<DEALT> },
    Native { name: "GetIllusionDamageReceived", signature: "(Hunit;)R", handler: get::<TAKEN> },
    Native { name: "SetIllusionDamageReceived", signature: "(Hunit;R)V", handler: set::<TAKEN> },
];
