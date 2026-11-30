//! winmm: time, and the multimedia timers Miles runs its service on. No
//! wave devices yet (sound comes later).

use super::*;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
static NEXT_TIMER: AtomicU32 = AtomicU32::new(1);
static TIMERS: Mutex<Option<HashMap<u32, Arc<AtomicBool>>>> = Mutex::new(None);

fn now_ms() -> u64 {
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

pub fn get(name: &str) -> Imp {
    match name {
        "timeGetTime" => stdcall(0, |_| now_ms() as u32 as u64),
        "timeBeginPeriod" | "timeEndPeriod" => stdcall(1, |_| 0),
        "timeGetDevCaps" => stdcall(2, |c| {
            unsafe {
                mem::write_u32(c.arg(0), 1);
                mem::write_u32(c.arg(0) + 4, 1_000_000);
            }
            0
        }),
        // timeSetEvent(delay, resolution, callback, user, flags): the
        // callback (id, msg, user, 0, 0) on a guest thread of its own.
        "timeSetEvent" => stdcall(5, |c| {
            let (delay, cb, user, periodic) = (c.arg(0).max(1), c.arg(2), c.arg(3), c.arg(4) & 1 != 0);
            if c.arg(4) & 0x10 != 0 {
                log::warn!("timeSetEvent: an event, not a callback (not done)");
                return 0;
            }
            let id = NEXT_TIMER.fetch_add(1, Ordering::Relaxed);
            let stop = Arc::new(AtomicBool::new(false));
            TIMERS.lock().unwrap().get_or_insert_default().insert(id, stop.clone());
            let r = thread::host(format!("timer {id}"), move |cpu| {
                let step = Duration::from_millis(delay as u64);
                let mut next = Instant::now() + step;
                loop {
                    let now = Instant::now();
                    if next > now {
                        std::thread::sleep(next - now);
                    }
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    cpu.call(cb, &[id, 0, user, 0, 0]);
                    if !periodic {
                        break;
                    }
                    next += step;
                }
            });
            if r.is_err() { 0 } else { id as u64 }
        }),
        "timeKillEvent" => stdcall(1, |c| {
            match TIMERS.lock().unwrap().get_or_insert_default().remove(&c.arg(0)) {
                Some(s) => {
                    s.store(true, Ordering::Relaxed);
                    0
                }
                None => 97,
            }
        }),
        "waveOutGetNumDevs" | "waveInGetNumDevs" | "midiOutGetNumDevs" | "mixerGetNumDevs" => stdcall(0, |_| 0),
        // MMSYSERR_NODRIVER
        "waveOutOpen" => stdcall(6, |_| 6),
        "waveOutGetDevCapsA" => stdcall(3, |_| 6),
        _ => None,
    }
}
