//! Handles and what waits on them: events, mutexes, semaphores, threads,
//! critical sections. One lock over all of them and one condition that
//! wakes the waiters when anything changes (simple; enough for one game).

use super::{fs, thread};
use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub enum Obj {
    File(Arc<Mutex<fs::File>>),
    Find(fs::Find),
    Event { manual: bool, set: bool },
    Mutex { owner: u32, count: u32 },
    Semaphore { count: u32, max: u32 },
    Thread { id: u32, resumed: bool, code: Option<u32> },
    /// An I/O completion port: completions (bytes, key, OVERLAPPED*,
    /// status: 0, or the error).
    Port(std::collections::VecDeque<(u32, u32, u32, u32)>),
    /// A handle that does nothing (stdin, a port not used yet ...).
    Other(&'static str),
}

#[derive(Default)]
struct Table {
    next: u32,
    objs: HashMap<u32, Obj>,
    names: HashMap<String, u32>,
    /// Critical sections by address: owner thread, depth.
    sections: HashMap<u32, (u32, u32)>,
    /// Handles joined to a completion port: the port, the key.
    joined: HashMap<u32, (u32, u32)>,
}

static TABLE: Mutex<Option<Table>> = Mutex::new(None);
static CHANGED: Condvar = Condvar::new();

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
    with(|t| t.objs.remove(&h).is_some())
}

pub fn file(h: u32) -> Option<Arc<Mutex<fs::File>>> {
    with(|t| match t.objs.get(&h) {
        Some(Obj::File(f)) => Some(f.clone()),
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

/// `WaitForMultipleObjects`: `WAIT_OBJECT_0 + i`, `WAIT_TIMEOUT`.
pub fn wait(handles: &[u32], all: bool, timeout_ms: u32) -> u32 {
    let me = thread::id();
    let deadline = (timeout_ms != 0xFFFF_FFFF).then(|| Instant::now() + Duration::from_millis(timeout_ms as u64));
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
            Some(d) if now >= d => return WAIT_TIMEOUT,
            Some(d) => g = CHANGED.wait_timeout(g, d - now).unwrap_or_else(|e| e.into_inner()).0,
            None => g = CHANGED.wait(g).unwrap_or_else(|e| e.into_inner()),
        }
    }
}

/// `EnterCriticalSection` (`try_only`: `TryEnterCriticalSection`).
pub fn enter(cs: u32, try_only: bool) -> bool {
    let me = thread::id();
    let mut g = table();
    loop {
        let t = g.get_or_insert_with(Default::default);
        let s = t.sections.entry(cs).or_insert((0, 0));
        if s.0 == 0 || s.0 == me {
            *s = (me, s.1 + 1);
            return true;
        }
        if try_only {
            return false;
        }
        g = CHANGED.wait(g).unwrap_or_else(|e| e.into_inner());
    }
}

pub fn leave(cs: u32) {
    with(|t| {
        if let Some(s) = t.sections.get_mut(&cs) {
            s.1 = s.1.saturating_sub(1);
            if s.1 == 0 {
                s.0 = 0;
            }
        }
    });
    CHANGED.notify_all();
}

pub fn delete_section(cs: u32) {
    with(|t| t.sections.remove(&cs));
}

/// `CreateIoCompletionPort` of a handle: joined to `port` with `key`.
pub fn join(handle: u32, port: u32, key: u32) {
    with(|t| t.joined.insert(handle, (port, key)));
}

/// `PostQueuedCompletionStatus`.
pub fn port_post(h: u32, item: (u32, u32, u32)) -> bool {
    change(h, |o| match o {
        Obj::Port(q) => {
            q.push_back((item.0, item.1, item.2, 0));
            true
        }
        _ => false,
    })
}

/// An overlapped operation on `handle` done: the OVERLAPPED's status and
/// bytes set, its event set, the completion queued on the handle's port
/// (unless the event's low bit says not to), as Windows does.
pub fn complete(handle: u32, bytes: u32, ov: u32, status: u32) {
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
    change(port, |o| match o {
        Obj::Port(q) => {
            q.push_back((bytes, key, ov, status));
            true
        }
        _ => false,
    });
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
            Some(d) => g = CHANGED.wait_timeout(g, d - now).unwrap_or_else(|e| e.into_inner()).0,
            None => g = CHANGED.wait(g).unwrap_or_else(|e| e.into_inner()),
        }
    }
}
