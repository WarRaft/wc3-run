//! The textures' JPEG pictures (`jpeg.rs`) decoded on threads of ours, the
//! game going on: a map's loading decoded thousands on its only one, a
//! fifth of the time.
//!
//! Game.dll makes a BLP's texture by a function of the texture's
//! (`BlpTexture_Level`, +0x4df3a0, fastcall: ECX what for, EDX the width;
//! the height, the level, the texture, where a row's bytes go, where the
//! pixels'; pops 0x14), its uploading's (`GxD3d_Upload`) each time:
//!
//! - 0: the file's levels read (`ijlRead` each) into a buffer: here each
//!   JPEG only kept;
//! - 1: a level's pixels, asked just before the device's level is locked
//!   and they are copied there: here the lock ([`place`]) gives the
//!   picture its place (the copy has nothing in it yet);
//! - 2: the buffer freed: the pictures go to the threads.
//!
//! Whoever needs a level's pixels ([`Level::mem`]: drawing, a lock) waits
//! for its picture, or decodes it if no thread has taken it. A texture of
//! 16 bits is made from the pixels at once: decoded then as before. One
//! that's broken is black (the game's: all its texture's levels).
//!
//! `WC3RUN_PICTURES=0`: each decoded where it's asked for.
//!
//! [`Level::mem`]: crate::win::d3d8::res::Level::mem

use crate::cpu::{Call, Cpu};
use crate::{hook, loader, mem};
use std::cell::RefCell;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock, mpsc};

const LEVEL: u32 = 0x6F4D_F3A0;
const POPS: u32 = 0x14;
const A8R8G8B8: u32 = 21;

pub struct Picture {
    jpeg: Vec<u8>,
    w: u32,
    h: u32,
    to: AtomicU32,
    done: OnceLock<()>,
}

impl Picture {
    /// Its pixels are in their place: decoded here, or waited for.
    pub fn wait(&self) {
        self.done.get_or_init(|| {
            // SAFETY: the place is this picture's until it's done: the
            // buffer's (`place`, at once) or a level's, freed after a wait.
            let out = unsafe { std::slice::from_raw_parts_mut(self.to.load(Ordering::Acquire) as usize as *mut u8, (self.w * self.h * 4) as usize) };
            match blp::ijl::image(&self.jpeg) {
                Some(i) => super::jpeg::put(&i, out, self.w, self.h),
                None => {
                    log::warn!("a broken JPEG ({}x{}, {} bytes)", self.w, self.h, self.jpeg.len());
                    out.fill(0);
                }
            }
        });
    }
}

#[derive(Default)]
struct Making {
    /// The levels are being read.
    reading: bool,
    /// The pictures by where the game wanted them.
    kept: Vec<(u32, Arc<Picture>)>,
    /// The one the next lock is for.
    next: Option<Arc<Picture>>,
    placed: Vec<Arc<Picture>>,
}

thread_local! {
    static MAKING: RefCell<Making> = RefCell::default();
}

/// `ijlRead`'s: whether the JPEG (`w` x `h`, for `to`) is left for later.
pub fn later(jpeg: &[u8], w: u32, h: u32, to: u32) -> bool {
    MAKING.with_borrow_mut(|m| {
        if m.reading {
            let p = Picture { jpeg: jpeg.to_vec(), w, h, to: AtomicU32::new(to), done: OnceLock::new() };
            m.kept.push((to, Arc::new(p)));
        }
        m.reading
    })
}

/// A texture's level locked, its memory at `to`: the picture that will be
/// there, if one is to be.
pub fn place(to: u32, w: u32, h: u32, fmt: u32) -> Option<Arc<Picture>> {
    MAKING.with_borrow_mut(|m| {
        let p = m.next.take()?;
        if fmt != A8R8G8B8 || (w, h) != (p.w, p.h) {
            p.wait();
            return None;
        }
        p.to.store(to, Ordering::Release);
        m.placed.push(p.clone());
        Some(p)
    })
}

/// To the threads.
fn send(pictures: Vec<Arc<Picture>>) {
    static TO: OnceLock<Mutex<mpsc::Sender<Arc<Picture>>>> = OnceLock::new();
    let to = TO.get_or_init(|| {
        let (to, from) = mpsc::channel::<Arc<Picture>>();
        let from = Arc::new(Mutex::new(from));
        let n = std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, 6);
        for _ in 0..n {
            let from = from.clone();
            let run = move || {
                loop {
                    let p = from.lock().unwrap().recv();
                    let Ok(p) = p else { return };
                    p.wait();
                }
            };
            if let Err(e) = std::thread::Builder::new().name("pictures".into()).spawn(run) {
                log::warn!("pictures: no thread: {e}");
            }
        }
        Mutex::new(to)
    });
    let to = to.lock().unwrap();
    for p in pictures {
        // (None to take it: decoded when it's needed.)
        let _ = to.send(p);
    }
}

pub fn install(cpu: &mut dyn Cpu) {
    if std::env::var("WC3RUN_PICTURES").is_ok_and(|v| v == "0") {
        return;
    }
    let original = Arc::new(AtomicU32::new(0));
    let o = original.clone();
    let handler = Arc::new(move |c: &mut Call| {
        let args = [c.arg(0), c.arg(1), c.arg(2), c.arg(3), c.arg(4)];
        let what = c.ecx;
        if what == 0 {
            MAKING.set(Making { reading: true, ..Default::default() });
        }
        let r = hook::call_fast(c.cpu, o.load(Ordering::Relaxed), what, c.edx, &args) as u64;
        match what {
            0 => MAKING.with_borrow_mut(|m| m.reading = false),
            1 => {
                let at = unsafe { mem::read_u32(args[4]) };
                MAKING.with_borrow_mut(|m| m.next = m.kept.iter().find(|(to, _)| *to == at).map(|(_, p)| p.clone()));
            }
            2 => send(MAKING.take().placed),
            _ => {}
        }
        r
    });
    match hook::switchable(cpu, LEVEL, POPS as _, handler, true) {
        Ok(sw) => original.store(sw.original, Ordering::Relaxed),
        Err(e) => log::error!("pictures: a texture's levels at {}: {e}", loader::describe(LEVEL)),
    }
}
