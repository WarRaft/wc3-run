//! Handles and what waits on them: events, mutexes, semaphores, threads,
//! critical sections (these in the guest's own memory, below). One lock over
//! the rest and one condition that wakes their waiters when anything changes.

use super::{fs, thread};
use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub enum Obj {
    File(Arc<Mutex<fs::File>>),
    Find(fs::Find),
    /// A file's mapping (CreateFileMapping): the file, read-only.
    Mapping(Arc<Mutex<fs::File>>),
    /// Memory shared by name (CreateFileMapping of no file).
    Section(Arc<super::resource::Section>),
    Event { manual: bool, set: bool },
    Mutex { owner: u32, count: u32 },
    Semaphore { count: u32, max: u32 },
    Thread { id: u32, resumed: bool, code: Option<u32> },
    /// An I/O completion port: completions (bytes, key, OVERLAPPED*,
    /// status: 0, or the error).
    Port(std::collections::VecDeque<(u32, u32, u32, u32)>),
    /// The pipe of a mod's launcher, which we are.
    Pipe(Arc<crate::mods::Pipe>),
    /// A handle that does nothing (stdin, a port not used yet ...).
    Other(&'static str),
}

#[derive(Default)]
struct Table {
    next: u32,
    objs: HashMap<u32, Obj>,
    names: HashMap<String, u32>,
    /// Handles joined to a completion port: the port, the key.
    joined: HashMap<u32, (u32, u32)>,
}

static TABLE: Mutex<Option<Table>> = Mutex::new(None);
static CHANGED: Condvar = Condvar::new();
/// A completion queued (or a port closed): what `port_get` waits on, one
/// waiter woken a completion, as Windows does. Apart from `CHANGED`, which
/// every event set and reset wakes: a pool of 16 port threads woken by
/// each of those, all after the one lock, took a third of the main
/// thread's time in a busy map (Diablo).
static QUEUED: Condvar = Condvar::new();

fn table() -> MutexGuard<'static, Option<Table>> {
    TABLE.lock().unwrap_or_else(|e| e.into_inner())
}

fn with<R>(f: impl FnOnce(&mut Table) -> R) -> R {
    let mut t = table();
    f(t.get_or_insert_with(|| Table { next: 0x100, ..Default::default() }))
}

pub fn add(obj: Obj) -> u32 {
    with(|t| {
        let h = t.next;
        t.next += 4;
        t.objs.insert(h, obj);
        h
    })
}

/// A named object's handle (`CreateEvent` of a name that exists, `OpenEvent`).
pub fn named(name: &str) -> Option<u32> {
    with(|t| t.names.get(name).copied())
}

pub fn add_named(name: &str, obj: Obj) -> u32 {
    let h = add(obj);
    if !name.is_empty() {
        with(|t| t.names.insert(name.to_string(), h));
    }
    h
}

pub fn close(h: u32) -> bool {
    let r = with(|t| t.objs.remove(&h).map(|o| matches!(o, Obj::Port(_))));
    if r == Some(true) {
        QUEUED.notify_all();
    }
    r.is_some()
}

/// The files open now: their handle, the name the guest opened them by.
pub fn open_files() -> Vec<(u32, String)> {
    with(|t| t.objs.iter().filter_map(|(h, o)| if let Obj::File(f) = o { Some((*h, f.lock().unwrap().name.clone())) } else { None }).collect())
}

/// The launcher's pipe behind a handle.
pub fn pipe(h: u32) -> Option<Arc<crate::mods::Pipe>> {
    with(|t| match t.objs.get(&h) {
        Some(Obj::Pipe(p)) => Some(p.clone()),
        _ => None,
    })
}

pub fn file(h: u32) -> Option<Arc<Mutex<fs::File>>> {
    with(|t| match t.objs.get(&h) {
        Some(Obj::File(f)) => Some(f.clone()),
        _ => None,
    })
}

/// A mapping's file (CreateFileMapping's handle).
pub fn mapping(h: u32) -> Option<Arc<Mutex<fs::File>>> {
    with(|t| match t.objs.get(&h) {
        Some(Obj::Mapping(f)) => Some(f.clone()),
        _ => None,
    })
}

/// A shared memory's (CreateFileMapping of no file).
pub fn section(h: u32) -> Option<Arc<super::resource::Section>> {
    with(|t| match t.objs.get(&h) {
        Some(Obj::Section(s)) => Some(s.clone()),
        _ => None,
    })
}

pub fn with_find<R>(h: u32, f: impl FnOnce(&mut fs::Find) -> R) -> Option<R> {
    with(|t| match t.objs.get_mut(&h) {
        Some(Obj::Find(x)) => Some(f(x)),
        _ => None,
    })
}

pub fn is(h: u32, kind: &str) -> bool {
    with(|t| match t.objs.get(&h) {
        Some(Obj::Other(k)) => *k == kind,
        Some(Obj::File(_)) => kind == "file",
        _ => false,
    })
}

/// Changes an object and wakes the waiters; false if `h` isn't one.
pub fn change(h: u32, f: impl FnOnce(&mut Obj) -> bool) -> bool {
    let r = with(|t| t.objs.get_mut(&h).map(f).unwrap_or(false));
    CHANGED.notify_all();
    r
}

pub fn new_thread(id: u32, resumed: bool) -> u32 {
    add(Obj::Thread { id, resumed, code: None })
}

/// A thread's id by its handle, and a handle by its id.
pub fn thread_id(h: u32) -> Option<u32> {
    with(|t| match t.objs.get(&h) {
        Some(Obj::Thread { id, .. }) => Some(*id),
        _ => None,
    })
}

pub fn thread_handle(of: u32) -> Option<u32> {
    with(|t| t.objs.iter().find(|(_, o)| matches!(o, Obj::Thread { id, .. } if *id == of)).map(|(h, _)| *h))
}

/// `SuspendThread` of the calling thread (`me`: asleep till another resumes
/// it) or of one that hasn't begun: how many times it was suspended before.
/// None: one that runs, which can't be stopped from here.
pub fn suspend(h: u32, me: u32) -> Option<u32> {
    let mut before = None;
    change(h, |o| {
        if let Obj::Thread { id, resumed, code: None } = o {
            if !*resumed {
                before = Some(1);
            } else if *id == me {
                *resumed = false;
                before = Some(0);
            }
        }
        true
    });
    if before == Some(0) {
        wait_resumed(h);
    }
    before
}

pub fn wait_resumed(h: u32) {
    let mut t = table();
    while !matches!(t.as_ref().and_then(|t| t.objs.get(&h)), Some(Obj::Thread { resumed: true, .. }) | None) {
        t = CHANGED.wait(t).unwrap_or_else(|e| e.into_inner());
    }
}

pub fn thread_ended(h: u32, code: u32) {
    change(h, |o| {
        if let Obj::Thread { code: c, .. } = o {
            *c = Some(code);
        }
        true
    });
}

/// Whether `o` is signaled for thread `me`; takes it if `take` (an
/// auto-reset event reset, a mutex owned, a semaphore counted down).
fn signaled(o: &mut Obj, me: u32, take: bool) -> bool {
    match o {
        Obj::Event { manual, set } => {
            let s = *set;
            if s && take && !*manual {
                *set = false;
            }
            s
        }
        Obj::Mutex { owner, count } => {
            let free = *owner == 0 || *owner == me;
            if free && take {
                *owner = me;
                *count += 1;
            }
            free
        }
        Obj::Semaphore { count, .. } => {
            let s = *count > 0;
            if s && take {
                *count -= 1;
            }
            s
        }
        Obj::Thread { code, .. } => code.is_some(),
        _ => true,
    }
}

pub const WAIT_TIMEOUT: u32 = 0x102;
pub const WAIT_FAILED: u32 = 0xFFFF_FFFF;

// The guest's return address of the wait being made (for the log of one
// that waits long).
thread_local! {
    pub static CALLER: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    /// And its stack pointer then (the return addresses above it logged).
    pub static CALLER_SP: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

fn kind(o: &Obj) -> String {
    match o {
        Obj::File(_) => "a file".into(),
        Obj::Pipe(_) => "a pipe".into(),
        Obj::Find(_) => "a search".into(),
        Obj::Mapping(_) => "a file's mapping".into(),
        Obj::Section(_) => "shared memory".into(),
        Obj::Event { manual, set } => format!("an event (manual {manual}, set {set})"),
        Obj::Mutex { owner, count } => format!("a mutex (owner {owner:#x}, count {count})"),
        Obj::Semaphore { count, max } => format!("a semaphore ({count} of {max})"),
        Obj::Thread { id, resumed, code } => format!("a thread ({id:#x}, resumed {resumed}, ended {code:?})"),
        Obj::Port(q) => format!("a completion port ({} queued)", q.len()),
        Obj::Other(n) => (*n).to_string(),
    }
}

/// `WC3RUN_TRACE_SYNC=1`: events made, set, reset, and every wait.
pub fn tracing() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("WC3RUN_TRACE_SYNC").is_some())
}

/// The thread that draws, timing out its waits with no frame shown for 5
/// s: said once (what it waits for, from where), a hang's trace. Waits that
/// never time out say so themselves.
fn stalled(handles: &[u32], objs: &HashMap<u32, Obj>) {
    thread_local! {
        static SINCE: std::cell::Cell<Option<(u64, Instant, bool)>> = const { std::cell::Cell::new(None) };
    }
    if crate::win::host::render_thread() != Some(thread::id()) {
        return;
    }
    let frames = crate::win::host::frames();
    match SINCE.get() {
        Some((f, at, told)) if f == frames => {
            if !told && at.elapsed() > Duration::from_secs(5) {
                SINCE.set(Some((f, at, true)));
                let what: Vec<String> = handles.iter().map(|h| format!("{h:#x}: {}", objs.get(h).map(kind).unwrap_or_default())).collect();
                log::warn!("the drawing thread has shown no frame for 5 s, waiting (timing out) from {} for {}; the stack: {}", crate::loader::describe(CALLER.with(|c| c.get())), what.join(", "), guest_stack());
            }
        }
        _ => SINCE.set(Some((frames, Instant::now(), false))),
    }
}

/// Words on the guest's stack that are game.dll's code: its callers, most
/// likely.
fn guest_stack() -> String {
    let sp = CALLER_SP.with(|c| c.get());
    let game = crate::loader::find("game.dll").unwrap_or(0);
    (0..96)
        .map(|i| unsafe { crate::mem::read_u32(sp + 4 * i) })
        .filter(|&v| game != 0 && (game + 0x1000..game + 0x86c000).contains(&v))
        .take(10)
        .map(crate::loader::describe)
        .collect::<Vec<_>>()
        .join(" ")
}

/// `WaitForMultipleObjects`: `WAIT_OBJECT_0 + i`, `WAIT_TIMEOUT`.
pub fn wait(handles: &[u32], all: bool, timeout_ms: u32) -> u32 {
    let r = wait_(handles, all, timeout_ms);
    if tracing() {
        log::info!("sync: wait {handles:x?} ({timeout_ms}) = {r:#x} thread {:#x} from {}", thread::id(), crate::loader::describe(CALLER.with(|c| c.get())));
    }
    r
}

fn wait_(handles: &[u32], all: bool, timeout_ms: u32) -> u32 {
    let me = thread::id();
    let deadline = (timeout_ms != 0xFFFF_FFFF).then(|| Instant::now() + Duration::from_millis(timeout_ms as u64));
    let started = Instant::now();
    let mut told = false;
    let mut g = table();
    loop {
        let t = g.get_or_insert_with(Default::default);
        if handles.iter().any(|h| !t.objs.contains_key(h)) {
            return WAIT_FAILED;
        }
        if all {
            if handles.iter().all(|h| signaled(t.objs.get_mut(h).unwrap(), me, false)) {
                for h in handles {
                    signaled(t.objs.get_mut(h).unwrap(), me, true);
                }
                return 0;
            }
        } else if let Some(i) = handles.iter().position(|h| signaled(t.objs.get_mut(h).unwrap(), me, true)) {
            return i as u32;
        }
        let now = Instant::now();
        match deadline {
            Some(d) if now >= d => {
                stalled(handles, &t.objs);
                return WAIT_TIMEOUT;
            }
            Some(d) if d - now <= Duration::from_secs(1) => g = CHANGED.wait_timeout(g, d - now).unwrap_or_else(|e| e.into_inner()).0,
            // A long one (or none): said once after 5 s, waited in steps of
            // a second.
            _ => {
                if !told && now - started > Duration::from_secs(5) {
                    told = true;
                    let t = g.get_or_insert_with(Default::default);
                    let what: Vec<String> = handles.iter().map(|h| format!("{h:#x}: {}", t.objs.get(h).map(kind).unwrap_or_default())).collect();
                    // Words on the stack that are code's addresses: the
                    // callers, most likely.
                    let sp = CALLER_SP.with(|c| c.get());
                    let game = crate::loader::find("game.dll").unwrap_or(0);
                    let stack: Vec<String> = (0..96)
                        .map(|i| unsafe { crate::mem::read_u32(sp + 4 * i) })
                        .filter(|&v| game != 0 && (game + 0x1000..game + 0x86c000).contains(&v))
                        .take(10)
                        .map(crate::loader::describe)
                        .collect();
                    log::warn!(
                        "thread {me:#x} has waited 5 s (from {}, timeout {timeout_ms:#x}) for {}{}; the stack: {}",
                        crate::loader::describe(CALLER.with(|c| c.get())),
                        if all { "all of " } else { "" },
                        what.join(", "),
                        stack.join(" ")
                    );
                }
                let step = deadline.map(|d| d.saturating_duration_since(now)).unwrap_or(Duration::MAX).min(Duration::from_secs(1));
                g = CHANGED.wait_timeout(g, step).unwrap_or_else(|e| e.into_inner()).0;
            }
        }
    }
}

// Critical sections in the guest's own RTL_CRITICAL_SECTION, as Windows
// keeps them: OwningThread (+12) taken by a compare-and-swap, RecursionCount
// (+8) the owner's count, LockCount (+4) -1 when free (0 held), and our
// count of the threads asleep on it in LockSemaphore (+16, the event
// Windows would make). Uncontended, no lock of ours at all; contended, a
// thread sleeps on its section's own condvar, and a leave wakes one of them
// (as Windows' does), not every waiting thread of the process (one table
// and one condvar: 3 s of a 9 s load in them), nor every one of the
// section's (each woken took the lock again to find it taken).
const CS_LOCK_COUNT: u32 = 4;
const CS_RECURSION: u32 = 8;
const CS_OWNER: u32 = 12;
const CS_SLEEPERS: u32 = 16;

/// A field of a guest's section. Aligned (as nearly every section the game
/// makes): an atomic, no lock of ours. Unaligned (one inside a packed
/// structure): ARM64's atomics fault on it, so each of its operations,
/// reads and writes too, under one lock: whole, and ordered as the atomic
/// ones (the lock's release publishes what the owner wrote in the
/// section). A field is always one or the other: its address never moves.
pub(super) enum CsField {
    Atomic(&'static std::sync::atomic::AtomicU32),
    Unaligned(*mut u32),
}

/// The lock of every unaligned field.
static UNALIGNED: Mutex<()> = Mutex::new(());

impl CsField {
    /// The field at host address `at`.
    pub(super) fn at(at: usize) -> CsField {
        if at.is_multiple_of(4) {
            CsField::Atomic(unsafe { &*(at as *const std::sync::atomic::AtomicU32) })
        } else {
            CsField::Unaligned(at as *mut u32)
        }
    }

    /// `f` given the field's value; its value after, what `f` gives.
    fn locked<R>(p: *mut u32, f: impl FnOnce(u32) -> (u32, R)) -> R {
        let _g = UNALIGNED.lock().unwrap_or_else(|e| e.into_inner());
        let (v, r) = f(unsafe { p.read_unaligned() });
        unsafe { p.write_unaligned(v) };
        r
    }

    pub(super) fn load(&self, o: std::sync::atomic::Ordering) -> u32 {
        match self {
            CsField::Atomic(a) => a.load(o),
            CsField::Unaligned(p) => Self::locked(*p, |v| (v, v)),
        }
    }

    pub(super) fn store(&self, v: u32, o: std::sync::atomic::Ordering) {
        match self {
            CsField::Atomic(a) => a.store(v, o),
            CsField::Unaligned(p) => Self::locked(*p, |_| (v, ())),
        }
    }

    pub(super) fn fetch_add(&self, v: u32, o: std::sync::atomic::Ordering) -> u32 {
        match self {
            CsField::Atomic(a) => a.fetch_add(v, o),
            CsField::Unaligned(p) => Self::locked(*p, |old| (old.wrapping_add(v), old)),
        }
    }

    fn fetch_sub(&self, v: u32, o: std::sync::atomic::Ordering) -> u32 {
        match self {
            CsField::Atomic(a) => a.fetch_sub(v, o),
            CsField::Unaligned(p) => Self::locked(*p, |old| (old.wrapping_sub(v), old)),
        }
    }

    pub(super) fn compare_exchange(&self, old: u32, new: u32, ok: std::sync::atomic::Ordering, fail: std::sync::atomic::Ordering) -> Result<u32, u32> {
        match self {
            CsField::Atomic(a) => a.compare_exchange(old, new, ok, fail),
            CsField::Unaligned(p) => Self::locked(*p, |cur| if cur == old { (new, Ok(old)) } else { (cur, Err(cur)) }),
        }
    }
}

fn cs_field(cs: u32, off: u32) -> CsField {
    CsField::at((cs + off) as usize)
}

pub(super) type Parking = Arc<(Mutex<()>, Condvar)>;

/// A section's place to sleep (a slim lock's, a condition variable's:
/// `slim`), made the first time it's contended (kept: the guest's sections
/// live as long as their memory).
pub(super) fn parking(cs: u32) -> Parking {
    static ALL: Mutex<Option<HashMap<u32, Parking>>> = Mutex::new(None);
    ALL.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).entry(cs).or_default().clone()
}

/// `InitializeCriticalSection(AndSpinCount)`: free, no one asleep.
pub fn init_section(cs: u32, spin: u32) {
    use std::sync::atomic::Ordering::SeqCst;
    unsafe { crate::mem::write_u32(cs, 0) };
    cs_field(cs, CS_LOCK_COUNT).store(u32::MAX, SeqCst);
    cs_field(cs, CS_RECURSION).store(0, SeqCst);
    cs_field(cs, CS_OWNER).store(0, SeqCst);
    cs_field(cs, CS_SLEEPERS).store(0, SeqCst);
    unsafe { crate::mem::write_u32(cs + 20, spin) };
}

fn try_take(cs: u32, me: u32) -> bool {
    use std::sync::atomic::Ordering::*;
    let owner = cs_field(cs, CS_OWNER);
    let got = match owner.compare_exchange(0, me, SeqCst, SeqCst) {
        Ok(_) => true,
        Err(o) => o == me,
    };
    if got {
        let r = cs_field(cs, CS_RECURSION);
        r.store(r.load(Relaxed) + 1, Relaxed);
        cs_field(cs, CS_LOCK_COUNT).store(0, Relaxed);
    }
    got
}

/// `EnterCriticalSection` (`try_only`: `TryEnterCriticalSection`).
pub fn enter(cs: u32, try_only: bool) -> bool {
    use std::sync::atomic::Ordering::SeqCst;
    let me = thread::id();
    if try_take(cs, me) {
        return true;
    }
    if try_only {
        return false;
    }
    let started = Instant::now();
    let mut told = false;
    let p = parking(cs);
    let (m, c) = &*p;
    let sleepers = cs_field(cs, CS_SLEEPERS);
    loop {
        let g = m.lock().unwrap_or_else(|e| e.into_inner());
        sleepers.fetch_add(1, SeqCst);
        // Taken again under the parking lock: a leave after this sees the
        // sleeper and wakes it (it notifies under the same lock).
        if try_take(cs, me) {
            sleepers.fetch_sub(1, SeqCst);
            return true;
        }
        let _ = c.wait_timeout(g, Duration::from_secs(1)).unwrap_or_else(|e| e.into_inner());
        sleepers.fetch_sub(1, SeqCst);
        if try_take(cs, me) {
            return true;
        }
        if !told && started.elapsed() > Duration::from_secs(5) {
            told = true;
            let owner = cs_field(cs, CS_OWNER).load(SeqCst);
            log::warn!("thread {me:#x} has waited 5 s for the critical section {cs:#x}, held by thread {owner:#x} (from {})", crate::loader::describe(CALLER.with(|c| c.get())));
        }
    }
}

/// `LeaveCriticalSection`.
pub fn leave(cs: u32) {
    use std::sync::atomic::Ordering::*;
    let r = cs_field(cs, CS_RECURSION);
    let n = r.load(Relaxed);
    if n > 1 {
        r.store(n - 1, Relaxed);
        return;
    }
    r.store(0, Relaxed);
    cs_field(cs, CS_LOCK_COUNT).store(u32::MAX, Relaxed);
    cs_field(cs, CS_OWNER).store(0, SeqCst);
    if cs_field(cs, CS_SLEEPERS).load(SeqCst) != 0 {
        let p = parking(cs);
        let _g = p.0.lock().unwrap_or_else(|e| e.into_inner());
        p.1.notify_one();
    }
}

/// `CreateIoCompletionPort` of a handle: joined to `port` with `key`.
pub fn join(handle: u32, port: u32, key: u32) {
    with(|t| t.joined.insert(handle, (port, key)));
}

/// `PostQueuedCompletionStatus`.
pub fn port_post(h: u32, item: (u32, u32, u32)) -> bool {
    let r = with(|t| match t.objs.get_mut(&h) {
        Some(Obj::Port(q)) => {
            q.push_back((item.0, item.1, item.2, 0));
            true
        }
        _ => false,
    });
    QUEUED.notify_one();
    r
}

/// An overlapped operation on `handle` done: the OVERLAPPED's status and
/// bytes set, its event set, the completion queued on the handle's port
/// (unless the event's low bit says not to), as Windows does.
pub fn complete(handle: u32, bytes: u32, ov: u32, status: u32) {
    // Its OVERLAPPED freed already (the game leaving: sockets closed, their
    // reads ended, the memory given back): nothing to tell.
    if !crate::mem::readable(ov, 20) {
        log::debug!("a completion for {handle:#x}: its OVERLAPPED {ov:#x} is gone");
        return;
    }
    let event = unsafe {
        crate::mem::write_u32(ov, status);
        crate::mem::write_u32(ov + 4, bytes);
        crate::mem::read_u32(ov + 16)
    };
    if event & !1 != 0 {
        change(event & !1, |o| match o {
            Obj::Event { set, .. } => {
                *set = true;
                true
            }
            _ => false,
        });
    }
    if event & 1 != 0 {
        return;
    }
    let Some((port, key)) = with(|t| t.joined.get(&handle).copied()) else { return };
    with(|t| {
        if let Some(Obj::Port(q)) = t.objs.get_mut(&port) {
            q.push_back((bytes, key, ov, status));
        }
    });
    QUEUED.notify_one();
}

/// `GetQueuedCompletionStatus`: the next completion, waiting up to
/// `timeout_ms`; None on timeout (or if `h` isn't a port).
pub fn port_get(h: u32, timeout_ms: u32) -> Option<(u32, u32, u32, u32)> {    let deadline = (timeout_ms != 0xFFFF_FFFF).then(|| Instant::now() + Duration::from_millis(timeout_ms as u64));
    let mut g = table();
    loop {
        let t = g.get_or_insert_with(Default::default);
        match t.objs.get_mut(&h) {
            Some(Obj::Port(q)) => {
                if let Some(x) = q.pop_front() {
                    return Some(x);
                }
            }
            _ => return None,
        }
        let now = Instant::now();
        match deadline {
            Some(d) if now >= d => return None,
            Some(d) => g = QUEUED.wait_timeout(g, d - now).unwrap_or_else(|e| e.into_inner()).0,
            None => g = QUEUED.wait(g).unwrap_or_else(|e| e.into_inner()),
        }
    }
}

#[cfg(test)]
#[path = "sync.test.rs"]
mod tests;
