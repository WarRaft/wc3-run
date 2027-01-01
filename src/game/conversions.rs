//! UjAPI's conversions of a handle to one of another type (docs/ujapi.md).
//!
//! Where ours isn't UjAPI's: a handle of another kind than asked for gives
//! none (its is given as it is, and a native falls by it or does nothing).
//! Types whose handles are numbers of the game's, no objects, are given as
//! they are.

use super::features::Native;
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

macro_rules! natives {
    ($($name:literal $type:literal $class:literal;)+ | $($number:literal $of:literal;)+) => {
        &[
            &[
                Native { name: "ConvertColour", signature: "(IIII)I", handler: colour },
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
