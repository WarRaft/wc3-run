//! Reforged's natives of keys, the mouse, synced data (docs/reforged-api.md).
//!
//! - Heard: the window's messages, as the game's own loop hands them to its
//!   window (`message`, from user32's DispatchMessage): nothing of the
//!   game's hooked, one flag looked at while no map asks.
//! - Sent: as the frames' events are (`frame_events::send_as`), if a trigger
//!   is registered for it: so in the turns of every player's game, replays
//!   and all. Of the mouse's moves the last one, once a turn.
//! - Run: as the command comes, each trigger registered for the player and
//!   the event, by `frame_events::run`.
//! - An event's data is kept while an action that waits may ask for it: the
//!   event's number is pushed as the game's response 4 (the event: a handle;
//!   ours below any), which the game keeps with each execution, through its
//!   waits and in a save.
//!
//! TriggerRegisterPlayerEvent takes the new events here; what's registered is
//! ours, the event returned one of the game's that nothing fires.

use crate::cpu::{Call, Cpu, Handler};
use crate::game::features::Native;
use crate::game::{frame_events, frames, handlelists, reforged_orders};
use crate::win::host;
use crate::win::window::Msg;
use crate::{hook, mem};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Reforged's numbers of the events.
const MOUSE_DOWN: u32 = 305;
const MOUSE_UP: u32 = 306;
const MOUSE_MOVE: u32 = 307;
const SYNC_DATA: u32 = 309;
const KEY: u32 = 311;
const KEY_DOWN: u32 = 312;
const KEY_UP: u32 = 313;
const EVENTS: [u32; 7] = [MOUSE_DOWN, MOUSE_UP, MOUSE_MOVE, SYNC_DATA, KEY, KEY_DOWN, KEY_UP];
/// `MOUSE_BUTTON_TYPE_*`: left, middle, right.
const BUTTONS: [u32; 3] = [1, 2, 3];
/// The meta keys' bits: Shift, Ctrl, Alt, Windows'.
const SHIFT: u32 = 1;
const CTRL: u32 = 2;
const ALT: u32 = 4;
const WINDOWS: u32 = 8;

/// The commands' caches (no map's): a key or the mouse; synced data (its
/// prefix, its data).
pub const INPUT: &str = "wc3run\\input";
pub const SYNC: &str = "wc3run\\sync";
/// A value of a hashtable synced (UjAPI's `SyncSaved...`).
pub const TABLE: &str = "wc3run\\table";
/// A command's string, at most.
const LONGEST: usize = 255;

/// The game's natives (cdecl).
const REGISTER_PLAYER_EVENT: u32 = 0x6F3D_1C90;
const LOCATION: u32 = 0x6F3D_03B0;
const TRIGGER_PLAYER: u32 = 0x6F3B_B280;
const SAVE_INTEGER: u32 = 0x6F3C_A200;
const SAVE_REAL: u32 = 0x6F3C_A240;
const SAVE_BOOLEAN: u32 = 0x6F3C_A280;
const LOAD_INTEGER: u32 = 0x6F3C_AA90;
const LOAD_REAL: u32 = 0x6F3C_AAD0;
const LOAD_BOOLEAN: u32 = 0x6F3C_AB10;
/// A hashtable by its handle (fastcall; 0 none).
const TABLE_OF: u32 = 0x6F3B_ED90;
/// A player by its handle (fastcall; 0 none), its number (a byte).
const PLAYER_OF: u32 = 0x6F3B_D4D0;
const PLAYER_NUMBER: u32 = 0x30;
/// The game (its +0x28 the player of this machine); the script's state
/// (fastcall), its responses' stacks (+0x94, 16 bytes each: +4 how many, +8
/// them); a handle of an agent (thiscall: the agent, 0).
const GAME: u32 = 0x6FAB_65F4;
const SCRIPT_OF: u32 = 0x6F3A_8060;
const RESPONSES: u32 = 0x94;
const HANDLE_OF: u32 = 0x6F43_0C80;
const UNIT_OF: u32 = 0x6F3B_DCB0;
/// The response our event's number is (the game's own: the event).
const EVENT: u32 = 4;

/// The GameUI, its frame of the world, what's under the mouse there (an
/// agent, 0 none); the ground at a place of the picture (thiscall: x and y,
/// 0.8 by 0.6 up from the bottom left, where to, 1 the nearest place of the
/// map for one past its edges; 0: none, as under the bar at the top).
const GAME_UI: u32 = 0x6FAB_4F80;
const WORLD_FRAME: u32 = 0x3BC;
const UNDER_MOUSE: u32 = 0x244;
const PLACE_AT: u32 = 0x6F39_8EA0;
/// The same of a line of sight (thiscall: its two ends, what's looked for,
/// 1, the 1 above; the answer's kind there: 2 the ground, its place after
/// 16 bytes); the line of a place of the picture (thiscall: x, y, the two
/// ends), none out of the frame's rectangle, its bottom, left, top, right.
const PLACE_ON: u32 = 0x6F39_65C0;
const SIGHT: u32 = 0x6F60_72E0;
const RECTANGLE: u32 = 0x12C;
/// The frame that has the keyboard.
const FOCUS: u32 = 0x6FAC_E67C;
/// The net's object (fastcall: 0xD), its game's turns: how many so far;
/// whether a replay plays.
const NET_GLOBAL: u32 = 0x6F4C_34D0;
const TURNS: u32 = 0x1C68;
const IN_REPLAY: u32 = 0x6F53_F160;

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

/// What a trigger is registered for.
#[derive(Clone, Debug, PartialEq)]
enum What {
    /// One of `EVENTS`, whichever key, button, prefix.
    Any(u32),
    Key { key: u32, meta: u32, down: bool },
    Prefix(Vec<u8>),
    /// A hashtable (its handle) a value came to.
    Table(u32),
}

/// A trigger registered: its handle, its agent's id (another trigger may
/// get the handle), the player.
#[derive(Clone, Debug, PartialEq)]
struct Registered {
    trigger: u32,
    agent: (u32, u32),
    player: u32,
    what: What,
    /// What the script was given (`frame_events::never`).
    its: u32,
}

static REGISTERED: Mutex<Vec<Registered>> = Mutex::new(Vec::new());

/// An event of a player's.
#[derive(Clone, Debug, PartialEq)]
enum Event {
    /// `side`: 0xA0 to 0xA5 of a Shift, Ctrl, Alt; else the key.
    Key { key: u32, side: u32, meta: u32, down: bool },
    /// MOUSE_DOWN, MOUSE_UP, MOUSE_MOVE; the button, 0 of a move; the place's
    /// bits (x, y, z); on the screen (0.8 by 0.6, from its lower left).
    Mouse { event: u32, button: u32, at: [u32; 3], screen: [u32; 2] },
    Sync { prefix: Vec<u8>, data: Vec<u8> },
    /// A value of a hashtable: of which type (UjAPI's `variabletype`: 4
    /// integer, 5 real, 6 string, 7 handle, 8 boolean), the hashtable's
    /// handle, the keys; the value's bits, or the string.
    Table { kind: u32, table: u32, keys: [u32; 2], value: u32, text: Vec<u8> },
}

impl Event {
    /// Its own number: GetTriggerEventId's, but for EVENT_PLAYER_KEY.
    fn number(&self) -> u32 {
        match self {
            Event::Key { down: true, .. } => KEY_DOWN,
            Event::Key { .. } => KEY_UP,
            Event::Mouse { event, .. } => *event,
            Event::Sync { .. } | Event::Table { .. } => SYNC_DATA,
        }
    }

    /// Whether it's `what`'s.
    fn is(&self, what: &What) -> bool {
        match (what, self) {
            (What::Any(KEY), Event::Key { .. }) => true,
            (What::Any(_), Event::Table { .. }) => false,
            (What::Any(n), e) => *n == e.number(),
            (What::Key { key: k, meta: m, down: d }, Event::Key { key, side, meta, down }) => (k == key || k == side) && m == meta && d == down,
            (What::Prefix(p), Event::Sync { prefix, .. }) => p == prefix,
            (What::Table(h), Event::Table { table, .. }) => h == table,
            _ => false,
        }
    }

    /// The command's two strings.
    fn written(&self) -> (Vec<u8>, Vec<u8>) {
        match self {
            Event::Key { key, side, meta, down } => (format!("k {key:x} {side:x} {meta:x} {:x}", *down as u32).into(), Vec::new()),
            Event::Mouse { event, button, at, screen } => {
                (format!("m {event:x} {button:x} {:x} {:x} {:x} {:x} {:x}", at[0], at[1], at[2], screen[0], screen[1]).into(), Vec::new())
            }
            Event::Sync { prefix, data } => (cut(prefix).into(), cut(data).into()),
            Event::Table { kind, table, keys: [a, b], value, text } => (format!("t {kind:x} {table:x} {a:x} {b:x} {value:x}").into(), cut(text).into()),
        }
    }

    fn read(numbers: &[u8], text: &[u8]) -> Option<Event> {
        let numbers = std::str::from_utf8(numbers).ok()?;
        let (kind, rest) = numbers.split_once(' ')?;
        let n: Vec<u32> = rest.split(' ').map(|x| u32::from_str_radix(x, 16)).collect::<Result<_, _>>().ok()?;
        match (kind, &n[..]) {
            ("k", &[key, side, meta, down]) => Some(Event::Key { key, side, meta, down: down != 0 }),
            ("m", &[event, button, x, y, ref rest @ ..]) if (MOUSE_DOWN..=MOUSE_MOVE).contains(&event) => {
                // (A replay's or a save's of before: no more than the place.)
                let of = |i: usize| rest.get(i).copied().unwrap_or(0);
                Some(Event::Mouse { event, button, at: [x, y, of(0)], screen: [of(1), of(2)] })
            }
            ("t", &[kind @ 4..=8, table, a, b, value]) => Some(Event::Table { kind, table, keys: [a, b], value, text: text.into() }),
            _ => None,
        }
    }
}

/// A string as a command holds it: one too long to its last whole
/// character; else as it is, cut in a character by the script or not.
fn cut(s: &[u8]) -> &[u8] {
    if s.len() <= LONGEST {
        return s;
    }
    let mut end = LONGEST;
    while end > LONGEST - 3 && s[end] & 0xC0 == 0x80 {
        end -= 1;
    }
    &s[..end]
}

/// The events told whose data an action may still ask for, by their
/// numbers; the next's; how many are kept before those no one waits with
/// are dropped.
struct Told {
    next: u32,
    all: BTreeMap<u32, Event>,
    most: usize,
}

const FEW: usize = 64;
/// A handle is from here on: ours below.
const HANDLES: u32 = 0x10_0000;
static TOLD: Mutex<Told> = Mutex::new(Told { next: 1, all: BTreeMap::new(), most: FEW });

impl Told {
    fn keep(&mut self, e: Event) -> u32 {
        while self.all.contains_key(&self.next) {
            self.next = self.next % (HANDLES - 1) + 1;
        }
        let n = self.next;
        self.all.insert(n, e);
        self.next = n % (HANDLES - 1) + 1;
        n
    }

    /// Too many kept: those no execution has, dropped.
    fn prune(&mut self) {
        if self.all.len() >= self.most {
            let waits = reforged_orders::responses(EVENT);
            self.all.retain(|n, _| waits.contains(n));
            self.most = FEW.max(self.all.len() * 2);
        }
    }
}

/// Whether the messages are looked at: the map asked for an event, or for
/// what's held.
static LISTENS: AtomicBool = AtomicBool::new(false);
/// What's held now as the game's messages say: the keys by their numbers
/// (Shift, Ctrl, Alt by the sides too), the mouse's buttons by Windows'.
static HELD: Mutex<[bool; 256]> = Mutex::new([false; 256]);
/// The keys whose press was an event: their release is one too, a chat opened
/// between; one pressed in the chat isn't, let go after it.
static PRESSED: Mutex<[bool; 256]> = Mutex::new([false; 256]);
/// Where the mouse moved to, the game's pixels, not sent yet; where the last
/// move was; the turn one was sent in.
static MOVED: Mutex<Option<(i32, i32)>> = Mutex::new(None);
static LAST: Mutex<(i32, i32)> = Mutex::new((-1, -1));
static SENT_IN: AtomicU32 = AtomicU32::new(u32::MAX);
static SENT_AT: Mutex<Option<Instant>> = Mutex::new(None);

/// UjAPI's settings of the moves: whether its natives of the place on the
/// screen, on the ground answer for them; how many ms are between two sent
/// (never more than one a turn).
#[derive(Clone, Copy)]
struct Moves {
    screen: bool,
    world: bool,
    delay: i32,
}

const MOVES_FIRST: Moves = Moves { screen: true, world: false, delay: 10 };
static MOVES: Mutex<Moves> = Mutex::new(MOVES_FIRST);

fn listen() {
    if !LISTENS.load(Ordering::Relaxed) {
        let mut held = HELD.lock().unwrap();
        for (k, h) in held.iter_mut().enumerate() {
            *h = host::key_down(k as u32);
        }
        *PRESSED.lock().unwrap() = *held;
        LISTENS.store(true, Ordering::Relaxed);
    }
}

fn held(k: u32) -> bool {
    HELD.lock().unwrap().get(k as usize).copied().unwrap_or(false)
}

fn meta() -> u32 {
    let held = HELD.lock().unwrap();
    let on = |k: usize, bit: u32| if held[k] { bit } else { 0 };
    on(0x10, SHIFT) | on(0x11, CTRL) | on(0x12, ALT) | on(0x5B, WINDOWS) | on(0x5C, WINDOWS)
}

/// The mouse's button of a message, whether it's pressed.
fn button(msg: u32) -> Option<(u32, bool)> {
    Some(match msg {
        0x201 | 0x203 => (BUTTONS[0], true),
        0x202 => (BUTTONS[0], false),
        0x207 | 0x209 => (BUTTONS[1], true),
        0x208 => (BUTTONS[1], false),
        0x204 | 0x206 => (BUTTONS[2], true),
        0x205 => (BUTTONS[2], false),
        _ => return None,
    })
}

/// Windows' key of a button.
fn button_key(button: u32) -> u32 {
    match button {
        1 => 1,
        2 => 4,
        3 => 2,
        _ => 0,
    }
}

/// Which of a Shift, Ctrl, Alt a key's message is of; else the key.
fn side(key: u32, lparam: u32) -> u32 {
    let extended = lparam >> 24 & 1;
    match key {
        0x10 => 0xA0 + (lparam >> 16 & 0xFF == 0x36) as u32,
        0x11 => 0xA2 + extended,
        0x12 => 0xA4 + extended,
        _ => key,
    }
}

/// A message about to be handled by the game's window.
pub fn message(cpu: &mut dyn Cpu, m: &Msg) {
    if !LISTENS.load(Ordering::Relaxed) || m.hwnd != host::shown_window() {
        return;
    }
    let place = (m.lparam as i16 as i32, (m.lparam >> 16) as i16 as i32);
    match m.msg {
        0x100 | 0x101 | 0x104 | 0x105 => {
            let key = m.wparam & 0xFF;
            let down = m.msg & 1 == 0;
            let side = side(key, m.lparam);
            {
                let mut held = HELD.lock().unwrap();
                held[side as usize] = down;
                // (A Shift of either side.)
                held[key as usize] = down || side != key && held[side as usize ^ 1];
            }
            let told = {
                let mut pressed = PRESSED.lock().unwrap();
                let typed = down && typing();
                let was = std::mem::replace(&mut pressed[side as usize], down && !typed);
                if down { !typed } else { was }
            };
            if told && hears(cpu, |w| matches!(w, What::Key { .. } | What::Any(KEY | KEY_DOWN | KEY_UP))) {
                moved(cpu, true);
                send(cpu, Event::Key { key, side, meta: meta(), down });
            }
        }
        0x200 => {
            if std::mem::replace(&mut *LAST.lock().unwrap(), place) != place {
                *MOVED.lock().unwrap() = Some(place);
            }
        }
        _ => {
            let Some((button, down)) = button(m.msg) else { return };
            HELD.lock().unwrap()[button_key(button) as usize] = down;
            let event = if down { MOUSE_DOWN } else { MOUSE_UP };
            if hears(cpu, |w| *w == What::Any(event)) {
                moved(cpu, true);
                let (at, screen) = (ground(cpu, place), on_screen(place));
                send(cpu, Event::Mouse { event, button, at, screen });
            }
        }
    }
}

/// Each frame presented: the mouse's last move sent, once a turn.
pub fn frame(cpu: &mut dyn Cpu) {
    if LISTENS.load(Ordering::Relaxed) {
        moved(cpu, false);
    }
}

/// The mouse's move not sent yet, sent: once a turn, or `now` (before what
/// came after it).
fn moved(cpu: &mut dyn Cpu, now: bool) {
    let Some(place) = *MOVED.lock().unwrap() else { return };
    if !hears(cpu, |w| *w == What::Any(MOUSE_MOVE)) {
        *MOVED.lock().unwrap() = None;
        return;
    }
    let turn = turns(cpu);
    if !now && turn == SENT_IN.load(Ordering::Relaxed) {
        return;
    }
    let moves = *MOVES.lock().unwrap();
    {
        let mut sent = SENT_AT.lock().unwrap();
        if !now && sent.is_some_and(|t| (t.elapsed().as_millis() as i64) < moves.delay as i64) {
            return;
        }
        *sent = Some(Instant::now());
    }
    SENT_IN.store(turn, Ordering::Relaxed);
    *MOVED.lock().unwrap() = None;
    let (at, screen) = (ground(cpu, place), on_screen(place));
    send(cpu, Event::Mouse { event: MOUSE_MOVE, button: 0, at, screen });
}

/// How many turns the game has had.
fn turns(cpu: &mut dyn Cpu) -> u32 {
    let net = hook::call_fast(cpu, NET_GLOBAL, 0xD, 0, &[]);
    if net == 0 { 0 } else { rd(rd(rd(net + 0x10) + 8) + TURNS) }
}

/// The player of this machine.
fn local() -> u32 {
    rd(rd(GAME) + 0x28) & 0xFFFF
}

/// Whether this player's game sends such an event: a game played (no
/// replay), a trigger registered for it.
fn hears(cpu: &mut dyn Cpu, what: impl Fn(&What) -> bool) -> bool {
    if rd(GAME) == 0 || frames::no_ui() || host::is_loading() {
        return false;
    }
    let me = local();
    REGISTERED.lock().unwrap().iter().any(|r| r.player == me && what(&r.what)) && hook::call_fast(cpu, IN_REPLAY, 0, 0, &[]) == 0
}

/// Whether what's typed goes to a field (the chat's, one of the map's).
pub(super) fn typing() -> bool {
    let f = rd(FOCUS);
    f != 0 && crate::game::inspector::class(f).contains("EditBox")
}

/// The ground under a pixel of the game's, its bits; 0, 0 where the game has
/// none (the bar at the top).
fn ground(cpu: &mut dyn Cpu, (x, y): (i32, i32)) -> [u32; 3] {
    let (w, h) = frames::window();
    if w <= 0.0 || h <= 0.0 { [0; 3] } else { ground_at(cpu, x as f32 / w * 0.8, (1.0 - y as f32 / h) * 0.6) }
}

/// The same under a place of the screen, 0.8 by 0.6.
pub(super) fn ground_at(cpu: &mut dyn Cpu, x: f32, y: f32) -> [u32; 3] {
    let world = match rd(GAME_UI) {
        0 => 0,
        ui => rd(ui + WORLD_FRAME),
    };
    if world == 0 {
        return [0; 3];
    }
    let to = crate::win::heap::alloc(0x60);
    unsafe { mem::write(to, &[0; 0x60]) };
    let [bottom, _, top, _] = [0, 4, 8, 12].map(|o| f32::from_bits(rd(world + RECTANGLE + o)));
    let mut at = to;
    let there = if y >= bottom || top <= bottom {
        hook::call_fast(cpu, PLACE_AT, world, 0, &[x.to_bits(), y.to_bits(), to, 1]) != 0
    } else {
        below(cpu, world, x, y, [bottom, top], to) && {
            at = to + 0x30 + 0x10;
            unsafe { mem::write_u32(to + 0x30, 2) };
            hook::call_fast(cpu, PLACE_ON, world, 0, &[to, to + 12, to + 0x30, 1, 1]) != 0
        }
    };
    let at = [rd(at), rd(at + 4), rd(at + 8)];
    crate::win::heap::free(to);
    if there && at.iter().all(|v| f32::from_bits(*v).is_finite()) { at } else { [0; 3] }
}

/// A pixel of the game's on the screen: 0.8 by 0.6, from its lower left.
fn on_screen((x, y): (i32, i32)) -> [u32; 2] {
    let (w, h) = frames::window();
    if w <= 0.0 || h <= 0.0 { [0; 2] } else { [(x as f32 / w * 0.8).to_bits(), ((1.0 - y as f32 / h) * 0.6).to_bits()] }
}

/// The line of sight under the frame of the world, where the panel is
/// (Reforged's goes on there): two of the frame's, their ends' way on.
fn below(cpu: &mut dyn Cpu, world: u32, x: f32, y: f32, [bottom, top]: [f32; 2], to: u32) -> bool {
    let (low, high) = (bottom + (top - bottom) * 0.25, bottom + (top - bottom) * 0.75);
    let mut ends = [[0f32; 6]; 2];
    for (e, y) in ends.iter_mut().zip([low, high]) {
        if hook::call_fast(cpu, SIGHT, world, 0, &[x.to_bits(), y.to_bits(), to, to + 12]) == 0 {
            return false;
        }
        *e = std::array::from_fn(|i| f32::from_bits(rd(to + i as u32 * 4)));
    }
    let k = (y - low) / (high - low);
    for (i, (a, b)) in ends[0].iter().zip(ends[1]).enumerate() {
        unsafe { mem::write_u32(to + i as u32 * 4, (a + (b - a) * k).to_bits()) };
    }
    true
}

fn send(cpu: &mut dyn Cpu, e: Event) {
    // A key no trigger waits for isn't sent.
    let me = local();
    if !REGISTERED.lock().unwrap().iter().any(|r| r.player == me && e.is(&r.what)) {
        return;
    }
    log::debug!("input: sent: {e:?}");
    let (a, b) = e.written();
    frame_events::send_as(cpu, if matches!(e, Event::Sync { .. }) { SYNC } else { INPUT }, &a, &b);
}

/// The command comes to every player's game: the triggers run.
pub fn came(cpu: &mut dyn Cpu, player: u32, cache: &str, a: Vec<u8>, b: Vec<u8>) {
    let e = if cache == SYNC { Some(Event::Sync { prefix: a, data: b }) } else { Event::read(&a, &b) };
    let Some(e) = e else {
        log::warn!("input: an event of player {player} not read");
        return;
    };
    if let Event::Table { .. } = e {
        put(cpu, &e);
    }
    let all: Vec<Registered> = REGISTERED.lock().unwrap().iter().filter(|r| r.player == player && e.is(&r.what)).cloned().collect();
    for r in all {
        // One before may have destroyed it.
        if frame_events::agent(cpu, r.trigger) != Some(r.agent) {
            REGISTERED.lock().unwrap().retain(|x| (x.trigger, x.agent) != (r.trigger, r.agent));
            continue;
        }
        // (Or taken this event from it.)
        if !REGISTERED.lock().unwrap().iter().any(|x| x.its == r.its) {
            continue;
        }
        let mut mine = e.clone();
        if let (What::Key { key: asked, .. }, Event::Key { key, .. }) = (&r.what, &mut mine) {
            *key = *asked;
        }
        let number = {
            let mut told = TOLD.lock().unwrap();
            told.prune();
            told.keep(mine)
        };
        // EVENT_PLAYER_KEY's trigger is told of that event, down or up (as UjAPI's).
        let id = if r.what == What::Any(KEY) { KEY } else { e.number() };
        super::triggers::during(r.its, || frame_events::run(cpu, player, r.trigger, &[], &[(frame_events::TRIGGER_EVENT_ID, id), (EVENT, number)]));
    }
}

/// The event whose action or condition runs, if it's ours.
fn now(cpu: &mut dyn Cpu) -> Option<Event> {
    let n = response(cpu, EVENT)?;
    TOLD.lock().unwrap().all.get(&n).cloned()
}

/// What the event whose action or condition runs has as one of the game's
/// responses.
pub(super) fn response(cpu: &mut dyn Cpu, which: u32) -> Option<u32> {
    let script = hook::call_fast(cpu, SCRIPT_OF, rd(GAME), 0, &[]);
    if script == 0 {
        return None;
    }
    let stack = script + RESPONSES + which * 16;
    let n = rd(stack + 4);
    (n != 0).then(|| rd(rd(stack + 8) + (n - 1) * 4))
}

/// A trigger registered: the event, null for no trigger or no player.
fn register(c: &mut Call, trigger: u32, player: u32, what: What) -> u64 {
    let player = if player == 0 { 0 } else { hook::call_fast(c.cpu, PLAYER_OF, player, 0, &[]) };
    let Some(agent) = frame_events::agent(c.cpu, trigger) else { return 0 };
    if player == 0 {
        return 0;
    }
    let player = rd(player + PLAYER_NUMBER) & 0xFF;
    let e = frame_events::never(c.cpu, trigger);
    if e != 0 {
        REGISTERED.lock().unwrap().push(Registered { trigger, agent, player, what, its: e });
        listen();
    }
    e as u64
}

fn register_key(c: &mut Call) -> u64 {
    let [trigger, player, key, meta, down, ..] = c.args();
    if !(1..=0xFF).contains(&key) {
        return 0;
    }
    register(c, trigger, player, What::Key { key, meta, down: down != 0 })
}

fn register_sync(c: &mut Call) -> u64 {
    let [trigger, player, prefix, ..] = c.args();
    let prefix = frames::bytes(c.cpu, prefix);
    register(c, trigger, player, What::Prefix(cut(&prefix).into()))
}

/// Sent in the player's own game that calls it; in a replay it's there.
fn send_sync(c: &mut Call) -> u64 {
    let [prefix, data, ..] = c.args();
    let (prefix, data) = (frames::bytes(c.cpu, prefix), frames::bytes(c.cpu, data));
    if hook::call_fast(c.cpu, IN_REPLAY, 0, 0, &[]) == 0 {
        frame_events::send_as(c.cpu, SYNC, cut(&prefix), cut(&data));
    }
    1
}

fn sync_prefix(c: &mut Call) -> u64 {
    match now(c.cpu) {
        Some(Event::Sync { prefix, .. }) => frames::give_string(c.cpu, &prefix),
        _ => 0,
    }
}

fn sync_data(c: &mut Call) -> u64 {
    match now(c.cpu) {
        Some(Event::Sync { data, .. }) => frames::give_string(c.cpu, &data),
        _ => 0,
    }
}

/// UjAPI's: whose data it is.
fn sync_player(c: &mut Call) -> u64 {
    match now(c.cpu) {
        Some(Event::Sync { .. } | Event::Table { .. }) => c.cpu.call(TRIGGER_PLAYER, &[]) as u64,
        _ => 0,
    }
}

// UjAPI's hashtables synced: what this player's holds sent to every player's
// game, kept there under the same keys, the triggers told then.

/// A hashtable's value of a type (`Event::Table`'s), not a string.
fn value(cpu: &mut dyn Cpu, kind: u32, table: u32, [a, b]: [u32; 2]) -> u32 {
    let of = match kind {
        4 => LOAD_INTEGER,
        5 => LOAD_REAL,
        7 => return crate::game::projectiles::loaded(cpu, table, a, b),
        _ => LOAD_BOOLEAN,
    };
    cpu.call(of, &[table, a, b])
}

/// One that came, put in the hashtable.
fn put(cpu: &mut dyn Cpu, e: &Event) {
    let Event::Table { kind, table, keys: [a, b], value, text } = e else { return };
    if hook::call_fast(cpu, TABLE_OF, *table, 0, &[]) == 0 {
        return;
    }
    match kind {
        4 => _ = cpu.call(SAVE_INTEGER, &[*table, *a, *b, *value]),
        5 => {
            let at = crate::win::heap::alloc(4);
            unsafe { mem::write_u32(at, *value) };
            cpu.call(SAVE_REAL, &[*table, *a, *b, at]);
            crate::win::heap::free(at);
        }
        6 => crate::game::projectiles::save_text(cpu, *table, *a, *b, text),
        // (One of this player's alone isn't another's.)
        7 if handlelists::object(cpu, *value).is_some() => _ = crate::game::projectiles::save_in(cpu, *table, *a, *b, *value),
        7 => {}
        _ => _ = cpu.call(SAVE_BOOLEAN, &[*table, *a, *b, *value]),
    }
}

/// `kind`'s value sent; one the hashtable hasn't is sent as it's read: 0, "".
fn send_saved(c: &mut Call, kind: u32) -> u64 {
    let [table, a, b, ..] = c.args();
    if hook::call_fast(c.cpu, TABLE_OF, table, 0, &[]) == 0 || hook::call_fast(c.cpu, IN_REPLAY, 0, 0, &[]) != 0 {
        return 0;
    }
    let (value, text) = match kind {
        6 => (0, crate::game::projectiles::loaded_text(c.cpu, table, a, b)),
        _ => (value(c.cpu, kind, table, [a, b]), Vec::new()),
    };
    let e = Event::Table { kind, table, keys: [a, b], value, text };
    let (a, b) = e.written();
    frame_events::send_as(c.cpu, TABLE, &a, &b);
    0
}

fn register_table(c: &mut Call) -> u64 {
    let [trigger, player, table, ..] = c.args();
    if hook::call_fast(c.cpu, TABLE_OF, table, 0, &[]) == 0 {
        return 0;
    }
    register(c, trigger, player, What::Table(table))
}

/// Of the value told of.
fn of_table(c: &mut Call, f: fn(u32, u32, [u32; 2]) -> u32) -> u64 {
    match now(c.cpu) {
        Some(Event::Table { kind, table, keys, .. }) => f(kind, table, keys) as u64,
        _ => 0,
    }
}

fn trigger_key(c: &mut Call) -> u64 {
    match now(c.cpu) {
        Some(Event::Key { key, .. }) => key as u64,
        _ => 0,
    }
}

fn trigger_meta(c: &mut Call) -> u64 {
    match now(c.cpu) {
        Some(Event::Key { meta, .. }) => meta as u64,
        _ => 0,
    }
}

fn trigger_down(c: &mut Call) -> u64 {
    matches!(now(c.cpu), Some(Event::Key { down: true, .. })) as u64
}

fn trigger_button(c: &mut Call) -> u64 {
    match now(c.cpu) {
        Some(Event::Mouse { button, .. }) => button as u64,
        _ => 0,
    }
}

fn mouse_at(cpu: &mut dyn Cpu) -> Option<[u32; 3]> {
    match now(cpu)? {
        Event::Mouse { at, .. } => Some(at),
        _ => None,
    }
}

/// UjAPI's: the event's place on the ground, on the screen, one number of it;
/// of a move only what's asked for.
fn world_of(c: &mut Call, i: usize) -> u64 {
    match now(c.cpu) {
        Some(Event::Mouse { event, at, .. }) if event != MOUSE_MOVE || MOVES.lock().unwrap().world => at[i] as u64,
        _ => 0,
    }
}

fn screen_of(c: &mut Call, i: usize) -> u64 {
    match now(c.cpu) {
        Some(Event::Mouse { event, screen, .. }) if event != MOUSE_MOVE || MOVES.lock().unwrap().screen => screen[i] as u64,
        _ => 0,
    }
}

fn set_moves(c: &mut Call, f: impl Fn(&mut Moves, u32)) -> u64 {
    let v = c.arg(0);
    f(&mut MOVES.lock().unwrap(), v);
    0
}

fn trigger_x(c: &mut Call) -> u64 {
    mouse_at(c.cpu).map_or(0, |at| at[0]) as u64
}

fn trigger_y(c: &mut Call) -> u64 {
    mouse_at(c.cpu).map_or(0, |at| at[1]) as u64
}

/// A location of its own each time, the script's to remove.
fn trigger_place(c: &mut Call) -> u64 {
    let Some(at) = mouse_at(c.cpu) else { return 0 };
    let reals = crate::win::heap::alloc(8);
    unsafe {
        mem::write_u32(reals, at[0]);
        mem::write_u32(reals + 4, at[1]);
    }
    let l = c.cpu.call(LOCATION, &[reals, reals + 4]);
    crate::win::heap::free(reals);
    l as u64
}

fn is_key(c: &mut Call) -> u64 {
    listen();
    let k = c.arg(0);
    // (The first ones are the mouse's.)
    (k > 6 && held(k)) as u64
}

/// Every meta key of the number held; none named: no.
fn is_meta(c: &mut Call) -> u64 {
    listen();
    let keys = c.arg(0);
    (keys != 0 && meta() & keys == keys) as u64
}

fn is_button(c: &mut Call) -> u64 {
    listen();
    held(button_key(c.arg(0))) as u64
}

fn screen_x(_: &mut Call) -> u64 {
    frames::told_pixels(host::cursor()).0 as u32 as u64
}

fn screen_y(_: &mut Call) -> u64 {
    frames::told_pixels(host::cursor()).1 as u32 as u64
}

fn set_mouse(c: &mut Call) -> u64 {
    let [x, y, ..] = c.args();
    let (x, y) = frames::game_pixels((x as i32, y as i32));
    host::put_mouse(x, y);
    0
}

/// The unit the game has under the mouse (its name and bar shown), null over
/// the interface or anything else.
fn focus_unit(c: &mut Call) -> u64 {
    let world = match rd(GAME_UI) {
        0 => 0,
        ui => rd(ui + WORLD_FRAME),
    };
    let what = if world == 0 { 0 } else { rd(world + UNDER_MOUSE) };
    if what == 0 || !crate::game::inspector::class(what).starts_with("CUnit") {
        return 0;
    }
    let script = hook::call_fast(c.cpu, SCRIPT_OF, rd(GAME), 0, &[]);
    let h = hook::call_fast(c.cpu, HANDLE_OF, script, 0, &[what, 0]);
    if hook::call_fast(c.cpu, UNIT_OF, h, 0, &[]) == 0 { 0 } else { h as u64 }
}

/// The last game's not carried into the next.
/// The number of an event of ours (its handle), if it's one of these.
pub(super) fn number_of(event: u32) -> Option<u32> {
    REGISTERED.lock().unwrap().iter().find(|r| r.its == event).and_then(|r| if let What::Any(n) = r.what { Some(n) } else { None })
}

/// Of those of its events (their handles, `never`'s) nothing's told any more.
pub(super) fn gone(events: &[u32]) {
    REGISTERED.lock().unwrap().retain(|r| !events.contains(&r.its));
}

pub fn forget() {
    *MOVES.lock().unwrap() = MOVES_FIRST;
    *SENT_AT.lock().unwrap() = None;
    REGISTERED.lock().unwrap().clear();
    *TOLD.lock().unwrap() = Told { next: 1, all: BTreeMap::new(), most: FEW };
    LISTENS.store(false, Ordering::Relaxed);
    *MOVED.lock().unwrap() = None;
    SENT_IN.store(u32::MAX, Ordering::Relaxed);
}

pub fn install(cpu: &mut dyn Cpu) {
    let original = Arc::new(AtomicU32::new(0));
    let o = original.clone();
    let handler: Handler = Arc::new(move |c: &mut Call| {
        let [trigger, player, event, ..] = c.args();
        if EVENTS.contains(&event) {
            return register(c, trigger, player, What::Any(event));
        }
        if let Some(r) = super::player_ways::register(c) {
            return r;
        }
        c.cpu.call(o.load(Ordering::Relaxed), &[trigger, player, event]) as u64
    });
    match hook::switchable(cpu, REGISTER_PLAYER_EVENT, 0, handler, true) {
        Ok(sw) => original.store(sw.original, Ordering::Relaxed),
        Err(e) => log::error!("input: TriggerRegisterPlayerEvent at {REGISTER_PLAYER_EVENT:#x}: {e}"),
    }
}

pub fn save(w: &mut Vec<u8>) {
    use jass_vm::vm::saved;
    let all = REGISTERED.lock().unwrap();
    saved::u32(w, all.len() as u32);
    for r in all.iter() {
        for x in [r.trigger, r.agent.0, r.agent.1, r.player, r.its] {
            saved::u32(w, x);
        }
        match &r.what {
            What::Any(n) => [0, *n].iter().for_each(|x| saved::u32(w, *x)),
            What::Key { key, meta, down } => [1, *key, *meta, *down as u32].iter().for_each(|x| saved::u32(w, *x)),
            What::Prefix(p) => {
                saved::u32(w, 2);
                saved::bytes(w, p);
            }
            What::Table(h) => [3, *h].iter().for_each(|x| saved::u32(w, *x)),
        }
    }
    let told = TOLD.lock().unwrap();
    saved::u32(w, told.next);
    saved::u32(w, told.all.len() as u32);
    for (n, e) in &told.all {
        saved::u32(w, *n);
        saved::u32(w, matches!(e, Event::Sync { .. }) as u32);
        let (a, b) = e.written();
        saved::bytes(w, &a);
        saved::bytes(w, &b);
    }
    let m = *MOVES.lock().unwrap();
    [m.screen as u32, m.world as u32, m.delay as u32].iter().for_each(|x| saved::u32(w, *x));
}

/// `whole`: with the events' handles (since a save's version 24).
pub fn load(_cpu: &mut dyn Cpu, r: &mut jass_vm::vm::saved::Reader, whole: bool) -> Result<(), String> {
    forget();
    let mut all = Vec::new();
    for _ in 0..r.u32()? {
        let (trigger, agent, player) = (r.u32()?, (r.u32()?, r.u32()?), r.u32()?);
        let its = if whole { r.u32()? } else { 0 };
        let what = match r.u32()? {
            0 => What::Any(r.u32()?),
            1 => What::Key { key: r.u32()?, meta: r.u32()?, down: r.u32()? != 0 },
            2 => What::Prefix(r.bytes()?.to_vec()),
            3 => What::Table(r.u32()?),
            k => return Err(format!("an event of kind {k}")),
        };
        all.push(Registered { trigger, agent, player, what, its });
    }
    let next = r.u32()?;
    let mut told = BTreeMap::new();
    for _ in 0..r.u32()? {
        let (n, sync) = (r.u32()?, r.u32()? != 0);
        let (a, b) = (r.bytes()?.to_vec(), r.bytes()?.to_vec());
        let e = if sync { Event::Sync { prefix: a, data: b } } else { Event::read(&a, &b).ok_or("an event not read")? };
        told.insert(n, e);
    }
    if whole {
        *MOVES.lock().unwrap() = Moves { screen: r.u32()? != 0, world: r.u32()? != 0, delay: r.u32()? as i32 };
    }
    if !all.is_empty() {
        listen();
    }
    *REGISTERED.lock().unwrap() = all;
    *TOLD.lock().unwrap() = Told { next, all: told, most: FEW };
    Ok(())
}

pub const NATIVES: &[Native] = &[
    Native { name: "BlzTriggerRegisterPlayerKeyEvent", signature: "(Htrigger;Hplayer;Hoskeytype;IB)Hevent;", handler: register_key },
    Native { name: "BlzGetTriggerPlayerKey", signature: "()Hoskeytype;", handler: trigger_key },
    Native { name: "BlzGetTriggerPlayerMetaKey", signature: "()I", handler: trigger_meta },
    Native { name: "BlzGetTriggerPlayerIsKeyDown", signature: "()B", handler: trigger_down },
    Native { name: "GetMouseMoveEventScreenAxisEnabled", signature: "()B", handler: |_| MOVES.lock().unwrap().screen as u64 },
    Native { name: "SetMouseMoveEventScreenAxisEnabled", signature: "(B)V", handler: |c| set_moves(c, |m, v| m.screen = v != 0) },
    Native { name: "GetMouseMoveEventWorldAxisEnabled", signature: "()B", handler: |_| MOVES.lock().unwrap().world as u64 },
    Native { name: "SetMouseMoveEventWorldAxisEnabled", signature: "(B)V", handler: |c| set_moves(c, |m, v| m.world = v != 0) },
    Native { name: "GetMouseMoveEventDelay", signature: "()I", handler: |_| MOVES.lock().unwrap().delay as u32 as u64 },
    Native { name: "SetMouseMoveEventDelay", signature: "(I)V", handler: |c| set_moves(c, |m, v| m.delay = v as i32) },
    Native { name: "GetTriggerPlayerMouseWorldX", signature: "()R", handler: |c| world_of(c, 0) },
    Native { name: "GetTriggerPlayerMouseWorldY", signature: "()R", handler: |c| world_of(c, 1) },
    Native { name: "GetTriggerPlayerMouseWorldZ", signature: "()R", handler: |c| world_of(c, 2) },
    Native { name: "GetTriggerPlayerMouseScreenX", signature: "()R", handler: |c| screen_of(c, 0) },
    Native { name: "GetTriggerPlayerMouseScreenY", signature: "()R", handler: |c| screen_of(c, 1) },
    Native { name: "BlzGetTriggerPlayerMouseButton", signature: "()Hmousebuttontype;", handler: trigger_button },
    Native { name: "BlzGetTriggerPlayerMouseX", signature: "()R", handler: trigger_x },
    Native { name: "BlzGetTriggerPlayerMouseY", signature: "()R", handler: trigger_y },
    Native { name: "BlzGetTriggerPlayerMousePosition", signature: "()Hlocation;", handler: trigger_place },
    Native { name: "BlzTriggerRegisterPlayerSyncEvent", signature: "(Htrigger;Hplayer;SB)Hevent;", handler: register_sync },
    Native { name: "BlzSendSyncData", signature: "(SS)B", handler: send_sync },
    Native { name: "BlzGetTriggerSyncPrefix", signature: "()S", handler: sync_prefix },
    Native { name: "BlzGetTriggerSyncData", signature: "()S", handler: sync_data },
    Native { name: "BlzIsKeyPressed", signature: "(Hoskeytype;)B", handler: is_key },
    Native { name: "BlzIsMetaKeyPressed", signature: "(I)B", handler: is_meta },
    Native { name: "BlzIsMouseButtonPressed", signature: "(Hmousebuttontype;)B", handler: is_button },
    Native { name: "BlzGetMouseScreenPosX", signature: "()I", handler: screen_x },
    Native { name: "BlzGetMouseScreenPosY", signature: "()I", handler: screen_y },
    Native { name: "BlzGetMouseFocusUnit", signature: "()Hunit;", handler: focus_unit },
    Native { name: "BlzSetMousePos", signature: "(II)V", handler: set_mouse },
    // UjAPI's.
    Native { name: "GetTriggerSyncPlayer", signature: "()Hplayer;", handler: sync_player },
    Native { name: "TriggerRegisterPlayerHashtableDataSyncEvent", signature: "(Htrigger;Hplayer;Hhashtable;)Hevent;", handler: register_table },
    Native { name: "SyncSavedInteger", signature: "(Hhashtable;II)V", handler: |c| send_saved(c, 4) },
    Native { name: "SyncSavedReal", signature: "(Hhashtable;II)V", handler: |c| send_saved(c, 5) },
    Native { name: "SyncSavedString", signature: "(Hhashtable;II)V", handler: |c| send_saved(c, 6) },
    Native { name: "SyncSavedHandle", signature: "(Hhashtable;II)V", handler: |c| send_saved(c, 7) },
    Native { name: "SyncSavedBoolean", signature: "(Hhashtable;II)V", handler: |c| send_saved(c, 8) },
    Native { name: "GetSyncSavedVariableType", signature: "()Hvariabletype;", handler: |c| of_table(c, |kind, _, _| kind) },
    Native { name: "GetSyncSavedHashtable", signature: "()Hhashtable;", handler: |c| of_table(c, |_, table, _| table) },
    Native { name: "GetSyncSavedParentKey", signature: "()I", handler: |c| of_table(c, |_, _, keys| keys[0]) },
    Native { name: "GetSyncSavedChildKey", signature: "()I", handler: |c| of_table(c, |_, _, keys| keys[1]) },
];

#[cfg(test)]
#[path = "reforged_input.test.rs"]
mod tests;
