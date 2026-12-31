//! A map's AngelScript (`war3map.as`, else `Scripts\war3map.as`, and what it
//! includes) run by us: AngelScript's own compiler and VM (as-cpp), beside
//! the map's JASS VM of ours ([`super::game`]), whose threads, sleeps, code
//! and saves it shares. What a script sees is UjAPI's: natives and globals in
//! `Jass::` (the game's `common.j` and `common.ai`, and `jvm.j`: ours).
//!
//! - The game knows a map's script by its `config` and `main`: the JASS
//!   ones run first if the map has a `war3map.j`, then these; a map without
//!   one is given an empty one ([`STUB`]).
//! - A function of the script has an address before the program's bytecode,
//!   as those of ours have (`game::OWN`): its base less 4 × ([`CODE`] + its
//!   number).
//! - A save keeps its texts and its state (as-cpp's `save`): a load builds
//!   it again and goes on, its threads and `code` by the same numbers.
//! - `TriggerSleepAction` and `std::sleep` in a trigger's action are the
//!   game's sleep; elsewhere (the game would end the thread), and for
//!   `createThread`'s, a timer of the game's ([`Turns`]): UjAPI's way.
//! - Another script for each VM the game makes (`config`'s, the map's), its
//!   globals' first values made as its first function runs.

use as_cpp::run::{Script, Thread, Value as V};
use jass_vm::vm::saved::{self, Reader};
use jass_vm::vm::{Program, Value};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Mutex;

/// The script's functions' addresses start here, past the program's.
pub const CODE: u32 = 0x0200_0000;
/// Threads that wait by a timer ([`Turns`]) are functions here, below ours
/// (`game::OWN`), above those the game itself has asleep.
pub const TIMED: u32 = 0x0080_0000;
/// A map's `war3map.j` when it has none.
pub const STUB: &str = "function config takes nothing returns nothing\nendfunction\nfunction main takes nothing returns nothing\nendfunction\n";
/// Statements a run may do for each operation the game lets JASS's do
/// (300000): a statement does the work of several.
pub const STATEMENTS: usize = 100;

/// The script's files, by their paths in the map as they were asked for: the
/// first is its root (kept for a save).
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Sources {
    pub root: String,
    pub files: BTreeMap<String, Vec<u8>>,
}

/// The map opened last, if it has a script of AngelScript.
static MAP: Mutex<Option<(PathBuf, String)>> = Mutex::new(None);

const ROOTS: [&str; 2] = ["war3map.as", "Scripts\\war3map.as"];

/// The map's file opened: whether it has a script here.
pub fn map_opened(path: &Path) -> bool {
    let root = storm_rs::MpqArchive::open(path).ok().and_then(|a| ROOTS.into_iter().find(|r| a.read_file(r).is_ok()));
    *MAP.lock().unwrap() = root.map(|r| (path.to_path_buf(), r.to_string()));
    root.is_some()
}

/// Whether the map opened last has a script here.
pub fn has() -> bool {
    MAP.lock().unwrap().is_some()
}

/// `a\..\b` as `b`, slashes the map's.
fn tidy(path: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    for p in path.split(['\\', '/']) {
        match p {
            "" | "." => {}
            ".." => {
                out.pop();
            }
            p => out.push(p),
        }
    }
    out.join("\\")
}

/// Where `include` from `from` may be: beside it, then from the map's root.
fn places(include: &str, from: &str) -> [String; 2] {
    let dir = from.rsplit_once('\\').map_or("", |(d, _)| d);
    [tidy(&format!("{dir}\\{include}")), tidy(include)]
}

/// Threads waiting by a timer of the game's: one asleep where the game can't
/// have it (a timer's, a group's, `main`), or a `createThread`'s with its
/// coroutines, which take turns, a step each (a `yield` ends it; asleep, all
/// of them wait). As UjAPI does (AngelScript's context manager).
pub struct Turns {
    /// The timer's handle.
    pub timer: u32,
    /// `createThread`'s: its coroutines may be made, and yield.
    pub group: bool,
    pub threads: Vec<Thread>,
    pub current: usize,
}

impl Turns {
    pub fn one(group: bool, thread: Thread) -> Turns {
        Turns { timer: 0, group, threads: vec![thread], current: 0 }
    }
    /// The current one ended: the next one's turn is.
    pub fn ended(&mut self) {
        if self.current >= self.threads.len() {
            self.current = 0;
        }
    }
    /// It yielded.
    pub fn next(&mut self) {
        self.current = (self.current + 1) % self.threads.len().max(1);
    }
}

/// Whose the running thread is, and how it's to wait.
#[derive(Debug, Clone, Copy, Default)]
pub struct Now {
    /// The game can have it asleep (a trigger's action).
    pub sleeps: bool,
    pub group: bool,
    pub wait: Option<Wait>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Wait {
    Turn,
    Seconds(f64),
}

/// The game's `common.j`, and the natives of its `common.ai` (UjAPI's
/// library has neither those nor its globals).
#[derive(Debug, Default, Clone, PartialEq)]
pub struct GameScripts {
    pub common: String,
    pub ai: String,
}

impl GameScripts {
    pub fn new(common: &str, ai: &str) -> GameScripts {
        let native = |l: &&str| l.trim_start().starts_with("native ") || l.trim_start().starts_with("constant native ");
        GameScripts { common: common.into(), ai: ai.lines().filter(native).map(|l| format!("{l}\n")).collect() }
    }
}

/// A script being run in one of the game's VMs.
pub struct Running {
    pub sources: Rc<Sources>,
    pub script: Box<Script>,
    /// The game's scripts it's built with.
    pub game: GameScripts,
    /// `Jass::`'s constants, the values given.
    pub constants: Vec<(String, V)>,
    /// Native → its function in the game's (found on its first call).
    pub natives: RefCell<Vec<Option<u32>>>,
    /// Its globals have their first values.
    pub ready: Cell<bool>,
}

/// The JASS a script is compiled with: the game's, ours.
fn jass(game: &GameScripts) -> [(&str, &str); 3] {
    [("common.j", &game.common), ("common.ai", &game.ai), ("jvm.j", crate::game::jvm::JVM_J)]
}

fn built(root: &str, game: &GameScripts, read: &mut dyn FnMut(&str) -> Option<Vec<u8>>) -> Result<Running, String> {
    let text = read(root).ok_or(format!("no {root}"))?;
    let mut files = BTreeMap::from([(root.to_string(), text.clone())]);
    let t = std::time::Instant::now();
    let (script, messages) = Script::new(&jass(game), &[(root, &text)], &["WC3RUN"], &mut |include, from| {
        places(include, from).into_iter().find_map(|p| {
            let b = read(&p)?;
            files.insert(p.clone(), b.clone());
            Some((p, b))
        })
    });
    let Some(script) = script else {
        let errors: Vec<String> = messages.iter().filter(|m| m.kind == as_cpp::Kind::Error).map(|m| format!("{}:{}:{}: {}", m.section, m.row, m.col, m.text)).collect();
        return Err(format!("{} errors:\n{}", errors.len(), errors.iter().take(40).cloned().collect::<Vec<_>>().join("\n")));
    };
    let n = script.natives().count();
    log::info!("angelscript: {root} ({} files) built in {:?}, {n} natives", files.len(), t.elapsed());
    Ok(Running { sources: Rc::new(Sources { root: root.into(), files }), script, game: game.clone(), constants: Vec::new(), natives: RefCell::new(vec![None; n]), ready: Cell::new(false) })
}

/// The script of the map opened last, built (None: it has none).
pub fn of_map(game: &GameScripts) -> Option<Result<Running, String>> {
    let (path, root) = MAP.lock().unwrap().clone()?;
    let archive = match storm_rs::MpqArchive::open(&path) {
        Ok(a) => a,
        Err(e) => return Some(Err(format!("{}: {e}", path.display()))),
    };
    Some(built(&root, game, &mut |p| archive.read_file(p).ok()))
}

/// The script of a save, built again.
fn of_save(game: &GameScripts, s: &Sources) -> Result<Running, String> {
    let find = |p: &str| s.files.iter().find(|(n, _)| n.eq_ignore_ascii_case(p)).map(|(_, b)| b.clone());
    built(&s.root, game, &mut |p| find(p))
}

impl Running {
    /// `Jass::`'s constants given (`of` a name its value); those with none.
    pub fn set_constants(&mut self, mut of: impl FnMut(&str) -> Option<V>) -> Vec<String> {
        let (mut given, mut none) = (Vec::new(), Vec::new());
        self.script.set_globals(|name| {
            let v = of(name);
            match &v {
                Some(v) => given.push((name.to_string(), v.clone())),
                None => none.push(name.to_string()),
            }
            v
        });
        self.constants = given;
        none
    }

    /// Kept in a save: what it's built of, its constants' values, its state
    /// with these threads asleep.
    pub fn save(&self, threads: &[&Thread], w: &mut Vec<u8>) -> Result<(), String> {
        let state = self.script.save(threads)?;
        saved::bytes(w, self.game.common.as_bytes());
        saved::bytes(w, self.game.ai.as_bytes());
        saved::bytes(w, self.sources.root.as_bytes());
        saved::u32(w, self.sources.files.len() as u32);
        for (name, text) in &self.sources.files {
            saved::bytes(w, name.as_bytes());
            saved::bytes(w, text);
        }
        saved::u32(w, self.constants.len() as u32);
        for (name, v) in &self.constants {
            saved::bytes(w, name.as_bytes());
            let (kind, bits) = match v {
                V::Int(i) => (1, *i as u32),
                V::Real(r) => (2, *r),
                V::Bool(b) => (3, *b as u32),
                V::Handle(h) => (4, *h),
                V::Str(s) => (5, s.len() as u32),
                V::Nothing | V::Code(_) => (0, 0),
            };
            saved::u32(w, kind);
            saved::u32(w, bits);
            if let V::Str(s) = v {
                saved::bytes(w, s);
            }
        }
        saved::u32(w, self.ready.get() as u32);
        saved::bytes(w, &state);
        Ok(())
    }

    /// Of a save, with its threads.
    pub fn load(r: &mut Reader) -> Result<(Running, Vec<Thread>), String> {
        let text = |r: &mut Reader| Ok::<_, String>(String::from_utf8_lossy(r.bytes()?).into_owned());
        let game = GameScripts { common: text(r)?, ai: text(r)? };
        let mut sources = Sources { root: text(r)?, ..Sources::default() };
        for _ in 0..r.u32()? {
            let name = text(r)?;
            sources.files.insert(name, r.bytes()?.to_vec());
        }
        let mut constants = BTreeMap::new();
        for _ in 0..r.u32()? {
            let name = text(r)?;
            let (kind, bits) = (r.u32()?, r.u32()?);
            let v = match kind {
                0 => V::Nothing,
                1 => V::Int(bits as i32),
                2 => V::Real(bits),
                3 => V::Bool(bits != 0),
                4 => V::Handle(bits),
                5 => V::Str(r.bytes()?.to_vec()),
                k => return Err(format!("a constant of kind {k}")),
            };
            constants.insert(name, v);
        }
        let mut running = of_save(&game, &sources)?;
        running.set_constants(|n| constants.remove(n));
        running.ready.set(r.u32()? != 0);
        let threads = running.script.load(r.bytes()?)?;
        Ok((running, threads))
    }
}

/// The integers constants stand for in the texts (`constant integer X = 1`):
/// the compiler puts those in place, with no global of theirs.
pub fn literals(game: &GameScripts) -> HashMap<String, V> {
    let mut out = HashMap::new();
    for l in jass(game).into_iter().flat_map(|(_, t)| t.lines()) {
        let words: Vec<&str> = l.split("//").next().unwrap_or_default().split_whitespace().collect();
        let ["constant", "integer", name, "=", v] = words.as_slice() else { continue };
        let hex = v.strip_prefix("0x").or(v.strip_prefix('$'));
        let n = match (hex, v.strip_prefix('\'').and_then(|v| v.strip_suffix('\''))) {
            (Some(h), _) => u32::from_str_radix(h, 16).ok().map(|n| n as i32),
            (_, Some(c)) => Some(c.bytes().fold(0u32, |n, b| n << 8 | b as u32) as i32),
            _ => v.parse().ok(),
        };
        if let Some(n) = n {
            out.entry(name.to_string()).or_insert(V::Int(n));
        }
    }
    out
}

/// The program that gives `Jass::`'s globals their values: the game's and
/// `jvm.j`'s own, as JASS (`constant race RACE_HUMAN = ConvertRace(1)`).
pub fn constants(game: &GameScripts) -> Result<Rc<Program>, String> {
    thread_local! {
        static MADE: RefCell<Option<(GameScripts, Rc<Program>)>> = const { RefCell::new(None) };
    }
    if let Some(p) = MADE.with(|m| m.borrow().as_ref().filter(|(g, _)| g == game).map(|(_, p)| p.clone())) {
        return Ok(p);
    }
    let mut sources: Vec<(&str, &[u8])> = jass(game).iter().filter(|(n, _)| *n != "common.ai").map(|(n, t)| (*n, t.as_bytes())).collect();
    sources.push(("war3map.j", STUB.as_bytes()));
    let p = wc3_build::bytecode::strict(&sources)?;
    jass_vm::verify::program(&p)?;
    let p = Rc::new(p);
    MADE.with(|m| *m.borrow_mut() = Some((game.clone(), p.clone())));
    Ok(p)
}

/// A value of the JASS VM's as the script's.
pub fn given(v: &Value) -> V {
    match v {
        Value::Int(i) => V::Int(*i),
        Value::Real(r) => V::Real(*r),
        Value::Bool(b) => V::Bool(*b),
        // (A string is never null here.)
        Value::Str(s) => V::Str(s.as_ref().map_or(Vec::new(), |s| s.to_vec())),
        Value::Handle(h) => V::Handle(*h),
        _ => V::Nothing,
    }
}

#[cfg(test)]
#[path = "angelscript.test.rs"]
mod tests;
