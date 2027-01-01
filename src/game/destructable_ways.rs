//! UjAPI's natives of destructables (docs/ujapi.md): which of its type's
//! models one has, whether it's blighted, a name and a model of its own,
//! those round a place. Its looks are changed by `reforged_objects`, as a
//! skin's are.

use super::features::Native;
use super::reforged_abilities::{id_of, rd, wr};
use super::reforged_damage::{keep, let_go};
use super::{handlelists as lists, reforged_fields as fields, reforged_objects as objects, war3images};
use crate::cpu::Call;
use crate::hook;

/// A destructable's flags, one of them that it's blighted.
const FLAGS: u32 = 0x20;
const BLIGHTED: u32 = 0x100;
/// One looked at, through a filter and to a code (fastcall: it; where the
/// filter, the script's state, the code's object are from +4):
/// `EnumDestructablesInRect`'s.
const ENUMERATED: u32 = 0x6F3B_B8F0;
/// A filter of a handle (fastcall); the script's state (fastcall: the game),
/// a code's object (thiscall).
const FILTER_OF: u32 = 0x6F3B_D950;
const GAME: u32 = 0x6FAB_65F4;
const SCRIPT_OF: u32 = 0x6F3A_8060;
const OF_CODE: u32 = 0x6F43_09A0;

const NAME: u32 = u32::from_be_bytes(*b"bnam");
const MODEL: u32 = u32::from_be_bytes(*b"bfil");

fn first(c: &mut Call) -> Option<u32> {
    let h = c.arg(0);
    objects::destructable(c.cpu, h)
}

fn variation(c: &mut Call) -> u64 {
    first(c).map_or(0, |d| rd(d + objects::VARIATION) & 0xFF) as u64
}

fn set_variation(c: &mut Call) -> u64 {
    vary(c, false)
}

/// The model of its type that moves, whatever state it's in, if asked.
fn set_variation_ex(c: &mut Call) -> u64 {
    let moves = c.arg(2) != 0;
    vary(c, moves)
}

fn vary(c: &mut Call, moves: bool) -> u64 {
    let to = c.arg(1);
    if let Some(d) = first(c) {
        war3images::no_model(c.cpu, d);
        objects::vary(c.cpu, d, to, moves);
    }
    0
}

fn is_blighted(c: &mut Call) -> u64 {
    first(c).is_some_and(|d| rd(d + FLAGS) & BLIGHTED != 0) as u64
}

fn set_blighted(c: &mut Call) -> u64 {
    let on = c.arg(1) != 0;
    if let Some(d) = first(c) {
        let was = rd(d + FLAGS);
        let to = if on { was | BLIGHTED } else { was & !BLIGHTED };
        if to != was {
            wr(d + FLAGS, to);
            objects::texture(c.cpu, d);
        }
    }
    0
}

fn text(c: &mut Call) -> u64 {
    match (first(c), c.arg(1)) {
        (Some(d), NAME) => {
            let name = objects::name_of(c.cpu, d);
            fields::give(c, Some(name))
        }
        (Some(_), MODEL) => war3images::model(c),
        _ => fields::give(c, None),
    }
}

fn set_text(c: &mut Call) -> u64 {
    let (Some(d), what) = (first(c), c.arg(1)) else { return 0 };
    let to = fields::argument(c, 2);
    match what {
        NAME => objects::set_name(d, to),
        MODEL if to.is_empty() => return 0,
        MODEL => war3images::set_model_by(c.cpu, d, &String::from_utf8_lossy(&to)),
        _ => return 0,
    }
    1
}

fn in_range(c: &mut Call) -> u64 {
    let (at, filter, code) = (lists::reals(c, 0), c.arg(3), c.arg(4));
    let all: Vec<_> = lists::round(c.cpu, lists::DESTRUCTABLE, at).into_iter().map(id_of).collect();
    if all.is_empty() || code == 0 && filter == 0 {
        return 0;
    }
    let filter = if filter == 0 { 0 } else { hook::call_fast(c.cpu, FILTER_OF, filter, 0, &[]) };
    let script = hook::call_fast(c.cpu, SCRIPT_OF, rd(GAME), 0, &[]);
    let object = if code == 0 { 0 } else { hook::call_fast(c.cpu, OF_CODE, script, 0, &[code]) };
    keep(filter);
    keep(object);
    lists::with(&[code, filter, script, object], |asked| {
        for id in all {
            // (One before may have taken it away.)
            if let Some(d) = lists::live(id) {
                hook::call_fast(c.cpu, ENUMERATED, d, asked, &[]);
            }
        }
    });
    let_go(c.cpu, object);
    let_go(c.cpu, filter);
    0
}

pub const NATIVES: &[Native] = &[
    Native { name: "GetDestructableVariation", signature: "(Hdestructable;)I", handler: variation },
    Native { name: "SetDestructableVariation", signature: "(Hdestructable;I)V", handler: set_variation },
    Native { name: "SetDestructableVariationEx", signature: "(Hdestructable;IB)V", handler: set_variation_ex },
    Native { name: "IsDestructableBlighted", signature: "(Hdestructable;)B", handler: is_blighted },
    Native { name: "SetDestructableBlighted", signature: "(Hdestructable;B)V", handler: set_blighted },
    Native { name: "GetDestructableStringField", signature: "(Hdestructable;Hdestructablestringfield;)S", handler: text },
    Native { name: "SetDestructableStringField", signature: "(Hdestructable;Hdestructablestringfield;S)B", handler: set_text },
    Native { name: "EnumDestructablesInRange", signature: "(RRRHboolexpr;C)V", handler: in_range },
];
