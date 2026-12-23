//! Windows and messages, as user32 has them: classes, windows (HWND) with
//! the game's window procedures, a message queue per thread, timers.
//! The host's own window comes later (its events pumped in here).

use super::*;
use std::collections::VecDeque;
use std::sync::Condvar;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Default)]
pub struct Msg {
    pub hwnd: u32,
    pub msg: u32,
    pub wparam: u32,
    pub lparam: u32,
}

#[derive(Clone)]
pub struct Class {
    /// As it was registered (it's found with no case).
    pub name: String,
    pub proc_: u32,
    pub style: u32,
    pub instance: u32,
    pub extra: u32,
    pub cursor: u32,
}

#[derive(Clone)]
pub struct Window {
    pub class: String,
    pub proc_: u32,
    pub thread: u32,
    pub parent: u32,
    pub style: u32,
    pub ex_style: u32,
    pub rect: (i32, i32, i32, i32),
    pub visible: bool,
    pub user: u32,
    pub id: u32,
    pub instance: u32,
    pub extra: Vec<u32>,
    pub title: String,
}

struct Timer {
    hwnd: u32,
    id: u32,
    every: Duration,
    next: Instant,
    proc_: u32,
    thread: u32,
}

#[derive(Default)]
struct State {
    classes: HashMap<String, Class>,
    atoms: HashMap<u32, String>,
    windows: HashMap<u32, Window>,
    next_hwnd: u32,
    queues: HashMap<u32, VecDeque<Msg>>,
    timers: Vec<Timer>,
    focus: u32,
    active: u32,
    capture: u32,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
static POSTED: Condvar = Condvar::new();

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(s.get_or_insert_with(|| State { next_hwnd: 0x10010, ..Default::default() }))
}

pub fn class_name(p: u32) -> String {
    if p < 0x10000 {
        with(|s| s.atoms.get(&p).cloned()).unwrap_or_else(|| format!("#{p}"))
    } else {
        cstr(p).to_ascii_lowercase()
    }
}

pub fn register(name: String, class: Class) -> u32 {
    with(|s| {
        let atom = 0xC000 + s.atoms.len() as u32;
        s.atoms.insert(atom, name.clone());
        s.classes.insert(name, class);
        atom
    })
}

pub fn unregister(name: &str) -> bool {
    with(|s| s.classes.remove(name).is_some())
}

pub fn class(name: &str) -> Option<Class> {
    with(|s| s.classes.get(name).cloned())
}

pub fn window(h: u32) -> Option<Window> {
    with(|s| s.windows.get(&h).cloned())
}

pub fn change(h: u32, f: impl FnOnce(&mut Window)) -> bool {
    with(|s| s.windows.get_mut(&h).map(f).is_some())
}

pub fn add(w: Window) -> u32 {
    with(|s| {
        let h = s.next_hwnd;
        s.next_hwnd += 4;
        s.windows.insert(h, w);
        h
    })
}

pub fn remove(h: u32) {
    with(|s| {
        s.windows.remove(&h);
        s.timers.retain(|t| t.hwnd != h);
        if s.focus == h {
            s.focus = 0;
        }
        if s.active == h {
            s.active = 0;
        }
    });
}

pub fn windows() -> Vec<u32> {
    with(|s| {
        let mut v: Vec<u32> = s.windows.keys().copied().collect();
        v.sort();
        v
    })
}

pub fn set_focus(h: u32) -> u32 {
    with(|s| std::mem::replace(&mut s.focus, h))
}
pub fn focus() -> u32 {
    with(|s| s.focus)
}
pub fn set_active(h: u32) -> u32 {
    with(|s| std::mem::replace(&mut s.active, h))
}
pub fn active() -> u32 {
    with(|s| s.active)
}
pub fn set_capture(h: u32) -> u32 {
    with(|s| std::mem::replace(&mut s.capture, h))
}
pub fn capture() -> u32 {
    with(|s| s.capture)
}

/// Calls a window's procedure (`SendMessage` on its own thread).
pub fn send(cpu: &mut dyn Cpu, h: u32, msg: u32, wparam: u32, lparam: u32) -> u32 {
    match window(h) {
        Some(w) if w.proc_ != 0 => cpu.call(w.proc_, &[h, msg, wparam, lparam]),
        _ => 0,
    }
}

/// `SendMessage` from a handler: `c.send(hwnd, msg, wparam, lparam)`.
pub trait Send_ {
    fn send(&mut self, h: u32, msg: u32, wparam: u32, lparam: u32) -> u32;
}

impl Send_ for Call<'_> {
    fn send(&mut self, h: u32, msg: u32, wparam: u32, lparam: u32) -> u32 {
        send(self.cpu, h, msg, wparam, lparam)
    }
}

/// Posts to the queue of the window's thread (`hwnd` 0: this thread's).
pub fn post(m: Msg, thread_id: Option<u32>) -> bool {
    let t = thread_id.or_else(|| if m.hwnd == 0 { Some(thread::id()) } else { window(m.hwnd).map(|w| w.thread) });
    let Some(t) = t else { return false };
    with(|s| {
        let q = s.queues.entry(t).or_default();
        // WM_MOUSEMOVE isn't queued on Windows: one is made from where the
        // mouse is when the queue is read, so a pending one is the latest
        // position (a mouse sends hundreds a second; each handled, the game
        // falls behind and the cursor jumps).
        if m.msg == 0x200
            && let Some(old) = q.iter_mut().rev().find(|o| o.msg == 0x200 && o.hwnd == m.hwnd)
        {
            *old = m;
            return;
        }
        q.push_back(m)
    });
    POSTED.notify_all();
    true
}

pub fn set_timer(hwnd: u32, id: u32, ms: u32, proc_: u32) -> u32 {
    let every = Duration::from_millis(ms.max(10) as u64);
    with(|s| {
        // The window's thread's, whichever sets it (a mod's own thread the
        // game window's).
        let thread = s.windows.get(&hwnd).map_or_else(thread::id, |w| w.thread);
        s.timers.retain(|t| !(t.hwnd == hwnd && t.id == id));
        s.timers.push(Timer { hwnd, id, every, next: Instant::now() + every, proc_, thread });
    });
    if id == 0 { 1 } else { id }
}

pub fn kill_timer(hwnd: u32, id: u32) -> bool {
    with(|s| {
        let n = s.timers.len();
        s.timers.retain(|t| !(t.hwnd == hwnd && t.id == id));
        s.timers.len() != n
    })
}

/// The next message for this thread (and window `hwnd`, 0: any, and in
/// `min..=max`, 0..=0: any); removed if `remove`. A due timer gives
/// `WM_TIMER`. None if there's none and `wait` is false.
pub fn next(hwnd: u32, min: u32, max: u32, remove: bool, wait: bool) -> Option<Msg> {
    let me = thread::id();
    let fits = |m: &Msg| (hwnd == 0 || m.hwnd == hwnd) && ((min == 0 && max == 0) || (m.msg >= min && m.msg <= max));
    let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        let s = g.get_or_insert_with(Default::default);
        let q = s.queues.entry(me).or_default();
        if let Some(i) = q.iter().position(fits) {
            return Some(if remove { q.remove(i).unwrap() } else { q[i] });
        }
        let now = Instant::now();
        let mut soonest: Option<Instant> = None;
        for t in s.timers.iter_mut().filter(|t| t.thread == me) {
            if t.next <= now {
                let m = Msg { hwnd: t.hwnd, msg: 0x113, wparam: t.id, lparam: t.proc_ };
                if fits(&m) {
                    if remove {
                        t.next = now + t.every;
                    }
                    return Some(m);
                }
            }
            soonest = Some(soonest.map_or(t.next, |x: Instant| x.min(t.next)));
        }
        if !wait {
            return None;
        }
        let d = soonest.map(|x| x.saturating_duration_since(now)).unwrap_or(Duration::from_millis(50)).max(Duration::from_millis(1));
        g = POSTED.wait_timeout(g, d.min(Duration::from_millis(50))).unwrap_or_else(|e| e.into_inner()).0;
        drop(g);
        super::host::pump();
        g = STATE.lock().unwrap_or_else(|e| e.into_inner());
    }
}

/// Puts a message in the guest's MSG.
pub fn write_msg(at: u32, m: &Msg) {
    let t = super::host::ticks() as u32;
    let v = [m.hwnd, m.msg, m.wparam, m.lparam, t, 0, 0];
    let b: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
    unsafe { mem::write(at, &b) };
}

pub fn read_msg(at: u32) -> Msg {
    unsafe { Msg { hwnd: mem::read_u32(at), msg: mem::read_u32(at + 4), wparam: mem::read_u32(at + 8), lparam: mem::read_u32(at + 12) } }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A timer is the window's thread's, not the one's that sets it
    /// (AngelScript.dll's own thread sets the game window's).
    #[test]
    fn a_timer_is_its_windows_threads() {
        let w = Window {
            class: String::new(), proc_: 0, thread: 77, parent: 0, style: 0, ex_style: 0, rect: (0, 0, 0, 0),
            visible: false, user: 0, id: 0, instance: 0, extra: Vec::new(), title: String::new(),
        };
        let h = add(w);
        assert_eq!(set_timer(h, 1000, 100, 5), 1000);
        assert_eq!(with(|s| s.timers.iter().find(|t| t.hwnd == h).map(|t| t.thread)), Some(77));
        remove(h);
    }
}
