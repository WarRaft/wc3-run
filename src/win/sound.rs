//! waveOut on the host's audio output (cpal: CoreAudio on macOS). Miles
//! (`mss32.dll`) plays through it when DirectSound isn't there: the game's
//! PCM buffers (WAVEHDR) queued, played at the device's rate (linear
//! resampling), and given back as Windows does: WHDR_DONE set, then the
//! callback (`WOM_DONE`) from a guest thread of its own.
//!
//! The buffers are guest memory, the same addresses on the host: the audio
//! thread reads them where they are.

use super::*;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;

const WHDR_DONE: u32 = 1;
const WHDR_PREPARED: u32 = 2;
const WHDR_INQUEUE: u32 = 0x10;
const WOM_OPEN: u32 = 0x3BB;
const WOM_CLOSE: u32 = 0x3BC;
const WOM_DONE: u32 = 0x3BD;

#[derive(Clone, Copy)]
struct Format {
    rate: u32,
    channels: u16,
    bits: u16,
}

/// How the game wants to hear back (`fdwOpen`'s callback kind).
#[derive(Clone, Copy)]
enum Notify {
    None,
    Function(u32, u32),
    Event(u32),
    Window(u32),
    Thread(u32),
}

struct Device {
    format: Format,
    queue: VecDeque<u32>,
    /// Bytes of the first queued buffer already played.
    at: usize,
    paused: bool,
}

struct Open {
    dev: Arc<Mutex<Device>>,
    notify: Notify,
    done: mpsc::Sender<Option<u32>>,
    stop: mpsc::Sender<()>,
}

static DEVICES: Mutex<Option<HashMap<u32, Open>>> = Mutex::new(None);
static NEXT: AtomicU32 = AtomicU32::new(0x5A00);

fn flags(hdr: u32) -> u32 {
    unsafe { mem::read_u32(hdr + 16) }
}

fn set_flags(hdr: u32, f: u32) {
    unsafe { mem::write_u32(hdr + 16, f) }
}

/// One source frame from the queue (each channel -1..1); None if empty.
/// A buffer played to its end is handed to `done`.
fn frame(d: &mut Device, done: &mpsc::Sender<Option<u32>>, out: &mut [f32; 2]) -> bool {
    let bytes = (d.format.bits / 8) as usize;
    let size = bytes * d.format.channels as usize;
    loop {
        let Some(&hdr) = d.queue.front() else { return false };
        let (data, len) = unsafe { (mem::read_u32(hdr), mem::read_u32(hdr + 4) as usize) };
        if d.at + size > len {
            d.queue.pop_front();
            d.at = 0;
            let _ = done.send(Some(hdr));
            continue;
        }
        let p = data as usize + d.at;
        for (c, o) in out.iter_mut().enumerate().take(2) {
            let ch = c.min(d.format.channels as usize - 1);
            *o = unsafe {
                if bytes == 1 {
                    (*((p + ch) as *const u8) as f32 - 128.0) / 128.0
                } else {
                    (((p + ch * 2) as *const i16).read_unaligned()) as f32 / 32768.0
                }
            };
        }
        d.at += size;
        return true;
    }
}

/// The output stream, on a host thread of its own (it lives until `stop`).
fn start(dev: Arc<Mutex<Device>>, done: mpsc::Sender<Option<u32>>, stop: mpsc::Receiver<()>) -> Result<(), String> {
    let (ok_tx, ok_rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("waveOut".into())
        .spawn(move || {
            let run = || -> Result<cpal::Stream, String> {
                let host = cpal::default_host();
                let out = host.default_output_device().ok_or("no audio output")?;
                let cfg = out.default_output_config().map_err(|e| e.to_string())?;
                let (rate, channels) = (cfg.sample_rate().0 as f64, cfg.channels() as usize);
                let src = dev.lock().unwrap().format.rate as f64;
                log::info!("sound: {} Hz from the game to {rate} Hz, {channels} channels", src);
                let step = src / rate;
                let (mut t, mut cur, mut nxt) = (0.0f64, [0f32; 2], [0f32; 2]);
                let stream = out
                    .build_output_stream(
                        &cfg.config(),
                        move |buf: &mut [f32], _| {
                            let mut d = dev.lock().unwrap();
                            for f in buf.chunks_mut(channels) {
                                let mut s = [0f32; 2];
                                if !d.paused {
                                    for c in 0..2 {
                                        s[c] = cur[c] + (nxt[c] - cur[c]) * t as f32;
                                    }
                                    t += step;
                                    while t >= 1.0 {
                                        t -= 1.0;
                                        cur = nxt;
                                        if !frame(&mut d, &done, &mut nxt) {
                                            nxt = [0.0; 2];
                                        }
                                    }
                                }
                                for (i, v) in f.iter_mut().enumerate() {
                                    *v = if super::host::background() {
                                        0.0
                                    } else if channels == 1 { (s[0] + s[1]) / 2.0 } else { s[i.min(1)] };
                                }
                            }
                        },
                        |e| log::warn!("sound: {e}"),
                        None,
                    )
                    .map_err(|e| e.to_string())?;
                stream.play().map_err(|e| e.to_string())?;
                Ok(stream)
            };
            match run() {
                Ok(stream) => {
                    let _ = ok_tx.send(Ok(()));
                    let _ = stop.recv();
                    drop(stream);
                }
                Err(e) => {
                    let _ = ok_tx.send(Err(e));
                }
            }
        })
        .map_err(|e| e.to_string())?;
    ok_rx.recv().map_err(|e| e.to_string())?
}

/// Tells the game a buffer is done (or the device opened/closed).
fn tell(cpu: &mut dyn Cpu, hwo: u32, n: Notify, msg: u32, hdr: u32) {
    match n {
        Notify::None => {}
        Notify::Function(f, inst) => {
            cpu.call(f, &[hwo, msg, inst, hdr, 0]);
        }
        Notify::Event(e) => {
            sync::change(e, |o| match o {
                sync::Obj::Event { set, .. } => {
                    *set = true;
                    true
                }
                _ => false,
            });
        }
        Notify::Window(h) => {
            window::post(window::Msg { hwnd: h, msg, wparam: hwo, lparam: hdr }, None);
        }
        Notify::Thread(t) => {
            window::post(window::Msg { hwnd: 0, msg, wparam: hwo, lparam: hdr }, Some(t));
        }
    }
}

pub fn get(name: &str) -> Imp {
    match name {
        "waveOutGetNumDevs" => stdcall(0, |_| 1),
        "waveOutGetDevCapsA" => stdcall(3, |c| {
            let mut b = [0u8; 52];
            b[0..2].copy_from_slice(&1u16.to_le_bytes());
            b[4..8].copy_from_slice(&0x0100u32.to_le_bytes());
            b[8..15].copy_from_slice(b"wc3-run");
            b[40..44].copy_from_slice(&0xFFFu32.to_le_bytes());
            b[44..46].copy_from_slice(&2u16.to_le_bytes());
            b[48..52].copy_from_slice(&0xCu32.to_le_bytes());
            unsafe { mem::write(c.arg(1), &b[..c.arg(2).min(52) as usize]) };
            0
        }),
        "waveOutGetID" => stdcall(2, |c| {
            unsafe { mem::write_u32(c.arg(1), 0) };
            0
        }),
        "waveOutOpen" => stdcall(6, |c| {
            let (out, fmt, cb, inst, open) = (c.arg(0), c.arg(2), c.arg(3), c.arg(4), c.arg(5));
            let r16 = |o: u32| unsafe { mem::read_u16(fmt + o) };
            let format = Format { rate: unsafe { mem::read_u32(fmt + 4) }, channels: r16(2), bits: r16(14) };
            if r16(0) != 1 || !matches!(format.bits, 8 | 16) || !matches!(format.channels, 1 | 2) {
                return 32; // WAVERR_BADFORMAT
            }
            if open & 1 != 0 {
                return 0; // WAVE_FORMAT_QUERY
            }
            let notify = match open & 0x70000 {
                0x10000 => Notify::Window(cb),
                0x20000 => Notify::Thread(cb),
                0x30000 => Notify::Function(cb, inst),
                0x50000 => Notify::Event(cb),
                _ => Notify::None,
            };
            let hwo = NEXT.fetch_add(4, Ordering::Relaxed);
            let dev = Arc::new(Mutex::new(Device { format, queue: VecDeque::new(), at: 0, paused: false }));
            // The callbacks, from a guest thread of their own.
            let (done_tx, done_rx) = mpsc::channel::<Option<u32>>();
            let r = thread::host(format!("waveOut {hwo:#x}"), move |cpu| {
                let mut n = 0u64;
                while let Ok(Some(hdr)) = done_rx.recv() {
                    n += 1;
                    if n.is_multiple_of(200) {
                        log::debug!("waveOut {hwo:#x}: {n} buffers played");
                    }
                    set_flags(hdr, flags(hdr) & !WHDR_INQUEUE | WHDR_DONE);
                    tell(cpu, hwo, notify, WOM_DONE, hdr);
                }
            });
            if r.is_err() {
                return 1;
            }
            let (stop_tx, stop_rx) = mpsc::channel();
            if let Err(e) = start(dev.clone(), done_tx.clone(), stop_rx) {
                log::warn!("waveOutOpen: {e}");
                let _ = done_tx.send(None);
                return 6; // MMSYSERR_NODRIVER
            }
            DEVICES.lock().unwrap().get_or_insert_default().insert(hwo, Open { dev, notify, done: done_tx, stop: stop_tx });
            if out != 0 {
                unsafe { mem::write_u32(out, hwo) };
            }
            tell(c.cpu, hwo, notify, WOM_OPEN, 0);
            0
        }),
        "waveOutPrepareHeader" => stdcall(3, |c| {
            set_flags(c.arg(1), flags(c.arg(1)) | WHDR_PREPARED);
            0
        }),
        "waveOutUnprepareHeader" => stdcall(3, |c| {
            if flags(c.arg(1)) & WHDR_INQUEUE != 0 {
                return 33; // WAVERR_STILLPLAYING
            }
            set_flags(c.arg(1), flags(c.arg(1)) & !WHDR_PREPARED);
            0
        }),
        "waveOutWrite" => stdcall(3, |c| {
            let (hwo, hdr) = (c.arg(0), c.arg(1));
            let devs = DEVICES.lock().unwrap();
            let Some(o) = devs.as_ref().and_then(|d| d.get(&hwo)) else { return 5 };
            set_flags(hdr, flags(hdr) & !WHDR_DONE | WHDR_INQUEUE);
            o.dev.lock().unwrap().queue.push_back(hdr);
            0
        }),
        "waveOutPause" | "waveOutRestart" => {
            let pause = name == "waveOutPause";
            stdcall(1, move |c| {
                if let Some(o) = DEVICES.lock().unwrap().as_ref().and_then(|d| d.get(&c.arg(0))) {
                    o.dev.lock().unwrap().paused = pause;
                }
                0
            })
        }
        "waveOutReset" => stdcall(1, |c| {
            let devs = DEVICES.lock().unwrap();
            let Some(o) = devs.as_ref().and_then(|d| d.get(&c.arg(0))) else { return 5 };
            let mut d = o.dev.lock().unwrap();
            d.at = 0;
            for hdr in d.queue.drain(..) {
                let _ = o.done.send(Some(hdr));
            }
            0
        }),
        "waveOutClose" => stdcall(1, |c| {
            let hwo = c.arg(0);
            let Some(o) = DEVICES.lock().unwrap().get_or_insert_default().remove(&hwo) else { return 5 };
            if !o.dev.lock().unwrap().queue.is_empty() {
                DEVICES.lock().unwrap().get_or_insert_default().insert(hwo, o);
                return 33; // WAVERR_STILLPLAYING
            }
            let _ = o.stop.send(());
            let _ = o.done.send(None);
            tell(c.cpu, hwo, o.notify, WOM_CLOSE, 0);
            0
        }),
        "waveOutGetVolume" => stdcall(2, |c| {
            unsafe { mem::write_u32(c.arg(1), 0xFFFF_FFFF) };
            0
        }),
        "waveOutSetVolume" => stdcall(2, |_| 0),
        "waveOutMessage" => stdcall(4, |_| 8), // MMSYSERR_NOTSUPPORTED
        _ => None,
    }
}
