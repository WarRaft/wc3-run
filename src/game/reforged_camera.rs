//! Reforged's natives of the camera, what's drawn of the world (docs/reforged-api.md).
//!
//! The game's camera has eight fields (0 to 7): Reforged's others (8 to 13)
//! are kept here, going in time as the game's own, and put into the view the
//! game makes (its matrices: what's seen, clicked and found on the screen
//! reads them back). An eased way of the camera sets the game's own fields
//! anew each frame.
//!
//! The camera is each player's own: nothing here is in the game's state. What
//! a map set is saved, as the game saves its camera.

use crate::cpu::{Call, Cpu, Handler};
use crate::game::features::{self, Native};
use crate::game::reforged_abilities::agent;
use crate::game::stages::{self, Stage};
use crate::win::heap;
use crate::{hook, mem};
use jass_vm::vm::saved;
use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

/// The interface (0: none yet), its camera, the panels of a cinematic, how
/// it's shown (1 going, 3 gone: the cinematic's panels are on the screen).
const GAME_UI: u32 = 0x6FAB_4F80;
const CAMERA: u32 = 0x254;
const PANELS: u32 = 0x400;
const SHOWN: u32 = 0x180;
/// A frame's methods: hidden, shown.
const HIDE: u32 = 0xD0;
const SHOW: u32 = 0xD4;

/// A camera's field (thiscall): set (the field, the value, in how many
/// seconds, 1: degrees), its way in time stopped (the field).
const SET: u32 = 0x6F30_5A60;
const STOP_FIELD: u32 = 0x6F30_4190;
/// The camera's: the way of its target stopped; all stopped (1: the target
/// too); put to the game's own (the seconds).
const STOP_PAN: u32 = 0x6F30_69F0;
const STOP: u32 = 0x6F30_6B00;
const RESET: u32 = 0x6F30_6D80;
/// The target moved (x, y, the seconds, z, 1: with it).
const PAN: u32 = 0x6F30_7140;
/// A step of the wheel, a turn by Insert and Delete.
const WHEEL: u32 = 0x6F30_8C60;
const TURN: u32 = 0x6F30_8CA0;
/// Each frame (thiscall: the seconds).
const FRAME: u32 = 0x6F30_63D0;
/// A place put within the bounds, on the ground (thiscall: where to, it):
/// each frame the target's too, the height over the ground then added.
const BOUND: u32 = 0x6F30_3070;
/// Where the target is, a place (three reals) read.
const PLACE: u32 = 0x1A4;
const GET_PLACE: u32 = 0x6F47_43A0;
/// A camera of the engine's told the device (thiscall: its rectangle, 0): for
/// the drawing, and for what's under the pointer; the game's camera's.
const VIEW: u32 = 0x6F4E_6C80;
const ENGINES: u32 = 0x34;
/// The device's view (fastcall: where to; 4 by 3 reals) read, set.
const GET_VIEW: u32 = 0x6F52_6710;
const SET_VIEW: u32 = 0x6F52_6650;
/// The camera on a unit, by its key pressed twice; where that's called from
/// for a group's key, a hero's, an idle worker's.
const TO_UNIT: u32 = 0x6F2F_8EF0;
const BY_KEYS: [u32; 3] = [0x6F38_27B3, 0x6F37_6C96, 0x6F35_7706];

/// The natives there are of the fields.
const N_SET: u32 = 0x6F3B_48B0;
const N_ADJUST: u32 = 0x6F3B_48F0;
const N_GET: u32 = 0x6F3B_4CD0;
const N_SETUP_SET: u32 = 0x6F3C_D800;
const N_SETUP_GET: u32 = 0x6F3C_D830;
const N_FORCED: u32 = 0x6F3C_D960;
/// A setup by its handle (fastcall), applied (thiscall: with the target, in
/// time, the height, with it, all in one time, that time); where its target is.
const SETUP_OF: u32 = 0x6F3C_0830;
const APPLY: u32 = 0x6F3D_FAC0;
const DESTINATION: u32 = 0xA4;
/// A rect by its handle (fastcall): its least y, x, its most.
const RECT_OF: u32 = 0x6F3B_DB90;
const RECT: u32 = 0x24;
/// A script's string's characters.
const STRING_TEXT: u32 = 0x6F3B_AA40;
/// An object's two numbers, that a save keeps.
const NUMBERS: u32 = 0xC;

/// The clocks: the game's, the one of what's each player's own; which one a
/// value of the camera's goes by (its distance) its agent's flags say.
const CLOCKS: u32 = 0x6FAB_73D8;
const GAME_CLOCK: u32 = 0x14;
const OWN_CLOCK: u32 = 0x68;
const DISTANCE: u32 = 0xFC;
const AGENT: u32 = 0x6F03_FA30;
const AGENT_FLAGS: u32 = 0x14;
const NOT_IN_STEP: u32 = 0x8000_0000;
const TIME: u32 = 0x40;

/// The game's own fields, then ours: turned in the view (degrees in, radians
/// out, as the others' angles), the depth of field's, the target's height.
const OWN: usize = 8;
const FIRST: u32 = OWN as u32;
const EXTRAS: usize = 6;
const TURNS: usize = 3;
const FOCUS: usize = 3;
const BLUR: usize = 4;
const HEIGHT: usize = 5;
/// The fields the wheel, Insert and Delete change: all the game puts back to
/// its own then.
const BY_INPUT: u16 = 0x7F;
/// How long a field takes there.
const INPUT_TIME: f32 = 1.0;
/// Past a blocker's edge by this.
const OUT: f32 = 1.0;

type Id = (u32, u32);

/// A field of ours on its way.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Way {
    from: f32,
    by: f32,
    since: f64,
    takes: f32,
}

impl Way {
    fn at(&self, now: f64) -> f32 {
        let done = if self.takes > 0.0 { ((now - self.since) / self.takes as f64).clamp(0.0, 1.0) as f32 } else { 1.0 };
        self.from + self.by * done
    }
}

/// How an eased way goes: it gains speed for `up` seconds, loses it for the
/// last `down`; the speed in them as `(1 + bend) u - bend u²` of the whole.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Ease {
    takes: f32,
    up: f32,
    down: f32,
    bend: f32,
}

impl Ease {
    fn new(takes: f32, up: f32, down: f32, bend: f32) -> Ease {
        let (mut up, mut down) = (up.max(0.0), down.max(0.0));
        let both = up + down;
        if both > takes {
            (up, down) = (up * takes / both, down * takes / both);
        }
        // (Under -1 it would first go back.)
        Ease { takes, up, down, bend: bend.max(-1.0) }
    }

    /// What part of the way is done after `t` seconds.
    fn at(&self, t: f32) -> f32 {
        if t >= self.takes {
            return 1.0;
        }
        let t = t.max(0.0);
        let k = self.bend;
        let gained = |u: f32| (1.0 + k) * u * u / 2.0 - k * u * u * u / 3.0;
        let whole = self.takes - self.up - self.down + (self.up + self.down) * gained(1.0);
        let left = self.takes - t;
        if t < self.up {
            self.up * gained(t / self.up) / whole
        } else if left < self.down {
            1.0 - self.down * gained(left / self.down) / whole
        } else {
            (self.up * gained(1.0) + t - self.up) / whole
        }
    }
}

/// The camera going to a setup eased.
#[derive(Clone, Debug)]
struct Smooth {
    ease: Ease,
    since: f64,
    /// Each field still going (the game's own, then ours): from, by.
    fields: [Option<(f32, f32)>; OWN + EXTRAS],
    pan: Option<[(f32, f32); 2]>,
}

#[derive(Clone, Default, Debug, PartialEq)]
struct Setup {
    label: String,
    kind: u32,
    /// Our fields, as given, and in how many seconds.
    fields: [(f32, f32); EXTRAS],
}

struct Kept {
    /// The clock these go by, 0 for none yet.
    clock: u32,
    extras: [Way; EXTRAS],
    smooth: Option<Smooth>,
    setups: BTreeMap<Id, Setup>,
    kind: u32,
    /// Which fields the player's input changes, a bit each.
    input: u16,
    lock: bool,
    /// Rects the target may not go into, whether each is on.
    blockers: BTreeMap<Id, bool>,
    no_terrain: bool,
    no_sky: bool,
    no_panels: bool,
}

impl Kept {
    const NEW: Kept = Kept {
        clock: 0,
        extras: [Way { from: 0.0, by: 0.0, since: 0.0, takes: 0.0 }; EXTRAS],
        smooth: None,
        setups: BTreeMap::new(),
        kind: 0,
        input: BY_INPUT,
        lock: true,
        blockers: BTreeMap::new(),
        no_terrain: false,
        no_sky: false,
        no_panels: false,
    };

    fn turned(&self) -> bool {
        self.extras[..TURNS].iter().any(|w| w.from != 0.0 || w.by != 0.0)
    }

    fn raised(&self) -> bool {
        self.extras[HEIGHT].from != 0.0 || self.extras[HEIGHT].by != 0.0
    }
}

static KEPT: Mutex<Kept> = Mutex::new(Kept::NEW);
static HOOKS: Mutex<Vec<(u32, hook::Switch)>> = Mutex::new(Vec::new());
/// Ours is setting the game's fields; the player's input is.
static OURS: AtomicBool = AtomicBool::new(false);
static INPUT: AtomicBool = AtomicBool::new(false);

fn kept<R>(f: impl FnOnce(&mut Kept) -> R) -> R {
    f(&mut KEPT.lock().unwrap())
}

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

/// A real a native is given (by its address); 0 for what's no number.
fn real(at: u32) -> f32 {
    Some(f32::from_bits(rd(at))).filter(|v| v.is_finite()).unwrap_or(0.0)
}

fn camera() -> Option<u32> {
    let ui = rd(GAME_UI);
    (ui != 0).then(|| rd(ui + CAMERA)).filter(|c| *c != 0)
}

/// A clock's time (0 for none).
fn time(clock: u32) -> f64 {
    let clocks = rd(CLOCKS);
    if clocks == 0 || clock == 0 {
        return 0.0;
    }
    let at = clocks + clock + TIME;
    f32::from_bits(rd(at)) as f64 + rd(at + 4) as f64 * f32::from_bits(rd(at + 8)) as f64
}

/// The time the camera's own fields go by: a clock of the player's own, in a
/// game loaded the game's; ours goes on by the new one from where it was.
fn now(cpu: &mut dyn Cpu) -> f64 {
    let clock = camera().map_or(OWN_CLOCK, |c| {
        let a = hook::call_fast(cpu, AGENT, rd(c + DISTANCE + 8), rd(c + DISTANCE + 12), &[]);
        if a != 0 && rd(a + AGENT_FLAGS) & NOT_IN_STEP == 0 { GAME_CLOCK } else { OWN_CLOCK }
    });
    let now = time(clock);
    kept(|k| {
        if k.clock != clock {
            let by = now - time(k.clock);
            k.extras.iter_mut().for_each(|w| w.since += by);
            k.smooth.iter_mut().for_each(|s| s.since += by);
            k.clock = clock;
        }
    });
    now
}

/// Floats and the like where the guest reads or writes them.
fn with_room<R>(size: u32, f: impl FnOnce(u32) -> R) -> R {
    let at = heap::alloc(size);
    let r = f(at);
    heap::free(at);
    r
}

/// The hooks on as what's kept needs them.
fn switches() {
    let jvm = features::program().is_some();
    let (hidden, on) = kept(|k| {
        let smooth = k.smooth.is_some();
        let extras = k.extras.iter().any(|w| w.from != 0.0 || w.by != 0.0);
        let setups = k.setups.values().any(|s| s.fields != [(0.0, 0.0); EXTRAS]);
        let input = k.input != BY_INPUT;
        let on: Vec<(u32, bool)> = vec![
            (N_SET, jvm),
            (N_ADJUST, jvm),
            (N_GET, jvm),
            (N_SETUP_SET, jvm),
            (N_SETUP_GET, jvm),
            (SET, smooth || input),
            (STOP_FIELD, smooth || input),
            (STOP_PAN, smooth),
            (STOP, extras || smooth),
            (RESET, extras),
            (APPLY, extras || setups),
            (WHEEL, input),
            (TURN, input),
            (FRAME, smooth || k.no_panels),
            (BOUND, k.raised() || k.blockers.values().any(|on| *on)),
            (VIEW, k.turned()),
            (TO_UNIT, !k.lock),
        ];
        let mut hidden = 0;
        for (off, those) in [(k.no_sky, &SKY[..]), (k.no_terrain, &TERRAIN[..])] {
            hidden |= those.iter().filter(|_| off).fold(0, |all, s| all | 1u32 << *s as u32);
        }
        (hidden, on)
    });
    stages::HIDDEN.store(hidden, Ordering::Relaxed);
    let hooks = HOOKS.lock().unwrap();
    for (at, on) in on {
        hooks.iter().filter(|h| h.0 == at).for_each(|h| hook::set_switch(&h.1, on));
    }
}

/// What's drawn of the sky; of the ground, on it and by it.
const SKY: [Stage; 1] = [Stage::Sky];
const TERRAIN: [Stage; 7] = [Stage::Ground, Stage::FogOfWar, Stage::GroundShadows, Stage::WaterShadows, Stage::Footprints, Stage::Water, Stage::Ubersplats];

// The fields.

fn extra(field: u32) -> Option<usize> {
    let i = field.wrapping_sub(FIRST) as usize;
    (i < EXTRAS).then_some(i)
}

/// The shortest way about.
fn turn_by(from: f32, to: f32) -> f32 {
    let by = (to - from).rem_euclid(TAU);
    if by > PI { by - TAU } else { by }
}

/// One of ours to go to a value (degrees), or by one.
fn extra_goes(cpu: &mut dyn Cpu, i: usize, value: f32, takes: f32, adjust: bool) {
    let now = now(cpu);
    kept(|k| {
        let from = k.extras[i].at(now);
        let value = if i < TURNS { value.to_radians() } else { value };
        let by = match (adjust, i < TURNS) {
            (true, _) => value,
            (false, true) => turn_by(from, value),
            (false, false) => value - from,
        };
        k.extras[i] = if takes > 0.0 { Way { from, by, since: now, takes } } else { Way { from: if adjust { from + by } else { value }, by: 0.0, since: now, takes: 0.0 } };
        if let Some(s) = &mut k.smooth {
            s.fields[OWN + i] = None;
        }
    });
    switches();
}

/// Those of ours the camera has stopped where they are.
fn extras_stop(cpu: &mut dyn Cpu) {
    let now = now(cpu);
    kept(|k| k.extras.iter_mut().for_each(|w| *w = Way { from: w.at(now), ..Way::default() }));
}

fn set_field(c: &mut Call, original: u32) -> u32 {
    set_or_adjust(c, original, false)
}

fn adjust_field(c: &mut Call, original: u32) -> u32 {
    set_or_adjust(c, original, true)
}

fn set_or_adjust(c: &mut Call, original: u32, adjust: bool) -> u32 {
    let args = [c.arg(0), c.arg(1), c.arg(2)];
    if args[0] < FIRST {
        // (What it goes from, or by, is where an eased way has it now.)
        go(c.cpu);
        let_go(args[0]);
        return c.cpu.call(original, &args);
    }
    if let Some(i) = extra(args[0]) {
        extra_goes(c.cpu, i, real(args[1]), real(args[2]), adjust);
    }
    0
}

fn get_field(c: &mut Call, original: u32) -> u32 {
    let field = c.arg(0);
    go(c.cpu);
    if field < FIRST {
        return c.cpu.call(original, &[field]);
    }
    let now = now(c.cpu);
    extra(field).map_or(0, |i| kept(|k| k.extras[i].at(now)).to_bits())
}

// The setups.

fn numbers(at: u32) -> Id {
    (rd(at + NUMBERS), rd(at + NUMBERS + 4))
}

fn setup(cpu: &mut dyn Cpu, handle: u32) -> Option<u32> {
    if handle == 0 {
        return None;
    }
    Some(hook::call_fast(cpu, SETUP_OF, handle, 0, &[])).filter(|s| *s != 0)
}

fn setup_set_field(c: &mut Call, original: u32) -> u32 {
    let args = [c.arg(0), c.arg(1), c.arg(2), c.arg(3)];
    if args[1] < FIRST {
        return c.cpu.call(original, &args);
    }
    let (Some(i), Some(s)) = (extra(args[1]), setup(c.cpu, args[0])) else { return 0 };
    let to = (real(args[2]), real(args[3]).max(0.0));
    kept(|k| k.setups.entry(numbers(s)).or_default().fields[i] = to);
    switches();
    0
}

fn setup_get_field(c: &mut Call, original: u32) -> u32 {
    let (handle, field) = (c.arg(0), c.arg(1));
    if field < FIRST {
        return c.cpu.call(original, &[handle, field]);
    }
    let (Some(i), Some(s)) = (extra(field), setup(c.cpu, handle)) else { return 0 };
    kept(|k| k.setups.get(&numbers(s)).map_or(0.0, |s| s.fields[i].0)).to_bits()
}

/// A setup applied: ours with the game's.
fn apply(c: &mut Call, original: u32) -> u32 {
    let s = c.ecx;
    let args: [u32; 6] = std::array::from_fn(|i| c.arg(i as u32));
    let r = hook::call_fast(c.cpu, original, s, 0, &args);
    let forced = (args[4] != 0).then(|| real(args[5]));
    let fields = kept(|k| k.setups.get(&numbers(s)).map(|s| s.fields)).unwrap_or_default();
    for (i, (value, takes)) in fields.into_iter().enumerate() {
        extra_goes(c.cpu, i, value, forced.unwrap_or(takes), false);
    }
    r
}

/// A script's string (a `TRIGSTR_` one looked up); nothing for none.
fn text(cpu: &mut dyn Cpu, string: u32) -> String {
    let at = if string == 0 { 0 } else { cpu.call(STRING_TEXT, &[string]) };
    if at == 0 { String::new() } else { unsafe { mem::read_text(at) } }
}

fn set_label(c: &mut Call) -> u64 {
    let (handle, label) = (c.arg(0), c.arg(1));
    let Some(s) = setup(c.cpu, handle) else { return 0 };
    let label = text(c.cpu, label);
    kept(|k| k.setups.entry(numbers(s)).or_default().label = label);
    0
}

fn get_label(c: &mut Call) -> u64 {
    let handle = c.arg(0);
    let label = setup(c.cpu, handle).and_then(|s| kept(|k| k.setups.get(&numbers(s)).map(|s| s.label.clone())));
    super::frames::give_string(c.cpu, label.unwrap_or_default())
}

fn set_setup_kind(c: &mut Call) -> u64 {
    let (handle, kind) = (c.arg(0), c.arg(1));
    if let Some(s) = setup(c.cpu, handle) {
        kept(|k| k.setups.entry(numbers(s)).or_default().kind = kind);
    }
    0
}

fn setup_kind(c: &mut Call) -> u64 {
    let handle = c.arg(0);
    setup(c.cpu, handle).map_or(0, |s| kept(|k| k.setups.get(&numbers(s)).map_or(0, |s| s.kind))) as u64
}

fn set_kind(c: &mut Call) -> u64 {
    let kind = c.arg(0);
    kept(|k| k.kind = kind);
    0
}

fn kind(_: &mut Call) -> u64 {
    kept(|k| k.kind) as u64
}

// The eased way.

/// One of the game's fields (radians for an angle), by the original.
fn game_field(cpu: &mut dyn Cpu, field: u32) -> f32 {
    let get = original(N_GET).unwrap_or(N_GET);
    f32::from_bits(cpu.call(get, &[field]))
}

fn is_angle(field: usize) -> bool {
    (2..=5).contains(&field) || (OWN..OWN + TURNS).contains(&field)
}

fn original(at: u32) -> Option<u32> {
    HOOKS.lock().unwrap().iter().find(|h| h.0 == at).map(|h| h.1.original)
}

/// Ours at the game's, by its originals: not taken for another's.
fn ours<R>(f: impl FnOnce() -> R) -> R {
    let was = OURS.swap(true, Ordering::Relaxed);
    let r = f();
    OURS.store(was, Ordering::Relaxed);
    r
}

fn apply_smooth(c: &mut Call) -> u64 {
    let (handle, pan) = (c.arg(0), c.arg(1) != 0);
    let [takes, up, down, bend] = [2, 3, 4, 5].map(|i| real(c.arg(i)));
    let Some(s) = setup(c.cpu, handle) else { return 0 };
    go(c.cpu);
    let id = numbers(s);
    let Some(camera) = camera().filter(|_| takes > 0.0) else {
        let time = c.arg(2);
        c.cpu.call(N_FORCED, &[handle, pan as u32, time]);
        return 0;
    };
    let extras = kept(|k| k.setups.get(&id).map(|s| s.fields)).unwrap_or_default();
    let now = now(c.cpu);
    let mut fields = [None; OWN + EXTRAS];
    for (i, to) in fields.iter_mut().enumerate() {
        let (from, there) = if i < OWN {
            let get = original(N_SETUP_GET).unwrap_or(N_SETUP_GET);
            (game_field(c.cpu, i as u32), f32::from_bits(c.cpu.call(get, &[handle, i as u32])))
        } else {
            (kept(|k| k.extras[i - OWN].at(now)), extras[i - OWN].0)
        };
        *to = Some((from, if is_angle(i) { turn_by(from, there.to_radians()) } else { there - from }));
    }
    // What was going stops: the camera's own mode again, no unit followed.
    if let Some(stop) = original(STOP) {
        hook::call_fast(c.cpu, stop, camera, 0, &[pan as u32]);
    }
    let from = place(c.cpu, camera);
    let pan = pan.then(|| [0, 1].map(|i| (from[i], f32::from_bits(rd(s + DESTINATION + i as u32 * 4)) - from[i])));
    kept(|k| {
        k.extras.iter_mut().for_each(|w| *w = Way { from: w.at(now), ..Way::default() });
        k.smooth = Some(Smooth { ease: Ease::new(takes, up, down, bend), since: now, fields, pan });
    });
    switches();
    go(c.cpu);
    0
}

/// Where the target is.
fn place(cpu: &mut dyn Cpu, camera: u32) -> [f32; 3] {
    with_room(12, |at| {
        hook::call_fast(cpu, GET_PLACE, camera + PLACE, 0, &[at]);
        [0, 4, 8].map(|o| f32::from_bits(rd(at + o)))
    })
}

/// The eased way's fields as they are by now.
fn go(cpu: &mut dyn Cpu) {
    let Some(s) = kept(|k| k.smooth.clone()) else { return };
    let Some(camera) = camera() else { return };
    let Some(set) = original(SET) else { return };
    let t = (now(cpu) - s.since) as f32;
    let done = s.ease.at(t);
    ours(|| {
        for (i, f) in s.fields.iter().enumerate() {
            let Some((from, by)) = f else { continue };
            let v = from + by * done;
            if i < OWN {
                hook::call_fast(cpu, set, camera, 0, &[i as u32, v.to_bits(), 0, 0]);
            } else {
                kept(|k| k.extras[i - OWN] = Way { from: v, ..Way::default() });
            }
        }
        if let Some(p) = s.pan {
            let [x, y] = p.map(|(from, by)| (from + by * done).to_bits());
            hook::call_fast(cpu, PAN, camera, 0, &[x, y, 0, 0, 0]);
        }
    });
    if t >= s.ease.takes {
        kept(|k| k.smooth = None);
    }
    switches();
}

/// Another sets a field of the game's: the eased way leaves it. Not by the
/// player's input, if the map said so.
fn on_set(c: &mut Call, original: u32) -> u32 {
    let args = [c.arg(0), c.arg(1), c.arg(2), c.arg(3)];
    if !let_go(args[0]) {
        return 0;
    }
    hook::call_fast(c.cpu, original, c.ecx, c.edx, &args)
}

fn on_stop_field(c: &mut Call, original: u32) -> u32 {
    let field = c.arg(0);
    if !let_go(field) {
        return 0;
    }
    hook::call_fast(c.cpu, original, c.ecx, c.edx, &[field])
}

fn let_go(field: u32) -> bool {
    if OURS.load(Ordering::Relaxed) {
        return true;
    }
    kept(|k| {
        // (8 and 9 are the game's own there, that go with the distance and
        // the angle.)
        let of = match field {
            8 => 0,
            9 => 2,
            f => f,
        };
        if INPUT.load(Ordering::Relaxed) && k.input >> of & 1 == 0 {
            return false;
        }
        if let Some(s) = &mut k.smooth
            && let Some(f) = s.fields[..OWN].get_mut(field as usize)
        {
            *f = None;
        }
        true
    })
}

fn on_stop_pan(c: &mut Call, original: u32) -> u32 {
    if !OURS.load(Ordering::Relaxed) {
        kept(|k| k.smooth.iter_mut().for_each(|s| s.pan = None));
    }
    hook::call_fast(c.cpu, original, c.ecx, c.edx, &[])
}

/// All stopped (`StopCamera`, a reset): ours too.
fn on_stop(c: &mut Call, original: u32) -> u32 {
    let target = c.arg(0);
    if !INPUT.load(Ordering::Relaxed) && !OURS.load(Ordering::Relaxed) {
        extras_stop(c.cpu);
        kept(|k| k.smooth.iter_mut().for_each(|s| s.fields[OWN..].fill(None)));
    }
    hook::call_fast(c.cpu, original, c.ecx, c.edx, &[target])
}

fn on_reset(c: &mut Call, original: u32) -> u32 {
    let takes = c.arg(0);
    let r = hook::call_fast(c.cpu, original, c.ecx, c.edx, &[takes]);
    let takes = f32::from_bits(takes);
    (0..EXTRAS).for_each(|i| extra_goes(c.cpu, i, 0.0, takes, false));
    r
}

// The player's input.

fn on_wheel(c: &mut Call, original: u32) -> u32 {
    let step = c.arg(0);
    let was = camera().map(|c| rd(c + 0x20));
    let r = by_input(c, original, &[step]);
    ours_by_input(c, was != camera().map(|c| rd(c + 0x20)));
    r
}

fn on_turn(c: &mut Call, original: u32) -> u32 {
    let args = [c.arg(0), c.arg(1)];
    let r = by_input(c, original, &args);
    ours_by_input(c, true);
    r
}

fn by_input(c: &mut Call, original: u32, args: &[u32]) -> u32 {
    INPUT.store(true, Ordering::Relaxed);
    let r = hook::call_fast(c.cpu, original, c.ecx, c.edx, args);
    INPUT.store(false, Ordering::Relaxed);
    r
}

/// Ours the input may change go back to 0, as the game's own do.
fn ours_by_input(c: &mut Call, did: bool) {
    let input = kept(|k| k.input);
    for i in (0..EXTRAS).filter(|i| did && input >> (OWN + i) & 1 != 0) {
        extra_goes(c.cpu, i, 0.0, INPUT_TIME, false);
    }
}

fn set_by_input(c: &mut Call) -> u64 {
    let (field, on) = (c.arg(0) as usize, c.arg(1) != 0);
    if field < OWN + EXTRAS {
        kept(|k| if on { k.input |= 1 << field } else { k.input &= !(1 << field) });
        switches();
    }
    0
}

fn by_input_now(c: &mut Call) -> u64 {
    let field = c.arg(0) as usize;
    (field < OWN + EXTRAS && kept(|k| k.input) >> field & 1 != 0) as u64
}

fn set_lock(c: &mut Call) -> u64 {
    let on = c.arg(0) != 0;
    kept(|k| k.lock = on);
    switches();
    0
}

fn lock(_: &mut Call) -> u64 {
    kept(|k| k.lock) as u64
}

/// The camera to a unit: not by a key when the map said so.
fn on_to_unit(c: &mut Call, original: u32) -> u32 {
    if BY_KEYS.contains(&rd(c.esp)) {
        return 0;
    }
    let unit = c.arg(0);
    hook::call_fast(c.cpu, original, c.ecx, c.edx, &[unit])
}

// The blockers.

fn blocker(c: &mut Call) -> Option<Id> {
    let handle = c.arg(0);
    let r = if handle == 0 { 0 } else { hook::call_fast(c.cpu, RECT_OF, handle, 0, &[]) };
    (r != 0).then(|| numbers(r))
}

fn add_blocker(c: &mut Call) -> u64 {
    block(c, true)
}

fn enable_blocker(c: &mut Call) -> u64 {
    let on = c.arg(1) != 0;
    block(c, on)
}

fn block(c: &mut Call, on: bool) -> u64 {
    if let Some(id) = blocker(c) {
        kept(|k| k.blockers.insert(id, on));
        switches();
    }
    0
}

/// A rect: its least x, y, its most.
type Box2 = [f32; 4];

fn within(b: &Box2, x: f32, y: f32) -> bool {
    x > b[0] && x < b[2] && y > b[1] && y < b[3]
}

/// Where a target asked for at x, y may be: out of every blocker, the
/// nearest place at an edge of one that `allowed` lets it be at.
fn out_of(blockers: &[Box2], x: f32, y: f32, mut allowed: impl FnMut(f32, f32) -> bool) -> (f32, f32) {
    let free = |x: f32, y: f32| !blockers.iter().any(|b| within(b, x, y));
    if free(x, y) {
        return (x, y);
    }
    // (Past an edge of its own or of another's: blockers side by side.)
    let mut xs = vec![x];
    let mut ys = vec![y];
    for b in blockers {
        xs.extend([b[0] - OUT, b[2] + OUT]);
        ys.extend([b[1] - OUT, b[3] + OUT]);
    }
    let mut all: Vec<(f32, f32)> = xs.iter().flat_map(|x| ys.iter().map(|y| (*x, *y))).filter(|(x, y)| free(*x, *y)).collect();
    let far = |p: &(f32, f32)| (p.0 - x).powi(2) + (p.1 - y).powi(2);
    all.sort_by(|a, b| far(a).total_cmp(&far(b)));
    all.into_iter().find(|p| allowed(p.0, p.1)).unwrap_or((x, y))
}

/// The bounds', then the blockers', then a height of its own in place of the
/// ground's.
fn on_bound(c: &mut Call, original: u32) -> u32 {
    let to = c.arg(0);
    let r = out_of_blockers(c, original);
    let now = now(c.cpu);
    if let Some(z) = kept(|k| k.raised().then(|| k.extras[HEIGHT].at(now))) {
        wr(to + 8, z.to_bits());
    }
    r
}

fn out_of_blockers(c: &mut Call, original: u32) -> u32 {
    let (camera, to, from) = (c.ecx, c.arg(0), c.arg(1));
    let r = hook::call_fast(c.cpu, original, camera, c.edx, &[to, from]);
    let ids: Vec<Id> = kept(|k| k.blockers.iter().filter(|b| *b.1).map(|b| *b.0).collect());
    let mut blockers: Vec<Box2> = Vec::new();
    for id in ids {
        if let Some(r) = agent(c.cpu, id) {
            let [y0, x0, y1, x1] = [0, 4, 8, 12].map(|o| f32::from_bits(rd(r + RECT + o)));
            blockers.push([x0, y0, x1, y1]);
        }
    }
    let [x, y] = [0, 4].map(|o| f32::from_bits(rd(to + o)));
    if !blockers.iter().any(|b| within(b, x, y)) {
        return r;
    }
    let cpu = &mut *c.cpu;
    with_room(24, |at| {
        let mut bound = |x: f32, y: f32| {
            wr(at + 12, x.to_bits());
            wr(at + 16, y.to_bits());
            wr(at + 20, 0);
            hook::call_fast(cpu, original, camera, 0, &[at, at + 12]);
            [0, 4, 8].map(|o| f32::from_bits(rd(at + o)))
        };
        let (x, y) = out_of(&blockers, x, y, |x, y| {
            let b = bound(x, y);
            (b[0] - x).abs() < OUT / 2.0 && (b[1] - y).abs() < OUT / 2.0
        });
        let b = bound(x, y);
        (0..3).for_each(|i| wr(to + i * 4, b[i as usize].to_bits()));
    });
    r
}

// The view.

/// A row a side of the world (x, y, z), then the place; what's right of the
/// camera, up, ahead of it.
type View = [[f32; 3]; 4];

/// What a view is times for the camera to look up, to its left, and lean,
/// about itself.
fn turned([pitch, yaw, roll]: [f32; TURNS]) -> [[f32; 3]; 3] {
    let mul = |a: [[f32; 3]; 3], b: [[f32; 3]; 3]| -> [[f32; 3]; 3] { std::array::from_fn(|r| std::array::from_fn(|c| (0..3).map(|k| a[r][k] * b[k][c]).sum())) };
    let ((sp, cp), (sy, cy), (sr, cr)) = (pitch.sin_cos(), yaw.sin_cos(), roll.sin_cos());
    let y = [[cy, 0.0, -sy], [0.0, 1.0, 0.0], [sy, 0.0, cy]];
    let p = [[1.0, 0.0, 0.0], [0.0, cp, sp], [0.0, -sp, cp]];
    let r = [[cr, sr, 0.0], [-sr, cr, 0.0], [0.0, 0.0, 1.0]];
    mul(mul(y, p), r)
}

fn on_view(c: &mut Call, original: u32) -> u32 {
    let (engines, args) = (c.ecx, [c.arg(0), c.arg(1)]);
    let r = hook::call_fast(c.cpu, original, engines, c.edx, &args);
    if camera().is_none_or(|c| rd(c + ENGINES) != engines) {
        return r;
    }
    let now = now(c.cpu);
    let by = turned(kept(|k| [0, 1, 2].map(|i| k.extras[i].at(now))));
    with_room(48, |at| {
        hook::call_fast(c.cpu, GET_VIEW, at, 0, &[]);
        let view: View = std::array::from_fn(|r| std::array::from_fn(|c| f32::from_bits(rd(at + (r * 12 + c * 4) as u32))));
        for (i, v) in view.iter().flat_map(|row| (0..3).map(|c| (0..3).map(|k| row[k] * by[k][c]).sum::<f32>())).enumerate() {
            wr(at + i as u32 * 4, v.to_bits());
        }
        hook::call_fast(c.cpu, SET_VIEW, at, 0, &[]);
    });
    r
}

/// The depth of field's: kept, nothing drawn by them.
fn focus(c: &mut Call) -> u64 {
    let v = real(c.arg(0)).max(0.0);
    extra_goes(c.cpu, FOCUS, v, 0.0, false);
    0
}

fn blur(c: &mut Call) -> u64 {
    let v = real(c.arg(0)).max(0.0);
    extra_goes(c.cpu, BLUR, v, 0.0, false);
    0
}

// What's shown.

fn show_terrain(c: &mut Call) -> u64 {
    let on = c.arg(0) != 0;
    kept(|k| k.no_terrain = !on);
    switches();
    0
}

fn show_sky(c: &mut Call) -> u64 {
    let on = c.arg(0) != 0;
    kept(|k| k.no_sky = !on);
    switches();
    0
}

fn hide_panels(c: &mut Call) -> u64 {
    let hide = c.arg(0) != 0;
    let was = kept(|k| std::mem::replace(&mut k.no_panels, hide));
    switches();
    if was != hide {
        panels(c.cpu, !hide);
    }
    0
}

/// A cinematic's panels, while there's one, shown or not.
fn panels(cpu: &mut dyn Cpu, show: bool) {
    let ui = rd(GAME_UI);
    let frame = if ui == 0 || !matches!(rd(ui + SHOWN), 1..=3) { 0 } else { rd(ui + PANELS) };
    if frame != 0 {
        let method = rd(rd(frame) + if show { SHOW } else { HIDE });
        hook::call_fast(cpu, method, frame, 0, &[]);
    }
}

/// Before the camera's own look at itself, each frame.
fn on_frame(c: &mut Call, original: u32) -> u32 {
    let secs = c.arg(0);
    go(c.cpu);
    if kept(|k| k.no_panels) {
        panels(c.cpu, false);
    }
    hook::call_fast(c.cpu, original, c.ecx, c.edx, &[secs])
}

// The hooks, the save.

type Around = fn(&mut Call, u32) -> u32;

/// The hooks (off till a map asks): how many bytes of arguments they pop.
const AROUND: &[(u32, u16, Around)] = &[
    (N_SET, 0, set_field),
    (N_ADJUST, 0, adjust_field),
    (N_GET, 0, get_field),
    (N_SETUP_SET, 0, setup_set_field),
    (N_SETUP_GET, 0, setup_get_field),
    (SET, 16, on_set),
    (STOP_FIELD, 4, on_stop_field),
    (STOP_PAN, 0, on_stop_pan),
    (STOP, 4, on_stop),
    (RESET, 4, on_reset),
    (APPLY, 24, apply),
    (WHEEL, 4, on_wheel),
    (TURN, 8, on_turn),
    (FRAME, 4, on_frame),
    (BOUND, 8, on_bound),
    (VIEW, 8, on_view),
    (TO_UNIT, 4, on_to_unit),
];

pub fn install(cpu: &mut dyn Cpu) {
    for &(at, pop, f) in AROUND {
        let original = Arc::new(AtomicU32::new(0));
        let o = original.clone();
        let handler: Handler = Arc::new(move |c: &mut Call| f(c, o.load(Ordering::Relaxed)) as u64);
        match hook::switchable(cpu, at, pop, handler, false) {
            Ok(sw) => {
                original.store(sw.original, Ordering::Relaxed);
                HOOKS.lock().unwrap().push((at, sw));
            }
            Err(e) => log::error!("camera: the hook at {at:#x}: {e}"),
        }
    }
}

/// Another game: nothing of the last one's.
pub fn forget() {
    kept(|k| *k = Kept::NEW);
    switches();
}

fn put_f(w: &mut Vec<u8>, all: &[f32]) {
    all.iter().for_each(|v| saved::u32(w, v.to_bits()));
}

fn take_f(r: &mut saved::Reader) -> Result<f32, String> {
    Ok(f32::from_bits(r.u32()?))
}

pub fn save(w: &mut Vec<u8>) {
    kept(|k| {
        let now = time(k.clock);
        for e in &k.extras {
            put_f(w, &[e.from, e.by, (now - e.since) as f32, e.takes]);
        }
        saved::u32(w, k.smooth.is_some() as u32);
        if let Some(s) = &k.smooth {
            put_f(w, &[s.ease.takes, s.ease.up, s.ease.down, s.ease.bend, (now - s.since) as f32]);
            for f in s.fields.iter().copied().chain([0, 1].map(|i| s.pan.map(|p| p[i]))) {
                saved::u32(w, f.is_some() as u32);
                let (from, by) = f.unwrap_or_default();
                put_f(w, &[from, by]);
            }
        }
        saved::u32(w, k.setups.len() as u32);
        for (id, s) in &k.setups {
            for v in [id.0, id.1, s.kind] {
                saved::u32(w, v);
            }
            saved::bytes(w, s.label.as_bytes());
            s.fields.iter().for_each(|f| put_f(w, &[f.0, f.1]));
        }
        saved::u32(w, k.blockers.len() as u32);
        for (id, on) in &k.blockers {
            for v in [id.0, id.1, *on as u32] {
                saved::u32(w, v);
            }
        }
        for v in [k.kind, k.input as u32, k.lock as u32, k.no_terrain as u32, k.no_sky as u32, k.no_panels as u32] {
            saved::u32(w, v);
        }
    });
}

pub fn load(_cpu: &mut dyn Cpu, r: &mut saved::Reader) -> Result<(), String> {
    forget();
    // (By no clock yet: 0 is now.)
    let mut k = Kept::NEW;
    for e in &mut k.extras {
        *e = Way { from: take_f(r)?, by: take_f(r)?, since: -take_f(r)? as f64, takes: take_f(r)? };
    }
    if r.u32()? != 0 {
        let ease = Ease { takes: take_f(r)?, up: take_f(r)?, down: take_f(r)?, bend: take_f(r)? };
        let since = -take_f(r)? as f64;
        let mut one = || -> Result<Option<(f32, f32)>, String> {
            let on = r.u32()? != 0;
            let f = (take_f(r)?, take_f(r)?);
            Ok(on.then_some(f))
        };
        let mut fields = [None; OWN + EXTRAS];
        for f in &mut fields {
            *f = one()?;
        }
        let pan = one()?.zip(one()?).map(|(x, y)| [x, y]);
        k.smooth = Some(Smooth { ease, since, fields, pan });
    }
    for _ in 0..r.u32()? {
        let id = (r.u32()?, r.u32()?);
        let kind = r.u32()?;
        let label = String::from_utf8_lossy(r.bytes()?).into_owned();
        let mut fields = [(0.0, 0.0); EXTRAS];
        for f in &mut fields {
            *f = (take_f(r)?, take_f(r)?);
        }
        k.setups.insert(id, Setup { label, kind, fields });
    }
    for _ in 0..r.u32()? {
        let id = (r.u32()?, r.u32()?);
        k.blockers.insert(id, r.u32()? != 0);
    }
    (k.kind, k.input) = (r.u32()?, r.u32()? as u16);
    [k.lock, k.no_terrain, k.no_sky, k.no_panels] = [r.u32()? != 0, r.u32()? != 0, r.u32()? != 0, r.u32()? != 0];
    kept(|all| *all = k);
    switches();
    Ok(())
}

pub const NATIVES: &[Native] = &[
    Native { name: "AddCameraBlocker", signature: "(Hrect;)V", handler: add_blocker },
    Native { name: "EnableCameraBlocker", signature: "(Hrect;B)V", handler: enable_blocker },
    Native { name: "BlzCameraGetCameraType", signature: "()I", handler: kind },
    Native { name: "BlzCameraSetCameraType", signature: "(I)V", handler: set_kind },
    Native { name: "BlzCameraSetupApplyForceDurationSmooth", signature: "(Hcamerasetup;BRRRR)V", handler: apply_smooth },
    Native { name: "BlzCameraSetupGetCameraType", signature: "(Hcamerasetup;)I", handler: setup_kind },
    Native { name: "BlzCameraSetupSetCameraType", signature: "(Hcamerasetup;I)V", handler: set_setup_kind },
    Native { name: "BlzCameraSetupGetLabel", signature: "(Hcamerasetup;)S", handler: get_label },
    Native { name: "BlzCameraSetupSetLabel", signature: "(Hcamerasetup;S)V", handler: set_label },
    Native { name: "BlzGetCameraAllowsHotkeyTargetLock", signature: "()B", handler: lock },
    Native { name: "BlzSetCameraAllowsHotkeyTargetLock", signature: "(B)V", handler: set_lock },
    Native { name: "GetCameraFieldControlledByInput", signature: "(Hcamerafield;)B", handler: by_input_now },
    Native { name: "SetCameraFieldControlledByInput", signature: "(Hcamerafield;B)V", handler: set_by_input },
    Native { name: "CameraSetDepthOfFieldScale", signature: "(R)V", handler: blur },
    Native { name: "CameraSetFocalDistance", signature: "(R)V", handler: focus },
    Native { name: "BlzShowTerrain", signature: "(B)V", handler: show_terrain },
    Native { name: "BlzShowSkyBox", signature: "(B)V", handler: show_sky },
    Native { name: "BlzHideCinematicPanels", signature: "(B)V", handler: hide_panels },
];

#[cfg(test)]
#[path = "reforged_camera.test.rs"]
mod tests;
