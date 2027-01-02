//! UjAPI's conversions of a handle to one of another type (docs/ujapi.md).
//!
//! Where ours isn't UjAPI's: a handle of another kind than asked for gives
//! none (its is given as it is, and a native falls by it or does nothing).
//! Types whose handles are numbers of the game's, no objects, are given as
//! they are.

use super::features::Native;
use super::frames::{bytes, give_string};
use super::handlelists::{self, EFFECT, is_a, object};
use crate::cpu::{Call, Cpu};

fn to_object(c: &mut Call, is: impl FnOnce(&mut dyn Cpu, u32) -> bool) -> u64 {
    let h = c.arg(0);
    if object(c.cpu, h).is_some_and(|o| is(c.cpu, o)) { h as u64 } else { 0 }
}

/// A handle that's one of a class, else none.
fn to<const CLASS: u32>(c: &mut Call) -> u64 {
    to_object(c, |cpu, o| is_a(cpu, o, CLASS))
}

/// A location: not what's ours and only kept as one.
fn to_location(c: &mut Call) -> u64 {
    to_object(c, |cpu, o| is_a(cpu, o, u32::from_be_bytes(*b"+loc")) && !handlelists::is_list(o) && !super::frame_cameras::is_camera(o))
}

fn to_camera(c: &mut Call) -> u64 {
    to_object(c, |_, o| super::frame_cameras::is_camera(o))
}

fn to_agent(c: &mut Call) -> u64 {
    to_object(c, |_, _| true)
}

fn as_it_is(c: &mut Call) -> u64 {
    c.arg(0) as u64
}

/// A colour of its four parts, each 255 at most (a negative one too).
fn colour(c: &mut Call) -> u64 {
    c.args()[..4].iter().fold(0, |all, v| all << 8 | (*v).min(0xFF)) as u64
}

fn yes_or_no(c: &mut Call) -> u64 {
    let s = if c.arg(0) != 0 { "true" } else { "false" };
    give_string(c.cpu, s)
}

const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn encode(s: &[u8]) -> Vec<u8> {
    let mut to = Vec::with_capacity(s.len().div_ceil(3) * 4);
    for three in s.chunks(3) {
        let all = (0..3).fold(0, |all, i| all << 8 | *three.get(i).unwrap_or(&0) as usize);
        to.extend((0..4).map(|i| if i <= three.len() { DIGITS[all >> (18 - 6 * i) & 63] } else { b'=' }));
    }
    to
}

/// None of what isn't Base64. Its `=` at the end may be left out, blanks are
/// passed over.
fn decode(s: &[u8]) -> Option<Vec<u8>> {
    let s: Vec<u8> = s.iter().copied().filter(|b| !b.is_ascii_whitespace()).collect();
    let end = s.iter().rposition(|b| *b != b'=').map_or(0, |i| i + 1);
    if s.len() - end > 2 || end % 4 == 1 {
        return None;
    }
    let digits = s[..end].iter().map(|b| DIGITS.iter().position(|d| d == b)).collect::<Option<Vec<_>>>()?;
    let mut to = Vec::with_capacity(end / 4 * 3 + 2);
    for four in digits.chunks(4) {
        let all = (0..4).fold(0, |all, i| all << 6 | four.get(i).unwrap_or(&0));
        to.extend((0..four.len() - 1).map(|i| (all >> (16 - 8 * i)) as u8));
    }
    Some(to)
}

fn to_base64(c: &mut Call) -> u64 {
    let s = c.arg(0);
    let s = encode(&bytes(c.cpu, s));
    give_string(c.cpu, s)
}

/// (A string ends at its first 0.)
fn from_base64(c: &mut Call) -> u64 {
    let s = c.arg(0);
    let s = decode(&bytes(c.cpu, s)).unwrap_or_default();
    let end = s.iter().position(|b| *b == 0).unwrap_or(s.len());
    give_string(c.cpu, &s[..end])
}

macro_rules! natives {
    ($($name:literal $type:literal $class:literal;)+ | $($number:literal $of:literal;)+) => {
        &[
            &[
                Native { name: "ConvertColour", signature: "(IIII)I", handler: colour },
                Native { name: "B2I", signature: "(B)I", handler: |c| (c.arg(0) != 0) as u64 },
                Native { name: "B2S", signature: "(B)S", handler: yes_or_no },
                Native { name: "IntegerToHandle", signature: "(I)Hhandle;", handler: as_it_is },
                // (A function's number in the thread's list of those the
                // script gave: of any other number the VM makes none.)
                Native { name: "C2I", signature: "(C)I", handler: as_it_is },
                Native { name: "I2C", signature: "(I)C", handler: as_it_is },
                Native { name: "StringToBase64", signature: "(S)S", handler: to_base64 },
                Native { name: "StringFromBase64", signature: "(S)S", handler: from_base64 },
                Native { name: "HandleToHandle", signature: "(Hhandle;)Hhandle;", handler: as_it_is },
                Native { name: "HandleToAgent", signature: "(Hhandle;)Hagent;", handler: to_agent },
                Native { name: "HandleToEffect", signature: "(Hhandle;)Heffect;", handler: to::<EFFECT> },
                Native { name: "HandleToLocation", signature: "(Hhandle;)Hlocation;", handler: to_location },
                Native { name: "HandleToCameraHandle", signature: "(Hhandle;)Hcamerahandle;", handler: to_camera },
            ],
            &[$(Native { name: concat!("HandleTo", $name), signature: concat!("(Hhandle;)H", $type, ";"), handler: to::<{ u32::from_be_bytes(*$class) }> },)+],
            &[$(Native { name: concat!("HandleTo", $number), signature: concat!("(Hhandle;)H", $of, ";"), handler: as_it_is },)+],
        ]
    };
}

pub const NATIVES: &[&[Native]] = natives! {
    "Event" "event" b"+evt";
    "Widget" "widget" b"+w3w";
    "Destructable" "destructable" b"+w3d";
    "Item" "item" b"item";
    "Force" "force" b"+frc";
    "Group" "group" b"+grp";
    "Trigger" "trigger" b"+trg";
    "Triggercondition" "triggercondition" b"tcnd";
    "Triggeraction" "triggeraction" b"+tac";
    "Timer" "timer" b"+tmr";
    "Region" "region" b"+agr";
    "Rect" "rect" b"+rct";
    "Boolexpr" "boolexpr" b"bExp";
    "Sound" "sound" b"+snd";
    "Conditionfunc" "conditionfunc" b"+flt";
    "Filterfunc" "filterfunc" b"+flt";
    "Unitpool" "unitpool" b"pool";
    "Itempool" "itempool" b"ipol";
    "Camerasetup" "camerasetup" b"+cst";
    "Fogmodifier" "fogmodifier" b"+fgm";
    "Dialog" "dialog" b"+dlg";
    "Button" "button" b"+dlb";
    "Quest" "quest" b"+que";
    "Questitem" "questitem" b"+qui";
    "Defeatcondition" "defeatcondition" b"+dfc";
    "Timerdialog" "timerdialog" b"+tid";
    "Leaderboard" "leaderboard" b"+ldb";
    "Multiboard" "multiboard" b"+mdb";
    "Multiboarditem" "multiboarditem" b"+mbi";
    "Trackable" "trackable" b"+trk";
    "Gamecache" "gamecache" b"gcch";
    "Hashtable" "hashtable" b"ghth";
    |
    "Race" "race";
    "Alliancetype" "alliancetype";
    "Racepreference" "racepreference";
    "Gamestate" "gamestate";
    "IGamestate" "igamestate";
    "FGamestate" "fgamestate";
    "Playerstate" "playerstate";
    "Playerscore" "playerscore";
    "Playergameresult" "playergameresult";
    "AIDifficulty" "aidifficulty";
    "Eventid" "eventid";
    "Gameevent" "gameevent";
    "Playerevent" "playerevent";
    "Playerunitevent" "playerunitevent";
    "Limitop" "limitop";
    "Widgetevent" "widgetevent";
    "Dialogevent" "dialogevent";
    "Gamespeed" "gamespeed";
    "Gamedifficulty" "gamedifficulty";
    "Gametype" "gametype";
    "Mapflag" "mapflag";
    "Mapvisibility" "mapvisibility";
    "Mapsetting" "mapsetting";
    "Mapdensity" "mapdensity";
    "Mapcontrol" "mapcontrol";
    "Playerslotstate" "playerslotstate";
    "Volumegroup" "volumegroup";
    "Camerafield" "camerafield";
    "Playercolor" "playercolor";
    "Placement" "placement";
    "Startlocprio" "startlocprio";
    "Raritycontrol" "raritycontrol";
    "Blendmode" "blendmode";
    "Texmapflags" "texmapflags";
    "Effecttype" "effecttype";
    "Weathereffect" "weathereffect";
    "Terraindeformation" "terraindeformation";
    "Fogstate" "fogstate";
    "Version" "version";
    "Itemtype" "itemtype";
    "Texttag" "texttag";
    "Attacktype" "attacktype";
    "Damagetype" "damagetype";
    "Weapontype" "weapontype";
    "Soundtype" "soundtype";
    "Lightning" "lightning";
    "Pathingtype" "pathingtype";
    "Image" "image";
    "Ubersplat" "ubersplat";
    "AnimType" "animtype";
    "SubAnimType" "subanimtype";
};

#[cfg(test)]
#[path = "conversions.test.rs"]
mod tests;
