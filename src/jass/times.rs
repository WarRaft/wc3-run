//! Where the scripts' time goes (`WC3RUN_SCRIPTS=1`), every [`EVERY`]
//! logged: the functions the game runs (triggers' conditions and actions,
//! timers', groups' callbacks), the natives, and which of the natives each
//! function pays for. A run's own time is without its natives, a native's
//! without the script it runs again (`ForGroup`'s callback: its own run).
//! `=2`: each function's statements too, the called ones apart (counting
//! them slows the VM: its times then aren't the game's).

use jass_vm::vm::{Program, Thread, Vm};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_secs(20);
/// How many lines of each table.
const LINES: usize = 40;

pub fn level() -> u8 {
    static LEVEL: OnceLock<u8> = OnceLock::new();
    *LEVEL.get_or_init(|| std::env::var("WC3RUN_SCRIPTS").ok().and_then(|v| v.parse().ok()).unwrap_or(0))
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum What {
    /// A function the game runs.
    Run(u32),
    Native(u32),
}

#[derive(Clone, Copy, Default)]
struct Sum {
    calls: u64,
    own: Duration,
    /// With what it calls.
    all: Duration,
}

struct Open {
    what: What,
    began: Instant,
    /// What was called from it took.
    inside: Duration,
}

struct Times {
    program: *const Program,
    since: Instant,
    open: Vec<Open>,
    sums: HashMap<What, Sum>,
    /// (the function run, its native).
    pairs: HashMap<(u32, u32), Sum>,
    statements: HashMap<u32, u64>,
}

thread_local! {
    static TIMES: RefCell<Option<Times>> = const { RefCell::new(None) };
}

/// `what` begun, till the guard goes. None with `WC3RUN_SCRIPTS` unset.
pub fn begin<'a>(vm: &'a Vm, what: What) -> Option<Guard<'a>> {
    if level() == 0 {
        return None;
    }
    TIMES.with(|t| {
        let mut t = t.borrow_mut();
        let program = &*vm.program as *const Program;
        // Another VM's (an AI's) inside or beside the map's: not mixed.
        if t.as_ref().is_some_and(|t| t.program != program && !t.open.is_empty()) {
            return None;
        }
        if t.as_ref().is_none_or(|t| t.program != program) {
            *t = Some(Times { program, since: Instant::now(), open: Vec::new(), sums: HashMap::new(), pairs: HashMap::new(), statements: HashMap::new() });
        }
        t.as_mut().unwrap().open.push(Open { what, began: Instant::now(), inside: Duration::ZERO });
        Some(Guard(vm))
    })
}

pub struct Guard<'a>(&'a Vm);

impl Drop for Guard<'_> {
    fn drop(&mut self) {
        TIMES.with(|t| {
            let mut t = t.borrow_mut();
            let Some(t) = t.as_mut() else { return };
            let Some(o) = t.open.pop() else { return };
            let all = o.began.elapsed();
            let own = all.saturating_sub(o.inside);
            let add = |s: &mut Sum| {
                s.calls += 1;
                s.own += own;
                s.all += all;
            };
            add(t.sums.entry(o.what).or_default());
            if let Some(up) = t.open.last_mut() {
                up.inside += all;
                if let (What::Run(f), What::Native(n)) = (up.what, o.what) {
                    add(t.pairs.entry((f, n)).or_default());
                }
            } else if t.since.elapsed() >= EVERY {
                t.say(&self.0.program);
                *t = Times { program: t.program, since: Instant::now(), open: Vec::new(), sums: HashMap::new(), pairs: HashMap::new(), statements: HashMap::new() };
            }
        });
    }
}

/// A statement of `t` about to run (`=2`).
pub fn statement(t: &Thread) {
    if let Some(f) = t.running() {
        TIMES.with(|t| {
            if let Some(t) = t.borrow_mut().as_mut() {
                *t.statements.entry(f).or_default() += 1;
            }
        });
    }
}

impl Times {
    fn say(&self, program: &Program) {
        let wall = self.since.elapsed().as_secs_f64();
        let share = |d: Duration| 100.0 * d.as_secs_f64() / wall;
        let function = |f: u32| program.functions[f as usize].name.as_str();
        let native = |n: u32| program.natives[n as usize].name.as_str();
        let (mut runs, mut natives) = (Vec::new(), Vec::new());
        for (&w, &s) in &self.sums {
            match w {
                What::Run(f) => runs.push((function(f), s)),
                What::Native(n) => natives.push((native(n), s)),
            }
        }
        let own = |v: &[(&str, Sum)]| v.iter().map(|(_, s)| s.own).sum::<Duration>();
        let calls = |v: &[(&str, Sum)]| v.iter().map(|(_, s)| s.calls).sum::<u64>();
        let mut out = format!(
            "scripts, {wall:.0} s: {:.2}% of the time: the VM {:.2}% ({} runs), natives {:.2}% ({} calls)",
            share(own(&runs) + own(&natives)), share(own(&runs)), calls(&runs), share(own(&natives)), calls(&natives)
        );
        // (By the time, then the name: the same order each time.)
        runs.sort_by(|a, b| b.1.all.cmp(&a.1.all).then(a.0.cmp(b.0)));
        natives.sort_by(|a, b| b.1.own.cmp(&a.1.own).then(a.0.cmp(b.0)));
        out += "\n  a run: with all %, the VM's own %, runs, us a run";
        for (name, s) in runs.iter().take(LINES) {
            out += &format!("\n  {:6.3} {:6.3} {:8} {:8.1} {name}", share(s.all), share(s.own), s.calls, s.all.as_secs_f64() * 1e6 / s.calls as f64);
        }
        out += "\n  a native: its own %, calls, us a call";
        for (name, s) in natives.iter().take(LINES) {
            out += &format!("\n  {:6.3} {:8} {:8.2} {name}", share(s.own), s.calls, s.own.as_secs_f64() * 1e6 / s.calls as f64);
        }
        let mut pairs: Vec<_> = self.pairs.iter().map(|(&(f, n), &s)| (function(f), native(n), s)).collect();
        pairs.sort_by(|a, b| b.2.own.cmp(&a.2.own).then((a.0, a.1).cmp(&(b.0, b.1))));
        out += "\n  a run's native: its own %, calls";
        for (f, n, s) in pairs.iter().take(LINES) {
            out += &format!("\n  {:6.3} {:8} {f}: {n}", share(s.own), s.calls);
        }
        if !self.statements.is_empty() {
            let all: u64 = self.statements.values().sum();
            let mut st: Vec<_> = self.statements.iter().map(|(&f, &n)| (function(f), n)).collect();
            st.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
            out += &format!("\n  statements, {all}: a function's %, how many");
            for (f, n) in st.iter().take(LINES) {
                out += &format!("\n  {:6.2} {n:9} {f}", 100.0 * *n as f64 / all as f64);
            }
        }
        log::info!("{out}");
    }
}
