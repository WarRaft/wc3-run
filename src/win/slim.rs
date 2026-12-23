//! kernel32's slim locks (SRW), condition variables, interlocked lists, and
//! the later ways to make a section or a semaphore: what `std::mutex` and
//! the C runtime of a mod's DLL stand on.
//!
//! A slim lock is one word of the guest's, 0 when free, with nothing told
//! when it is made or gone: its state is kept in that word (so memory
//! reused is a free lock again), its sleepers wait where a critical
//! section's do (`sync::parking`, by address).

use super::nls::wstr;
use super::sync::{self, CsField, Obj, parking};
use super::*;
use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};

/// Held by one alone.
const ALONE: u32 = 1;
/// Someone sleeps on it (or did).
const ASLEEP: u32 = 1 << 31;
/// A reader's; as many as there are.
const READER: u32 = 2;

fn word(at: u32) -> CsField {
    CsField::at(at as usize)
}

/// Takes the lock if it can be now.
fn try_lock(at: u32, shared: bool) -> bool {
    let w = word(at);
    let mut v = w.load(SeqCst);
    loop {
        let free = if shared { v & ALONE == 0 } else { v & !ASLEEP == 0 };
        if !free {
            return false;
        }
        match w.compare_exchange(v, v + if shared { READER } else { ALONE }, SeqCst, SeqCst) {
            Ok(_) => return true,
            Err(now) => v = now,
        }
    }
}

fn lock(at: u32, shared: bool) {
    if try_lock(at, shared) {
        return;
    }
    let started = Instant::now();
    let mut told = false;
    let p = parking(at);
    let mut g = p.0.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        if try_lock(at, shared) {
            return;
        }
        // Said that one sleeps while it's still held, under the parking
        // lock: who frees it sees that, and wakes it only after it waits.
        let w = word(at);
        let v = w.load(SeqCst);
        if v & !ASLEEP == 0 || w.compare_exchange(v, v | ASLEEP, SeqCst, SeqCst).is_err() {
            continue;
        }
        g = p.1.wait_timeout(g, Duration::from_secs(1)).unwrap_or_else(|e| e.into_inner()).0;
        if !told && started.elapsed() > Duration::from_secs(5) {
            told = true;
            log::warn!("thread {:#x} has waited 5 s for the slim lock {at:#x} ({:#x})", thread::id(), word(at).load(SeqCst));
        }
    }
}

fn unlock(at: u32, shared: bool) {
    let w = word(at);
    let mut v = w.load(SeqCst);
    loop {
        let left = (v & !ASLEEP).saturating_sub(if shared { READER } else { ALONE });
        // Its last holder gone, the sleepers all woken: the word is 0.
        let to = if left == 0 { 0 } else { left | v & ASLEEP };
        match w.compare_exchange(v, to, SeqCst, SeqCst) {
            Ok(_) => {
                if to == 0 && v & ASLEEP != 0 {
                    let p = parking(at);
                    let _g = p.0.lock().unwrap_or_else(|e| e.into_inner());
                    p.1.notify_all();
                }
                return;
            }
            Err(now) => v = now,
        }
    }
}

/// Sleeps on a condition variable (its word counts the wakes), `leave` done
/// once a wake can no longer be missed; false when `ms` passed.
fn sleep(cv: u32, ms: u32, leave: impl FnOnce()) -> bool {
    let deadline = (ms != u32::MAX).then(|| Instant::now() + Duration::from_millis(ms as u64));
    let p = parking(cv);
    let mut g = p.0.lock().unwrap_or_else(|e| e.into_inner());
    let was = word(cv).load(SeqCst);
    leave();
    while word(cv).load(SeqCst) == was {
        g = match deadline {
            None => p.1.wait(g).unwrap_or_else(|e| e.into_inner()),
            Some(d) => {
                let left = d.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return false;
                }
                p.1.wait_timeout(g, left).unwrap_or_else(|e| e.into_inner()).0
            }
        };
    }
    true
}

fn wake(cv: u32, all: bool) {
    let p = parking(cv);
    let _g = p.0.lock().unwrap_or_else(|e| e.into_inner());
    word(cv).fetch_add(1, SeqCst);
    if all { p.1.notify_all() } else { p.1.notify_one() }
}

fn slept(woken: bool) -> u64 {
    if !woken {
        set_last_error(1460); // ERROR_TIMEOUT
    }
    woken as u64
}

/// The interlocked lists' lock: every one of their operations is ours.
static LISTS: Mutex<()> = Mutex::new(());

/// A list's header changed under the lock (first entry, depth, count of
/// changes): `f` gives the first entry and the depth from those before,
/// and what to answer.
fn list(at: u32, f: impl FnOnce(u32, u16) -> (u32, u16, u32)) -> u64 {
    let _g = LISTS.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let (first, depth, changes) = (mem::read_u32(at), mem::read_u16(at + 4), mem::read_u16(at + 6));
        let (first, depth, answer) = f(first, depth);
        mem::write_u32(at, first);
        mem::write_u32(at + 4, depth as u32 | (changes.wrapping_add(1) as u32) << 16);
        answer as u64
    }
}

/// A semaphore made, or the one of that name.
fn semaphore(name: String, count: u32, max: u32) -> u64 {
    if max as i32 <= 0 || count > max {
        set_last_error(87);
        return 0;
    }
    if let Some(h) = (!name.is_empty()).then(|| sync::named(&name)).flatten() {
        set_last_error(ERROR_ALREADY_EXISTS);
        return h as u64;
    }
    set_last_error(0);
    sync::add_named(&name, Obj::Semaphore { count, max }) as u64
}

pub fn get(name: &str) -> Imp {
    match name {
        "InitializeSRWLock" | "InitializeConditionVariable" => stdcall(1, |c| {
            word(c.arg(0)).store(0, SeqCst);
            0
        }),
        "AcquireSRWLockExclusive" | "AcquireSRWLockShared" => {
            let shared = name.ends_with("Shared");
            stdcall(1, move |c| {
                lock(c.arg(0), shared);
                0
            })
        }
        "TryAcquireSRWLockExclusive" | "TryAcquireSRWLockShared" => {
            let shared = name.ends_with("Shared");
            stdcall(1, move |c| try_lock(c.arg(0), shared) as u64)
        }
        "ReleaseSRWLockExclusive" | "ReleaseSRWLockShared" => {
            let shared = name.ends_with("Shared");
            stdcall(1, move |c| {
                unlock(c.arg(0), shared);
                0
            })
        }
        // (variable, lock, milliseconds, 1: the lock held as a reader's)
        "SleepConditionVariableSRW" => stdcall(4, |c| {
            let (at, shared) = (c.arg(1), c.arg(3) & 1 != 0);
            let woken = sleep(c.arg(0), c.arg(2), || unlock(at, shared));
            lock(at, shared);
            slept(woken)
        }),
        "SleepConditionVariableCS" => stdcall(3, |c| {
            let cs = c.arg(1);
            let woken = sleep(c.arg(0), c.arg(2), || sync::leave(cs));
            sync::enter(cs, false);
            slept(woken)
        }),
        "WakeConditionVariable" | "WakeAllConditionVariable" => {
            let all = name == "WakeAllConditionVariable";
            stdcall(1, move |c| {
                wake(c.arg(0), all);
                0
            })
        }
        // (section, spins, flags)
        "InitializeCriticalSectionEx" => stdcall(3, |c| {
            sync::init_section(c.arg(0), c.arg(1) & 0x00FF_FFFF);
            1
        }),
        "CreateSemaphoreA" => stdcall(4, |c| semaphore(cstr(c.arg(3)), c.arg(1), c.arg(2))),
        "CreateSemaphoreW" => stdcall(4, |c| semaphore(wstr(c.arg(3)), c.arg(1), c.arg(2))),
        "InitializeSListHead" => stdcall(1, |c| {
            unsafe { mem::write(c.arg(0), &[0; 8]) };
            0
        }),
        "InterlockedPushEntrySList" => stdcall(2, |c| {
            let entry = c.arg(1);
            list(c.arg(0), |first, depth| {
                unsafe { mem::write_u32(entry, first) };
                (entry, depth.wrapping_add(1), first)
            })
        }),
        "InterlockedPopEntrySList" => stdcall(1, |c| {
            list(c.arg(0), |first, depth| match first {
                0 => (0, 0, 0),
                e => (unsafe { mem::read_u32(e) }, depth.wrapping_sub(1), e),
            })
        }),
        "InterlockedFlushSList" => stdcall(1, |c| list(c.arg(0), |first, _| (0, 0, first))),
        "QueryDepthSList" => stdcall(1, |c| unsafe { mem::read_u16(c.arg(0) + 4) } as u64),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A word of the guest's, for a test's threads.
    fn words() -> u32 {
        mem::map(0, 0x1000, false).unwrap()
    }

    #[test]
    fn one_writer_or_readers() {
        let at = words();
        assert!(try_lock(at, true) && try_lock(at, true));
        assert!(!try_lock(at, false));
        unlock(at, true);
        unlock(at, true);
        assert!(try_lock(at, false));
        assert!(!try_lock(at, true) && !try_lock(at, false));
        unlock(at, false);
        assert_eq!(unsafe { mem::read_u32(at) }, 0);
    }

    #[test]
    fn writers_and_readers_of_a_count() {
        let at = words();
        let threads: Vec<_> = (0..8)
            .map(|i| {
                std::thread::spawn(move || {
                    for _ in 0..5_000 {
                        // Two words kept the same by the writers: a reader
                        // sees them so.
                        let shared = i % 2 == 0;
                        lock(at, shared);
                        let (p, q) = ((at + 8) as usize as *mut u32, (at + 12) as usize as *mut u32);
                        unsafe {
                            if shared {
                                assert_eq!(p.read_volatile(), q.read_volatile());
                            } else {
                                p.write_volatile(p.read_volatile() + 1);
                                q.write_volatile(q.read_volatile() + 1);
                            }
                        }
                        unlock(at, shared);
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        assert_eq!(unsafe { (mem::read_u32(at + 8), mem::read_u32(at)) }, (20_000, 0));
    }

    #[test]
    fn a_condition_wakes_and_times_out() {
        let at = words();
        let (cv, srw, full) = (at, at + 4, at + 8);
        lock(srw, false);
        assert!(!sleep(cv, 20, || unlock(srw, false)));
        // A hand to hand of 2000: every wake counts.
        let other = std::thread::spawn(move || {
            for i in 0..2000 {
                lock(srw, false);
                while unsafe { (full as usize as *const u32).read_volatile() } != 1 {
                    assert!(sleep(cv, 10_000, || unlock(srw, false)), "lost at {i}");
                    lock(srw, false);
                }
                unsafe { (full as usize as *mut u32).write_volatile(0) };
                unlock(srw, false);
                wake(cv, true);
            }
        });
        for i in 0..2000 {
            lock(srw, false);
            while unsafe { (full as usize as *const u32).read_volatile() } != 0 {
                assert!(sleep(cv, 10_000, || unlock(srw, false)), "lost at {i}");
                lock(srw, false);
            }
            unsafe { (full as usize as *mut u32).write_volatile(1) };
            unlock(srw, false);
            wake(cv, true);
        }
        other.join().unwrap();
    }
}
