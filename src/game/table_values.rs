//! UjAPI's natives of a hashtable's other values (docs/ujapi.md): any handle,
//! an attack's, a damage's and a weapon's type, a function. They're in the
//! place of handles, each with its kind beside, as the game's own.

use super::features::Native;
use super::handlelists::object;
use super::projectiles;
use crate::cpu::Call;

/// The kinds: an agent (its count of references kept by the table); one
/// whose handle is a number (the game's: a fog state's); ours, a function.
const AGENT: u32 = 1;
const NUMBER: u32 = 6;
const FUNCTION: u32 = 0x66;

/// None given, a handle there's nothing of: no, and what's there stays.
fn save_handle(c: &mut Call) -> u64 {
    let [table, parent, child, h, ..] = c.args();
    let kind = match object(c.cpu, h) {
        Some(_) => AGENT,
        None if h != 0 && h < 0x10_0000 => NUMBER,
        None => return 0,
    };
    projectiles::save_as(c.cpu, table, parent, child, h, kind) as u64
}

fn load_handle(c: &mut Call) -> u64 {
    let [table, parent, child, ..] = c.args();
    match projectiles::kind_of(c.cpu, table, parent, child) {
        0 | FUNCTION => 0,
        _ => projectiles::loaded(c.cpu, table, parent, child) as u64,
    }
}

/// A type is a number, 0 one too.
fn save_type(c: &mut Call) -> u64 {
    let [table, parent, child, h, ..] = c.args();
    projectiles::save_as(c.cpu, table, parent, child, h, NUMBER) as u64
}

fn load_type(c: &mut Call) -> u64 {
    let [table, parent, child, ..] = c.args();
    match projectiles::kind_of(c.cpu, table, parent, child) {
        NUMBER => projectiles::loaded(c.cpu, table, parent, child) as u64,
        _ => 0,
    }
}

/// (A function's number in the thread's list of those the script gave.)
fn save_code(c: &mut Call) -> u64 {
    let [table, parent, child, code, ..] = c.args();
    if code == 0 {
        return 0;
    }
    projectiles::save_as(c.cpu, table, parent, child, code, FUNCTION) as u64
}

fn load_code(c: &mut Call) -> u64 {
    let [table, parent, child, ..] = c.args();
    match projectiles::kind_of(c.cpu, table, parent, child) {
        FUNCTION => projectiles::loaded(c.cpu, table, parent, child) as u64,
        _ => 0,
    }
}

pub const NATIVES: &[Native] = &[
    Native { name: "SaveHandle", signature: "(Hhashtable;IIHhandle;)B", handler: save_handle },
    Native { name: "LoadHandle", signature: "(Hhashtable;II)Hhandle;", handler: load_handle },
    Native { name: "SaveAttackTypeHandle", signature: "(Hhashtable;IIHattacktype;)B", handler: save_type },
    Native { name: "LoadAttackTypeHandle", signature: "(Hhashtable;II)Hattacktype;", handler: load_type },
    Native { name: "SaveDamageTypeHandle", signature: "(Hhashtable;IIHdamagetype;)B", handler: save_type },
    Native { name: "LoadDamageTypeHandle", signature: "(Hhashtable;II)Hdamagetype;", handler: load_type },
    Native { name: "SaveWeaponTypeHandle", signature: "(Hhashtable;IIHweapontype;)B", handler: save_type },
    Native { name: "LoadWeaponTypeHandle", signature: "(Hhashtable;II)Hweapontype;", handler: load_type },
    Native { name: "SaveCode", signature: "(Hhashtable;IIC)B", handler: save_code },
    Native { name: "LoadCode", signature: "(Hhashtable;II)C", handler: load_code },
];
