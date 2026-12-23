//! The guest's exceptions (`win::seh`), thrown and caught by a DLL of its
//! own (`tests/seh/seh.c`: frames as MSVC's runtime has them, by hand).
//! Every test once more with the interpreter only (`WC3RUN_JIT=0`), and
//! those that end the process in a process of their own.

use std::cell::Cell;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard};
use wc3_run::cpu::{self, Cpu};
use wc3_run::{loader, mem, win};

/// The DLL's notes are one for all: a test at a time.
static ONE: Mutex<()> = Mutex::new(());
/// Held by a function of ours while it calls the guest: let go, and not
/// left poisoned to the next, when an exception goes past it.
static HELD: Mutex<u32> = Mutex::new(0);
static ENTERED: AtomicU32 = AtomicU32::new(0);
static DROPPED: AtomicU32 = AtomicU32::new(0);

thread_local! {
    /// The host's stack at `HostMark`: the highest and the lowest.
    static STACK: Cell<(usize, usize)> = const { Cell::new((0, usize::MAX)) };
}

struct Counted;

impl Drop for Counted {
    fn drop(&mut self) {
        DROPPED.fetch_add(1, Ordering::Relaxed);
    }
}

fn host(dll: &str, name: &str) -> win::Imp {
    match (dll, name) {
        ("sehhost", "HostCall") => win::stdcall(2, |c| {
            ENTERED.fetch_add(1, Ordering::Relaxed);
            let _counted = Counted;
            let (f, a) = (c.arg(0), c.arg(1));
            c.cpu.reserve(64);
            let r = c.cpu.call(f, &[a]);
            c.cpu.release();
            r as u64
        }),
        ("sehhost", "HostMark") => win::stdcall(0, |_| {
            let here = 0u8;
            let at = std::hint::black_box(&here) as *const u8 as usize;
            STACK.with(|s| s.set((s.get().0.max(at), s.get().1.min(at))));
            0
        }),
        _ => None,
    }
}

struct Guest {
    cpu: cpu::Backend,
    dll: u32,
}

impl Guest {
    /// This thread made a guest's, the DLL loaded.
    fn new() -> Guest {
        win::provide(host);
        let mut cpu = cpu::new().unwrap();
        win::thread::main_thread(&mut cpu).unwrap();
        loader::add_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/seh"));
        let dll = loader::load(&mut cpu, "seh.dll", false).unwrap().expect("tests/seh/seh.dll");
        Guest { cpu, dll }
    }

    fn at(&self, name: &str) -> u32 {
        loader::export(self.dll, name).unwrap_or_else(|| panic!("seh.dll has no {name}"))
    }

    fn run(&mut self, name: &str, args: &[u32]) -> u32 {
        let f = self.at(name);
        unsafe { mem::write_u32(self.at("notes"), 0) };
        let r = self.cpu.call(f, args);
        let teb = win::thread::teb();
        assert_eq!(unsafe { mem::read_u32(teb) }, u32::MAX, "{name}: frames left on the chain");
        r
    }

    /// What the handlers noted: who, the record's flags.
    fn notes(&self) -> Vec<(u32, u32)> {
        let n = unsafe { mem::read_u32(self.at("notes")) };
        (0..n).map(|i| unsafe { mem::read_u32(self.at("noted") + 4 * i) }).map(|v| (v >> 16, v & 0xFFFF)).collect()
    }
}

fn guest() -> (MutexGuard<'static, ()>, Guest) {
    let g = ONE.lock().unwrap_or_else(|e| e.into_inner());
    (g, Guest::new())
}

#[test]
fn continued() {
    let (_one, mut g) = guest();
    // EAX as the handler set it, of the context's EBX and a parameter; the
    // other registers, DF and the x87 as they were.
    for _ in 0..200 {
        assert_eq!(g.run("t_continue", &[0]), 0x107);
        assert_eq!(g.notes(), [(1, 0)]);
    }
}

#[test]
fn searched_and_unwound_in_order() {
    let (_one, mut g) = guest();
    assert_eq!(g.run("t_nested", &[0]), 0xE000_0001);
    assert_eq!(g.notes(), [(1, 0), (2, 0), (3, 0), (1, 2), (2, 2)]);
}

#[test]
fn thrown_in_a_catch() {
    let (_one, mut g) = guest();
    assert_eq!(g.run("t_throw_in_catch", &[0]), 0xE000_0051);
    // Frame 2 catches; in its catch one thrown and caught (9), then one
    // past it: 2 asked again (as nested: its handler hasn't returned), 3
    // catches it.
    assert_eq!(g.notes(), [(2, 0), (9, 0), (0, 0x50), (0x102, 0x10), (3, 0), (0x102, 2)]);
}

#[test]
fn thrown_in_a_search() {
    let (_one, mut g) = guest();
    // 2 raises another when asked: 2 asked of that one (nested), 3 catches.
    assert_eq!(g.run("t_throw_in_search", &[0]), 0xE000_0002);
    assert_eq!(g.notes(), [(2, 0), (2, 0x10), (3, 0), (2, 2)]);
}

#[test]
fn unwinds_that_meet() {
    let (_one, mut g) = guest();
    // 2 catches, 1 is unwound and unwinds on to 3 itself: not asked again.
    assert_eq!(g.run("t_collided", &[0]), 0x77);
    assert_eq!(g.notes(), [(1, 0), (2, 0), (1, 2), (2, 2)]);
}

#[test]
fn wrong_answers() {
    let (_one, mut g) = guest();
    // 42 answered: STATUS_INVALID_DISPOSITION raised, not to be continued;
    // continued all the same: STATUS_NONCONTINUABLE_EXCEPTION, and so on
    // till there's no room (not run here: `ends`).
    let (code, said) = ended("wrong");
    assert_eq!(code, Some(4), "{said}");
    assert!(said.contains("0xc0000025") && said.contains("no room"), "{said}");
    let _ = &mut g;
}

#[test]
fn many_throws() {
    let (_one, mut g) = guest();
    // Raised here, past a function of ours, past two; caught with
    // RtlUnwind or (16) without; and bad reads.
    for how in [0, 1, 2, 3, 16, 17, 18] {
        STACK.set((0, usize::MAX));
        let (entered, dropped) = (ENTERED.load(Ordering::Relaxed), DROPPED.load(Ordering::Relaxed));
        assert_eq!(g.run("t_loop", &[20000, how]), 20000, "how {how}");
        let (high, low) = STACK.get();
        assert!(high - low < 64 << 10, "how {how}: the host's stack grew {} bytes", high - low);
        let n = ENTERED.load(Ordering::Relaxed) - entered;
        assert_eq!(n, 20000 * (how & 15) * u32::from(how & 15 < 3), "how {how}");
        assert_eq!(DROPPED.load(Ordering::Relaxed) - dropped, n, "how {how}: ours left without its values dropped");
    }
}

#[test]
fn past_ours_and_back() {
    let (_one, mut g) = guest();
    for _ in 0..200 {
        assert_eq!(g.run("t_returns", &[0]), 0xE000_0010);
        assert_eq!(g.run("t_returns_through", &[0]), 0xE000_0011);
        assert_eq!(g.run("t_longjmp", &[0]), 0x1234);
        assert_eq!(g.notes(), [(1, 2), (0, 0x1234)]);
    }
}

#[test]
fn a_lock_of_ours_is_let_go() {
    let (_one, mut g) = guest();
    let f = g.at("t_loop");
    let raises = g.cpu.thunk(0, std::sync::Arc::new(move |c| {
        let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
        *held += 1;
        c.cpu.call(f, &[1, 0]) as u64
    })).unwrap();
    assert_eq!(g.cpu.call(raises, &[]), 1);
    assert!(HELD.try_lock().is_ok());
}

#[test]
fn two_threads() {
    let (_one, g) = guest();
    let f = g.at("t_loop");
    let (tx, rx) = std::sync::mpsc::channel();
    for how in [0u32, 2] {
        let tx = tx.clone();
        win::thread::host(format!("throws {how}"), move |cpu| tx.send(cpu.call(f, &[50000, how])).unwrap()).unwrap();
    }
    for _ in 0..2 {
        assert_eq!(rx.recv_timeout(std::time::Duration::from_secs(120)), Ok(50000));
    }
}

#[test]
fn faults() {
    let (_one, mut g) = guest();
    const AV: u32 = 0xC000_0005;
    let bad = 0x40;
    // Each fault's code, parameters, and EAX when it's mended and done.
    // At the fault EAX is 0x11, EBX 0x31, ECX 3; after: EAX + 0x11 + EBX.
    let cases: [(&str, u32, &[u32], Option<u32>); 9] = [
        ("read", AV, &[0, bad + 8], Some(0x1000)),
        ("write", AV, &[1, bad + 8], Some(0x11)),
        ("fpu", AV, &[0, bad + 16], Some(5)),
        ("movs", AV, &[1, bad], Some(0)),
        ("divide", 0xC000_0094, &[], Some(0x11 / 2)),
        ("overflow", 0xC000_0095, &[], Some(0x11 / 2)),
        ("illegal", 0xC000_001D, &[], Some(0x11)),
        ("int3", 0x8000_0003, &[0], Some(0x11)),
        ("call", AV, &[0, bad], None),
    ];
    // Enough times to be compiled (made on other threads: a while).
    let start = std::time::Instant::now();
    let mut n = 0;
    while n < 300 || start.elapsed().as_millis() < 1500 {
        for (k, &(name, code, params, done)) in cases.iter().enumerate() {
            for mend in [0, 1] {
                if mend == 1 && done.is_none() {
                    continue;
                }
                let r = g.run("t_fault", &[k as u32, bad, mend]);
                let told: Vec<u32> = (0..8).map(|i| unsafe { mem::read_u32(g.at("fault") + 4 * i) }).collect();
                assert_eq!((told[0], told[1]), (code, params.len() as u32), "{name} (run {n})");
                assert_eq!(&told[2..2 + params.len()], params, "{name} (run {n})");
                assert_eq!(told[4..], [0, 0x11, 0x31, 3], "{name} (run {n}): the registers");
                let want = if mend == 1 { done.unwrap() + 0x11 + 0x31 } else { code };
                assert_eq!(r, want, "{name} mended {mend} (run {n})");
            }
        }
        n += 1;
    }
}

#[test]
fn the_filter() {
    let (_one, mut g) = guest();
    assert_eq!(g.run("t_filter", &[0]), 1);
}

#[test]
fn past_the_games_frames() {
    let (_one, mut g) = guest();
    // Its destructors, the last made first, with their frame's EBP.
    assert_eq!(g.run("t_game_frame", &[0]), 0xE000_0010);
    assert_eq!(g.notes(), [(3, 0), (2, 0xBEEF), (0, 0xBEEF)]);
}

/// `ends` run in a process of its own: its exit code (none: a signal) and
/// what it said.
fn ended(how: &str) -> (Option<i32>, String) {
    let o = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "ends", "--nocapture", "--test-threads=1"]).env("SEH_ENDS", how).output().unwrap();
    (o.status.code(), String::from_utf8_lossy(&o.stderr).into_owned())
}

/// What ends the process (nothing unless `ended` asks).
#[test]
fn ends() {
    let Ok(how) = std::env::var("SEH_ENDS") else { return };
    if how == "game" {
        // No module but the game's: a bad read by code of no module's.
        let mut cpu = cpu::new().unwrap();
        wc3_run::crash::install();
        win::thread::main_thread(&mut cpu).unwrap();
        let code = mem::map(0, 0x1000, true).unwrap();
        unsafe { mem::write(code, &[0xA1, 0x40, 0, 0, 0, 0xC3]) };
        cpu.call(code, &[]);
        return;
    }
    wc3_run::crash::install();
    let mut g = Guest::new();
    match how.as_str() {
        "wrong" => g.run("t_wrong", &[0]),
        "throw" => g.run("t_unhandled", &[0]),
        "fault" => g.run("t_unhandled", &[1]),
        _ => panic!("{how}"),
    };
}

#[test]
fn nobodys() {
    let (code, said) = ended("throw");
    assert_eq!(code, Some(4), "{said}");
    assert!(said.contains(r#"exception 0xe06d7363 (a C++ exception, std::runtime_error: "out of luck") at seh.dll+0x"#), "{said}");
    let (code, said) = ended("fault");
    assert_eq!(code, Some(4), "{said}");
    assert!(said.contains("exception 0xc0000005 (an access violation reading 0x8) at seh.dll+0x"), "{said}");
    assert!(said.contains("eax 00000011 ebx 00000031 ecx 00000003"), "{said}");
    // The game alone: the host's fault, told of as ever.
    let (code, said) = ended("game");
    assert_ne!(code, Some(0), "{said}");
    assert!(said.contains("reading or writing 0x40") && said.contains("the emulated guest at"), "{said}");
}

/// The rest without compiled code.
#[test]
fn interpreted() {
    if std::env::var_os("WC3RUN_JIT").is_some() || std::env::var_os("SEH_ENDS").is_some() {
        return;
    }
    let o = std::process::Command::new(std::env::current_exe().unwrap()).env("WC3RUN_JIT", "0").output().unwrap();
    assert!(o.status.success(), "{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
}
