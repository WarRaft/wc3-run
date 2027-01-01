//! UjAPI's lists of handles (docs/ujapi.md): what's put in one is held by its
//! numbers, so one removed from the game is out of it by itself; the numbers
//! go with a save. A list's an agent of the game's (a location, its only
//! use of it), so its handle's the game's: in a hashtable, in a save.
//!
//! Where ours isn't UjAPI's: an enumeration round a place goes by what was made
//! first (its own by where they are); a negative index gives nothing; a list
//! added to another, taken out of it, does what it says (its loses some).

use super::reforged_abilities::{A_BUFF, AN_ABILITY, TYPE, agent, id_of};
use super::reforged_damage::{keep, let_go};
use super::war3images::at_place;
use crate::cpu::{Call, Cpu};
use crate::game::features::Native;
use crate::win::heap;
use crate::{hook, mem};
use jass_vm::vm::saved;
use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

type Id = (u32, u32);

const fn id(c: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*c)
}

/// The classes' codes: `GetHandleBaseTypeId`'s. (An effect's any of
/// theirs, `+E..`: `EFFECT` is ours for all of them.)
pub(super) const UNIT: u32 = id(b"+w3u");
pub(super) const ITEM: u32 = id(b"item");
pub(super) const DESTRUCTABLE: u32 = id(b"+w3d");
pub(super) const WIDGET: u32 = id(b"+w3w");
const PROJECTILE: u32 = id(b"+w3B");
pub(super) const TRACKABLE: u32 = id(b"+trk");
pub(super) const EFFECT: u32 = 0;
const ANY: u32 = 1;
pub(super) const ORDER: u32 = id(b"+ord");
pub(super) const LIST: u32 = id(b"+lst");

/// Whether a class is another or comes of it (fastcall); an object's class,
/// its type's rawcode where it has one.
const IS_CLASS: u32 = 0x6F47_1910;
const M_CLASS: u32 = 0x1C;
const WIDGET_TYPE: u32 = 0x30;
/// The live agents by their numbers: a row of 8 each, -2 one in use, the
/// agent (+0xC its kind, +0x18 its second number, +0x20 gone, +0x54 the object).
const AGENTS: u32 = 0x6FAB_7788;
const ROWS: u32 = 0xC;
const HOW_MANY: u32 = 0x1C;
const USED: u32 = -2i32 as u32;
const AN_AGENT: u32 = id(b"+agl");

/// The script's state, a handle's object, an object's handle; a filter by its
/// handle and its asking; a code by its handle, run, its thread ended.
const SCRIPT_STATE: u32 = 0x6F3A_8060;
const GAME: u32 = 0x6FAB_65F4;
const OF_HANDLE: u32 = 0x6F42_8050;
const HANDLE_OF: u32 = 0x6F43_0C80;
const FILTER_OF: u32 = 0x6F3B_D950;
const M_LETS: u32 = 0x78;
const OF_CODE: u32 = 0x6F43_09A0;
const RUN: u32 = 0x6F3B_A890;
const END_THREAD: u32 = 0x6F45_3C50;

/// The game's natives.
const N_LOCATION: u32 = 0x6F3D_03B0;
const N_REMOVE_LOCATION: u32 = 0x6F3C_0DD0;
const N_SAVE_LOCATION: u32 = 0x6F3C_A4A0;
const N_LOAD_LOCATION: u32 = 0x6F3C_AD30;
const N_LOCATION_AT: [u32; 2] = [0x6F3C_0E10, 0x6F3C_0E30];
const N_TRIGGERING_TRACKABLE: u32 = 0x6F3C_3DA0;
const N_SIDES: [u32; 4] = [0x6F3C_1940, 0x6F3C_1960, 0x6F3C_1980, 0x6F3C_19A0];

static LISTS: Mutex<BTreeMap<Id, Vec<Id>>> = Mutex::new(BTreeMap::new());
/// What the filters, the codes running now are asked of, the last one's last.
static ASKED: Mutex<[Vec<u32>; 2]> = Mutex::new([Vec::new(), Vec::new()]);
pub(super) const BY_FILTER: usize = 0;
pub(super) const BY_CODE: usize = 1;

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn state(cpu: &mut dyn Cpu) -> u32 {
    hook::call_fast(cpu, SCRIPT_STATE, rd(GAME), 0, &[])
}

/// The object of a script's handle, one there is still.
pub(super) fn object(cpu: &mut dyn Cpu, handle: u32) -> Option<u32> {
    if handle < 0x10_0000 {
        return None;
    }
    let state = state(cpu);
    let o = Some(hook::call_fast(cpu, OF_HANDLE, state, 0, &[handle])).filter(|o| *o != 0)?;
    agent(cpu, id_of(o)).filter(|a| *a == o)
}

pub(super) fn handle(cpu: &mut dyn Cpu, object: Option<u32>) -> u64 {
    let Some(o) = object else { return 0 };
    if is_sprite(o) {
        return o as u64;
    }
    let state = state(cpu);
    hook::call_fast(cpu, HANDLE_OF, state, 0, &[o, 0]) as u64
}

/// A sprite's handle (`sprites`) is held as it is, in an object's place: odd,
/// as no object's is; its numbers these and itself.
const A_SPRITE: u32 = u32::MAX;

fn is_sprite(o: u32) -> bool {
    o & 1 == 1
}

fn numbers_of(o: u32) -> Id {
    if is_sprite(o) { (A_SPRITE, o) } else { id_of(o) }
}

/// What a handle in a list is: an object, a sprite.
fn one(cpu: &mut dyn Cpu, handle: u32) -> Option<u32> {
    if super::sprites::is_there(cpu, handle) { Some(handle) } else { object(cpu, handle) }
}

/// The object of its numbers, by the table alone.
pub(super) fn live((row, serial): Id) -> Option<u32> {
    if row == A_SPRITE {
        return Some(serial).filter(|&h| super::sprites::is_left(h));
    }
    let table = rd(AGENTS);
    if row >> 31 != 0 || row >= rd(table + HOW_MANY) {
        return None;
    }
    let row = rd(table + ROWS) + row * 8;
    let a = if rd(row) == USED { rd(row + 4) } else { 0 };
    (a != 0 && rd(a + 0xC) == AN_AGENT && rd(a + 0x18) == serial && rd(a + 0x20) == 0).then(|| rd(a + 0x54)).filter(|o| *o != 0)
}

/// An object's class. (One table of methods, one class: asked once.)
pub(super) fn class_of(cpu: &mut dyn Cpu, o: u32) -> u32 {
    static CLASSES: Mutex<Option<HashMap<u32, u32>>> = Mutex::new(None);
    let methods = rd(o);
    if let Some(c) = CLASSES.lock().unwrap().get_or_insert_default().get(&methods) {
        return *c;
    }
    let c = hook::call_fast(cpu, rd(methods + M_CLASS), o, 0, &[]);
    CLASSES.lock().unwrap().get_or_insert_default().insert(methods, c);
    c
}

/// Whether an object's of a class, by its code or by ours for a kind.
pub(super) fn is_a(cpu: &mut dyn Cpu, o: u32, base: u32) -> bool {
    match base {
        ANY => return true,
        _ if is_sprite(o) => return false,
        EFFECT => return class_of(cpu, o) >> 16 == id(b"\0\0+E"),
        AN_ABILITY => return comes_of(cpu, o, AN_ABILITY) && !comes_of(cpu, o, A_BUFF),
        _ => {}
    }
    comes_of(cpu, o, base)
}

fn comes_of(cpu: &mut dyn Cpu, o: u32, base: u32) -> bool {
    if is_sprite(o) {
        return false;
    }
    static KNOWN: Mutex<Option<HashMap<(u32, u32), bool>>> = Mutex::new(None);
    let class = class_of(cpu, o);
    if class == base {
        return true;
    }
    if let Some(v) = KNOWN.lock().unwrap().get_or_insert_default().get(&(class, base)) {
        return *v;
    }
    let v = hook::call_fast(cpu, IS_CLASS, class, base, &[]) != 0;
    KNOWN.lock().unwrap().get_or_insert_default().insert((class, base), v);
    v
}

/// Its type's rawcode, 0 for what has none.
fn type_of(cpu: &mut dyn Cpu, o: u32) -> u32 {
    if comes_of(cpu, o, WIDGET) || comes_of(cpu, o, PROJECTILE) {
        rd(o + WIDGET_TYPE)
    } else if comes_of(cpu, o, AN_ABILITY) {
        rd(o + TYPE)
    } else {
        0
    }
}

/// All there are of a class, the first made first: by their second numbers,
/// one more for each made.
fn every(cpu: &mut dyn Cpu, base: u32) -> Vec<u32> {
    let table = rd(AGENTS);
    let mut found = Vec::new();
    for row in 0..rd(table + HOW_MANY) {
        let at = rd(table + ROWS) + row * 8;
        let a = if rd(at) == USED { rd(at + 4) } else { 0 };
        if a == 0 || rd(a + 0xC) != AN_AGENT {
            continue;
        }
        let made = rd(a + 0x18);
        if let Some(o) = live((row, made)).filter(|&o| is_a(cpu, o, base)) {
            found.push((made, row, o));
        }
    }
    found.sort_unstable();
    found.into_iter().map(|f| f.2).collect()
}

/// A native's first argument, a list.
fn list(c: &mut Call, n: u32) -> Option<Id> {
    let h = c.arg(n);
    let id = id_of(object(c.cpu, h)?);
    LISTS.lock().unwrap().contains_key(&id).then_some(id)
}

/// Whether an object's a list of ours.
pub(super) fn is_list(o: u32) -> bool {
    LISTS.lock().unwrap().contains_key(&id_of(o))
}

/// What a list holds that's there still; the rest is out of it from now.
fn held(list: Id) -> Vec<u32> {
    let mut lists = LISTS.lock().unwrap();
    let Some(l) = lists.get_mut(&list) else { return Vec::new() };
    let mut now = Vec::with_capacity(l.len());
    l.retain(|&id| live(id).map(|o| now.push(o)).is_some());
    now
}

fn add(list: Id, o: u32) -> bool {
    let mut lists = LISTS.lock().unwrap();
    let Some(l) = lists.get_mut(&list) else { return false };
    let id = numbers_of(o);
    if l.contains(&id) {
        return false;
    }
    l.push(id);
    true
}

fn take(list: Id, o: u32) -> bool {
    let mut lists = LISTS.lock().unwrap();
    let Some(l) = lists.get_mut(&list) else { return false };
    let was = l.len();
    l.retain(|&i| i != numbers_of(o));
    l.len() != was
}

pub(super) fn with<R>(words: &[u32], f: impl FnOnce(u32) -> R) -> R {
    let at = heap::alloc(words.len() as u32 * 4);
    words.iter().zip(0..).for_each(|(&w, i)| unsafe { mem::write_u32(at + i * 4, w) });
    let r = f(at);
    heap::free(at);
    r
}

fn create(c: &mut Call) -> u64 {
    let h = with(&[0], |zero| c.cpu.call(N_LOCATION, &[zero, zero]));
    if let Some(o) = object(c.cpu, h) {
        let mut lists = LISTS.lock().unwrap();
        lists.retain(|id, _| live(*id).is_some());
        lists.insert(id_of(o), Vec::new());
    }
    h as u64
}

fn destroy(c: &mut Call) -> u64 {
    if let Some(l) = list(c, 0) {
        LISTS.lock().unwrap().remove(&l);
        let h = c.arg(0);
        c.cpu.call(N_REMOVE_LOCATION, &[h]);
    }
    0
}

fn clear(c: &mut Call) -> u64 {
    if let Some(l) = list(c, 0) {
        LISTS.lock().unwrap().insert(l, Vec::new());
    }
    0
}

fn add_handle(c: &mut Call) -> u64 {
    let h = c.arg(1);
    if let (Some(l), Some(o)) = (list(c, 0), one(c.cpu, h)) {
        add(l, o);
    }
    0
}

fn remove_handle(c: &mut Call) -> u64 {
    let h = c.arg(1);
    if let (Some(l), Some(o)) = (list(c, 0), one(c.cpu, h)) {
        take(l, o);
    }
    0
}

/// `f` of all the second list holds on the first: how many it did.
fn each_of(c: &mut Call, f: fn(Id, u32) -> bool) -> u64 {
    let (Some(to), Some(from)) = (list(c, 0), list(c, 1)) else { return 0 };
    held(from).into_iter().filter(|&o| f(to, o)).count() as u64
}

fn add_list(c: &mut Call) -> u64 {
    each_of(c, add)
}

fn remove_list(c: &mut Call) -> u64 {
    each_of(c, take)
}

/// How many weren't there any more. (Any question of the list puts them out
/// already.)
fn remove_empty(c: &mut Call) -> u64 {
    let Some(l) = list(c, 0) else { return 0 };
    let had = LISTS.lock().unwrap().get(&l).map_or(0, Vec::len);
    (had - held(l).len()) as u64
}

fn contains(c: &mut Call) -> u64 {
    let h = c.arg(1);
    let (Some(l), Some(o)) = (list(c, 0), one(c.cpu, h)) else { return 0 };
    held(l).contains(&o) as u64
}

/// All a native's list holds, what a filter or a code's asked of now
/// (`sprites`).
pub(super) fn held_by(c: &mut Call) -> Vec<u32> {
    list(c, 0).map_or(Vec::new(), held)
}

pub(super) fn asked_now(by: usize) -> Option<u32> {
    ASKED.lock().unwrap()[by].last().copied()
}

/// What of the world a sprite's of.
pub(super) fn with_sprite(cpu: &mut dyn Cpu, sprite: u32) -> Option<u32> {
    every(cpu, ANY).into_iter().find(|&o| [WIDGET, EFFECT, PROJECTILE, TRACKABLE].into_iter().any(|k| is_a(cpu, o, k)) && rd(o + 0x28) == sprite)
}

/// Those a list holds of a class; of a type, if one's given.
fn of(c: &mut Call, base: u32, kind: Option<u32>) -> Vec<u32> {
    let Some(l) = list(c, 0) else { return Vec::new() };
    held(l).into_iter().filter(|&o| is_a(c.cpu, o, base) && kind.is_none_or(|k| type_of(c.cpu, o) == k)).collect()
}

fn contains_type(c: &mut Call) -> u64 {
    let kind = c.arg(1);
    let all = of(c, ANY, None);
    all.into_iter().any(|o| type_of(c.cpu, o) == kind || comes_of(c.cpu, o, kind)) as u64
}

fn count<const BASE: u32>(c: &mut Call) -> u64 {
    of(c, BASE, None).len() as u64
}

fn count_ex(c: &mut Call) -> u64 {
    let base = c.arg(1);
    of(c, base, None).len() as u64
}

/// The one at an index of these.
fn at(c: &mut Call, all: Vec<u32>, index: u32) -> u64 {
    let o = all.get(index as usize).copied();
    handle(c.cpu, o)
}

fn by_index<const BASE: u32>(c: &mut Call) -> u64 {
    let (all, i) = (of(c, BASE, None), c.arg(1));
    at(c, all, i)
}

fn by_index_ex(c: &mut Call) -> u64 {
    let (base, i) = (c.arg(1), c.arg(2));
    let all = of(c, base, None);
    at(c, all, i)
}

fn by_type(c: &mut Call) -> u64 {
    let (kind, i) = (c.arg(1), c.arg(2));
    let all = of(c, ANY, Some(kind));
    at(c, all, i)
}

// Through a filter, to a code.

fn asked_of<const BASE: u32>(c: &mut Call, by: usize) -> u64 {
    let last = ASKED.lock().unwrap()[by].last().copied();
    let o = last.filter(|&o| is_a(c.cpu, o, BASE));
    handle(c.cpu, o)
}

fn filtered<const BASE: u32>(c: &mut Call) -> u64 {
    asked_of::<BASE>(c, BY_FILTER)
}

fn enumerated<const BASE: u32>(c: &mut Call) -> u64 {
    asked_of::<BASE>(c, BY_CODE)
}

/// Those of these the filter lets (0: all of them), asked one after another.
fn let_by(c: &mut Call, all: Vec<u32>, filter: u32) -> Vec<Id> {
    let filter = if filter == 0 { 0 } else { hook::call_fast(c.cpu, FILTER_OF, filter, 0, &[]) };
    keep(filter);
    let mut lets = Vec::new();
    for id in all.into_iter().map(numbers_of).collect::<Vec<_>>() {
        // (A filter may take some away.)
        let Some(o) = live(id) else { continue };
        if filter != 0 {
            ASKED.lock().unwrap()[BY_FILTER].push(o);
            let yes = hook::call_fast(c.cpu, rd(rd(filter) + M_LETS), filter, 0, &[]) != 0;
            ASKED.lock().unwrap()[BY_FILTER].pop();
            if !yes {
                continue;
            }
        }
        lets.push(id);
    }
    let_go(c.cpu, filter);
    lets
}

/// The same as they are.
pub(super) fn let_through(c: &mut Call, all: Vec<u32>, filter: u32) -> Vec<u32> {
    let_by(c, all, filter).into_iter().filter_map(live).collect()
}

/// These, those the filter lets, put in the native's list.
pub(super) fn put(c: &mut Call, all: Vec<u32>, filter: u32) {
    let Some(l) = list(c, 0) else { return };
    for id in let_by(c, all, filter) {
        if let Some(o) = live(id) {
            add(l, o);
        }
    }
}

/// A unit's abilities or its buffs through a filter (the second argument) to
/// a code (the third): whether there was one.
fn through<const BUFFS: bool>(c: &mut Call) -> u64 {
    let all = if BUFFS { super::reforged_abilities::of_unit(c, true) } else { super::reforged_abilities::listed(c) };
    let (filter, code) = (c.arg(1), c.arg(2));
    let lets = let_through(c, all, filter);
    let any = !lets.is_empty();
    run(c, lets, code);
    any as u64
}

pub(super) fn run(c: &mut Call, all: Vec<u32>, code: u32) {
    if code == 0 {
        return;
    }
    let state = state(c.cpu);
    let code = hook::call_fast(c.cpu, OF_CODE, state, 0, &[code]);
    keep(code);
    for id in all.into_iter().map(numbers_of).collect::<Vec<_>>() {
        let Some(o) = live(id).filter(|_| code != 0) else { continue };
        ASKED.lock().unwrap()[BY_CODE].push(o);
        with(&[0, 0], |r| {
            hook::call_fast(c.cpu, RUN, code, 0, &[r, r + 4, 1, 0, 0]);
            if rd(r + 4) != 0 {
                hook::call_fast(c.cpu, END_THREAD, rd(r + 4), 0, &[]);
            }
        });
        ASKED.lock().unwrap()[BY_CODE].pop();
    }
    let_go(c.cpu, code);
}

fn for_each(c: &mut Call) -> u64 {
    let (all, code) = (of(c, ANY, None), c.arg(1));
    run(c, all, code);
    0
}

fn for_each_of(c: &mut Call) -> u64 {
    let (base, code) = (c.arg(1), c.arg(2));
    let all = of(c, base, None);
    run(c, all, code);
    0
}

fn for_each_of_type(c: &mut Call) -> u64 {
    let (base, kind, code) = (c.arg(1), c.arg(2), c.arg(3));
    let all = of(c, base, Some(kind));
    run(c, all, code);
    0
}

fn enum_by_id(c: &mut Call) -> u64 {
    let (base, filter) = (c.arg(1), c.arg(2));
    let mut all = every(c.cpu, base);
    all.reverse();
    put(c, all, filter);
    0
}

fn enum_by_type(c: &mut Call) -> u64 {
    let (base, kind, filter) = (c.arg(1), c.arg(2), c.arg(3));
    let mut all = every(c.cpu, base);
    all.reverse();
    all.retain(|&o| type_of(c.cpu, o) == kind);
    put(c, all, filter);
    0
}

/// Of a class, where `within` has them: what has a place in the world.
fn places(cpu: &mut dyn Cpu, base: u32, within: impl Fn(f32, f32) -> bool) -> Vec<u32> {
    let mut all = every(cpu, base);
    all.retain(|&o| {
        (is_a(cpu, o, EFFECT) || [WIDGET, PROJECTILE, TRACKABLE].into_iter().any(|k| comes_of(cpu, o, k))) && {
            let [x, y] = at_place(cpu, o);
            within(x, y)
        }
    });
    all
}

pub(super) fn round(cpu: &mut dyn Cpu, base: u32, [x, y, r]: [f32; 3]) -> Vec<u32> {
    if ![x, y, r].iter().all(|v| v.is_finite()) || r < 0.0 {
        return Vec::new();
    }
    places(cpu, base, |a, b| (a - x) * (a - x) + (b - y) * (b - y) <= r * r)
}

pub(super) fn reals<const N: usize>(c: &mut Call, from: u32) -> [f32; N] {
    std::array::from_fn(|i| f32::from_bits(rd(c.arg(from + i as u32))))
}

fn range(c: &mut Call, base: u32, filter: u32) -> u64 {
    let at = reals(c, 1);
    let all = round(c.cpu, base, at);
    put(c, all, filter);
    0
}

/// The effects round a place through a filter to a code: not those attached,
/// which have no place of their own.
fn effects_in_range(c: &mut Call) -> u64 {
    let (at, filter, code) = (reals(c, 0), c.arg(3), c.arg(4));
    let mut all = round(c.cpu, EFFECT, at);
    all.retain(|&e| super::reforged_effects::place_of(e).is_some());
    let lets = let_through(c, all, filter);
    run(c, lets, code);
    0
}

/// No event is an effect's (UjAPI has none either).
fn no_effect(_: &mut Call) -> u64 {
    0
}

fn range_of(c: &mut Call, base: u32, filter: u32) -> u64 {
    let loc = c.arg(1);
    if loc != 0 {
        let [r] = reals(c, 2);
        let [x, y] = N_LOCATION_AT.map(|n| f32::from_bits(c.cpu.call(n, &[loc])));
        let all = round(c.cpu, base, [x, y, r]);
        put(c, all, filter);
    }
    0
}

/// A rect's: left, bottom, right, top.
pub(super) fn sides(c: &mut Call, rect: u32) -> Option<[f32; 4]> {
    (rect != 0).then(|| N_SIDES.map(|n| f32::from_bits(c.cpu.call(n, &[rect]))))
}

fn rect(c: &mut Call, base: u32, filter: u32) -> u64 {
    let r = c.arg(1);
    if let Some([left, bottom, right, top]) = sides(c, r) {
        let all = places(c.cpu, base, |x, y| (left..=right).contains(&x) && (bottom..=top).contains(&y));
        put(c, all, filter);
    }
    0
}

fn in_range<const BASE: u32>(c: &mut Call) -> u64 {
    let filter = c.arg(4);
    range(c, BASE, filter)
}

fn in_range_of<const BASE: u32>(c: &mut Call) -> u64 {
    let filter = c.arg(3);
    range_of(c, BASE, filter)
}

fn in_rect<const BASE: u32>(c: &mut Call) -> u64 {
    let filter = c.arg(2);
    rect(c, BASE, filter)
}

fn in_range_ex(c: &mut Call) -> u64 {
    let (base, filter) = (c.arg(4), c.arg(5));
    range(c, base, filter)
}

fn in_range_of_ex(c: &mut Call) -> u64 {
    let (base, filter) = (c.arg(3), c.arg(4));
    range_of(c, base, filter)
}

fn in_rect_ex(c: &mut Call) -> u64 {
    let (base, filter) = (c.arg(2), c.arg(3));
    rect(c, base, filter)
}

/// A unit's abilities, its buffs.
fn of_unit<const BASE: u32>(c: &mut Call) -> u64 {
    let (u, filter) = (c.arg(1), c.arg(2));
    if let Some(u) = object(c.cpu, u).filter(|&u| is_a(c.cpu, u, UNIT)) {
        let mut all = super::reforged_abilities::abilities(c.cpu, u);
        all.retain(|&a| is_a(c.cpu, a, BASE));
        put(c, all, filter);
    }
    0
}

fn orders_of_unit(c: &mut Call) -> u64 {
    let (u, filter) = (c.arg(1), c.arg(2));
    if let Some(u) = object(c.cpu, u).filter(|&u| is_a(c.cpu, u, UNIT)) {
        let all = super::unit_ways::orders(c.cpu, u);
        put(c, all, filter);
    }
    0
}

// In a hashtable, in a save.

fn save_handle(c: &mut Call) -> u64 {
    if list(c, 3).is_none() {
        return 0;
    }
    let args = [0, 1, 2, 3].map(|n| c.arg(n));
    c.cpu.call(N_SAVE_LOCATION, &args) as u64
}

fn load_handle(c: &mut Call) -> u64 {
    let args = [0, 1, 2].map(|n| c.arg(n));
    let h = c.cpu.call(N_LOAD_LOCATION, &args);
    if object(c.cpu, h).is_some_and(is_list) { h as u64 } else { 0 }
}

pub fn forget() {
    LISTS.lock().unwrap().clear();
    *ASKED.lock().unwrap() = [Vec::new(), Vec::new()];
}

pub fn save(w: &mut Vec<u8>) {
    let lists = LISTS.lock().unwrap();
    saved::u32(w, lists.len() as u32);
    for (id, l) in lists.iter() {
        for v in [id.0, id.1, l.len() as u32] {
            saved::u32(w, v);
        }
        for id in l {
            saved::u32(w, id.0);
            saved::u32(w, id.1);
        }
    }
}

pub fn load(r: &mut saved::Reader) -> Result<(), String> {
    forget();
    for _ in 0..r.u32()? {
        let id = (r.u32()?, r.u32()?);
        let l = (0..r.u32()?).map(|_| Ok((r.u32()?, r.u32()?))).collect::<Result<_, String>>()?;
        LISTS.lock().unwrap().insert(id, l);
    }
    Ok(())
}

macro_rules! kinds {
    ($($name:literal $type:literal $base:expr;)+) => {
        &[$(
            Native { name: concat!("HandleListGet", $name, "Count"), signature: "(Hhandlelist;)I", handler: count::<{ $base }> },
            Native { name: concat!("HandleListGet", $name, "ByIndex"), signature: concat!("(Hhandlelist;I)H", $type, ";"), handler: by_index::<{ $base }> },
            Native { name: concat!("HandleListGetEnum", $name), signature: concat!("()H", $type, ";"), handler: enumerated::<{ $base }> },
            Native { name: concat!("HandleListGetFilter", $name), signature: concat!("()H", $type, ";"), handler: filtered::<{ $base }> },
        )+]
    };
}

macro_rules! enums {
    ($($name:literal $base:expr;)+) => {
        &[$(
            Native { name: concat!("HandleListEnum", $name, "InRange"), signature: "(Hhandlelist;RRRHboolexpr;)V", handler: in_range::<{ $base }> },
            Native { name: concat!("HandleListEnum", $name, "InRangeOfLoc"), signature: "(Hhandlelist;Hlocation;RHboolexpr;)V", handler: in_range_of::<{ $base }> },
            Native { name: concat!("HandleListEnum", $name, "InRect"), signature: "(Hhandlelist;Hrect;Hboolexpr;)V", handler: in_rect::<{ $base }> },
        )+]
    };
}

/// UjAPI's: trackables round a point, to a code.
fn trackables_in_range(c: &mut Call) -> u64 {
    let (at, filter, code) = (reals(c, 0), c.arg(3), c.arg(4));
    let all = round(c.cpu, TRACKABLE, at);
    let lets = let_through(c, all, filter);
    run(c, lets, code);
    0
}

fn triggering_trackable(c: &mut Call) -> u64 {
    c.cpu.call(N_TRIGGERING_TRACKABLE, &[]) as u64
}

pub const NATIVES: &[&[Native]] = &[
    &[
        Native { name: "EnumUnitAbilities", signature: "(Hunit;Hboolexpr;C)B", handler: through::<false> },
        Native { name: "EnumUnitBuffs", signature: "(Hunit;Hboolexpr;C)B", handler: through::<true> },
        Native { name: "GetFilterAbility", signature: "()Hability;", handler: filtered::<AN_ABILITY> },
        Native { name: "GetEnumAbility", signature: "()Hability;", handler: enumerated::<AN_ABILITY> },
        Native { name: "GetFilterBuff", signature: "()Hbuff;", handler: filtered::<A_BUFF> },
        Native { name: "GetEnumBuff", signature: "()Hbuff;", handler: enumerated::<A_BUFF> },
        Native { name: "HandleListCreate", signature: "()Hhandlelist;", handler: create },
        Native { name: "HandleListDestroy", signature: "(Hhandlelist;)V", handler: destroy },
        Native { name: "HandleListClear", signature: "(Hhandlelist;)V", handler: clear },
        Native { name: "HandleListAddHandle", signature: "(Hhandlelist;Hhandle;)V", handler: add_handle },
        Native { name: "HandleListRemoveHandle", signature: "(Hhandlelist;Hhandle;)V", handler: remove_handle },
        Native { name: "HandleListAddList", signature: "(Hhandlelist;Hhandlelist;)I", handler: add_list },
        Native { name: "HandleListRemoveList", signature: "(Hhandlelist;Hhandlelist;)I", handler: remove_list },
        Native { name: "HandleListRemoveEmpty", signature: "(Hhandlelist;)I", handler: remove_empty },
        Native { name: "HandleListContainsHandle", signature: "(Hhandlelist;Hhandle;)B", handler: contains },
        Native { name: "HandleListContainsTypeId", signature: "(Hhandlelist;I)B", handler: contains_type },
        Native { name: "HandleListGetCount", signature: "(Hhandlelist;)I", handler: count::<ANY> },
        Native { name: "HandleListGetCountEx", signature: "(Hhandlelist;I)I", handler: count_ex },
        Native { name: "HandleListGetHandleByIndex", signature: "(Hhandlelist;I)Hhandle;", handler: by_index::<ANY> },
        Native { name: "HandleListGetHandleByIndexEx", signature: "(Hhandlelist;II)Hhandle;", handler: by_index_ex },
        Native { name: "HandleListGetHandleById", signature: "(Hhandlelist;II)Hhandle;", handler: by_type },
        Native { name: "HandleListGetEnumHandle", signature: "()Hhandle;", handler: enumerated::<ANY> },
        Native { name: "HandleListGetFilterHandle", signature: "()Hhandle;", handler: filtered::<ANY> },
        Native { name: "HandleListForEach", signature: "(Hhandlelist;C)V", handler: for_each },
        Native { name: "HandleListForEachById", signature: "(Hhandlelist;IC)V", handler: for_each_of },
        Native { name: "HandleListForEachByIdEx", signature: "(Hhandlelist;IIC)V", handler: for_each_of_type },
        Native { name: "HandleListEnumById", signature: "(Hhandlelist;IHboolexpr;)V", handler: enum_by_id },
        Native { name: "HandleListEnumByIdEx", signature: "(Hhandlelist;IIHboolexpr;)V", handler: enum_by_type },
        Native { name: "HandleListEnumInRangeEx", signature: "(Hhandlelist;RRRIHboolexpr;)V", handler: in_range_ex },
        Native { name: "HandleListEnumInRangeOfLocEx", signature: "(Hhandlelist;Hlocation;RIHboolexpr;)V", handler: in_range_of_ex },
        Native { name: "HandleListEnumInRectEx", signature: "(Hhandlelist;Hrect;IHboolexpr;)V", handler: in_rect_ex },
        Native { name: "HandleListEnumUnitAbilities", signature: "(Hhandlelist;Hunit;Hboolexpr;)V", handler: of_unit::<AN_ABILITY> },
        Native { name: "HandleListEnumUnitBuffs", signature: "(Hhandlelist;Hunit;Hboolexpr;)V", handler: of_unit::<A_BUFF> },
        Native { name: "HandleListEnumUnitOrders", signature: "(Hhandlelist;Hunit;Hboolexpr;)V", handler: orders_of_unit },
        Native { name: "GetTriggerTrackable", signature: "()Htrackable;", handler: triggering_trackable },
        Native { name: "GetFilterSpecialEffect", signature: "()Heffect;", handler: filtered::<EFFECT> },
        Native { name: "GetEnumSpecialEffect", signature: "()Heffect;", handler: enumerated::<EFFECT> },
        Native { name: "GetTriggerSpecialEffect", signature: "()Heffect;", handler: no_effect },
        Native { name: "EnumSpecialEffectsInRange", signature: "(RRRHboolexpr;C)V", handler: effects_in_range },
        Native { name: "GetFilterTrackable", signature: "()Htrackable;", handler: filtered::<TRACKABLE> },
        Native { name: "GetEnumTrackable", signature: "()Htrackable;", handler: enumerated::<TRACKABLE> },
        Native { name: "EnumTrackablesInRange", signature: "(RRRHboolexpr;C)V", handler: trackables_in_range },
        Native { name: "SaveHandleList", signature: "(Hhashtable;IIHhandlelist;)B", handler: save_handle },
        Native { name: "LoadHandleList", signature: "(Hhashtable;II)Hhandlelist;", handler: load_handle },
    ],
    kinds! {
        "Agent" "agent" ANY;
        "Widget" "widget" WIDGET;
        "Unit" "unit" UNIT;
        "Item" "item" ITEM;
        "Destructable" "destructable" DESTRUCTABLE;
        "Effect" "effect" EFFECT;
        "Projectile" "projectile" PROJECTILE;
        "Ability" "ability" AN_ABILITY;
        "Buff" "buff" A_BUFF;
        "Order" "orderhandle" ORDER;
    },
    enums! {
        "" ANY;
        "Agents" ANY;
        "Widgets" WIDGET;
        "Units" UNIT;
        "Items" ITEM;
        "Destructables" DESTRUCTABLE;
        "SpecialEffects" EFFECT;
        "Projectiles" PROJECTILE;
    },
];
