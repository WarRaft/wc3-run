//! Our VM in place of the game's (Game.dll 1.26a), for a map asking for
//! it (`vm=1` in its `war3map.bni`'s `[jass]`; `WC3RUN_JASS=0`
//! turns it off whatever the map says, `=1` on, for checking).
//!
//! - Ours is the map's program (`war3map.jvm`, made by wc3-build of the
//!   map's code: read and verified), else the texts (`common.j`,
//!   `Blizzard.j`, `war3map.j`) compiled by wc3-build, once for the same
//!   texts (the game compiles a map's twice as it loads). The game's
//!   compiler (0x6F458900) is then given each text's declarations only
//!   (wc3-build's `declarations`: types, natives, globals' names,
//!   functions with no bodies): the game needs its program's names and
//!   addresses, not its code, and its parse of the texts was most of a
//!   map's compiling. What we can't take (a program that doesn't verify;
//!   vJASS left in, a memory hack) is run by the game's VM, compiled by
//!   it whole, as before, and said.
//! - A function of ours has its bytecode address in the game's: the one
//!   of the game's function of its name, else one of our own before the
//!   program's bytecode (its base less 4 × (`OWN` + the function's
//!   index): `war3map.j`'s functions needn't be the program's, its names
//!   uglified, its classes arrays). The game's lookup of a function by
//!   name (0x6F45E8C0, `ExecuteFunc`'s) finds ours first, so a program's
//!   `Execute` is the game's `ExecuteFunc` of its function's name: run as
//!   the game runs it.
//! - A VM made of that program (0x6F455760, giving the VM's id: its
//!   thread's number among the game's) is ours, known by its globals
//!   table (`[t+0x285C]`, shared by its threads).
//! - A player's AI (0x6F2DB0F0: `common.j`, `common.ai` and its script
//!   compiled, a VM made of them) is ours too when the map's is: compiled
//!   by us the same way.
//! - Every run of the script goes through the game's `Interpret`
//!   (0x6F45E9D0: a thread, a bytecode address, where its value goes, the
//!   operations' limit): a function's start runs that function in ours,
//!   its parameters taken from the frame the caller pushed; a global
//!   initializer's start runs nothing (ours are set before the first run);
//!   a thread that slept goes on. What the game's does around it is done
//!   as it does: the thread made current (TLS) and not, the caller's
//!   frame let go or its value written, the codes returned (1 done, 2
//!   limit, 3 slept, 4 aborted, 6 a variable unset, 7 division by zero).
//! - Natives are called as the game's `CALLNATIVE` calls them: the
//!   function its table has, its arguments by its signature (a real a
//!   pointer to it, a string its object, code made by the game's own of
//!   the function's bytecode address), cdecl; then the thread's sleep and
//!   abort flags read.
//! - A thread of ours waiting is given an address before the program's
//!   bytecode (its base less 4 × a number of ours, below `OWN`) to go on from: the
//!   game's save keeps it as its distance from the base, so it's the same
//!   number after a load.
//! - A saved game: the game's JASS state (0x6F44B400; its program's
//!   bytecode too: a load doesn't compile the script) followed by ours
//!   (the program's `war3map.jvm` or the script's texts, the globals, the
//!   threads waiting), read back after the game's (0x6F455250) and the
//!   program made again. A save
//!   with ours is run by ours whatever `WC3RUN_JASS` says (the game's VM
//!   can't go on with our threads); one without by the game's.

use jass_vm::vm::{Fault, Host, Outcome, Program, Reals, Stop, Thread, Ty, Value, Vm};
use super::angelscript;
use crate::cpu::{Call, Cpu};
use crate::{hook, mem};
use as_cpp::run as ascript;
use jass_vm::vm::saved::{self, Reader};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

/// The compiler: ECX (name, text) pairs ended by a null name, EDX a
/// callback, two more on the stack (popped); the program.
const COMPILE: u32 = 0x6F45_8900;
/// The game's loading of a file (fastcall: ECX its name, EDX where its
/// buffer goes, then where its size goes (or 0) and a flag; 1 when
/// found): the map's script's too (0x6F3B1970, `war3map.j`, then
/// `Scripts\war3map.j`), its buffer Storm's (let go by 0x6F4BC6B0).
const LOAD_FILE: u32 = 0x6F4C_1550;
/// What lets a loaded file's buffer go (fastcall: ECX it, EDX 1: Storm's
/// `SFileUnloadFile`).
const UNLOAD_FILE: u32 = 0x6F4B_C6B0;
/// A VM of a program (ECX); the VM's id.
const NEW_VM: u32 = 0x6F45_5760;
/// The interpreter: thiscall (a thread), ip, out, limit, flag; pops 16.
const INTERPRET: u32 = 0x6F45_E9D0;
/// A filter's or a condition's function run (thiscall: `[0x6FAB65F4]`; the
/// code's number, where its value goes, where its thread's number is (0:
/// one made for it), two flags, the trigger; pops 24): 1 done, else as the
/// interpreter's.
const EVALUATE: u32 = 0x6F3A_8340;
/// The thread made current (ECX) and not (TLS slot 5's stack).
const PUSH_THREAD: u32 = 0x6F44_EA20;
const POP_THREAD: u32 = 0x6F44_9CE0;
/// A function's record by name: thiscall (`[t+0x2884]`), name; its
/// bytecode at +0x18.
const FUNCTION: u32 = 0x6F45_AE80;
/// A function's bytecode address by name: thiscall (a thread), name;
/// pops 4 (`ExecuteFunc`'s lookup).
const FIND: u32 = 0x6F45_E8C0;
/// The native `ExecuteFunc` (cdecl: its name's string object).
const EXECUTE_FUNC: u32 = 0x6F3D_3F30;
/// Our own functions' addresses: the bytecode's base less 4 × (this +
/// the function's index); those of threads waiting are below it.
const OWN: u32 = 0x0100_0000;
/// A native's record by name (ECX): +0x1C its function.
const NATIVE: u32 = 0x6F44_EA00;
/// A string's id in a thread's table: thiscall, its characters (held).
const INTERN: u32 = 0x6F45_D210;
/// A `code` argument made of a bytecode address: thiscall, the address.
const CODE_ARG: u32 = 0x6F45_CE50;
/// A `code`'s number by its address: a record made in the thread's
/// (`[t+0x2890]`: thiscall, the address, 0, 0), +0 the address, +0x18 the
/// number (its address at `[[t+0x2888]+8][number]`, `+4` how many).
const CODE_NEW: u32 = 0x6F45_C590;
/// A frame let go: thiscall (the frame), the thread; then back to the
/// pool (ECX `FRAMES`), the frame.
const FRAME_RELEASE: u32 = 0x6F45_B720;
const FRAME_FREE: u32 = 0x6F45_AD70;
const FRAMES: u32 = 0x6FAB_728C;
/// The game's JASS state saved: thiscall (the save's stream).
const SAVE: u32 = 0x6F44_B400;
/// And loaded: fastcall (the stream, the save's version), 4 more; true if
/// it was.
const LOAD: u32 = 0x6F45_5250;
/// A save's stream: a number written (thiscall, the number), numbers
/// (thiscall, where they are, how many); read: a number (thiscall, where
/// it goes), and whether bytes are there (thiscall, where, how many):
/// then at `[s+4] - [s+8] + where`. Where reading is: `[s+0x14]`.
const WRITE_U32: u32 = 0x6F4C_2360;
const WRITE_U32S: u32 = 0x6F4C_2760;
const READ_U32: u32 = 0x6F4C_2D30;
const READABLE: u32 = 0x6F4C_2B30;
/// The game's threads (ECX 5 the table: `+0x8C` how many), one by its
/// number (ECX).
const TABLES: u32 = 0x6F4C_34D0;
const THREAD: u32 = 0x6F44_9D10;
/// Ours after the game's in a save: "WC3J", then the bytes' count.
const MAGIC: u32 = u32::from_le_bytes(*b"WC3J");
const VERSION: u32 = 30;
/// The oldest read: 6 has no screen's transition, 7 no loading screen's
/// key (players' saves of the releases before them).
const OLDEST: u32 = 6;

static ORIGINAL: AtomicU32 = AtomicU32::new(0);
static ORIGINAL_COMPILE: AtomicU32 = AtomicU32::new(0);
static ORIGINAL_NEW_VM: AtomicU32 = AtomicU32::new(0);
static ORIGINAL_SAVE: AtomicU32 = AtomicU32::new(0);
static ORIGINAL_LOAD: AtomicU32 = AtomicU32::new(0);
static ORIGINAL_FIND: AtomicU32 = AtomicU32::new(0);
static ORIGINAL_EVALUATE: AtomicU32 = AtomicU32::new(0);
static ORIGINAL_LOAD_FILE: AtomicU32 = AtomicU32::new(0);
static SWITCH: std::sync::Mutex<Option<hook::Switch>> = std::sync::Mutex::new(None);

/// What a program was made of (kept for a save: a load makes it again).
enum Source {
    /// Texts compiled here (`common.j`, `Blizzard.j`, a `war3map.j`; an
    /// AI's).
    Texts(Vec<(String, Vec<u8>)>),
    /// The map's program (`war3map.jvm`).
    Jvm(Arc<Vec<u8>>),
}

impl Source {
    fn program(&self) -> Result<Rc<Program>, String> {
        match self {
            Source::Texts(texts) => compiled(texts),
            // Read, then verified (`Program::read`'s).
            Source::Jvm(b) => Program::read(b).map(Rc::new).map_err(|e| format!("war3map.jvm: {e}")),
        }
    }
}

type Texts = Rc<Source>;

/// A program of ours and what it is in the game.
struct Game {
    texts: Texts,
    vm: Vm,
    /// Threads waiting, by their number (the address they were given to
    /// go on from: the bytecode's base less 4 × it).
    waiting: RefCell<HashMap<u32, Thread>>,
    next: Cell<u32>,
    /// Function → its bytecode address in the game's (0 none), and back.
    ip: RefCell<Vec<u32>>,
    by_ip: RefCell<HashMap<u32, u32>>,
    /// Native → its function in the game's (found on its first call).
    natives: RefCell<Vec<Option<u32>>>,
    strings: RefCell<HashMap<Rc<[u8]>, u32>>,
    /// Globals' names in guest memory (for the game's change callback).
    names: RefCell<HashMap<u32, u32>>,
    /// The map's script's calls, its state asked for (`WC3RUN_STATE`,
    /// [`super::record`]); not while ours run.
    record: Option<RefCell<jass_state::Recorder>>,
    paused: Cell<bool>,
    /// Functions that only look ([`super::plain`]), those asked of.
    looks: RefCell<HashMap<u32, bool>>,
    /// The map's AngelScript beside it ([`angelscript`]), and its threads
    /// waiting, their numbers as `waiting`'s.
    script: Option<angelscript::Running>,
    script_waiting: RefCell<HashMap<u32, ascript::Thread>>,
    /// Its threads waiting by a timer, by their places.
    turns: RefCell<BTreeMap<u32, angelscript::Turns>>,
    /// The running one's, and coroutines it made.
    now: Cell<angelscript::Now>,
    born: RefCell<Vec<ascript::Thread>>,
    /// The game's natives the threads need, found.
    timers: RefCell<HashMap<&'static str, u32>>,
}

thread_local! {
    /// The program whose map has AngelScript, and the game's scripts.
    static SCRIPTED: RefCell<Option<(u32, angelscript::GameScripts)>> = const { RefCell::new(None) };
    /// Programs compiled, by the game's program.
    static PROGRAMS: RefCell<HashMap<u32, (Rc<Program>, Texts)>> = RefCell::new(HashMap::new());
    /// Ours, by their globals table.
    static GAMES: RefCell<HashMap<u32, Rc<Game>>> = RefCell::new(HashMap::new());
}

/// What was ours of the map before goes.
fn forget() {
    SCRIPTED.with(|s| *s.borrow_mut() = None);
    PROGRAMS.with(|p| p.borrow_mut().clear());
    GAMES.with(|g| g.borrow_mut().clear());
}

fn switch(on: bool) {
    if let Some(sw) = SWITCH.lock().unwrap().as_ref() {
        hook::set_switch(sw, on);
    }
}

/// The map's feature; `WC3RUN_JASS=0` off, `=1` on for any map (checking
/// ours against replays of maps that don't ask: never a player's choice
/// in a game played, its players would desync).
fn active() -> bool {
    // A mod's DLL works in the game's own VM.
    if crate::mods::on() {
        return false;
    }
    match std::env::var("WC3RUN_JASS").as_deref() {
        Ok("0") => false,
        Ok("1") => true,
        _ => crate::game::features::vm(),
    }
}

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

/// The game's list links: a pointer if above 0, else the end.
fn link(v: u32) -> u32 {
    if (v as i32) > 0 { v } else { 0 }
}

fn cbytes(at: u32) -> Vec<u8> {
    if at == 0 {
        return Vec::new();
    }
    unsafe { std::ffi::CStr::from_ptr(at as usize as *const libc::c_char) }.to_bytes().to_vec()
}

fn guest_bytes(b: &[u8]) -> u32 {
    let a = crate::win::heap::alloc(b.len() as u32 + 1);
    unsafe {
        mem::write(a, b);
        mem::write(a + b.len() as u32, &[0]);
    }
    a
}

const REALS: Reals = Reals {
    add: crate::game::softfloat::add,
    sub: crate::game::softfloat::sub,
    mul: crate::game::softfloat::mul,
    div: crate::game::softfloat::div,
    from_int: crate::game::softfloat::from_int,
};

fn on_compile(c: &mut Call) -> u64 {
    let mut pairs = Vec::new();
    for i in 0.. {
        let (name, text) = (rd(c.ecx + 8 * i), rd(c.ecx + 8 * i + 4));
        if name == 0 {
            break;
        }
        pairs.push((String::from_utf8_lossy(&cbytes(name)).into_owned(), text));
    }
    let args = [c.arg(0), c.arg(1)];
    let original = |c: &mut Call| hook::call_fast(c.cpu, ORIGINAL_COMPILE.load(Ordering::Relaxed), c.ecx, c.edx, &args);
    let names: Vec<String> = pairs.iter().map(|(n, _)| n.to_ascii_lowercase()).collect();
    let script = names.iter().position(|n| n.ends_with("war3map.j"));
    let what = if script.is_some() {
        // A map's script: what was ours of the one before goes.
        forget();
        let on = active();
        switch(on);
        if !on {
            return original(c) as u64;
        }
        MAP_SCRIPT
    } else if names.iter().any(|n| n.ends_with(".ai")) && active() {
        // A player's AI (common.j, common.ai, its script), of a map whose
        // script is ours.
        "an AI script"
    } else {
        // Preload files ...: the game's.
        return original(c) as u64;
    };
    let name = pairs.last().unwrap().0.clone();
    // Ours first: the map's program, if it has one (then the texts aren't
    // ours), else the texts compiled.
    let jvm = if what == MAP_SCRIPT { crate::game::features::program() } else { None };
    let (texts, how) = match jvm {
        Some(b) => (Rc::new(Source::Jvm(b)), "its war3map.jvm"),
        None => {
            let mut texts: Vec<(String, Vec<u8>)> = pairs.iter().map(|(n, t)| (n.clone(), cbytes(*t))).collect();
            // Its state asked for: the functions that time it added.
            if what == MAP_SCRIPT && super::record::path().is_some() {
                if let Some(t) = texts.iter_mut().find(|(n, _)| n.to_ascii_lowercase().ends_with("war3map.j")) {
                    t.1 = super::record::appended(&t.1);
                }
            }
            (Rc::new(Source::Texts(texts)), "compiled by wc3-run")
        }
    };
    if matches!(*texts, Source::Jvm(_)) && super::record::path().is_some() {
        log::warn!("jass: WC3RUN_STATE: the map has only its war3map.jvm, no text to time its state with: not written");
    }
    let program = match cached(&texts) {
        Ok(p) => p,
        Err(e) => {
            log::warn!("jass: {what} ({name}) isn't ours, the game's VM runs it: {e}");
            return original(c) as u64;
        }
    };
    // The game's compiler given each text's declarations only (types,
    // natives, the names of globals and functions: what the game needs of
    // a program ours runs): its parse of the texts was most of a map's
    // compiling. The texts put back after.
    // Blizzard.j's: those of what the program has of it (the functions and
    // globals the map uses).
    let has: HashSet<&str> = program.functions.iter().map(|f| f.name.as_str()).chain(program.globals.iter().map(|g| g.name.as_str())).collect();
    let decls: Vec<Option<u32>> = names.iter().zip(&pairs).map(|(lower, (n, t))| declarations(n, *t, (lower.as_str() == "blizzard.j" || lower.ends_with("\\blizzard.j")).then_some(&has))).collect();
    let r = if decls.iter().all(Option::is_some) {
        for (k, d) in decls.iter().enumerate() {
            unsafe { mem::write_u32(c.ecx + 8 * k as u32 + 4, d.unwrap()) };
        }
        let t = std::time::Instant::now();
        let r = original(c);
        for (k, (_, text)) in pairs.iter().enumerate() {
            unsafe { mem::write_u32(c.ecx + 8 * k as u32 + 4, *text) };
        }
        if r != 0 {
            log::debug!("jass: the game compiled the declarations in {:?}", t.elapsed());
            r
        } else {
            log::warn!("jass: the game didn't compile the declarations: the texts themselves");
            original(c)
        }
    } else {
        original(c)
    };
    // A program's id may be one let go before.
    PROGRAMS.with(|p| p.borrow_mut().remove(&r));
    if r != 0 {
        if what == MAP_SCRIPT {
            crate::game::screen::script(&program);
        }
        log::info!("jass: {what} ({name}) {how} ({} functions): its VMs ours", program.functions.len());
        PROGRAMS.with(|ps| ps.borrow_mut().insert(r, (program, texts)));
        if what == MAP_SCRIPT && let Some((_, common)) = names.iter().zip(&pairs).find(|(n, _)| n.ends_with("common.j")) {
            let ai = if angelscript::has() { game_file(c.cpu, "Scripts\\common.ai").unwrap_or_default() } else { Vec::new() };
            let game = angelscript::GameScripts::new(&String::from_utf8_lossy(&cbytes(common.1)), &String::from_utf8_lossy(&ai));
            SCRIPTED.with(|s| *s.borrow_mut() = Some((r, game)));
        }
    }
    r as u64
}

thread_local! {
    /// The last texts' program (the game compiles a map's script twice as
    /// it loads), by their hash; texts' declarations, by theirs (in guest
    /// memory: the game may keep what it compiled; `common.j` and
    /// `Blizzard.j` the same for every map).
    static PROGRAM: RefCell<Option<(u64, Rc<Program>)>> = const { RefCell::new(None) };
    static DECLARATIONS: RefCell<HashMap<u64, Option<u32>>> = RefCell::new(HashMap::new());
}

fn hash_of(b: &impl std::hash::Hash) -> u64 {
    use std::hash::Hasher;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    b.hash(&mut h);
    h.finish()
}

/// `Source::program`, once for the same texts.
fn cached(texts: &Source) -> Result<Rc<Program>, String> {
    let key = match texts {
        Source::Texts(t) => hash_of(t),
        Source::Jvm(b) => hash_of(b),
    };
    if let Some(p) = PROGRAM.with(|c| c.borrow().as_ref().filter(|(k, _)| *k == key).map(|(_, p)| p.clone())) {
        return Ok(p);
    }
    let p = texts.program()?;
    PROGRAM.with(|c| *c.borrow_mut() = Some((key, p.clone())));
    Ok(p)
}

/// A text's declarations (wc3-build's; only those `kept` has, if it's
/// given) in guest memory, once for the same; None if they aren't to be
/// had.
fn declarations(name: &str, text: u32, kept: Option<&HashSet<&str>>) -> Option<u32> {
    let t = cbytes(text);
    let mut names: Option<Vec<&str>> = kept.map(|k| k.iter().copied().collect());
    if let Some(n) = &mut names {
        n.sort_unstable();
    }
    let key = hash_of(&(&t, &names));
    if let Some(d) = DECLARATIONS.with(|m| m.borrow().get(&key).copied()) {
        return d;
    }
    let made = match kept {
        Some(k) => wc3_build::bytecode::declarations_kept(&t, &|n| k.contains(n)),
        None => wc3_build::bytecode::declarations(&t),
    };
    let d = match made {
        Ok(d) => Some(guest_bytes(d.as_bytes())),
        Err(e) => {
            log::warn!("jass: {name}'s declarations not made ({e}): the game compiles the texts themselves");
            None
        }
    };
    DECLARATIONS.with(|m| m.borrow_mut().insert(key, d));
    d
}

const MAP_SCRIPT: &str = "the map's script";

/// Texts compiled by wc3-build's compiler, then verified.
fn compiled(texts: &[(String, Vec<u8>)]) -> Result<Rc<Program>, String> {
    let sources: Vec<(&str, &[u8])> = texts.iter().map(|(n, t)| (n.as_str(), t.as_slice())).collect();
    let t = std::time::Instant::now();
    // wc3-build's compiler (the one), then the verifier, as a map's
    // program is.
    let p = wc3_build::bytecode::strict(&sources)?;
    jass_vm::verify::program(&p).map_err(|e| format!("not verified: {e}"))?;
    log::debug!("jass: compiled in {:?}", t.elapsed());
    Ok(Rc::new(p))
}

/// `WC3RUN_JASS_LEAK=1`: the game's leak of locals' handles kept (a
/// replay recorded on the game's VM, a map's handle ids as the game gives
/// them); else a function's return lets go of all its variables hold.
fn leak_locals() -> bool {
    std::env::var("WC3RUN_JASS_LEAK").is_ok_and(|v| v == "1")
}

fn new_game(program: Rc<Program>, texts: Texts) -> Game {
    let n = program.natives.len();
    // The map's script (not an AI's), with the functions of ours added.
    let recorded = super::record::path().is_some() && program.function(super::record::STATE).is_some();
    let source = texts.clone();
    let vm = Vm::new(program, REALS);
    vm.leak_locals.set(leak_locals());
    // A debugger's (`WC3RUN_DEBUG`): each statement told it.
    vm.debug.set(super::debug::enabled() || super::times::level() > 1);
    Game {
        texts,
        vm,
        waiting: RefCell::new(HashMap::new()),
        next: Cell::new(0),
        ip: RefCell::new(Vec::new()),
        by_ip: RefCell::new(HashMap::new()),
        natives: RefCell::new(vec![None; n]),
        strings: RefCell::new(HashMap::new()),
        names: RefCell::new(HashMap::new()),
        record: recorded.then(|| {
            let t: Vec<&[u8]> = match &*source {
                Source::Texts(t) => t.iter().map(|(_, b)| b.as_slice()).collect(),
                Source::Jvm(_) => Vec::new(),
            };
            RefCell::new(jass_state::Recorder::new(&t))
        }),
        paused: Cell::new(false),
        looks: RefCell::default(),
        script: None,
        script_waiting: RefCell::default(),
        turns: RefCell::default(),
        now: Cell::default(),
        born: RefCell::default(),
        timers: RefCell::default(),
    }
}

/// The map's AngelScript built for a VM of its own; one that doesn't build
/// is said (the map goes on without it).
fn scripted(cpu: &mut dyn Cpu, t: u32, game: &Game, program: u32) -> Option<angelscript::Running> {
    let common = SCRIPTED.with(|s| s.borrow().as_ref().filter(|(p, _)| *p == program).map(|(_, c)| c.clone()))?;
    match angelscript::of_map(&common)? {
        Ok(mut r) => {
            let mut host = GameHost { cpu, t, game, looks: false };
            if let Err(e) = constants(&mut host, &mut r) {
                log::error!("angelscript: {e}");
            }
            Some(r)
        }
        Err(e) => {
            log::error!("angelscript: the map's script doesn't build: {e}");
            None
        }
    }
}

/// A VM made: its thread (the VM's id its number among the game's
/// threads) gives its globals table, which all its threads share. Ours
/// if its program is; a VM of ours let go before at that table goes.
fn on_new_vm(c: &mut Call) -> u64 {
    let program = c.ecx;
    let id = hook::call_fast(c.cpu, ORIGINAL_NEW_VM.load(Ordering::Relaxed), program, 0, &[]);
    if id == 0 {
        return 0;
    }
    let t = hook::call_fast(c.cpu, THREAD, id, 0, &[]);
    if t == 0 {
        return id as u64;
    }
    let key = rd(t + 0x285C);
    let ours = PROGRAMS.with(|ps| ps.borrow().get(&program).cloned());
    GAMES.with(|g| {
        let mut g = g.borrow_mut();
        g.remove(&key);
        if let Some((p, texts)) = ours {
            let mut game = new_game(p, texts);
            game.script = scripted(c.cpu, t, &game, program);
            g.insert(key, Rc::new(game));
            log::debug!("jass: VM {id} ours");
        }
    });
    id as u64
}

/// Thread `t`'s VM if it's ours.
fn game_of(t: u32) -> Option<Rc<Game>> {
    GAMES.with(|g| g.borrow().get(&rd(t + 0x285C)).cloned())
}

/// The game's thread running our code.
struct GameHost<'a> {
    cpu: &'a mut dyn Cpu,
    t: u32,
    game: &'a Game,
    /// A function that only looks, run with no thread of the game's: no
    /// native of its waits or ends it.
    looks: bool,
}

/// Each function's bytecode address in the game's (once): its function's
/// of the name, else one of our own (`OWN`).
fn addresses(cpu: &mut dyn Cpu, t: u32, game: &Game) {
    if !game.ip.borrow().is_empty() {
        return;
    }
    let table = rd(t + 0x2884);
    let base = rd(rd(t + 0x2858));
    let mut ips = Vec::new();
    let mut by_ip = HashMap::new();
    let mut found = 0;
    for (i, f) in game.vm.program.functions.iter().enumerate() {
        let name = guest_bytes(f.name.as_bytes());
        let rec = hook::call_fast(cpu, FUNCTION, table, 0, &[name]);
        crate::win::heap::free(name);
        let mut ip = if rec != 0 { rd(rec + 0x18) } else { 0 };
        if ip == 0 || by_ip.contains_key(&ip) {
            ip = base.wrapping_sub(4 * (OWN + i as u32));
        } else {
            found += 1;
        }
        by_ip.insert(ip, i as u32);
        ips.push(ip);
    }
    log::debug!("jass: {found} of {} functions found in the game's, the rest given addresses of ours", ips.len());
    *game.ip.borrow_mut() = ips;
    *game.by_ip.borrow_mut() = by_ip;
}

/// The game's lookup of a function by name (`ExecuteFunc`'s): in a VM
/// of ours, its function's address.
fn on_find(c: &mut Call) -> u64 {
    let (t, name) = (c.ecx, c.arg(0));
    if let Some(game) = game_of(t)
        && let Some(f) = game.vm.program.function(&String::from_utf8_lossy(&cbytes(name)))
    {
        addresses(c.cpu, t, &game);
        return game.ip.borrow()[f as usize] as u64;
    }
    hook::call_fast(c.cpu, ORIGINAL_FIND.load(Ordering::Relaxed), t, 0, &[name]) as u64
}

impl GameHost<'_> {
    fn addresses(&mut self) {
        addresses(self.cpu, self.t, self.game);
    }

    fn string_id(&mut self, s: &Option<Rc<[u8]>>) -> u32 {
        let Some(s) = s else { return 0 };
        if let Some(&id) = self.game.strings.borrow().get(s) {
            return id;
        }
        let p = guest_bytes(s);
        let id = hook::call_fast(self.cpu, INTERN, self.t, 0, &[p]);
        crate::win::heap::free(p);
        self.game.strings.borrow_mut().insert(s.clone(), id);
        id
    }

    fn string_object(&self, id: u32) -> u32 {
        rd(rd(self.t + 0x2874) + 8) + id * 16
    }

    fn string_of(&self, id: u32) -> Value {
        let node = rd(self.string_object(id) + 8);
        if node == 0 {
            return Value::Str(None);
        }
        Value::Str(Some(cbytes(rd(node + 0x1C)).into()))
    }

    /// A value as the game keeps it.
    fn raw(&mut self, v: &Value) -> u32 {
        match v {
            Value::Int(i) => *i as u32,
            Value::Real(r) => *r,
            Value::Bool(b) => *b as u32,
            Value::Str(s) => self.string_id(s),
            Value::Handle(h) => *h,
            Value::Code(Some(f)) => self.game.ip.borrow().get(*f as usize).copied().unwrap_or(0),
            // An object never goes to the game (the compiler gives its
            // number where an integer goes): its number all the same.
            Value::Object(o) => o.as_ref().map_or(0, |o| o.number()),
            Value::Code(None) | Value::Unset => 0,
        }
    }

    fn value(&self, ty: Ty, raw: u32) -> Value {
        match ty {
            Ty::Int => Value::Int(raw as i32),
            Ty::Real => Value::Real(raw),
            Ty::Bool => Value::Bool(raw != 0),
            Ty::Str => self.string_of(raw),
            Ty::Handle => Value::Handle(raw),
            Ty::Code => Value::Code(self.game.by_ip.borrow().get(&raw).copied()),
            Ty::Object(_) => Value::Object(None),
            Ty::Nothing => Value::Unset,
        }
    }
}

impl GameHost<'_> {
    /// Native `name`'s function in the game's, `known[n]` once it's found.
    fn found(&mut self, known: &RefCell<Vec<Option<u32>>>, n: usize, name: &str) -> Option<u32> {
        if let Some(f) = known.borrow()[n] {
            return Some(f);
        }
        let at = guest_bytes(name.as_bytes());
        let rec = hook::call_fast(self.cpu, NATIVE, at, 0, &[]);
        crate::win::heap::free(at);
        let f = if rec != 0 { rd(rec + 0x1C) } else { 0 };
        if f == 0 {
            log::warn!("jass: native {name} not registered: the thread ends");
            return None;
        }
        known.borrow_mut()[n] = Some(f);
        Some(f)
    }

    /// A native's function called as the game's `CALLNATIVE` calls it; what
    /// it gives, as the game keeps it.
    fn call(&mut self, func: u32, args: &[Value]) -> u32 {
        let reals = args.iter().filter(|a| matches!(a, Value::Real(_))).count() as u32;
        let block = if reals > 0 { crate::win::heap::alloc(4 * reals) } else { 0 };
        let mut at = block;
        let mut raw = Vec::with_capacity(args.len());
        for a in args {
            raw.push(match a {
                Value::Real(r) => {
                    unsafe { mem::write_u32(at, *r) };
                    at += 4;
                    at - 4
                }
                Value::Str(_) => {
                    let id = self.raw(a);
                    self.string_object(id)
                }
                Value::Code(Some(_)) => {
                    let ip = self.raw(a);
                    self.code(ip)
                }
                a => self.raw(a),
            });
        }
        let r = hook::call_regs(self.cpu, func, hook::Regs32::default(), &raw);
        if block != 0 {
            crate::win::heap::free(block);
        }
        r
    }

    /// A `code` argument made of a function's address.
    fn code(&mut self, ip: u32) -> u32 {
        hook::call_fast(self.cpu, CODE_ARG, self.t, 0, &[ip])
    }

    /// The function's address a `code` argument is made of.
    fn of_code(&self, code: u32) -> u32 {
        let all = rd(self.t + 0x2888);
        if code == 0 || all == 0 || code >= rd(all + 4) { 0 } else { rd(rd(all + 8) + code * 4) }
    }

    /// The bytecode's base, before which our own addresses are.
    fn base(&self) -> u32 {
        rd(rd(self.t + 0x2858))
    }
}

/// The map's AngelScript running: its natives the game's.
impl ascript::Host for GameHost<'_> {
    fn native(&mut self, script: &ascript::Script, id: usize, args: Vec<ascript::Value>) -> Result<ascript::Value, ascript::Stop> {
        use ascript::{Stop as S, Value as V};
        let game = self.game;
        let running = game.script.as_ref().ok_or(S::Abort)?;
        let native = &script.native(id).native;
        if let ("TriggerSleepAction", [V::Real(r)]) = (native.name.as_str(), args.as_slice()) {
            self.sleep(script, f32::from_bits(*r) as f64)?;
            return Ok(V::Nothing);
        }
        let func = self.found(&running.natives, id, &native.name).ok_or_else(|| S::Exception(format!("native {} isn't in the game", native.name)))?;
        let args: Vec<Value> = args
            .into_iter()
            .map(|a| match a {
                V::Int(i) => Value::Int(i),
                V::Real(r) => Value::Real(r),
                V::Bool(b) => Value::Bool(b),
                V::Str(s) => Value::Str(Some(s.into())),
                V::Handle(h) => Value::Handle(h),
                V::Code(0) | V::Nothing => Value::Int(0),
                V::Code(c) => {
                    let ip = self.base().wrapping_sub(4 * (OWN + angelscript::CODE + c as u32));
                    Value::Int(self.code(ip) as i32)
                }
            })
            .collect();
        if makes_frame(&native.name) {
            self.called_at(ascript::place());
        }
        let r = self.call(func, &args);
        let v = match native.returns.as_str() {
            "nothing" => V::Nothing,
            "code" => match self.base().wrapping_sub(self.of_code(r)) / 4 {
                n if r != 0 && n >= OWN + angelscript::CODE => V::Code((n - OWN - angelscript::CODE) as _),
                _ => V::Nothing,
            },
            "integer" => V::Int(r as i32),
            "real" => V::Real(r),
            "boolean" => V::Bool(r != 0),
            "string" => angelscript::given(&self.string_of(r)),
            _ => V::Handle(r),
        };
        if rd(self.t + 0x34) != 0 {
            return Err(S::Sleep(v));
        }
        if rd(self.t + 0x3C) != 0 {
            return Err(S::Abort);
        }
        Ok(v)
    }

    fn print(&mut self, text: &str) {
        log::info!("angelscript: {text}");
    }

    fn string_hash(&mut self, text: &[u8]) -> i32 {
        crate::game::strings::str_hash(text) as i32
    }

    fn sleep(&mut self, _: &ascript::Script, seconds: f64) -> Result<(), ascript::Stop> {
        let now = self.game.now.get();
        if now.sleeps {
            self.timer("TriggerSleepAction", &[Value::Real((seconds as f32).to_bits())]);
        } else {
            self.game.now.set(angelscript::Now { wait: Some(angelscript::Wait::Seconds(seconds)), ..now });
        }
        Err(ascript::Stop::Sleep(ascript::Value::Nothing))
    }

    fn create(&mut self, _: &ascript::Script, thread: ascript::Thread, beside: bool) -> bool {
        if !beside {
            self.wait(angelscript::Turns::one(true, thread), 0.0);
        } else if self.game.now.get().group {
            self.game.born.borrow_mut().push(thread);
        } else {
            log::warn!("angelscript: createCoRoutine outside createThread's thread: nothing is made");
        }
        true
    }

    fn yields(&mut self) -> bool {
        let now = self.game.now.get();
        self.game.now.set(angelscript::Now { wait: now.group.then_some(angelscript::Wait::Turn), ..now });
        now.group
    }

    fn time(&mut self) -> i64 {
        crate::game::smooth::game_time().map_or(0, |t| (t * 1e9) as i64)
    }
}

impl GameHost<'_> {
    /// One of the natives the threads need, called.
    fn timer(&mut self, name: &'static str, args: &[Value]) -> u32 {
        let known = self.game.timers.borrow().get(name).copied();
        let func = known.or_else(|| {
            let found = RefCell::new(vec![None]);
            let f = self.found(&found, 0, name)?;
            self.game.timers.borrow_mut().insert(name, f);
            Some(f)
        });
        func.map_or(0, |f| self.call(f, args))
    }

    /// Threads put to wait by a timer.
    fn wait(&mut self, mut turns: angelscript::Turns, seconds: f64) {
        let place = {
            let all = self.game.turns.borrow();
            (0..).find(|n| !all.contains_key(n)).unwrap()
        };
        turns.timer = self.timer("CreateTimer", &[]);
        let timer = Value::Handle(turns.timer);
        self.game.turns.borrow_mut().insert(place, turns);
        let ip = self.base().wrapping_sub(4 * (angelscript::TIMED + place));
        let code = self.code(ip);
        self.timer("TimerStart", &[timer, Value::Real((seconds.max(0.0) as f32).to_bits()), Value::Bool(false), Value::Int(code as i32)]);
    }
}

/// `common.j`'s and `jvm.j`'s constants made: their natives called, nothing
/// of the game's program told.
struct Constants<'a, 'b> {
    host: &'a mut GameHost<'b>,
    natives: RefCell<Vec<Option<u32>>>,
}

impl Host for Constants<'_, '_> {
    fn native(&mut self, vm: &Vm, n: u32, args: Vec<Value>) -> Result<Value, Stop> {
        let native = &vm.program.natives[n as usize];
        let func = self.host.found(&self.natives, n as usize, &native.name).ok_or(Stop::Abort)?;
        let r = self.host.call(func, &args);
        Ok(self.host.value(native.returns, r))
    }
    fn execute(&mut self, _: &Vm, _: u32) -> Result<(), Stop> {
        Err(Stop::Abort)
    }
    fn handle(&mut self, _: u32, _: bool) {}
    fn global_changed(&mut self, _: &Vm, _: u32, _: &Value) {}
}

/// `Jass::`'s constants in the script; their handles are held.
fn constants(host: &mut GameHost, running: &mut angelscript::Running) -> Result<(), String> {
    let program = angelscript::constants(&running.game)?;
    let vm = Vm::new(program.clone(), REALS);
    let mut c = Constants { natives: RefCell::new(vec![None; program.natives.len()]), host };
    let mut th = vm.thread(program.init, Vec::new(), &mut c);
    let r = vm.run(&mut th, &mut c, u32::MAX);
    if r != Outcome::Done(Value::Unset) {
        return Err(format!("the constants' values: {r:?}"));
    }
    let at: HashMap<&str, u32> = program.globals.iter().enumerate().map(|(i, g)| (g.name.as_str(), i as u32)).collect();
    let literals = angelscript::literals(&running.game);
    let none = running.set_constants(|name| at.get(name).map(|&g| angelscript::given(&vm.global(g))).or_else(|| literals.get(name).cloned()));
    for (_, v) in &running.constants {
        if let ascript::Value::Handle(h @ 1..) = v {
            Host::handle(host, *h, true);
        }
    }
    if !none.is_empty() {
        log::warn!("angelscript: {} constants with no value: {}", none.len(), none.join(", "));
    }
    Ok(())
}

/// The script's thread run by the game's (`sleeps`: the game can have it
/// asleep): what the interpreter gives back, as `on_interpret`.
fn run_script(host: &mut GameHost, th: ascript::Thread, limit: u32, sleeps: bool) -> Result<u32, u64> {
    let game = host.game;
    let running = game.script.as_ref().ok_or(4u64)?;
    if !running.ready.replace(true) {
        let before = game.now.replace(angelscript::Now::default());
        if let Err(e) = running.script.globals(host, 100_000_000) {
            log::error!("angelscript: the globals' values: {e}");
        }
        game.now.set(before);
    }
    run_turn(host, angelscript::Turns::one(false, th), limit, sleeps)
}

/// The turn of the one whose it is.
fn run_turn(host: &mut GameHost, mut turns: angelscript::Turns, limit: u32, sleeps: bool) -> Result<u32, u64> {
    use ascript::Outcome as O;
    let (game, t) = (host.game, host.t);
    let running = game.script.as_ref().ok_or(4u64)?;
    if turns.timer != 0 {
        host.timer("DestroyTimer", &[Value::Handle(turns.timer)]);
    }
    // (A native of it may run others: theirs is theirs.)
    let before = (game.now.replace(angelscript::Now { sleeps, group: turns.group, wait: None }), game.born.take());
    let mut th = turns.threads.remove(turns.current);
    let r = running.script.run(&mut th, host, limit as usize * angelscript::STATEMENTS);
    turns.threads.append(&mut game.born.replace(before.1));
    let wait = game.now.replace(before.0).wait;
    log::trace!("angelscript: {t:x} ran: {r:?}, {wait:?}, {:?}", running.script.stack(&th));
    for f in running.script.undone() {
        log::warn!("angelscript: {f}: not here, it does nothing");
    }
    let r = match r {
        O::Done(v) => Ok(v),
        O::Slept => match wait {
            Some(wait) => {
                turns.threads.insert(turns.current, th);
                let seconds = match wait {
                    angelscript::Wait::Seconds(s) => s,
                    angelscript::Wait::Turn => {
                        turns.next();
                        0.0
                    }
                };
                host.wait(turns, seconds);
                return Ok(0);
            }
            None => {
                let n = game.next.get() + 1;
                game.next.set(n);
                unsafe { mem::write_u32(t + 0x20, host.base().wrapping_sub(4 * n)) };
                game.script_waiting.borrow_mut().insert(n, th);
                return Err(3);
            }
        },
        O::Limit => {
            log::warn!("angelscript: a thread over its limit: {}", running.script.stack(&th).join(" < "));
            Err(2)
        }
        O::Aborted if rd(t + 0x3C) == INTERRUPTED => Err(6),
        O::Aborted => Err(4),
        O::Exception(e) => {
            log::warn!("angelscript: a thread ended: {e}");
            Err(7)
        }
    };
    if !turns.threads.is_empty() {
        turns.ended();
        host.wait(turns, 0.0);
    }
    r
}

/// Natives that make a frame: numbered by where they're called at.
fn makes_frame(name: &str) -> bool {
    matches!(name, "CreateFrame" | "CreateSimpleFrame" | "CreateFrameByType" | "BlzCreateFrame" | "BlzCreateSimpleFrame" | "BlzCreateFrameByType" | "AddFrameListItem")
}

impl Host for GameHost<'_> {
    fn asks_place(&self, vm: &Vm, n: u32) -> bool {
        makes_frame(&vm.program.natives[n as usize].name)
    }

    fn called_at(&mut self, place: u32) {
        crate::game::frames::called_at(place);
    }

    fn line(&mut self, vm: &Vm, t: &jass_vm::vm::Thread) {
        super::debug::line(vm, t);
        if super::times::level() > 1 {
            super::times::statement(t);
        }
    }

    /// The game's `ExecuteFunc` of the function's name (its lookup finds
    /// ours: `on_find`): a thread of its own, run as the game runs it.
    fn execute(&mut self, vm: &Vm, f: u32) -> Result<(), Stop> {
        if let Some(rec) = self.game.record.as_ref().filter(|_| !self.game.paused.get()) {
            rec.borrow_mut().execute(vm, f);
        }
        self.addresses();
        let name: Rc<[u8]> = vm.program.functions[f as usize].name.as_bytes().into();
        let id = self.string_id(&Some(name));
        let obj = self.string_object(id);
        hook::call_regs(self.cpu, EXECUTE_FUNC, hook::Regs32::default(), &[obj]);
        if rd(self.t + 0x34) != 0 {
            return Err(Stop::Sleep(Value::Unset));
        }
        if rd(self.t + 0x3C) != 0 {
            return Err(Stop::Abort);
        }
        Ok(())
    }

    fn native(&mut self, vm: &Vm, n: u32, args: Vec<Value>) -> Result<Value, Stop> {
        let _times = super::times::begin(vm, super::times::What::Native(n));
        let native = &vm.program.natives[n as usize];
        let func = self.found(&self.game.natives, n as usize, &native.name).ok_or(Stop::Abort)?;
        let r = self.call(func, &args);
        let r = if native.returns == Ty::Code { self.of_code(r) } else { r };
        let v = self.value(native.returns, r);
        if let Some(rec) = self.game.record.as_ref().filter(|_| !self.game.paused.get()) {
            rec.borrow_mut().native(vm, &native.name, native.returns, &args, &v);
        }
        if self.looks {
            return Ok(v);
        }
        if rd(self.t + 0x34) != 0 {
            return Err(Stop::Sleep(v));
        }
        if rd(self.t + 0x3C) != 0 {
            return Err(Stop::Abort);
        }
        Ok(v)
    }

    /// (Not a field's of an object, `ConvertUnitIntegerField`: its code,
    /// far over any handle, as `unitintegerfield` is a kind of one.)
    fn handle(&mut self, id: u32, hold: bool) {
        if id >= 0x2000_0000 {
            return;
        }
        let f = rd(self.t + 0x28A0);
        if f != 0 {
            hook::call_fast(self.cpu, f, id, !hold as u32, &[rd(self.t + 0x28A4)]);
        }
    }

    fn global_changed(&mut self, vm: &Vm, g: u32, v: &Value) {
        let f = rd(self.t + 0x2898);
        if f == 0 {
            return;
        }
        let name = *self.game.names.borrow_mut().entry(g).or_insert_with(|| guest_bytes(vm.program.globals[g as usize].name.as_bytes()));
        let raw = self.raw(v);
        hook::call_fast(self.cpu, f, name, raw, &[rd(self.t + 0x289C)]);
    }
}

fn pop_thread(cpu: &mut dyn Cpu) {
    hook::call_fast(cpu, POP_THREAD, 0, 0, &[]);
}

/// A filter or a condition that only looks run by our VM at once, with no
/// thread of the game's made for it ([`super::plain`]).
fn on_evaluate(c: &mut Call) -> u64 {
    let args: [u32; 6] = std::array::from_fn(|k| c.arg(k as u32));
    let original = |c: &mut Call| hook::call_fast(c.cpu, ORIGINAL_EVALUATE.load(Ordering::Relaxed), c.ecx, 0, &args) as u64;
    let [code, out, thread, ..] = args;
    if rd(thread) != 0 {
        return original(c);
    }
    let ours = look(c, code);
    if !checking() {
        return match ours {
            Some(raw) => {
                unsafe { mem::write_u32(out, raw) };
                1
            }
            None => original(c),
        };
    }
    let r = original(c);
    if let Some(raw) = ours {
        static SEEN: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
        if (r, rd(out)) != (1, raw) && SEEN[1].fetch_add(1, Ordering::Relaxed) < 20 {
            log::warn!("jass: a filter that only looks (code {code}): ours {raw:#x}, the game's {:#x}, ended {r}", rd(out));
        }
        let n = SEEN[0].fetch_add(1, Ordering::Relaxed) + 1;
        if n % 100_000 == 0 {
            log::info!("jass: {n} filters that only look checked, {} differ", SEEN[1].load(Ordering::Relaxed));
        }
    }
    r
}

/// `WC3RUN_LOOKS=check`: such a function run both ways, compared (`=0`: the
/// game's way alone).
fn checking() -> bool {
    static CHECK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *CHECK.get_or_init(|| std::env::var("WC3RUN_LOOKS").is_ok_and(|v| v == "check"))
}

/// The value (as the game keeps it) of code number `code`'s function, if
/// it's one of ours that only looks and it ends well.
fn look(c: &mut Call, code: u32) -> Option<u32> {
    let t = hook::call_fast(c.cpu, THREAD, rd(c.ecx + 8), 0, &[]);
    let game = game_of(t).filter(|_| t != 0)?;
    let vm = &game.vm;
    if !vm.initialized.get() || vm.debug.get() {
        return None;
    }
    let ip = rd(rd(rd(t + 0x2888) + 8) + 4 * code);
    let f = *game.by_ip.borrow().get(&ip)?;
    if !super::plain::only_looks(&vm.program, f, &mut game.looks.borrow_mut()) {
        return None;
    }
    let mut host = GameHost { cpu: c.cpu, t, game: &game, looks: true };
    let _times = super::times::begin(vm, super::times::What::Run(f));
    let mut th = vm.thread(f, Vec::new(), &mut host);
    match vm.run(&mut th, &mut host, u32::MAX) {
        Outcome::Done(v) => Some(host.raw(&v)),
        _ => {
            vm.end(th, &mut host);
            None
        }
    }
}

fn on_interpret(c: &mut Call) -> u64 {
    let t = c.ecx;
    let [ip, out, limit, flag, ..] = c.args();
    // The script's frames on the UI (made again after a load).
    crate::game::frames::settle(c.cpu);
    let Some(game) = game_of(t) else {
        return hook::call_regs(c.cpu, ORIGINAL.load(Ordering::Relaxed), hook::Regs32 { ecx: t, ..Default::default() }, &[ip, out, limit, flag]) as u64;
    };
    unsafe { mem::write_u32(t + 0x20, ip) };
    hook::call_this(c.cpu, PUSH_THREAD, t);
    unsafe {
        mem::write_u32(t + 0x44, limit);
        for o in [0x34, 0x38, 0x3C] {
            mem::write_u32(t + o, 0);
        }
    }
    if (limit as i32) <= 0 {
        pop_thread(c.cpu);
        return 2;
    }
    let mut host = GameHost { cpu: c.cpu, t, game: &game, looks: false };
    host.addresses();
    let vm = &game.vm;
    if !vm.initialized.get() {
        vm.initialized.set(true);
        let mut th = vm.thread(vm.program.init, Vec::new(), &mut host);
        let r = vm.run(&mut th, &mut host, u32::MAX);
        if r != Outcome::Done(Value::Unset) {
            log::warn!("jass: the globals' values: {r:?}");
        }
    }
    let start = game.by_ip.borrow().get(&ip).copied();
    // Before the bytecode, not a function of ours: a thread waiting.
    let before = ip.wrapping_sub(rd(rd(t + 0x2858))) as i32 >> 2;
    let waiting = if start.is_none() && before < 0 && !(game.script.is_some() && (before.unsigned_abs() >= angelscript::TIMED || game.script_waiting.borrow().contains_key(&before.unsigned_abs()))) {
        let th = game.waiting.borrow_mut().remove(&before.unsigned_abs());
        if th.is_none() {
            log::warn!("jass: thread {} waiting isn't known: it ends", before.unsigned_abs());
            pop_thread(host.cpu);
            return 4;
        }
        th
    } else {
        None
    };
    // The script's function, or its threads waiting.
    let own = before.unsigned_abs();
    // A trigger's action: the game goes on with it once it wakes.
    let sleeps = flag == 0 && rd(t + 0x18) != 0;
    if let Some(running) = game.script.as_ref().filter(|_| start.is_none() && before < 0) {
        let turns = own.checked_sub(angelscript::TIMED).and_then(|n| game.turns.borrow_mut().remove(&n));
        let r = if let Some(turns) = turns {
            Some(run_turn(&mut host, turns, limit, false))
        } else if own >= OWN + angelscript::CODE {
            running.script.thread((own - OWN - angelscript::CODE) as i32).map(|th| run_script(&mut host, th, limit, sleeps))
        } else {
            let th = game.script_waiting.borrow_mut().remove(&own);
            th.map(|th| run_script(&mut host, th, limit, sleeps))
        };
        if let Some(r) = r {
            return match r {
                Ok(v) => finish(&mut host, out, Value::Int(v as i32)),
                Err(code) => {
                    pop_thread(host.cpu);
                    code
                }
            };
        }
    }
    let named = start.map(|f| vm.program.functions[f as usize].name.as_str());
    // The state's time come (`WC3RUN_STATE`): written, wc3-run ends.
    if let Some(rec) = game.record.as_ref().filter(|_| named == Some(super::record::STATE)) {
        super::record::write(&rec.borrow().state(vm));
    }
    let mut th = match waiting {
        Some(th) => th,
        None => match start {
            Some(f) => {
                let func = &vm.program.functions[f as usize];
                if named == Some("main") {
                    crate::game::player_ways::started(host.cpu);
                }
                let n = func.params.len() as u32;
                let mut args = Vec::new();
                if n > 0 {
                    // The arguments: on the stack of the frame before the
                    // caller's.
                    let frame = link(rd(t + 0x2868));
                    let before = if frame != 0 { link(rd(frame + 4)) } else { 0 };
                    let count = if before != 0 { rd(before + 0x8C) } else { 0 };
                    for (k, &ty) in func.params.iter().enumerate() {
                        let slot = count.wrapping_sub(n) + k as u32;
                        let raw = if before != 0 && slot < count { rd(rd(before + 8 + 4 * slot) + 0x20) } else { 0 };
                        args.push(host.value(ty, raw));
                    }
                }
                log::trace!("jass: {} run", func.name);
                vm.thread(f, args, &mut host)
            }
            // A global's initializer: ours are set already.
            None => return finish(&mut host, out, Value::Unset),
        },
    };
    let ran = {
        let _times = th.function().and_then(|f| super::times::begin(vm, super::times::What::Run(f)));
        vm.run(&mut th, &mut host, limit)
    };
    match ran {
        Outcome::Done(v) => {
            if named == Some("main") {
                after_main(&mut host);
            }
            // The script's of the name, after the JASS's.
            if let (Some(running), Some(name @ ("main" | "config"))) = (&game.script, named)
                && let Some(th) = running.script.find(name).and_then(|f| running.script.thread(f))
                && let Err(code) = run_script(&mut host, th, limit, false)
            {
                pop_thread(host.cpu);
                return code;
            }
            finish(&mut host, out, v)
        }
        Outcome::Slept => {
            let n = game.next.get() + 1;
            game.next.set(n);
            unsafe { mem::write_u32(t + 0x20, rd(rd(t + 0x2858)).wrapping_sub(4 * n)) };
            game.waiting.borrow_mut().insert(n, th);
            pop_thread(host.cpu);
            3
        }
        r => {
            let code = match &r {
                Outcome::Limit => 2,
                // (6: its thread is destroyed by who ran it.)
                Outcome::Aborted if rd(t + 0x3C) == INTERRUPTED => {
                    vm.end(th, &mut host);
                    pop_thread(host.cpu);
                    return 6;
                }
                Outcome::Aborted => 4,
                // A value of another kind than its register's (a native
                // giving one): as a variable read before it's set.
                Outcome::Fault(Fault::Unset { .. } | Fault::Null { .. } | Fault::Kind { .. }) => 6,
                _ => 7,
            };
            if code >= 6 {
                log::warn!("jass: a thread ended: {r:?}");
                if let Some(rec) = &game.record {
                    rec.borrow_mut().problems.push(format!("a thread ended: {r:?}"));
                }
            }
            vm.end(th, &mut host);
            pop_thread(host.cpu);
            code
        }
    }
}

/// `main` done, the state asked for (`WC3RUN_STATE`): written now (no
/// seconds), else ours start the timer to it.
fn after_main(host: &mut GameHost) {
    let game = host.game;
    let Some(rec) = &game.record else { return };
    if super::record::seconds() <= 0.0 {
        super::record::write(&rec.borrow().state(&game.vm));
    }
    let Some(f) = game.vm.program.function(super::record::WAIT) else { return };
    game.paused.set(true);
    let mut th = game.vm.thread(f, Vec::new(), host);
    let r = game.vm.run(&mut th, host, u32::MAX);
    game.paused.set(false);
    if r == Outcome::Done(Value::Unset) {
        log::info!("jass: main done, the state in {} s of the game's time", super::record::seconds());
    } else {
        log::warn!("jass: WC3RUN_STATE's timer not started: {r:?}");
    }
}

/// A function returned to the game: as the game's `RETURN` of the
/// caller's frame.
fn finish(host: &mut GameHost, out: u32, v: Value) -> u64 {
    let t = host.t;
    let frame = link(rd(t + 0x2868));
    if frame != 0 && rd(frame + 0xB8) != 0 {
        if out != 0 && v != Value::Unset {
            let raw = host.raw(&v);
            unsafe { mem::write_u32(out, raw) };
        }
    } else if frame != 0 {
        hook::call_fast(host.cpu, FRAME_RELEASE, frame, 0, &[t]);
        hook::call_fast(host.cpu, FRAME_FREE, FRAMES, 0, &[frame]);
    }
    pop_thread(host.cpu);
    1
}

/// The game's threads (each JASS VM's and their threads').
fn threads(cpu: &mut dyn Cpu) -> Vec<u32> {
    let table = hook::call_fast(cpu, TABLES, 5, 0, &[]);
    if table == 0 {
        return Vec::new();
    }
    (0..rd(table + 0x8C)).map(|i| hook::call_fast(cpu, THREAD, i, 0, &[])).filter(|&t| t != 0).collect()
}

/// A thread's +0x3C, not 0 to end it as it goes on: ours (an execution of
/// a trigger interrupted).
const INTERRUPTED: u32 = 0x7763_0001;

/// The game's thread of this number, if it runs now (or waits for what it
/// called), told to end as it goes on: whether it does.
pub fn interrupt(cpu: &mut dyn Cpu, number: u32) -> bool {
    let table = hook::call_fast(cpu, TABLES, 5, 0, &[]);
    let t = hook::call_fast(cpu, THREAD, number, 0, &[]);
    if table == 0 || t == 0 || !(0..rd(table + 0x14)).any(|i| rd(rd(table + 0xC) + 4 * i) == t) {
        return false;
    }
    unsafe { mem::write_u32(t + 0x3C, INTERRUPTED) };
    true
}

/// Thread `t`'s number if it's one of ours waiting.
fn waiting_number(t: u32) -> Option<u32> {
    let code = rd(t + 0x2858);
    if code == 0 {
        return None;
    }
    let before = rd(t + 0x20).wrapping_sub(rd(code)) as i32 >> 2;
    (before < 0 && before.unsigned_abs() < angelscript::TIMED).then_some(before.unsigned_abs())
}

/// The thread's `code` numbers of functions of ours, and how far each is
/// before the bytecode: a save has a function by its name in the game's
/// program, ours as `<null>`.
fn own_codes(t: u32) -> Vec<(u32, u32)> {
    let (base, codes) = (rd(rd(t + 0x2858)), rd(t + 0x2888));
    let far = |n: u32| base.wrapping_sub(rd(rd(codes + 8) + 4 * n)) as i32 >> 2;
    (1..rd(codes + 4)).map(|n| (n, far(n))).filter(|&(n, d)| d >= angelscript::TIMED as i32 && rd(rd(codes + 8) + 4 * n) != 0).map(|(n, d)| (n, d as u32)).collect()
}

/// Those given back after a load.
fn give_codes(cpu: &mut dyn Cpu, t: u32, own: &[(u32, u32)]) -> Result<(), String> {
    let (base, codes) = (rd(rd(t + 0x2858)), rd(t + 0x2888));
    for &(n, far) in own {
        if n >= rd(codes + 4) {
            return Err(format!("the game has no code {n}"));
        }
        let ip = base.wrapping_sub(4 * far);
        unsafe { mem::write_u32(rd(codes + 8) + 4 * n, ip) };
        let record = hook::call_fast(cpu, CODE_NEW, rd(t + 0x2890), 0, &[ip, 0, 0]);
        unsafe {
            mem::write_u32(record, ip);
            mem::write_u32(record + 0x18, n);
        }
    }
    Ok(())
}

/// The game's state saved, then ours: each VM of ours (its id, the
/// script's texts, the globals, the threads waiting that the game still
/// has).
fn on_save(c: &mut Call) -> u64 {
    let stream = c.ecx;
    let r = hook::call_fast(c.cpu, ORIGINAL_SAVE.load(Ordering::Relaxed), stream, c.edx, &[]);
    // The VMs the game still has, each by a thread's id (its own if it's
    // there: a load finds the VM by it), and their threads waiting.
    let all = threads(c.cpu);
    let mut ids: HashMap<u32, u32> = HashMap::new();
    let mut codes: HashMap<u32, Vec<(u32, u32)>> = HashMap::new();
    for &t in &all {
        codes.entry(rd(t + 0x285C)).or_insert_with(|| own_codes(t));
        let id = rd(t + 0x2850);
        if rd(t + 0x18) == 0 {
            ids.insert(rd(t + 0x285C), id);
        } else {
            ids.entry(rd(t + 0x285C)).or_insert(id);
        }
    }
    let live: HashSet<(u32, u32)> = all.iter().filter_map(|&t| Some((rd(t + 0x285C), waiting_number(t)?))).collect();
    let games: Vec<(u32, Rc<Game>)> = GAMES.with(|g| {
        let mut g = g.borrow_mut();
        g.retain(|k, _| ids.contains_key(k));
        g.iter().map(|(k, g)| (*k, g.clone())).collect()
    });
    if games.is_empty() {
        return r as u64;
    }
    let mut w = Vec::new();
    saved::u32(&mut w, games.len() as u32);
    let mut kept = 0;
    for (key, g) in &games {
        saved::u32(&mut w, ids[key]);
        match &*g.texts {
            Source::Texts(texts) => {
                saved::u32(&mut w, 0);
                saved::u32(&mut w, texts.len() as u32);
                for (name, text) in texts {
                    saved::bytes(&mut w, name.as_bytes());
                    saved::bytes(&mut w, text);
                }
            }
            Source::Jvm(b) => {
                saved::u32(&mut w, 1);
                saved::bytes(&mut w, b);
            }
        }
        saved::u32(&mut w, g.next.get());
        let mut waiting = g.waiting.borrow_mut();
        // Those the game let go (a thread made again) go too.
        waiting.retain(|n, _| live.contains(&(*key, *n)));
        let (numbers, threads): (Vec<u32>, Vec<&Thread>) = waiting.iter().map(|(n, t)| (*n, t)).unzip();
        saved::u32(&mut w, numbers.len() as u32);
        numbers.iter().for_each(|&n| saved::u32(&mut w, n));
        g.vm.save(&threads, &mut w);
        kept += waiting.len();
        let own = &codes[key];
        saved::u32(&mut w, own.len() as u32);
        for &(n, far) in own {
            saved::u32(&mut w, n);
            saved::u32(&mut w, far);
        }
        // Its AngelScript; one that can't be kept is said, the save without.
        let mut asleep = g.script_waiting.borrow_mut();
        asleep.retain(|n, _| live.contains(&(*key, *n)));
        let (numbers, mut threads): (Vec<u32>, Vec<&ascript::Thread>) = asleep.iter().map(|(n, t)| (*n, t)).unzip();
        let turns = g.turns.borrow();
        threads.extend(turns.values().flat_map(|t| &t.threads));
        let mut state = Vec::new();
        let there = g.script.as_ref().is_some_and(|s| s.save(&threads, &mut state).inspect_err(|e| log::error!("angelscript: the script isn't saved: {e}")).is_ok());
        saved::u32(&mut w, there as u32);
        if there {
            saved::u32(&mut w, numbers.len() as u32);
            numbers.iter().for_each(|&n| saved::u32(&mut w, n));
            saved::u32(&mut w, turns.len() as u32);
            for (place, t) in turns.iter() {
                for v in [*place, t.timer, t.group as u32, t.current as u32, t.threads.len() as u32] {
                    saved::u32(&mut w, v);
                }
            }
            w.append(&mut state);
            kept += threads.len();
        }
    }
    // The UI's frames the script made (ours, not the game's).
    crate::game::frames::save(&mut w);
    crate::game::screen::save(&mut w);
    crate::game::loading::save(&mut w);
    crate::game::reforged_units::save(&mut w);
    crate::game::reforged_damage::save(&mut w);
    crate::game::reforged_orders::save(&mut w);
    crate::game::reforged_abilities::save(&mut w);
    crate::game::reforged_texts::save(&mut w);
    crate::game::reforged_items::save(&mut w);
    crate::game::reforged_fields::save_types(&mut w);
    crate::game::reforged_fields::save(&mut w);
    crate::game::reforged_unit_fields::save(&mut w);
    crate::game::reforged_effects::save(&mut w);
    crate::game::reforged_marks::save(&mut w);
    crate::game::reforged_input::save(&mut w);
    crate::game::reforged_sounds::save(&mut w);
    crate::game::reforged_camera::save(&mut w);
    crate::game::reforged_interface::save(&mut w);
    crate::game::reforged_objects::save(&mut w);
    crate::game::reforged_world::save(&mut w);
    crate::game::reforged_equipment::save(&mut w);
    crate::game::equipment_panel::save(&mut w);
    crate::game::reforged_water::save(&mut w);
    crate::game::war3images::save(&mut w);
    crate::game::handlelists::save(&mut w);
    crate::game::handles::save(&mut w);
    crate::game::buffs::save(&mut w);
    crate::game::projectiles::save(&mut w);
    crate::game::widget_events::save(&mut w);
    crate::game::unit_work::save(&mut w);
    crate::game::unit_ways::save(&mut w);
    crate::game::sprites::save(&mut w);
    crate::game::unit_looks::save(&mut w);
    crate::game::type_fields::save(&mut w);
    crate::game::ability_orders::save(&mut w);
    crate::game::frame_cameras::save(&mut w);
    crate::game::doodads::save(&mut w);
    crate::game::buff_events::save(&mut w);
    crate::game::lightnings::save(&mut w);
    crate::game::text_tags::save(c.cpu, &mut w);
    crate::game::item_stacks::save(c.cpu, &mut w);
    crate::game::item_ways::save(c.cpu, &mut w);
    crate::game::unit_events::save(&mut w);
    crate::game::ability_ways::save(&mut w);
    crate::game::player_ways::save(&mut w);
    crate::game::ground_places::save(&mut w);
    crate::game::game_rules::save(&mut w);
    let len = w.len() as u32;
    w.resize(w.len().next_multiple_of(4), 0);
    for v in [MAGIC, VERSION, len] {
        hook::call_fast(c.cpu, WRITE_U32, stream, 0, &[v]);
    }
    let block = crate::win::heap::alloc(w.len() as u32);
    unsafe { mem::write(block, &w) };
    hook::call_fast(c.cpu, WRITE_U32S, stream, 0, &[block, w.len() as u32 / 4]);
    crate::win::heap::free(block);
    log::info!("jass: saved with the game's: {} bytes of ours, {kept} threads waiting", len);
    r as u64
}

/// A number of the save, if it's there.
fn read_u32(cpu: &mut dyn Cpu, stream: u32) -> Option<u32> {
    let at = rd(stream + 0x14);
    let out = crate::win::heap::alloc(4);
    hook::call_fast(cpu, READ_U32, stream, 0, &[out]);
    let v = rd(out);
    crate::win::heap::free(out);
    (rd(stream + 0x14) == at + 4).then_some(v)
}

/// Ours after the game's in a save, its version first (else nothing read).
fn read_ours(cpu: &mut dyn Cpu, stream: u32) -> Option<Result<(u32, Vec<u8>), String>> {
    let at = rd(stream + 0x14);
    if read_u32(cpu, stream) != Some(MAGIC) {
        unsafe { mem::write_u32(stream + 0x14, at) };
        return None;
    }
    Some((|| {
        let version = read_u32(cpu, stream).ok_or("no version")?;
        if !(OLDEST..=VERSION).contains(&version) {
            return Err(format!("its version {version}, not {OLDEST} to {VERSION}"));
        }
        let len = read_u32(cpu, stream).ok_or("no length")?;
        // In parts: the stream holds a window of the save.
        let padded = len.next_multiple_of(4);
        let mut bytes = Vec::with_capacity(padded as usize);
        while (bytes.len() as u32) < padded {
            let at = rd(stream + 0x14);
            let n = (padded - bytes.len() as u32).min(0x1000);
            if hook::call_fast(cpu, READABLE, stream, 0, &[at, n]) == 0 {
                return Err(format!("{len} bytes not there (from {at:#x}, the save's {:#x})", rd(stream + 0x10)));
            }
            bytes.extend_from_slice(unsafe { mem::slice(rd(stream + 4).wrapping_sub(rd(stream + 8)).wrapping_add(at), n) });
            unsafe { mem::write_u32(stream + 0x14, at + n) };
        }
        bytes.truncate(len as usize);
        Ok((version, bytes))
    })())
}

/// Ours made again of what a save had: the script compiled, the globals
/// and threads waiting set; each VM found by its id.
fn restore(cpu: &mut dyn Cpu, version: u32, bytes: &[u8]) -> Result<usize, String> {
    let all = threads(cpu);
    let ids: HashMap<u32, u32> = all.into_iter().map(|t| (rd(t + 0x2850), t)).collect();
    let mut r = Reader(bytes);
    let mut waiting = 0;
    for _ in 0..r.u32()? {
        let id = r.u32()?;
        let texts = Rc::new(match r.u32()? {
            0 => {
                let mut texts = Vec::new();
                for _ in 0..r.u32()? {
                    let name = String::from_utf8_lossy(r.bytes()?).into_owned();
                    texts.push((name, r.bytes()?.to_vec()));
                }
                Source::Texts(texts)
            }
            1 => Source::Jvm(Arc::new(r.bytes()?.to_vec())),
            k => return Err(format!("a program of kind {k}")),
        });
        let program = texts.program()?;
        let game = new_game(program.clone(), texts);
        game.next.set(r.u32()?);
        let numbers = (0..r.u32()?).map(|_| r.u32()).collect::<Result<Vec<_>, _>>()?;
        let threads = game.vm.load(&mut r)?;
        if threads.len() != numbers.len() {
            return Err("the threads waiting aren't those saved".into());
        }
        waiting += threads.len();
        game.waiting.borrow_mut().extend(numbers.into_iter().zip(threads));
        let t = *ids.get(&id).ok_or(format!("the game has no VM {id}"))?;
        if version >= 13 {
            let own = (0..r.u32()?).map(|_| Ok((r.u32()?, r.u32()?))).collect::<Result<Vec<_>, String>>()?;
            give_codes(cpu, t, &own)?;
        }
        let mut game = game;
        if version >= 13 && r.u32()? != 0 {
            let numbers = (0..r.u32()?).map(|_| r.u32()).collect::<Result<Vec<_>, _>>()?;
            let turns = (0..r.u32()?).map(|_| Ok([r.u32()?, r.u32()?, r.u32()?, r.u32()?, r.u32()?])).collect::<Result<Vec<_>, String>>()?;
            let (running, mut threads) = angelscript::Running::load(&mut r).map_err(|e| format!("its AngelScript: {e}"))?;
            waiting += threads.len();
            if threads.len() as u64 != numbers.len() as u64 + turns.iter().map(|t| t[4] as u64).sum::<u64>() {
                return Err("its AngelScript's threads aren't those saved".into());
            }
            let mut rest = threads.split_off(numbers.len()).into_iter();
            for [place, timer, group, current, n] in turns {
                let threads = rest.by_ref().take(n as usize).collect();
                game.turns.get_mut().insert(place, angelscript::Turns { timer, group: group != 0, threads, current: current as usize });
            }
            game.script_waiting.borrow_mut().extend(numbers.into_iter().zip(threads));
            game.script = Some(running);
        }
        GAMES.with(|g| g.borrow_mut().insert(rd(t + 0x285C), Rc::new(game)));
    }
    crate::game::frames::load(&mut r, version >= 15, version >= 24, version >= 27)?;
    if version >= 7 {
        crate::game::screen::load(&mut r)?;
    } else {
        crate::game::screen::forget();
    }
    if version >= 8 {
        crate::game::loading::load(&mut r)?;
    }
    if version >= 9 {
        crate::game::reforged_units::load(cpu, &mut r)?;
        crate::game::reforged_damage::load(&mut r, version >= 16, version >= 27)?;
        crate::game::reforged_orders::load(&mut r, version >= 24)?;
    } else {
        crate::game::reforged_damage::forget();
        crate::game::reforged_orders::forget();
    }
    if version >= 10 {
        crate::game::reforged_abilities::load(cpu, &mut r)?;
        crate::game::reforged_texts::load(cpu, &mut r)?;
        crate::game::reforged_items::load(cpu, &mut r)?;
    } else {
        crate::game::reforged_abilities::forget();
        crate::game::reforged_texts::forget();
        crate::game::reforged_items::forget();
    }
    if version >= 11 {
        crate::game::reforged_fields::forget();
        if version >= 14 {
            crate::game::reforged_fields::load_types(cpu, &mut r)?;
        }
        crate::game::reforged_fields::load(cpu, &mut r)?;
        crate::game::reforged_unit_fields::load(cpu, &mut r)?;
    } else {
        crate::game::reforged_fields::forget();
        crate::game::reforged_unit_fields::forget();
    }
    if version >= 14 {
        crate::game::reforged_effects::load(cpu, &mut r)?;
        crate::game::reforged_marks::load(cpu, &mut r)?;
        crate::game::reforged_input::load(cpu, &mut r, version >= 24)?;
        crate::game::reforged_sounds::load(cpu, &mut r)?;
        crate::game::reforged_camera::load(cpu, &mut r)?;
        crate::game::reforged_interface::load(cpu, &mut r)?;
        let colours = crate::game::reforged_objects::load(cpu, &mut r, version < 21, version >= 26)?;
        crate::game::doodads::forget();
        crate::game::doodads::load_colours(cpu, colours);
        crate::game::reforged_world::load(cpu, &mut r, version < 28)?;
        crate::game::reforged_equipment::load(cpu, &mut r)?;
        crate::game::equipment_panel::load(cpu, &mut r)?;
        crate::game::reforged_water::load(cpu, &mut r)?;
        crate::game::war3images::load(cpu, &mut r)?;
        crate::game::handlelists::load(&mut r)?;
        crate::game::handles::load(&mut r)?;
    } else {
        crate::game::reforged_effects::forget();
        crate::game::reforged_marks::forget();
        crate::game::reforged_input::forget();
        crate::game::reforged_sounds::forget();
        crate::game::reforged_camera::forget();
        crate::game::reforged_interface::forget();
        crate::game::reforged_objects::forget();
        crate::game::doodads::forget();
        crate::game::reforged_world::forget();
        crate::game::reforged_equipment::forget();
        crate::game::equipment_panel::forget();
        crate::game::reforged_water::forget();
        crate::game::war3images::forget();
        crate::game::handlelists::forget();
        crate::game::handles::forget();
    }
    if version >= 14 {
        crate::game::buffs::load(cpu, &mut r, version >= 22)?;
    } else {
        crate::game::buffs::forget();
    }
    if version >= 14 {
        crate::game::projectiles::load(cpu, &mut r)?;
        crate::game::widget_events::load(&mut r, version >= 24)?;
    } else {
        crate::game::projectiles::forget();
        crate::game::widget_events::forget();
    }
    if version >= 17 {
        crate::game::unit_work::load(cpu, &mut r)?;
    } else {
        crate::game::unit_work::forget();
    }
    if version >= 18 {
        crate::game::unit_ways::load(cpu, &mut r)?;
    } else {
        crate::game::unit_ways::forget();
    }
    if version >= 19 {
        crate::game::sprites::load(cpu, &mut r)?;
        crate::game::unit_looks::load(cpu, &mut r)?;
        crate::game::type_fields::load(cpu, &mut r)?;
    } else {
        crate::game::sprites::forget();
        crate::game::unit_looks::forget();
        crate::game::type_fields::forget();
    }
    if version >= 20 {
        crate::game::ability_orders::load(cpu, &mut r)?;
        crate::game::frame_cameras::load(cpu, &mut r)?;
    } else {
        crate::game::ability_orders::forget();
        crate::game::frame_cameras::forget();
    }
    if version >= 21 {
        crate::game::doodads::load(cpu, &mut r)?;
    }
    if version >= 22 {
        crate::game::buff_events::load(&mut r)?;
        crate::game::lightnings::load(cpu, &mut r)?;
    } else {
        crate::game::buff_events::forget();
    }
    if version >= 23 {
        crate::game::text_tags::load(cpu, &mut r)?;
        crate::game::item_stacks::load(&mut r)?;
        crate::game::item_ways::load(&mut r)?;
    } else {
        crate::game::text_tags::forget();
        crate::game::item_stacks::forget();
        crate::game::item_ways::forget();
    }
    if version >= 24 {
        crate::game::unit_events::load(&mut r)?;
    } else {
        crate::game::unit_events::forget();
    }
    if version >= 25 {
        crate::game::ability_ways::load(&mut r)?;
    } else {
        crate::game::ability_ways::forget();
    }
    if version >= 26 {
        crate::game::player_ways::load(&mut r)?;
    } else {
        crate::game::player_ways::forget();
    }
    if version >= 29 {
        crate::game::ground_places::load(&mut r)?;
    } else {
        crate::game::ground_places::forget();
    }
    if version >= 30 {
        crate::game::game_rules::load(&mut r)?;
    } else {
        crate::game::game_rules::forget();
    }
    Ok(waiting)
}

/// The game's state loaded, then ours if the save has it: then ours runs
/// the script, else the game's.
fn on_load(c: &mut Call) -> u64 {
    let stream = c.ecx;
    let args = [c.arg(0), c.arg(1), c.arg(2), c.arg(3)];
    forget();
    let r = hook::call_fast(c.cpu, ORIGINAL_LOAD.load(Ordering::Relaxed), stream, c.edx, &args);
    let mut on = false;
    if r != 0 {
        match read_ours(c.cpu, stream) {
            None => log::debug!("jass: the save has no VM of ours"),
            Some(Err(e)) => log::error!("jass: the save's VM of ours not read: {e}"),
            Some(Ok((version, bytes))) => match restore(c.cpu, version, &bytes) {
                Ok(n) => {
                    on = true;
                    log::info!("jass: the save's VM ours ({n} threads waiting)");
                    if !active() {
                        log::warn!("jass: WC3RUN_JASS=0, but the save was made by ours: run by ours");
                    }
                }
                Err(e) => {
                    forget();
                    log::error!("jass: the save's VM of ours not made again: {e}");
                }
            },
        }
    }
    switch(on);
    r as u64
}

/// A file as the game reads one (the map's, else the game's).
fn game_file(cpu: &mut dyn Cpu, name: &str) -> Option<Vec<u8>> {
    let (name, out) = (crate::win::new_cstr(name), crate::win::heap::alloc(8));
    let read = hook::call_fast(cpu, ORIGINAL_LOAD_FILE.load(Ordering::Relaxed), name, out, &[out + 4, 0]);
    crate::win::heap::free(name);
    let (buf, size) = (rd(out), rd(out + 4));
    crate::win::heap::free(out);
    (read != 0 && buf != 0).then(|| {
        let bytes = unsafe { mem::slice(buf, size) }.to_vec();
        hook::call_fast(cpu, UNLOAD_FILE, buf, 1, &[]);
        bytes
    })
}

/// A map's script the game loads and the map hasn't (`[build]
/// script=jvm`: its program `war3map.jvm` alone): the program's
/// declarations (`Program::script`), read through the same loading from
/// the map open, given as its `war3map.j` (and `Scripts\war3map.j`) in a
/// buffer of Storm's (`SMemAlloc`), as the game's own. The game's
/// compiler is then given them (ours runs the program), and its map's
/// checksum is of them: the same for every player of the map.
fn on_load_file(c: &mut Call) -> u64 {
    let args = [c.arg(0), c.arg(1)];
    let original = ORIGINAL_LOAD_FILE.load(Ordering::Relaxed);
    let found = hook::call_fast(c.cpu, original, c.ecx, c.edx, &args);
    let name = crate::win::cstr(c.ecx).to_ascii_lowercase();
    if found != 0 || !(name == "war3map.j" || name == "scripts\\war3map.j") {
        return found as u64;
    }
    let jvm = game_file(c.cpu, "war3map.jvm");
    let (script, of) = if let Some(bytes) = jvm {
        match Program::read(&bytes) {
            Ok(p) if !p.script.is_empty() => (p.script, "its war3map.jvm's declarations"),
            Ok(_) => return 0,
            Err(e) => {
                log::warn!("jass: the map has no war3map.j, and its war3map.jvm isn't a program: {e}");
                return 0;
            }
        }
    } else {
        // Its script AngelScript's alone: an empty one for the game.
        if !angelscript::has() || crate::mods::on() {
            return 0;
        }
        (angelscript::STUB.as_bytes().to_vec(), "empty, its script is war3map.as")
    };
    let Some(alloc) = crate::loader::find("storm.dll").and_then(|s| crate::loader::export(s, "#401")) else { return 0 };
    let at = c.cpu.call(alloc, &[script.len() as u32 + 1, 0, 0, 0]) as u32;
    if at == 0 {
        return 0;
    }
    unsafe {
        mem::write(at, &script);
        mem::write(at + script.len() as u32, &[0]);
        mem::write_u32(c.edx, at);
        if args[0] != 0 {
            mem::write_u32(args[0], script.len() as u32);
        }
    }
    log::info!("jass: the map's {name}: {of} ({} bytes)", script.len());
    1
}

/// Hooks the game's compiler, its VMs' making, its JASS state's saving
/// and loading, and its interpreter (once
/// Game.dll is loaded). The interpreter's switch is on only while a map
/// asking for the feature is played.
pub fn install(cpu: &mut dyn Cpu) {
    type Hook = (u32, u16, &'static AtomicU32, fn(&mut Call) -> u64);
    let mut hooks: Vec<Hook> = vec![
        (LOAD_FILE, 8, &ORIGINAL_LOAD_FILE, on_load_file),
        (COMPILE, 8, &ORIGINAL_COMPILE, on_compile),
        (NEW_VM, 0, &ORIGINAL_NEW_VM, on_new_vm),
        (SAVE, 0, &ORIGINAL_SAVE, on_save),
        (LOAD, 16, &ORIGINAL_LOAD, on_load),
        (FIND, 4, &ORIGINAL_FIND, on_find),
    ];
    if std::env::var("WC3RUN_LOOKS").as_deref() != Ok("0") {
        hooks.push((EVALUATE, 24, &ORIGINAL_EVALUATE, on_evaluate));
    }
    for (at, pop, original, f) in hooks {
        match hook::switchable(cpu, at, pop, Arc::new(f), true) {
            Ok(sw) => original.store(sw.original, Ordering::Relaxed),
            Err(e) => log::error!("jass: {at:#x}: {e}"),
        }
    }
    match hook::switchable(cpu, INTERPRET, 16, Arc::new(on_interpret), false) {
        Ok(sw) => {
            ORIGINAL.store(sw.original, Ordering::Relaxed);
            *SWITCH.lock().unwrap() = Some(sw);
        }
        Err(e) => log::error!("jass: the interpreter: {e}"),
    }
}
