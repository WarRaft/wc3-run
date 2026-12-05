//! Our VM in place of the game's (Game.dll 1.26a), for a map asking for
//! it (`jass=1` in its `war3map.bni`'s `[features]`; `WC3RUN_JASS=0`
//! turns it off whatever the map says, `=1` on, for checking).
//!
//! - The game still compiles the script (its compiler, 0x6F458900, given
//!   `common.j`, `Blizzard.j` and the map's `war3map.j` texts): we take
//!   the texts and compile them too. What we can't compile (vJASS left in,
//!   a memory hack) is run by the game's VM, as before, and said.
//! - A VM made of that program (0x6F455760, giving the VM's id, kept at
//!   `[vm+0x2850]`, its threads' `[t+0x2854]`) is ours: found on its first
//!   run by that id, then by its globals table (`[t+0x285C]`, shared by
//!   its threads).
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
//! - Saving a game with a thread of ours waiting isn't done yet: the
//!   save's bytecode address for it means nothing to the game.

use super::compile::{compile, Source};
use super::vm::{Fault, Host, Outcome, Program, Reals, Stop, Thread, Ty, Value, Vm};
use crate::cpu::{Call, Cpu};
use crate::{hook, mem};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

/// The compiler: ECX (name, text) pairs ended by a null name, EDX a
/// callback, two more on the stack (popped); the program.
const COMPILE: u32 = 0x6F45_8900;
/// A VM of a program (ECX); the VM's id.
const NEW_VM: u32 = 0x6F45_5760;
/// The interpreter: thiscall (a thread), ip, out, limit, flag; pops 16.
const INTERPRET: u32 = 0x6F45_E9D0;
/// The thread made current (ECX) and not (TLS slot 5's stack).
const PUSH_THREAD: u32 = 0x6F44_EA20;
const POP_THREAD: u32 = 0x6F44_9CE0;
/// A function's record by name: thiscall (`[t+0x2884]`), name; its
/// bytecode at +0x18.
const FUNCTION: u32 = 0x6F45_AE80;
/// A native's record by name (ECX): +0x1C its function.
const NATIVE: u32 = 0x6F44_EA00;
/// A string's id in a thread's table: thiscall, its characters (held).
const INTERN: u32 = 0x6F45_D210;
/// A `code` argument made of a bytecode address: thiscall, the address.
const CODE_ARG: u32 = 0x6F45_CE50;
/// A frame let go: thiscall (the frame), the thread; then back to the
/// pool (ECX `FRAMES`), the frame.
const FRAME_RELEASE: u32 = 0x6F45_B720;
const FRAME_FREE: u32 = 0x6F45_AD70;
const FRAMES: u32 = 0x6FAB_728C;

static ORIGINAL: AtomicU32 = AtomicU32::new(0);
static ORIGINAL_COMPILE: AtomicU32 = AtomicU32::new(0);
static ORIGINAL_NEW_VM: AtomicU32 = AtomicU32::new(0);
static SWITCH: std::sync::Mutex<Option<hook::Switch>> = std::sync::Mutex::new(None);

/// A program of ours and what it is in the game.
struct Game {
    vm: Vm,
    /// Function → its bytecode address in the game's (0 none), and back.
    ip: RefCell<Vec<u32>>,
    by_ip: RefCell<HashMap<u32, u32>>,
    /// Native → its function in the game's (found on its first call).
    natives: RefCell<Vec<Option<u32>>>,
    strings: RefCell<HashMap<Rc<[u8]>, u32>>,
    /// Globals' names in guest memory (for the game's change callback).
    names: RefCell<HashMap<u32, u32>>,
}

thread_local! {
    /// Programs compiled, by the game's program.
    static PROGRAMS: RefCell<HashMap<u32, Rc<Program>>> = RefCell::new(HashMap::new());
    /// Ours not run yet: the program, by the VM's id.
    static NEW: RefCell<HashMap<u32, Rc<Program>>> = RefCell::new(HashMap::new());
    /// Ours, by their globals table.
    static GAMES: RefCell<HashMap<u32, Rc<Game>>> = RefCell::new(HashMap::new());
    /// Threads waiting, by the game's thread: the address it was given to
    /// go on from, the thread.
    static WAITING: RefCell<HashMap<u32, (u32, Thread)>> = RefCell::new(HashMap::new());
}

/// The map's feature; `WC3RUN_JASS=0` off, `=1` on for any map (checking
/// ours against replays of maps that don't ask: never a player's choice
/// in a game played, its players would desync).
fn active() -> bool {
    match std::env::var("WC3RUN_JASS").as_deref() {
        Ok("0") => false,
        Ok("1") => true,
        _ => crate::game::features::has("jass"),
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
    let r = hook::call_fast(c.cpu, ORIGINAL_COMPILE.load(Ordering::Relaxed), c.ecx, c.edx, &args);
    log::debug!("jass: the game compiled {:?}: {r:#x}", pairs.iter().map(|p| &p.0).collect::<Vec<_>>());
    if !pairs.iter().any(|(n, _)| n.to_ascii_lowercase().ends_with("war3map.j")) {
        return r as u64;
    }
    // A map's script: what was ours of the one before goes.
    PROGRAMS.with(|p| p.borrow_mut().clear());
    NEW.with(|p| p.borrow_mut().clear());
    GAMES.with(|g| g.borrow_mut().clear());
    WAITING.with(|w| w.borrow_mut().clear());
    let on = active();
    if let Some(sw) = SWITCH.lock().unwrap().as_ref() {
        hook::set_switch(sw, on);
    }
    if !on || r == 0 {
        return r as u64;
    }
    let texts: Vec<(String, Vec<u8>)> = pairs.iter().map(|(n, t)| (n.clone(), cbytes(*t))).collect();
    let sources: Vec<Source> = texts.iter().map(|(n, t)| Source { name: n, text: t }).collect();
    let t = std::time::Instant::now();
    match compile(&sources) {
        Ok(p) => {
            log::info!("jass: the map's script compiled by wc3-run ({} functions in {:?}): its VM ours", p.functions.len(), t.elapsed());
            PROGRAMS.with(|ps| ps.borrow_mut().insert(r, Rc::new(p)));
        }
        Err(e) => log::warn!("jass: the map's script isn't ours, the game's VM runs it: {e}"),
    }
    r as u64
}

fn on_new_vm(c: &mut Call) -> u64 {
    let program = c.ecx;
    let id = hook::call_fast(c.cpu, ORIGINAL_NEW_VM.load(Ordering::Relaxed), program, 0, &[]);
    if let Some(p) = PROGRAMS.with(|ps| ps.borrow().get(&program).cloned()) {
        NEW.with(|n| n.borrow_mut().insert(id, p));
        log::debug!("jass: VM {id} ours");
    }
    id as u64
}

/// Thread `t`'s VM if it's ours.
fn game_of(t: u32) -> Option<Rc<Game>> {
    let key = rd(t + 0x285C);
    if let Some(g) = GAMES.with(|g| g.borrow().get(&key).cloned()) {
        return Some(g);
    }
    let id = match rd(t + 0x2850) {
        0 => rd(t + 0x2854),
        id => id,
    };
    let p = NEW.with(|n| n.borrow_mut().remove(&id))?;
    let n = p.natives.len();
    let game = Rc::new(Game {
        vm: Vm::new(p, REALS),
        ip: RefCell::new(Vec::new()),
        by_ip: RefCell::new(HashMap::new()),
        natives: RefCell::new(vec![None; n]),
        strings: RefCell::new(HashMap::new()),
        names: RefCell::new(HashMap::new()),
    });
    GAMES.with(|g| g.borrow_mut().insert(key, game.clone()));
    log::info!("jass: VM {id} run by wc3-run");
    Some(game)
}

/// The game's thread running our code.
struct GameHost<'a> {
    cpu: &'a mut dyn Cpu,
    t: u32,
    game: &'a Game,
}

impl GameHost<'_> {
    /// Each function's bytecode address (once).
    fn addresses(&mut self) {
        if !self.game.ip.borrow().is_empty() {
            return;
        }
        let table = rd(self.t + 0x2884);
        let mut ips = Vec::new();
        let mut by_ip = HashMap::new();
        for (i, f) in self.game.vm.program.functions.iter().enumerate() {
            let name = guest_bytes(f.name.as_bytes());
            let rec = hook::call_fast(self.cpu, FUNCTION, table, 0, &[name]);
            crate::win::heap::free(name);
            let ip = if rec != 0 { rd(rec + 0x18) } else { 0 };
            if ip != 0 {
                by_ip.insert(ip, i as u32);
            }
            ips.push(ip);
        }
        log::debug!("jass: {} of {} functions found in the game's", by_ip.len(), ips.len());
        *self.game.ip.borrow_mut() = ips;
        *self.game.by_ip.borrow_mut() = by_ip;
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
            Ty::Nothing => Value::Unset,
        }
    }
}

impl Host for GameHost<'_> {
    fn native(&mut self, vm: &Vm, n: u32, args: Vec<Value>) -> Result<Value, Stop> {
        let native = &vm.program.natives[n as usize];
        let found = self.game.natives.borrow()[n as usize];
        let func = match found {
            Some(f) => f,
            None => {
                let name = guest_bytes(native.name.as_bytes());
                let rec = hook::call_fast(self.cpu, NATIVE, name, 0, &[]);
                crate::win::heap::free(name);
                let f = if rec != 0 { rd(rec + 0x1C) } else { 0 };
                if f == 0 {
                    log::warn!("jass: native {} not registered: the thread ends", native.name);
                    return Err(Stop::Abort);
                }
                self.game.natives.borrow_mut()[n as usize] = Some(f);
                f
            }
        };
        let reals = args.iter().filter(|a| matches!(a, Value::Real(_))).count() as u32;
        let block = if reals > 0 { crate::win::heap::alloc(4 * reals) } else { 0 };
        let mut at = block;
        let mut raw = Vec::with_capacity(args.len());
        for a in &args {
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
                    hook::call_fast(self.cpu, CODE_ARG, self.t, 0, &[ip])
                }
                a => self.raw(a),
            });
        }
        let r = hook::call_regs(self.cpu, func, hook::Regs32::default(), &raw);
        if block != 0 {
            crate::win::heap::free(block);
        }
        let v = self.value(native.returns, r);
        if rd(self.t + 0x34) != 0 {
            return Err(Stop::Sleep(v));
        }
        if rd(self.t + 0x3C) != 0 {
            return Err(Stop::Abort);
        }
        Ok(v)
    }

    fn handle(&mut self, id: u32, hold: bool) {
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

fn on_interpret(c: &mut Call) -> u64 {
    let t = c.ecx;
    let [ip, out, limit, flag, ..] = c.args();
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
    let mut host = GameHost { cpu: c.cpu, t, game: &game };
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
    let waiting = WAITING.with(|w| w.borrow_mut().remove(&t));
    let waiting = match waiting {
        Some((at, th)) => {
            crate::win::heap::free(at);
            // Else the game's thread was made again: the one waiting gone.
            (at == ip).then_some(th)
        }
        None => None,
    };
    let start = game.by_ip.borrow().get(&ip).copied();
    let mut th = match waiting {
        Some(th) => th,
        None => match start {
            Some(f) => {
                let func = &vm.program.functions[f as usize];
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
    match vm.run(&mut th, &mut host, limit) {
        Outcome::Done(v) => finish(&mut host, out, v),
        Outcome::Slept => {
            let at = crate::win::heap::alloc(4);
            unsafe { mem::write_u32(t + 0x20, at) };
            WAITING.with(|w| w.borrow_mut().insert(t, (at, th)));
            pop_thread(host.cpu);
            3
        }
        r => {
            let code = match &r {
                Outcome::Limit => 2,
                Outcome::Aborted => 4,
                Outcome::Fault(Fault::Unset { .. }) => 6,
                _ => 7,
            };
            if code >= 6 {
                log::warn!("jass: a thread ended: {r:?}");
            }
            pop_thread(host.cpu);
            code
        }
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

/// Hooks the game's compiler, its VMs' making and its interpreter (once
/// Game.dll is loaded). The interpreter's switch is on only while a map
/// asking for the feature is played.
pub fn install(cpu: &mut dyn Cpu) {
    let hooks: [(u32, u16, &AtomicU32, fn(&mut Call) -> u64); 2] = [(COMPILE, 8, &ORIGINAL_COMPILE, on_compile), (NEW_VM, 0, &ORIGINAL_NEW_VM, on_new_vm)];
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
