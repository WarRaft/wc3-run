//! UjAPI's orders (docs/ujapi.md): a unit's, each by a handle: the game's own
//! object (an agent of its), so its handle's the game's, in a save too. One
//! that's carried out is gone: nothing's known of it any more.
//!
//! An order: +0x24 its number, +0x2C the next, of a point's +0x48 and +0x50
//! where to, of a target's +0x58 whom.
//!
//! Where ours isn't UjAPI's: a filter's asked of the order (its of none),
//! the next one's the same handle as by its index, an index out of them or no
//! unit gives none (it falls).

use super::features::Native;
use super::handlelists::{self, DESTRUCTABLE, ITEM, ORDER, UNIT, WIDGET, class_of, is_a, object};
use super::reforged_abilities::{rd, referred};
use super::reforged_units::unit;
use super::unit_ways::{O_ID, O_NEXT, orders};
use crate::cpu::{Call, Cpu};

const O_X: u32 = 0x48;
const O_Y: u32 = 0x50;
const O_TARGET: u32 = 0x58;
/// The classes of those with a place, with a target.
const TO_POINT: u32 = u32::from_be_bytes(*b"ord.");
const TO_TARGET: u32 = u32::from_be_bytes(*b"ordt");
const WITH_ITEM: u32 = u32::from_be_bytes(*b"ort2");

/// The game's natives.
const N_LOCATION: u32 = 0x6F3D_03B0;
const N_ISSUED: u32 = 0x6F3C_2C80;
const N_ORDERED: u32 = 0x6F3B_B530;

fn order(c: &mut Call) -> Option<u32> {
    let h = c.arg(0);
    object(c.cpu, h).filter(|&o| is_a(c.cpu, o, ORDER))
}

fn give(c: &mut Call, o: Option<u32>) -> u64 {
    handlelists::handle(c.cpu, o)
}

/// Where it's to: 0, 0 of one that's to nowhere.
fn place(cpu: &mut dyn Cpu, o: u32) -> [u32; 2] {
    if [TO_POINT, TO_TARGET, WITH_ITEM].contains(&class_of(cpu, o)) { [rd(o + O_X), rd(o + O_Y)] } else { [0, 0] }
}

fn target(cpu: &mut dyn Cpu, o: u32) -> Option<u32> {
    if [TO_TARGET, WITH_ITEM].contains(&class_of(cpu, o)) { referred(cpu, o + O_TARGET) } else { None }
}

fn of_unit(c: &mut Call) -> Vec<u32> {
    unit(c).map_or(Vec::new(), |u| orders(c.cpu, u))
}

fn by_index(c: &mut Call) -> u64 {
    let i = c.arg(1) as usize;
    let o = of_unit(c).get(i).copied();
    give(c, o)
}

/// Of those of one number, by their own index.
fn by_id(c: &mut Call) -> u64 {
    let (id, i) = (c.arg(1), c.arg(2) as usize);
    let o = of_unit(c).into_iter().filter(|o| rd(o + O_ID) == id).nth(i);
    give(c, o)
}

/// The order an event's of: the one its unit has of that number.
fn of_event(c: &mut Call) -> u64 {
    let (id, u) = (c.cpu.call(N_ISSUED, &[]), c.cpu.call(N_ORDERED, &[]));
    if id == 0 {
        return 0;
    }
    let Some(u) = object(c.cpu, u).filter(|&u| is_a(c.cpu, u, UNIT)) else { return 0 };
    let o = orders(c.cpu, u).into_iter().find(|o| rd(o + O_ID) == id);
    give(c, o)
}

fn id(c: &mut Call) -> u64 {
    order(c).map_or(0, |o| rd(o + O_ID)) as u64
}

fn next(c: &mut Call) -> u64 {
    let o = order(c).and_then(|o| referred(c.cpu, o + O_NEXT));
    give(c, o)
}

fn target_at<const Y: usize>(c: &mut Call) -> u64 {
    order(c).map_or(0, |o| place(c.cpu, o)[Y]) as u64
}

/// (UjAPI's always 0: the game keeps nowhere where an order came from.)
fn source_at(_: &mut Call) -> u64 {
    0
}

fn location(c: &mut Call, at: [u32; 2]) -> u64 {
    let words = crate::win::heap::alloc(8);
    for (i, v) in (0..).zip(at) {
        unsafe { crate::mem::write_u32(words + 4 * i, v) };
    }
    let h = c.cpu.call(N_LOCATION, &[words, words + 4]);
    crate::win::heap::free(words);
    h as u64
}

fn target_loc(c: &mut Call) -> u64 {
    let Some(o) = order(c) else { return 0 };
    let at = place(c.cpu, o);
    location(c, at)
}

fn source_loc(c: &mut Call) -> u64 {
    if order(c).is_some() { location(c, [0, 0]) } else { 0 }
}

fn target_of<const CLASS: u32>(c: &mut Call) -> u64 {
    let t = order(c).and_then(|o| target(c.cpu, o)).filter(|&t| is_a(c.cpu, t, CLASS));
    give(c, t)
}

pub const NATIVES: &[Native] = &[
    Native { name: "GetUnitOrderByIndex", signature: "(Hunit;I)Horderhandle;", handler: by_index },
    Native { name: "GetUnitOrderByOrderId", signature: "(Hunit;II)Horderhandle;", handler: by_id },
    Native { name: "GetTriggerOrder", signature: "()Horderhandle;", handler: of_event },
    Native { name: "OrderGetNext", signature: "(Horderhandle;)Horderhandle;", handler: next },
    Native { name: "OrderGetId", signature: "(Horderhandle;)I", handler: id },
    Native { name: "OrderGetTargetX", signature: "(Horderhandle;)R", handler: target_at::<0> },
    Native { name: "OrderGetTargetY", signature: "(Horderhandle;)R", handler: target_at::<1> },
    Native { name: "OrderGetTargetLoc", signature: "(Horderhandle;)Hlocation;", handler: target_loc },
    Native { name: "OrderGetSourceX", signature: "(Horderhandle;)R", handler: source_at },
    Native { name: "OrderGetSourceY", signature: "(Horderhandle;)R", handler: source_at },
    Native { name: "OrderGetSourceLoc", signature: "(Horderhandle;)Hlocation;", handler: source_loc },
    Native { name: "OrderGetTarget", signature: "(Horderhandle;)Hwidget;", handler: target_of::<WIDGET> },
    Native { name: "OrderGetTargetDestructable", signature: "(Horderhandle;)Hdestructable;", handler: target_of::<DESTRUCTABLE> },
    Native { name: "OrderGetTargetItem", signature: "(Horderhandle;)Hitem;", handler: target_of::<ITEM> },
    Native { name: "OrderGetTargetUnit", signature: "(Horderhandle;)Hunit;", handler: target_of::<UNIT> },
];
