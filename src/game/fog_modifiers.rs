//! UjAPI's natives of fog modifiers (docs/ujapi.md): whom one is for, what it
//! does, where, and the fog worked out at once.
//!
//! One has its state as the constants' own bits (`FOG_OF_WAR_MASKED` and on,
//! the kind of its place, started, shared, after the units), so it's read and
//! set there; the game looks at it each time it works the fog out.

use super::features::Native;
use super::handlelists::{reals, with};
use super::reforged_abilities::{rd, wr};
use crate::cpu::Call;
use crate::hook;

/// Agents by their handles (fastcall).
const MODIFIER_OF: u32 = 0x6F3B_DDD0;
const PLAYER_OF: u32 = 0x6F3B_D4D0;
const RECT_OF: u32 = 0x6F3B_DB90;
const NUMBER: u32 = 0x30;
/// A rect's: its edges, as a modifier's are kept; a location's x, y.
const EDGES: u32 = 0x24;
const N_PLAYER: u32 = 0x6F3B_BB30;
const N_RECT: u32 = 0x6F3D_0A20;
const N_LOCATION_X: u32 = 0x6F3C_0E10;
const N_LOCATION_Y: u32 = 0x6F3C_0E30;
/// The game, its fog, worked out anew (fastcall).
const GAME: u32 = 0x6FAB_65F4;
const FOG: u32 = 0x34;
const WORK_OUT: u32 = 0x6F40_A8F0;

/// A modifier: its state's bits, its players' (a word), the radius, the
/// edges (the least y, x, the greatest), the point (x, y, z), a location it
/// goes by.
const STATE: u32 = 0x20;
const PLAYERS: u32 = 0x24;
const RADIUS: u32 = 0x2C;
const RECT: u32 = 0x30;
const POINT: u32 = 0x40;
const LOCATION: u32 = 0x4C;

const BY_RECT: u32 = 8;
const BY_RADIUS: u32 = 16;
const BY_LOCATION: u32 = 32;
const STATES: u32 = 0x1FF;
/// Over the greatest map from corner to corner: the game makes room for each
/// row of a radius, and falls of one too great.
const MOST: f32 = 100_000.0;

fn first(c: &mut Call) -> Option<u32> {
    let h = c.arg(0);
    let m = if h == 0 { 0 } else { hook::call_fast(c.cpu, MODIFIER_OF, h, 0, &[]) };
    (m != 0).then_some(m)
}

fn real(at: u32) -> f32 {
    f32::from_bits(rd(at))
}

fn put(at: u32, v: f32) {
    if v.is_finite() {
        wr(at, v.to_bits());
    }
}

fn work_out(c: &mut Call) -> u64 {
    let game = rd(GAME);
    let fog = if game == 0 { 0 } else { rd(game + FOG) };
    if fog != 0 {
        hook::call_fast(c.cpu, WORK_OUT, fog, 0, &[]);
    }
    0
}

// Whom it's for.

fn players(m: u32) -> u32 {
    rd(m + PLAYERS) & 0xFFFF
}

fn set_players(m: u32, to: u32) {
    wr(m + PLAYERS, to & 0xFFFF);
}

/// The bit of a player's handle.
fn bit(c: &mut Call) -> Option<u32> {
    let h = c.arg(1);
    let p = if h == 0 { 0 } else { hook::call_fast(c.cpu, PLAYER_OF, h, 0, &[]) };
    (p != 0).then(|| 1 << (rd(p + NUMBER) & 0xF))
}

fn is_mask(c: &mut Call) -> u64 {
    let of = c.arg(1);
    first(c).is_some_and(|m| players(m) & of != 0) as u64
}

fn mask(c: &mut Call) -> u64 {
    first(c).map_or(0, players) as u64
}

fn set_mask(c: &mut Call) -> u64 {
    let to = c.arg(1);
    if let Some(m) = first(c) {
        set_players(m, to);
    }
    0
}

/// The last of them, as UjAPI's.
fn player(c: &mut Call) -> u64 {
    match first(c).map_or(0, players) {
        0 => 0,
        of => c.cpu.call(N_PLAYER, &[of.ilog2()]) as u64,
    }
}

fn change(c: &mut Call, f: fn(u32, u32) -> u32) -> u64 {
    if let (Some(m), Some(bit)) = (first(c), bit(c)) {
        set_players(m, f(players(m), bit));
    }
    0
}

// What it does.

fn is_state(c: &mut Call) -> u64 {
    let of = c.arg(1) & STATES;
    first(c).is_some_and(|m| rd(m + STATE) & of != 0) as u64
}

fn set_state(c: &mut Call) -> u64 {
    let (mut of, on) = (c.arg(1) & STATES, c.arg(2) != 0);
    if let Some(m) = first(c) {
        // (The game would look at the location it hasn't.)
        if on && rd(m + LOCATION) == 0 {
            of &= !BY_LOCATION;
        }
        let was = rd(m + STATE);
        wr(m + STATE, if on { was | of } else { was & !of });
    }
    0
}

// Where.

fn by_rect(m: u32) -> bool {
    rd(m + STATE) & BY_RECT != 0
}

/// The edges: the least x, y, the greatest.
fn edges(m: u32) -> [f32; 4] {
    [RECT + 4, RECT, RECT + 12, RECT + 8].map(|at| real(m + at))
}

fn set_edges(m: u32, [x, y, a, b]: [f32; 4]) {
    if [x, y, a, b].iter().all(|v| v.is_finite()) {
        for (at, v) in [(4, x.min(a)), (0, y.min(b)), (12, x.max(a)), (8, y.max(b))] {
            put(m + RECT + at, v);
        }
    }
}

/// The location one goes by: it holds it, so it's there though the script has
/// removed it.
fn location(m: u32) -> Option<u32> {
    let l = rd(m + LOCATION);
    (rd(m + STATE) & BY_LOCATION != 0 && l != 0).then_some(l + EDGES)
}

/// From now on by a point of its own, where its location is: the script's
/// location isn't to be moved.
fn settle(m: u32) {
    if let Some(l) = location(m) {
        (0..2).for_each(|i| wr(m + POINT + i * 4, rd(l + i * 4)));
        wr(m + STATE, rd(m + STATE) & !BY_LOCATION | BY_RADIUS);
    }
}

/// x (0), y (1): a rect's are its middle's.
fn place(m: u32, i: u32) -> f32 {
    if by_rect(m) {
        let e = edges(m);
        (e[i as usize] + e[i as usize + 2]) / 2.0
    } else {
        real(location(m).unwrap_or(m + POINT) + i * 4)
    }
}

fn set_place(m: u32, i: u32, to: f32) {
    if by_rect(m) {
        let mut e = edges(m);
        let by = to - place(m, i);
        e[i as usize] += by;
        e[i as usize + 2] += by;
        set_edges(m, e);
    } else {
        settle(m);
        put(m + POINT + i * 4, to);
    }
}

fn coordinate<const I: u32>(c: &mut Call) -> u64 {
    first(c).map_or(0.0, |m| place(m, I)).to_bits() as u64
}

fn set_coordinate<const I: u32>(c: &mut Call) -> u64 {
    let [to] = reals(c, 1);
    if let Some(m) = first(c) {
        set_place(m, I, to);
    }
    0
}

/// What a rect hasn't: 0, and not to be set.
fn of_point(c: &mut Call, at: u32) -> u64 {
    first(c).filter(|m| !by_rect(*m)).map_or(0, |m| rd(m + at)) as u64
}

fn set_z(m: u32, to: f32) {
    if !by_rect(m) {
        put(m + POINT + 8, to);
    }
}

fn set_radius(m: u32, to: f32) {
    if !by_rect(m) {
        put(m + RADIUS, to.clamp(0.0, MOST));
    }
}

fn set_z_of(c: &mut Call) -> u64 {
    let [to] = reals(c, 1);
    if let Some(m) = first(c) {
        set_z(m, to);
    }
    0
}

fn set_radius_of(c: &mut Call) -> u64 {
    let [to] = reals(c, 1);
    if let Some(m) = first(c) {
        set_radius(m, to);
    }
    0
}

/// Its place and a third number: its radius, its z.
fn set_with(c: &mut Call, third: fn(u32, f32)) -> u64 {
    let [x, y, more] = reals(c, 1);
    if let Some(m) = first(c) {
        set_place(m, 0, x);
        set_place(m, 1, y);
        third(m, more);
    }
    0
}

fn set_position(c: &mut Call) -> u64 {
    let [x, y] = reals(c, 1);
    if let Some(m) = first(c) {
        set_place(m, 0, x);
        set_place(m, 1, y);
    }
    0
}

fn set_location(c: &mut Call) -> u64 {
    let l = c.arg(1);
    if let Some(m) = first(c).filter(|_| l != 0) {
        for (i, native) in [(0, N_LOCATION_X), (1, N_LOCATION_Y)] {
            let v = c.cpu.call(native, &[l]);
            set_place(m, i, f32::from_bits(v));
        }
    }
    0
}

/// A new rect, the script's own.
fn rect(c: &mut Call) -> u64 {
    let Some(m) = first(c).filter(|m| by_rect(*m)) else { return 0 };
    let e = edges(m).map(f32::to_bits);
    with(&e, |at| c.cpu.call(N_RECT, &[at, at + 4, at + 8, at + 12])) as u64
}

fn set_rect(c: &mut Call) -> u64 {
    let h = c.arg(1);
    let r = if h == 0 { 0 } else { hook::call_fast(c.cpu, RECT_OF, h, 0, &[]) };
    if let Some(m) = first(c).filter(|m| r != 0 && by_rect(*m)) {
        (0..4).for_each(|i| wr(m + RECT + i * 4, rd(r + EDGES + i * 4)));
    }
    0
}

fn set_rect_ex(c: &mut Call) -> u64 {
    let e = reals(c, 1);
    if let Some(m) = first(c).filter(|m| by_rect(*m)) {
        set_edges(m, e);
    }
    0
}

pub const NATIVES: &[Native] = &[
    Native { name: "FogUpdate", signature: "()V", handler: work_out },
    Native { name: "IsFogModifierPlayerMask", signature: "(Hfogmodifier;I)B", handler: is_mask },
    Native { name: "GetFogModifierPlayerMask", signature: "(Hfogmodifier;)I", handler: mask },
    Native { name: "SetFogModifierPlayerMask", signature: "(Hfogmodifier;I)V", handler: set_mask },
    Native { name: "GetFogModifierForPlayer", signature: "(Hfogmodifier;)Hplayer;", handler: player },
    Native { name: "SetFogModifierForPlayer", signature: "(Hfogmodifier;Hplayer;)V", handler: |c| change(c, |_, bit| bit) },
    Native { name: "AddFogModifierPlayer", signature: "(Hfogmodifier;Hplayer;)V", handler: |c| change(c, |all, bit| all | bit) },
    Native { name: "RemoveFogModifierPlayer", signature: "(Hfogmodifier;Hplayer;)V", handler: |c| change(c, |all, bit| all & !bit) },
    Native { name: "IsFogModifierFogState", signature: "(Hfogmodifier;Hfogstate;)B", handler: is_state },
    Native { name: "SetFogModifierFogState", signature: "(Hfogmodifier;Hfogstate;B)V", handler: set_state },
    Native { name: "GetFogModifierX", signature: "(Hfogmodifier;)R", handler: coordinate::<0> },
    Native { name: "SetFogModifierX", signature: "(Hfogmodifier;R)V", handler: set_coordinate::<0> },
    Native { name: "GetFogModifierY", signature: "(Hfogmodifier;)R", handler: coordinate::<1> },
    Native { name: "SetFogModifierY", signature: "(Hfogmodifier;R)V", handler: set_coordinate::<1> },
    Native { name: "GetFogModifierZ", signature: "(Hfogmodifier;)R", handler: |c| of_point(c, POINT + 8) },
    Native { name: "SetFogModifierZ", signature: "(Hfogmodifier;R)V", handler: set_z_of },
    Native { name: "GetFogModifierRadius", signature: "(Hfogmodifier;)R", handler: |c| of_point(c, RADIUS) },
    Native { name: "SetFogModifierRadius", signature: "(Hfogmodifier;R)V", handler: set_radius_of },
    Native { name: "SetFogModifierRadiusEx", signature: "(Hfogmodifier;RRR)V", handler: |c| set_with(c, set_radius) },
    Native { name: "SetFogModifierPosition", signature: "(Hfogmodifier;RR)V", handler: set_position },
    Native { name: "SetFogModifierPositionWithZ", signature: "(Hfogmodifier;RRR)V", handler: |c| set_with(c, set_z) },
    Native { name: "SetFogModifierPositionLoc", signature: "(Hfogmodifier;Hlocation;)V", handler: set_location },
    Native { name: "GetFogModifierRect", signature: "(Hfogmodifier;)Hrect;", handler: rect },
    Native { name: "SetFogModifierRect", signature: "(Hfogmodifier;Hrect;)V", handler: set_rect },
    Native { name: "SetFogModifierRectEx", signature: "(Hfogmodifier;RRRR)V", handler: set_rect_ex },
];
