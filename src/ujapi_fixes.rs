//! Fixes to UjAPI's own DLLs, written over them in memory as they load
//! (their files are as their author made them). All there are are here,
//! under the one key: UjAPI's there (`mods::load`; `[test] ujapi=1` in a
//! project). We ship one certain version (AngelScript.dll 2.1.0.90), and
//! each fix knows the bytes it's written over: a DLL with others there runs
//! without the fix, and says so.
//!
//! - The script run: the root's `war3map.as` first ([`script`]).
//! - `#include`: beside its file, as theirs, then from the map's root
//!   ([`include`]).
//! - A native's `bool` is 0 or 1 ([`boolean`]).
//! - `TriggerSleepAction` in a function the game calls ([`sleep`]), what the
//!   game answers of its event the same after it ([`wake`]).
//! - Strings given to natives in `config` ([`config`]).

use crate::cpu::Cpu;
use crate::hook::{self, Regs};
use crate::win::heap;
use crate::{loader, mem};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// Where AngelScript.dll's addresses below count from (its file's base).
const FILE_BASE: u32 = 0x1000_0000;
/// Its include callback: (the include, the file it's in, the builder).
const INCLUDE: u32 = 0x1014_5650;
/// Its main script chosen: the name to look for ("Scripts\war3map.as", then
/// it alone) pushed, its length above it.
const SCRIPT: u32 = 0x1014_66A3;
/// A native's result of one word put in the context's register: EAX it, the
/// function's description at [EBP-2Ch] (+3Ch its result's type).
const RESULT: u32 = 0x1006_E1BF;
/// CContextMgr's sleep of the running context (ECX the milliseconds).
const SLEEP: u32 = 0x1000_39B0;
/// The manager's running of a thread's context (EDI) once its time comes:
/// before it, and after (EAX how it ended).
const RUN: u32 = 0x1000_3FA7;
const RAN: u32 = 0x1000_3FAE;
/// What runs the map's `main`.
const MAIN: u32 = 0x1014_67B0;
/// The pointer to Storm's SFileFileExistsEx.
const EXISTS: u32 = 0x101F_1184;
/// The context manager.
const MANAGER: u32 = 0x101F_0BEC;
/// The contexts running, an array (its data, its length), the last the
/// innermost.
const ACTIVE: u32 = 0x1012_5F20;
/// `operator new`.
const NEW: u32 = 0x1014_C9E1;
/// `vector::push_back` of a pointer (ECX the vector, where it's from).
const PUSH: u32 = 0x1000_4650;
/// Game.dll's: the map's `config` about to be run (Map_RunConfig, its JASS
/// machine made): ESI the machine's number, [ESP] the object that keeps it.
const RUN_CONFIG: u32 = 0x6F3B_547E;

/// Game.dll's: what it answers of an event (`GetTriggerUnit()` ..., 15 of
/// them, each a stack) kept for a sleeping thread, of an object with where
/// they're kept at +8: held, put back, taken off again, let go.
const EVENT_HOLD: u32 = 0x6F44_5050;
const EVENT_PUT: u32 = 0x6F44_50B0;
const EVENT_TAKE: u32 = 0x6F44_50F0;
const EVENT_FREE: u32 = 0x6F44_5080;
/// One of them now: (which), of the game's handles (its table's object).
const EVENT: u32 = 0x6F42_80B0;
const HANDLES: u32 = 0x6F3A_8060;
const EVENTS: u32 = 15;
/// The game's object with the JASS machine.
const JASS: u32 = 0x6FAB_65F4;
/// `asCDataType`'s token of a `bool` in this version.
const TOKEN_BOOL: u32 = 69;
/// The manager's user data's number in a context.
const MANAGER_DATA: u32 = 0x3EA;

/// Whether the map's `config` is what runs (till its `main`).
static IN_CONFIG: AtomicBool = AtomicBool::new(false);

/// The sleeping contexts' events (the context, the object), and the one
/// whose context runs.
static ASLEEP: Mutex<Vec<(u32, u32)>> = Mutex::new(Vec::new());
static AWAKE: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// AngelScript.dll's fixes, it loaded at `base`.
pub fn angelscript(cpu: &mut dyn Cpu, base: u32) -> Result<(), String> {
    let at = move |a: u32| a - FILE_BASE + base;
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    unsafe { mem::write(page, b"war3map.as\0") };
    let cell = page + 0x100;
    fix(cpu, "the root's war3map.as first", at(SCRIPT), &[0xC7, 0x41, 0x10, 0, 0, 0, 0], move |r, c| script(r, c, at(EXISTS), page))?;
    fix(cpu, "#include from the map's root", at(INCLUDE), &[0x55, 0x8B, 0xEC, 0x6A, 0xFF], move |r, c| include(r, c, at(EXISTS), page))?;
    fix(cpu, "a native's bool", at(RESULT), &[0x8B, 0x4D, 0xCC, 0x89, 0x81, 0x88, 0x01, 0, 0], |r, _| boolean(r))?;
    fix(cpu, "TriggerSleepAction", at(SLEEP), &[0x55, 0x8B, 0xEC, 0x51, 0x56], move |_, c| sleep(c, at, cell))?;
    fix(cpu, "an event after a sleep", at(RUN), &[0x8B, 0x07, 0x8B, 0xCF, 0xFF, 0x50, 0x14], |r, c| wake(r, c))?;
    fix(cpu, "an event after a sleep, done", at(RAN), &[0x6A, 0x00, 0x8B, 0xF8, 0x8D, 0x4D, 0xF8], |_, c| woken(c))?;
    fix(cpu, "strings in config", RUN_CONFIG, &[0x68, 0xE0, 0x93, 0x04, 0x00], |r, _| config(r))?;
    fix(cpu, "main", at(MAIN), &[0x55, 0x8B, 0xEC, 0x6A, 0xFF], |_, _| IN_CONFIG.store(false, Relaxed))
}

/// `what` put at `addr` if the code there is the one it was written for.
fn fix(cpu: &mut dyn Cpu, what: &str, addr: u32, code: &[u8], f: impl Fn(&mut Regs, &mut dyn Cpu) + Send + Sync + 'static) -> Result<(), String> {
    let len = code.len() as u32;
    if !loader::loaded(addr) || !mem::readable(addr, len) || unsafe { mem::slice(addr, len) } != code {
        log::warn!("UjAPI: another version's code at {addr:#x}: not fixed: {what}");
        return Ok(());
    }
    hook::probe_mut_cpu(cpu, addr, len, f).map_err(|e| format!("UjAPI: {what}: {e}"))
}

/// The root's `war3map.as` (`root`, the guest's text) if there is one, as
/// the game takes the root's `war3map.j` first; theirs took
/// `Scripts\war3map.as`, in a map with both maybe a file left there with no
/// `main`.
fn script(r: &Regs, cpu: &mut dyn Cpu, exists: u32, root: u32) {
    let exists = unsafe { mem::read_u32(exists) };
    if exists != 0 && cpu.call(exists, &[0, root, 0]) != 0 {
        unsafe {
            mem::write_u32(r.esp, root);
            mem::write_u32(r.esp + 4, "war3map.as".len() as u32);
        }
    }
}

/// An include theirs wouldn't find beside its file and the map's root has:
/// its file made one of the root (`root`, the guest's "war3map.as"), so
/// theirs finds it there and calls it by its path from the root.
fn include(r: &mut Regs, cpu: &mut dyn Cpu, exists: u32, root: u32) {
    let (name, from) = unsafe { (mem::read_text(mem::read_u32(r.esp + 4)), mem::read_text(mem::read_u32(r.esp + 8))) };
    let exists = unsafe { mem::read_u32(exists) };
    if exists == 0 {
        return;
    }
    let cell = root + 0x200;
    let mut there = |path: Option<String>| {
        let Some(p) = path.filter(|p| p.is_ascii() && p.len() < 0x400) else { return false };
        unsafe { mem::write(cell, &[p.as_bytes(), b"\0"].concat()) };
        cpu.call(exists, &[0, cell, 0]) != 0
    };
    if !there(place(&name, &from)) && there(place(&name, "")) {
        log::debug!("UjAPI: #include {name:?} of {from}: the root's");
        unsafe { mem::write_u32(r.esp + 8, root) };
    }
}

/// The path of `name` beside `from`, `.` and `..` taken; none: above the
/// root, or a disk's.
fn place(name: &str, from: &str) -> Option<String> {
    let mut parts: Vec<&str> = from.split(['\\', '/']).collect();
    parts.pop();
    for p in name.split(['\\', '/']) {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            p if p.contains(':') => return None,
            p => parts.push(p),
        }
    }
    Some(parts.join("\\"))
}

/// A native's result declared `bool` is its low byte, 0 or 1 (C++'s `bool`
/// leaves the others as they were, and theirs gave them to the next native:
/// `B2S(a == b)`, its word compared with 1, was "false").
fn boolean(r: &mut Regs) {
    let function = unsafe { mem::read_u32(r.ebp - 0x2C) };
    if unsafe { mem::read_u32(function + 0x3C) } == TOKEN_BOOL {
        r.eax = (r.eax & 0xFF != 0) as u32;
    }
}

/// The context running is made one of the manager's threads if it isn't: a
/// function the game calls (a trigger's action, a timer's) runs outside
/// them, and theirs, asleep, was never woken. A `createThread` of it, which
/// their sleep then finds and gives its time. Not in `config`: what runs it
/// lets the context go when it stops.
fn sleep(cpu: &mut dyn Cpu, at: impl Fn(u32) -> u32, cell: u32) {
    let word = |a: u32| unsafe { mem::read_u32(a) };
    let manager = word(at(MANAGER));
    let active = cpu.call(at(ACTIVE), &[]);
    if manager == 0 || active == 0 || word(active + 4) == 0 || IN_CONFIG.load(Relaxed) {
        return;
    }
    let context = word(word(active) + 4 * (word(active + 4) - 1));
    if context == 0 || hook::call_fast(cpu, word(word(context) + 0xD8), context, 0, &[MANAGER_DATA]) != manager {
        return;
    }
    // The event's answers as they are now (one asleep before and stopped
    // since, its place taken: let go).
    let kept = heap::alloc(12 + 4 * EVENTS);
    let handles = hook::call_this(cpu, HANDLES, word(JASS));
    unsafe { mem::write(kept, &[0; 12]) };
    unsafe { mem::write_u32(kept + 8, kept + 12) };
    for i in 0..EVENTS {
        let now = hook::call_fast(cpu, EVENT, handles, 0, &[i]);
        unsafe { mem::write_u32(kept + 12 + 4 * i, now) };
    }
    hook::call_this(cpu, EVENT_HOLD, kept);
    let before = {
        let mut asleep = ASLEEP.lock().unwrap();
        let i = asleep.iter().position(|a| a.0 == context);
        let before = i.map(|i| asleep.swap_remove(i).1);
        asleep.push((context, kept));
        before
    };
    if let Some(k) = before {
        hook::call_this(cpu, EVENT_FREE, k);
        heap::free(k);
    }
    // A thread: when it wakes, its coroutines (a vector), the one now,
    // whether the context is kept once done.
    let threads = (word(manager)..word(manager + 4)).step_by(4).map(word);
    if threads.into_iter().any(|t| (word(t + 4)..word(t + 8)).step_by(4).any(|c| word(c) == context)) {
        return;
    }
    let thread = cpu.call(at(NEW), &[0x18]);
    unsafe {
        mem::write(thread, &[0; 0x18]);
        mem::write_u32(cell, context);
        hook::call_fast(cpu, at(PUSH), thread + 4, 0, &[cell]);
        mem::write_u32(cell, thread);
        hook::call_fast(cpu, at(PUSH), manager, 0, &[cell]);
    }
}

/// A context slept and runs again: the event's answers it had are the game's
/// till it stops, as the game's own does for a JASS thread.
fn wake(r: &Regs, cpu: &mut dyn Cpu) {
    let kept = {
        let mut asleep = ASLEEP.lock().unwrap();
        asleep.iter().position(|a| a.0 == r.edi).map_or(0, |i| asleep.swap_remove(i).1)
    };
    if kept != 0 {
        hook::call_this(cpu, EVENT_PUT, kept);
    }
    AWAKE.lock().unwrap().push(kept);
}

/// It stopped (done, or asleep again with its own kept by [`sleep`]).
fn woken(cpu: &mut dyn Cpu) {
    let kept = AWAKE.lock().unwrap().pop().unwrap_or(0);
    if kept != 0 {
        hook::call_fast(cpu, EVENT_TAKE, kept, 0, &[0]);
        hook::call_this(cpu, EVENT_FREE, kept);
        heap::free(kept);
    }
}

/// The JASS machine's number kept before `config` runs, not after: a
/// string given to a native there is made in that machine, and without its
/// number the game closed.
fn config(r: &Regs) {
    IN_CONFIG.store(true, Relaxed);
    // Another map's: its handles went with it.
    ASLEEP.lock().unwrap().drain(..).for_each(|(_, k)| {
        heap::free(k);
    });
    unsafe { mem::write_u32(mem::read_u32(r.esp) + 8, r.esi) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_includes_place() {
        let p = |n, f| place(n, f);
        assert_eq!(p(r"Scripts\API\Trigger.as", r"Scripts\war3map.as").as_deref(), Some(r"Scripts\Scripts\API\Trigger.as"));
        assert_eq!(p(r"Scripts\\API/Trigger.as", "").as_deref(), Some(r"Scripts\API\Trigger.as"));
        assert_eq!(p(r"..\c.as", r"AS\a.as").as_deref(), Some("c.as"));
        assert_eq!(p(r"..\..\c.as", r"AS\a.as"), None);
        assert_eq!(p(r"C:\c.as", ""), None);
    }
}
