//! Where the GPU's time goes (`WC3RUN_GPU_TIME=1`): its own clock at each
//! pass's beginning and end, read back when it's done with them, nothing
//! waited for (the frame rate stays what it is). `=2`: the picture's pass
//! cut by the world's stages too (each cut costs a little itself).
//! A GPU with no such clock (Metal's AMD): `tests/gpu-trace.sh`.
//!
//! A pass's time is by the GPU's clock from its first work to its last:
//! passes may overlap, so "busy" is what any of them took.

use super::*;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, Sender, channel};

/// Queries a batch, two a pass.
const MOST: u32 = 1024;

pub fn level() -> u8 {
    static LEVEL: OnceLock<u8> = OnceLock::new();
    *LEVEL.get_or_init(|| std::env::var("WC3RUN_GPU_TIME").ok().and_then(|v| v.parse().ok()).unwrap_or(0))
}

/// A batch's passes and their times' buffer, on its way back.
type Read = (Vec<String>, w::Buffer);

pub struct Times {
    set: w::QuerySet,
    resolved: w::Buffer,
    /// Nanoseconds a tick.
    tick: f64,
    device: w::Device,
    passes: RefCell<Vec<String>>,
    done: (Sender<Read>, Receiver<Read>),
    free: RefCell<Vec<w::Buffer>>,
    sum: RefCell<Sum>,
}

#[derive(Default)]
struct Sum {
    by: BTreeMap<String, (f64, u64)>,
    busy: f64,
    /// The last time the GPU was done, how long it did nothing since.
    last: u64,
    idle: f64,
    frames: u32,
}

impl Times {
    pub fn new(device: &w::Device, queue: &w::Queue) -> Option<Times> {
        if level() == 0 {
            return None;
        }
        if !device.features().contains(w::Features::TIMESTAMP_QUERY) {
            log::warn!("the GPU's time: it has no clock to ask (macOS: tests/gpu-trace.sh)");
            return None;
        }
        let size = MOST as u64 * 8;
        Some(Times {
            set: device.create_query_set(&w::QuerySetDescriptor { label: Some("times"), ty: w::QueryType::Timestamp, count: MOST }),
            resolved: device.create_buffer(&w::BufferDescriptor { label: Some("times"), size, usage: w::BufferUsages::QUERY_RESOLVE | w::BufferUsages::COPY_SRC, mapped_at_creation: false }),
            tick: queue.get_timestamp_period() as f64,
            device: device.clone(),
            passes: RefCell::default(),
            done: channel(),
            free: RefCell::default(),
            sum: RefCell::default(),
        })
    }

    /// A pass's clock: given when it's begun.
    pub fn pass(&self, name: &str) -> Option<w::RenderPassTimestampWrites<'_>> {
        let mut passes = self.passes.borrow_mut();
        let at = 2 * passes.len() as u32;
        if at + 2 > MOST {
            return None;
        }
        passes.push(name.to_string());
        Some(w::RenderPassTimestampWrites { query_set: &self.set, beginning_of_pass_write_index: Some(at), end_of_pass_write_index: Some(at + 1) })
    }

    /// The batch's times to be read back: after its last pass.
    pub fn resolve(&self, enc: &mut w::CommandEncoder) -> Option<Read> {
        let passes = self.passes.take();
        if passes.is_empty() {
            return None;
        }
        let n = 2 * passes.len() as u32;
        let size = MOST as u64 * 8;
        let to = self.free.borrow_mut().pop().unwrap_or_else(|| self.device.create_buffer(&w::BufferDescriptor { label: Some("times read"), size, usage: w::BufferUsages::COPY_DST | w::BufferUsages::MAP_READ, mapped_at_creation: false }));
        enc.resolve_query_set(&self.set, 0..n, &self.resolved, 0);
        enc.copy_buffer_to_buffer(&self.resolved, 0, &to, 0, n as u64 * 8);
        Some((passes, to))
    }

    /// The batch is submitted: its times come when they come.
    pub fn sent(&self, read: Option<Read>, end: bool) {
        if let Some((passes, b)) = read {
            let (done, buf) = (self.done.0.clone(), b.clone());
            b.slice(..passes.len() as u64 * 16).map_async(w::MapMode::Read, move |r| {
                if r.is_ok() {
                    let _ = done.send((passes, buf));
                }
            });
        }
        let mut s = self.sum.borrow_mut();
        while let Ok((passes, b)) = self.done.1.try_recv() {
            if let Ok(data) = b.slice(..passes.len() as u64 * 16).get_mapped_range() {
                let at: Vec<u64> = data.chunks_exact(8).map(|x| u64::from_le_bytes(x.try_into().unwrap())).collect();
                s.add(&passes, &at, self.tick);
            }
            b.unmap();
            self.free.borrow_mut().push(b);
        }
        s.frames += end as u32;
        if s.frames == 300 {
            s.say();
            *s = Sum { last: s.last, ..Default::default() };
        }
    }
}

impl Sum {
    fn add(&mut self, passes: &[String], at: &[u64], tick: f64) {
        let mut spans: Vec<(u64, u64)> = Vec::new();
        for (name, t) in passes.iter().zip(at.chunks_exact(2)) {
            // (A pass with nothing in it may have no times.)
            if t[0] == 0 || t[1] < t[0] {
                continue;
            }
            let e = self.by.entry(name.clone()).or_default();
            e.0 += (t[1] - t[0]) as f64 * tick;
            e.1 += 1;
            spans.push((t[0], t[1]));
        }
        spans.sort();
        for (a, b) in spans {
            if self.last != 0 && a > self.last {
                self.idle += (a - self.last) as f64 * tick;
            }
            self.busy += b.saturating_sub(a.max(self.last)) as f64 * tick;
            self.last = self.last.max(b);
        }
    }

    fn say(&self) {
        let ms = |t: f64| t / 1e6 / self.frames as f64;
        let mut by: Vec<_> = self.by.iter().collect();
        by.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
        let by: Vec<String> = by.iter().map(|(name, (t, n))| format!("{name} {:.2} ({:.1})", ms(*t), *n as f64 / self.frames as f64)).collect();
        log::info!("the GPU: busy {:.2} ms a frame, idle {:.2}; by pass, ms (how many a frame): {}", ms(self.busy), ms(self.idle), by.join(", "));
    }
}

/// A stage's name in the times.
pub fn stage(n: u32) -> &'static str {
    match n {
        0 => "sky",
        1 => "ground",
        2 => "fog of war",
        3 | 4 => "ground's shadows",
        6 => "weather",
        7 => "selection circles",
        8 | 9 => "indicators, footprints",
        10 => "doodads",
        11 => "units",
        13 => "destructibles",
        14 => "water",
        15 => "bars",
        17 => "occlusion mask",
        18 => "buildings",
        19 => "ubersplats",
        20 => "lightning",
        21 => "floating text",
        _ => "interface, clears",
    }
}
