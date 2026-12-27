//! Meshes with bones, skinned by the GPU. The game multiplies each vertex
//! of such a mesh by its bone's matrix on the CPU, each frame, and streams
//! the result (`GxD3d_FillVertices`, `game::device`'s). Here the mesh as
//! the model has it is copied to the GPU once, a vertex with its bone's
//! number after it, and a draw brings the bones' matrices alone.
//!
//! - One bone a vertex (the game mixes a vertex group's bones in one
//!   matrix itself), its number a byte: 256 matrices at most, 12 KB, a
//!   uniform block (every backend has room for that: GL's least is 16 KB).
//! - What's given (`give`) stands for the vertices at the place the game
//!   would have written them, till its buffer is locked again; a draw that
//!   reads from there is the mesh's.
//! - A mesh is known by what's in it (a hash made once a frame for each
//!   one seen): a model unloaded and another in its memory is another.
//! - `WC3RUN_SKIN=0`: the CPU's; `=check`: the CPU's made too and compared.

use super::*;
use std::sync::Arc;

/// The palette's block: 256 matrices of 3 rows.
pub const P_SIZE: u64 = 256 * 48;
/// The meshes' first buffer.
const MESHES: u64 = 16 << 20;

/// A part of the vertices given: where, its step (0: one for all).
pub type Part = (u32, u32);

/// The vertices the game gives with their bones.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Given {
    pub count: u32,
    /// The device's format: 0 to 5 (colours: odd; 2 and 3 one set of
    /// coordinates, 4 and 5 two).
    pub format: u32,
    pub positions: Part,
    pub normals: Part,
    pub colours: Part,
    pub bones: Part,
    pub uv0: Part,
    pub uv1: Part,
}

impl Given {
    pub fn size(&self) -> u32 {
        24 + 4 * [0, 1, 2, 3, 4, 5][self.format as usize]
    }

    /// The parts used and their sizes, in a vertex's order.
    fn parts(&self) -> impl Iterator<Item = (Part, u32)> + use<> {
        let (colour, sets) = (self.format & 1 != 0, self.format / 2);
        let all = [(true, self.positions, 12), (true, self.normals, 12), (colour, self.colours, 4), (sets > 0, self.uv0, 8), (sets > 1, self.uv1, 8), (true, self.bones, 1)];
        all.into_iter().filter(|p| p.0).map(|(_, p, n)| (p, n))
    }

    fn hash(&self) -> u64 {
        let mut h = mix(self.count as u64 ^ 0x9E37_79B9_7F4A_7C15, self.format as u64 + 1);
        for ((at, step), size) in self.parts() {
            h = mix(h ^ step as u64, 0xA076_1D64_78BD_642F);
            h = hash(h, unsafe { mem::slice(at, (self.count - 1) * step + size) });
        }
        h
    }

    /// The vertices as the GPU has them: the format's, the bone's number
    /// after.
    fn bytes(&self) -> Vec<u8> {
        let mut v = Vec::with_capacity((self.count * (self.size() + 4)) as usize);
        for i in 0..self.count {
            for ((at, step), size) in self.parts() {
                v.extend_from_slice(unsafe { mem::slice(at + step * i, size) });
            }
            v.extend([0; 3]);
        }
        v
    }
}

#[inline]
fn mix(a: u64, b: u64) -> u64 {
    let m = a as u128 * b as u128;
    m as u64 ^ (m >> 64) as u64
}

fn hash(mut h: u64, b: &[u8]) -> u64 {
    let word = |b: &[u8]| u64::from_le_bytes(b.try_into().unwrap());
    let mut c = b.chunks_exact(16);
    for w in &mut c {
        h = mix(word(&w[..8]) ^ 0xE703_7ED1_A0B4_28DB, word(&w[8..]) ^ h);
    }
    let mut last = [0u8; 16];
    last[..c.remainder().len()].copy_from_slice(c.remainder());
    mix(word(&last[..8]) ^ 0x8EBC_6AF0_9C88_C6E3 ^ b.len() as u64, word(&last[8..]) ^ h)
}

/// A mesh on the GPU.
pub struct Mesh {
    pub buf: w::Buffer,
    /// Its first vertex's number in the buffer.
    pub first: u32,
    /// How many matrices it reads (the last bone used and one).
    bones: u32,
    /// Each used bone's vertices: their box's middle and half its size.
    boxes: Vec<(u8, [f32; 3], [f32; 3])>,
    /// What was copied to the GPU (`=check`).
    bytes: Vec<u8>,
}

/// A mesh with its bones where they are: what a draw brings.
#[derive(Clone)]
pub struct Skin {
    pub mesh: Arc<Mesh>,
    /// The matrices, 3 rows of 4 each (a vertex times a row).
    pub palette: Arc<Vec<f32>>,
    /// Where the game has them.
    pub from: u32,
}

/// The game's matrices as the palette's rows.
pub fn rows(matrices: impl Iterator<Item = [f32; 12]>) -> Vec<f32> {
    matrices.flat_map(|m| (0..3).flat_map(move |k| [m[k], m[3 + k], m[6 + k], m[9 + k]])).collect()
}

impl Skin {
    /// With the matrices at `matrices` (the game's: 4 rows of 3 each, the
    /// place last).
    pub fn new(mesh: Arc<Mesh>, matrices: u32) -> Skin {
        let from = unsafe { mem::slice(matrices, 48 * mesh.bones) };
        let palette = rows(from.chunks_exact(48).map(|m| std::array::from_fn(|i| f32::from_le_bytes(m[4 * i..4 * i + 4].try_into().unwrap()))));
        Skin { mesh, palette: Arc::new(palette), from: matrices }
    }

    /// The box its vertices are in (a little more: each bone's box turned).
    pub fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for (b, c, half) in &self.mesh.boxes {
            for k in 0..3 {
                let r = &self.palette[12 * *b as usize + 4 * k..][..4];
                let at = r[0] * c[0] + r[1] * c[1] + r[2] * c[2] + r[3];
                let far = r[0].abs() * half[0] + r[1].abs() * half[1] + r[2].abs() * half[2];
                (lo[k], hi[k]) = (lo[k].min(at - far), hi[k].max(at + far));
            }
        }
        (lo, hi)
    }

    /// Its ball, before the world's matrix.
    pub fn ball(&self) -> Option<([f32; 3], f32)> {
        let (lo, hi) = self.bounds();
        if !(0..3).all(|k| lo[k] <= hi[k] && lo[k].is_finite() && hi[k].is_finite()) {
            return None;
        }
        let half = (0..3).map(|k| (hi[k] - lo[k]).powi(2)).sum::<f32>().sqrt() / 2.0;
        Some((std::array::from_fn(|k| (lo[k] + hi[k]) / 2.0), half))
    }
}

/// The meshes there are.
#[derive(Default)]
pub struct Meshes {
    buf: Option<(w::Buffer, u64)>,
    used: u64,
    /// The frame the buffer was begun in.
    since: u64,
    by_hash: FastMap<u64, Arc<Mesh>>,
    /// Those looked up this frame, by where the game has them.
    seen: FastMap<Given, Arc<Mesh>>,
    seen_in: u64,
}

static FRAME: AtomicU64 = AtomicU64::new(1);

/// The frame being drawn (one more at each present).
pub fn frame() -> u64 {
    FRAME.load(Ordering::Relaxed)
}

pub fn next_frame() {
    FRAME.fetch_add(1, Ordering::Relaxed);
}

impl Gpu {
    fn mesh(&mut self, v: &Given) -> Arc<Mesh> {
        let frame = FRAME.load(Ordering::Relaxed);
        let m = &mut self.meshes;
        if m.seen_in != frame {
            m.seen.clear();
            m.seen_in = frame;
        }
        if let Some(mesh) = m.seen.get(v) {
            return mesh.clone();
        }
        let h = v.hash();
        if let Some(mesh) = m.by_hash.get(&h) {
            m.seen.insert(*v, mesh.clone());
            return mesh.clone();
        }
        let bytes = v.bytes();
        let stride = (v.size() + 4) as u64;
        let size = bytes.len() as u64;
        let mut at = m.used.next_multiple_of(stride);
        if m.buf.as_ref().is_none_or(|(_, room)| at + size > *room) {
            // Full: begun anew (what a batch still uses is kept by it),
            // larger if it was filled soon.
            let last = m.buf.as_ref().map_or(MESHES, |(_, room)| if frame - m.since < 600 { room * 2 } else { *room });
            let room = last.min(self.device.limits().max_buffer_size).max(size);
            let buf = self.device.create_buffer(&w::BufferDescriptor { label: Some("meshes"), size: room, usage: w::BufferUsages::VERTEX | w::BufferUsages::COPY_DST, mapped_at_creation: false });
            log::debug!("skin: {} meshes in {} KB; a buffer of {} KB", m.by_hash.len(), m.used >> 10, room >> 10);
            m.buf = Some((buf, room));
            m.since = frame;
            m.by_hash.clear();
            m.seen.clear();
            at = 0;
        }
        m.used = at + size;
        let buf = m.buf.as_ref().expect("made").0.clone();
        let mut boxes: Vec<Option<([f32; 3], [f32; 3])>> = vec![None; 256];
        for v in bytes.chunks_exact(stride as usize) {
            let p: [f32; 3] = std::array::from_fn(|k| f32::from_le_bytes(v[4 * k..4 * k + 4].try_into().unwrap()));
            let (lo, hi) = boxes[v[stride as usize - 4] as usize].get_or_insert((p, p));
            for k in 0..3 {
                (lo[k], hi[k]) = (lo[k].min(p[k]), hi[k].max(p[k]));
            }
        }
        let boxes: Vec<_> = boxes.into_iter().enumerate().filter_map(|(i, b)| b.map(|(lo, hi)| (i as u8, std::array::from_fn(|k| (lo[k] + hi[k]) / 2.0), std::array::from_fn(|k| (hi[k] - lo[k]) / 2.0)))).collect();
        self.uploads().write_at(&buf, at, &bytes);
        let mesh = Arc::new(Mesh { buf, first: (at / stride) as u32, bones: boxes.last().map_or(0, |b| b.0 as u32 + 1), boxes, bytes: if how() == How::Check { bytes } else { Vec::new() } });
        self.sent[2] += size;
        let m = &mut self.meshes;
        m.by_hash.insert(h, mesh.clone());
        m.seen.insert(*v, mesh.clone());
        mesh
    }

    /// A palette put with the uniforms (the last one again if the same):
    /// its offset. (`room` made for P_SIZE before.)
    pub fn palette(&mut self, k: &Skin) -> u32 {
        let p = &k.palette;
        if let Some((at, last)) = &self.last_p
            && Arc::ptr_eq(last, p) {
                return *at;
            }
        let at = self.uni.len() as u32;
        floats(&mut self.uni, p);
        self.uni.resize(self.uni.len().next_multiple_of(256), 0);
        self.last_p = Some((at, p.clone()));
        if between() && let Some(going) = crate::game::smooth::bones_going(k.from) {
            self.moves.push(between::Move::Bones { at, count: p.len() / 12, going });
        }
        at
    }
}

/// How bones are done.
#[derive(Clone, Copy, PartialEq)]
enum How {
    Cpu,
    Gpu,
    Check,
}

fn how() -> How {
    static HOW: OnceLock<How> = OnceLock::new();
    *HOW.get_or_init(|| match std::env::var("WC3RUN_SKIN").as_deref() {
        // (The layers view reads each draw's vertices.)
        _ if !on() || super::super::layers::on() => How::Cpu,
        Ok("0") => How::Cpu,
        Ok("check") => How::Check,
        _ => How::Gpu,
    })
}

/// Whether the GPU does the bones.
pub fn on_gpu() -> bool {
    how() != How::Cpu
}

/// The skin that stands for vertices of the game's buffer: where, how many,
/// their size.
static STANDS: Mutex<Option<(u32, u32, u32, Skin)>> = Mutex::new(None);

/// The game's vertices given, moved by the matrices at `matrices`, to be at
/// `to`. False: the CPU is to write them there.
pub fn give(to: u32, v: Given, matrices: u32) -> bool {
    if how() == How::Cpu || v.count == 0 || v.format > 5 || matrices == 0 {
        return false;
    }
    let Some(mesh) = with(|g| g.mesh(&v)) else { return false };
    *STANDS.lock().unwrap() = Some((to, v.count, v.size(), Skin::new(mesh, matrices)));
    how() == How::Gpu
}

/// How many draws were of what's given (`=check`: as many as given, or
/// more: a mesh's layers).
static DRAWN: AtomicU64 = AtomicU64::new(0);

/// The game's vertex buffer is locked: what stood there doesn't. (Not its
/// indices': those come after the vertices, before the draw.)
pub fn over() {
    *STANDS.lock().unwrap() = None;
    if between() {
        crate::game::smooth::locked();
    }
}

/// The skin that stands for `n` vertices of `size` bytes at `at`, and which
/// of its is the first.
pub fn standing(at: u32, n: u32, size: u32) -> Option<(Skin, u32)> {
    let s = STANDS.lock().unwrap();
    let (to, count, own, skin) = s.as_ref()?;
    let found = own == &size && at >= *to && at + n * size <= to + count * size;
    if found {
        DRAWN.fetch_add(1, Ordering::Relaxed);
    } else if at < to + count * own && at + n * size > *to {
        log::error!("skin: a draw of {n} vertices of {size} bytes at {at:#x} isn't the {count} of {own} given at {to:#x}");
    }
    found.then(|| (skin.clone(), (at - to) / size))
}

/// `=check`: what the CPU wrote at `to` compared with what the shader
/// makes of the mesh.
pub fn check(to: u32, v: &Given) {
    if how() != How::Check {
        return;
    }
    static COUNTS: Mutex<[u64; 3]> = Mutex::new([0; 3]);
    let Some((_, _, _, skin)) = STANDS.lock().unwrap().clone() else { return };
    let mut c = COUNTS.lock().unwrap();
    let size = v.size() as usize;
    let real = |b: &[u8], i: usize| f32::from_le_bytes(b[4 * i..4 * i + 4].try_into().unwrap());
    let theirs = unsafe { mem::slice(to, v.count * v.size()) };
    let ours = v.bytes();
    let mut bad = (ours != skin.mesh.bytes).then(|| "another mesh is on the GPU".to_string());
    for (i, (a, b)) in ours.chunks_exact(size + 4).zip(theirs.chunks_exact(size)).enumerate() {
        let m = &skin.palette[12 * a[size] as usize..][..12];
        for part in [0, 1] {
            let p: [f32; 4] = [real(a, 3 * part), real(a, 3 * part + 1), real(a, 3 * part + 2), 1.0 - part as f32];
            for k in 0..3 {
                let x: f32 = (0..4).map(|j| p[j] * m[4 * k + j]).sum();
                let y = real(b, 3 * part + k);
                // (Large places: an f32's own step there.)
                if (x - y).abs() > 1e-3 + 1e-5 * y.abs() {
                    bad = Some(format!("vertex {i}, number {}: {x}, the game's {y}", 3 * part + k));
                }
            }
        }
        if a[24..size] != b[24..] {
            bad = Some(format!("vertex {i}: another colour or coordinates"));
        }
    }
    c[0] += 1;
    c[1] += v.count as u64;
    if let Some(e) = bad {
        c[2] += 1;
        if c[2] <= 20 {
            log::error!("skin: {e}");
        }
    }
    if c[0].is_multiple_of(5000) {
        log::info!("skin: {} meshes given, {} vertices, {} not the same; {:?} meshes kept, {} draws of them", c[0], c[1], c[2], with(|g| g.meshes.by_hash.len()), DRAWN.load(Ordering::Relaxed));
    }
}
