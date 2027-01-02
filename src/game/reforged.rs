//! Reforged's natives of `common.j` that 1.26a hasn't, on the game's own
//! functions (docs/reforged-api.md): bits and rounding, the players'
//! numbers, a group as a list. The numbers are 1.26a's: 12 players, 16
//! slots. A null group or unit does nothing (0, null).

use crate::cpu::{Call, Cpu};
use crate::game::features::Native;
use crate::{hook, mem};

/// Game.dll's: a group by its handle, 0 for none (fastcall).
const GROUP_OF: u32 = 0x6F3B_EA30;
/// A unit put in a group, taken out of it (thiscall: the group, the unit).
const GROUP_ADD: u32 = 0x6F3D_AEC0;
const GROUP_REMOVE: u32 = 0x6F3D_AEE0;
/// Whether a unit is in a group (thiscall: the group, the unit).
const GROUP_HAS: u32 = 0x6F3D_AEF0;
/// The script's state (fastcall: the game, `[GAME]`), and a script's
/// handle of an agent by it (thiscall: the state, the agent, 0).
const SCRIPT_STATE: u32 = 0x6F3A_8060;
const GAME: u32 = 0x6FAB_65F4;
const HANDLE_OF: u32 = 0x6F43_0C80;

/// A group's list of units: its first node, how many; a node's next, its
/// unit.
const LIST: u32 = 0x24;
const FIRST: u32 = 0xC;
const COUNT: u32 = 0x10;
const NEXT: u32 = 4;
const UNIT: u32 = 8;

/// A number as a value of one of Reforged's types: the number itself.
fn convert(c: &mut Call) -> u64 {
    c.arg(0) as u64
}

fn bit_and(c: &mut Call) -> u64 {
    (c.arg(0) & c.arg(1)) as u64
}

fn bit_or(c: &mut Call) -> u64 {
    (c.arg(0) | c.arg(1)) as u64
}

fn bit_xor(c: &mut Call) -> u64 {
    (c.arg(0) ^ c.arg(1)) as u64
}

/// The nearest whole number, a half away from zero.
fn rounded(r: f32) -> i32 {
    r.round() as i32
}

fn math_round(c: &mut Call) -> u64 {
    rounded(f32::from_bits(unsafe { mem::read_u32(c.arg(0)) })) as u32 as u64
}

fn max_players(_: &mut Call) -> u64 {
    12
}

fn max_player_slots(_: &mut Call) -> u64 {
    16
}

fn neutral_aggressive(_: &mut Call) -> u64 {
    12
}

fn neutral_victim(_: &mut Call) -> u64 {
    13
}

fn neutral_extra(_: &mut Call) -> u64 {
    14
}

fn neutral_passive(_: &mut Call) -> u64 {
    15
}

pub(super) fn group_of(cpu: &mut dyn Cpu, handle: u32) -> Option<u32> {
    Some(hook::call_fast(cpu, GROUP_OF, handle, 0, &[])).filter(|g| *g != 0)
}

fn count(group: u32) -> u32 {
    unsafe { mem::read_u32(group + LIST + COUNT) }
}

/// The units of a group, in its order.
pub(super) fn units(group: u32) -> Vec<u32> {
    let mut out = Vec::new();
    let mut node = unsafe { mem::read_u32(group + LIST + FIRST) };
    while (node as i32) > 0 && out.len() < count(group) as usize {
        out.push(unsafe { mem::read_u32(node + UNIT) });
        node = unsafe { mem::read_u32(node + NEXT) };
    }
    out
}

pub(super) fn group_size(c: &mut Call) -> u64 {
    let group = c.arg(0);
    group_of(c.cpu, group).map_or(0, count) as u64
}

pub(super) fn group_unit_at(c: &mut Call) -> u64 {
    let (group, index) = (c.arg(0), c.arg(1) as usize);
    let Some(unit) = group_of(c.cpu, group).and_then(|g| units(g).get(index).copied()).filter(|u| *u != 0) else { return 0 };
    let state = hook::call_fast(c.cpu, SCRIPT_STATE, unsafe { mem::read_u32(GAME) }, 0, &[]);
    hook::call_fast(c.cpu, HANDLE_OF, state, 0, &[unit, 0]) as u64
}

/// `f` of each unit of the second group on the first, where the first `had`
/// it: how many.
fn each_of(c: &mut Call, f: u32, had: bool) -> u64 {
    let (to, from) = (c.arg(0), c.arg(1));
    let (Some(to), Some(from)) = (group_of(c.cpu, to), group_of(c.cpu, from)) else { return 0 };
    let mut n = 0;
    for unit in units(from).into_iter().filter(|u| *u != 0) {
        if (hook::call_fast(c.cpu, GROUP_HAS, to, 0, &[unit]) != 0) == had {
            hook::call_fast(c.cpu, f, to, 0, &[unit]);
            n += 1;
        }
    }
    n
}

pub(super) fn add_group(c: &mut Call) -> u64 {
    each_of(c, GROUP_ADD, false)
}

pub(super) fn remove_group(c: &mut Call) -> u64 {
    each_of(c, GROUP_REMOVE, true)
}

pub const NATIVES: &[Native] = &[
    Native { name: "BlzBitAnd", signature: "(II)I", handler: bit_and },
    Native { name: "BlzBitOr", signature: "(II)I", handler: bit_or },
    Native { name: "BlzBitXor", signature: "(II)I", handler: bit_xor },
    Native { name: "MathRound", signature: "(R)I", handler: math_round },
    Native { name: "GetBJMaxPlayers", signature: "()I", handler: max_players },
    Native { name: "GetBJMaxPlayerSlots", signature: "()I", handler: max_player_slots },
    Native { name: "GetBJPlayerNeutralVictim", signature: "()I", handler: neutral_victim },
    Native { name: "GetBJPlayerNeutralExtra", signature: "()I", handler: neutral_extra },
    Native { name: "GetPlayerNeutralPassive", signature: "()I", handler: neutral_passive },
    Native { name: "GetPlayerNeutralAggressive", signature: "()I", handler: neutral_aggressive },
    Native { name: "BlzGroupGetSize", signature: "(Hgroup;)I", handler: group_size },
    Native { name: "BlzGroupUnitAt", signature: "(Hgroup;I)Hunit;", handler: group_unit_at },
    Native { name: "BlzGroupAddGroupFast", signature: "(Hgroup;Hgroup;)I", handler: add_group },
    Native { name: "BlzGroupRemoveGroupFast", signature: "(Hgroup;Hgroup;)I", handler: remove_group },
    Native { name: "ConvertMouseButtonType", signature: "(I)Hmousebuttontype;", handler: convert },
    Native { name: "ConvertAnimType", signature: "(I)Hanimtype;", handler: convert },
    Native { name: "ConvertSubAnimType", signature: "(I)Hsubanimtype;", handler: convert },
    // (UjAPI's.)
    Native { name: "ConvertVariableType", signature: "(I)Hvariabletype;", handler: convert },
    Native { name: "ConvertOsKeyType", signature: "(I)Hoskeytype;", handler: convert },
    Native { name: "ConvertAbilityIntegerField", signature: "(I)Habilityintegerfield;", handler: convert },
    Native { name: "ConvertAbilityRealField", signature: "(I)Habilityrealfield;", handler: convert },
    Native { name: "ConvertAbilityBooleanField", signature: "(I)Habilitybooleanfield;", handler: convert },
    Native { name: "ConvertAbilityStringField", signature: "(I)Habilitystringfield;", handler: convert },
    Native { name: "ConvertAbilityIntegerLevelField", signature: "(I)Habilityintegerlevelfield;", handler: convert },
    Native { name: "ConvertAbilityRealLevelField", signature: "(I)Habilityreallevelfield;", handler: convert },
    Native { name: "ConvertAbilityBooleanLevelField", signature: "(I)Habilitybooleanlevelfield;", handler: convert },
    Native { name: "ConvertAbilityStringLevelField", signature: "(I)Habilitystringlevelfield;", handler: convert },
    Native { name: "ConvertAbilityIntegerLevelArrayField", signature: "(I)Habilityintegerlevelarrayfield;", handler: convert },
    Native { name: "ConvertAbilityRealLevelArrayField", signature: "(I)Habilityreallevelarrayfield;", handler: convert },
    Native { name: "ConvertAbilityBooleanLevelArrayField", signature: "(I)Habilitybooleanlevelarrayfield;", handler: convert },
    Native { name: "ConvertAbilityStringLevelArrayField", signature: "(I)Habilitystringlevelarrayfield;", handler: convert },
    Native { name: "ConvertUnitIntegerField", signature: "(I)Hunitintegerfield;", handler: convert },
    Native { name: "ConvertUnitRealField", signature: "(I)Hunitrealfield;", handler: convert },
    Native { name: "ConvertUnitBooleanField", signature: "(I)Hunitbooleanfield;", handler: convert },
    Native { name: "ConvertUnitStringField", signature: "(I)Hunitstringfield;", handler: convert },
    Native { name: "ConvertUnitWeaponIntegerField", signature: "(I)Hunitweaponintegerfield;", handler: convert },
    Native { name: "ConvertUnitWeaponRealField", signature: "(I)Hunitweaponrealfield;", handler: convert },
    Native { name: "ConvertUnitWeaponBooleanField", signature: "(I)Hunitweaponbooleanfield;", handler: convert },
    Native { name: "ConvertUnitWeaponStringField", signature: "(I)Hunitweaponstringfield;", handler: convert },
    Native { name: "ConvertItemIntegerField", signature: "(I)Hitemintegerfield;", handler: convert },
    Native { name: "ConvertItemRealField", signature: "(I)Hitemrealfield;", handler: convert },
    Native { name: "ConvertItemBooleanField", signature: "(I)Hitembooleanfield;", handler: convert },
    Native { name: "ConvertItemStringField", signature: "(I)Hitemstringfield;", handler: convert },
    Native { name: "ConvertMoveType", signature: "(I)Hmovetype;", handler: convert },
    Native { name: "ConvertTargetFlag", signature: "(I)Htargetflag;", handler: convert },
    Native { name: "ConvertArmorType", signature: "(I)Harmortype;", handler: convert },
    Native { name: "ConvertHeroAttribute", signature: "(I)Hheroattribute;", handler: convert },
    Native { name: "ConvertDefenseType", signature: "(I)Hdefensetype;", handler: convert },
    Native { name: "ConvertRegenType", signature: "(I)Hregentype;", handler: convert },
    Native { name: "ConvertUnitCategory", signature: "(I)Hunitcategory;", handler: convert },
    Native { name: "ConvertPathingFlag", signature: "(I)Hpathingflag;", handler: convert },
    Native { name: "ConvertFogStyle", signature: "(I)Hfogstyle;", handler: convert },
    Native { name: "ConvertEquipmentType", signature: "(I)HequipmentType;", handler: convert },
    Native { name: "ConvertItemTag", signature: "(I)HitemTag;", handler: convert },
    // (UjAPI's.)
    Native { name: "ConvertTradeState", signature: "(I)Htradestate;", handler: convert },
    Native { name: "ConvertDestructableStringField", signature: "(I)Hdestructablestringfield;", handler: convert },
    Native { name: "ConvertMappedField", signature: "(I)Hmappedfield;", handler: convert },
    Native { name: "ConvertAttachmentType", signature: "(I)Hattachmenttype;", handler: convert },
    Native { name: "ConvertBoneType", signature: "(I)Hbonetype;", handler: convert },
    Native { name: "ConvertCursorAnimType", signature: "(I)Hcursoranimtype;", handler: convert },
    Native { name: "ConvertDamageFlag", signature: "(I)Hdamageflag;", handler: convert },
    Native { name: "ConvertTimeType", signature: "(I)Htimetype;", handler: convert },
    Native { name: "ConvertRenderStage", signature: "(I)Hrenderstage;", handler: convert },
    Native { name: "ConvertConnectionType", signature: "(I)Hconnectiontype;", handler: convert },
    Native { name: "ConvertLoadoutSlot", signature: "(I)Hloadoutslot;", handler: convert },
];
