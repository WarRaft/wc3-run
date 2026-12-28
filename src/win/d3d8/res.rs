//! Resources: textures (their levels' pixels in guest memory, uploaded to
//! GL when changed), surfaces, vertex and index buffers.

use super::*;

/// A D3D format's GL upload: internal format, format, type, bytes a pixel
/// (0: compressed, then the bytes of a 4x4 block in `block`).
#[derive(Clone, Copy)]
pub struct Fmt {
    pub internal: u32,
    pub format: u32,
    pub kind: u32,
    pub bytes: u32,
    pub block: u32,
}

pub fn format(d3d: u32) -> Option<Fmt> {
    const BGRA: u32 = 0x80E1;
    const UB: u32 = 0x1401;
    let f = |internal, format, kind, bytes| Some(Fmt { internal, format, kind, bytes, block: 0 });
    let c = |internal, block| Some(Fmt { internal, format: 0, kind: 0, bytes: 0, block });
    match d3d {
        21 => f(0x8058, BGRA, UB, 4),     // A8R8G8B8
        22 => f(0x8051, BGRA, UB, 4),     // X8R8G8B8
        23 => f(0x1907, 0x1907, 0x8363, 2), // R5G6B5
        24 => f(0x8050, BGRA, 0x8366, 2), // X1R5G5B5
        25 => f(0x8057, BGRA, 0x8366, 2), // A1R5G5B5
        26 => f(0x8056, BGRA, 0x8365, 2), // A4R4G4B4
        28 => f(0x803C, 0x1906, UB, 1),   // A8
        50 => f(0x8040, 0x1909, UB, 1),   // L8
        51 => f(0x8045, 0x190A, UB, 2),   // A8L8
        0x3154_5844 => c(0x83F1, 8),      // DXT1
        0x3354_5844 => c(0x83F2, 16),     // DXT3
        0x3554_5844 => c(0x83F3, 16),     // DXT5
        _ => None,
    }
}

pub struct Level {
    mem: u32,
    /// What its pixels are made of on another thread.
    picture: Option<std::sync::Arc<crate::game::pictures::Picture>>,
    pub pitch: u32,
    pub w: u32,
    pub h: u32,
    pub size: u32,
}

impl Level {
    /// Its pixels, all there.
    pub fn mem(&self) -> u32 {
        if let Some(p) = &self.picture {
            p.wait();
        }
        self.mem
    }
}

fn level(fmt: u32, w: u32, h: u32) -> Level {
    let (pitch, size) = match format(fmt) {
        Some(f) if f.bytes == 0 => {
            let (bw, bh) = (w.div_ceil(4).max(1), h.div_ceil(4).max(1));
            (bw * f.block, bw * bh * f.block)
        }
        Some(f) => (w * f.bytes, w * f.bytes * h),
        None => (w * 4, w * 4 * h),
    };
    Level { mem: heap::alloc(size.max(4)), picture: None, pitch, w, h, size }
}

pub struct Texture {
    pub fmt: u32,
    pub levels: Vec<Level>,
    pub gl: u32,
    pub dirty: bool,
    pub refs: u32,
}

/// A surface: a texture's level, or memory of its own.
pub struct Surface {
    pub fmt: u32,
    pub of: Option<(u32, usize)>,
    pub own: Option<Level>,
    pub refs: u32,
    pub usage: u32,
}

pub struct Buffer {
    pub mem: u32,
    pub size: u32,
    pub fvf_or_format: u32,
    pub usage: u32,
    pub refs: u32,
    /// Locked since the GPU's copy was made.
    pub dirty: bool,
}

pub enum Obj {
    Texture(Texture),
    Surface(Surface),
    Vertices(Buffer),
    Indices(Buffer),
}

pub static OBJS: Mutex<Option<FastMap<u32, Obj>>> = Mutex::new(None);

pub fn with<R>(at: u32, f: impl FnOnce(&mut Obj) -> R) -> Option<R> {
    OBJS.lock().unwrap().get_or_insert_default().get_mut(&at).map(f)
}

fn add(at: u32, o: Obj) {
    OBJS.lock().unwrap().get_or_insert_default().insert(at, o);
}

fn addref(at: u32) -> u64 {
    with(at, |o| {
        let r = match o {
            Obj::Texture(t) => &mut t.refs,
            Obj::Surface(s) => &mut s.refs,
            Obj::Vertices(b) | Obj::Indices(b) => &mut b.refs,
        };
        *r += 1;
        *r as u64
    })
    .unwrap_or(1)
}

fn release(at: u32) -> u64 {
    let gone = {
        let mut objs = OBJS.lock().unwrap();
        let objs = objs.get_or_insert_default();
        let Some(o) = objs.get_mut(&at) else { return 0 };
        let r = match o {
            Obj::Texture(t) => &mut t.refs,
            Obj::Surface(s) => &mut s.refs,
            Obj::Vertices(b) | Obj::Indices(b) => &mut b.refs,
        };
        *r = r.saturating_sub(1);
        if *r > 0 {
            return *r as u64;
        }
        objs.remove(&at)
    };
    if matches!(gone, Some(Obj::Texture(_) | Obj::Vertices(_) | Obj::Indices(_))) {
        super::gpu::forget(at);
    }
    match gone {
        Some(Obj::Texture(t)) => {
            for l in t.levels {
                heap::free(l.mem());
            }
            if t.gl != 0 && !super::gpu::on() {
                crate::gl::DeleteTextures(1, &t.gl);
            }
        }
        Some(Obj::Surface(s)) => {
            if let Some(l) = s.own {
                heap::free(l.mem());
            }
            if let Some((t, _)) = s.of {
                release(t);
            }
        }
        Some(Obj::Vertices(b)) | Some(Obj::Indices(b)) => {
            heap::free(b.mem);
        }
        None => {}
    }
    heap::free(at);
    0
}

/// IDirect3DResource8's methods (QueryInterface ... GetType), the device
/// for GetDevice.
fn resource(kind: u32) -> Vec<Method> {
    vec![
        ("QueryInterface", 3, m(|_| E_NOINTERFACE)),
        ("AddRef", 1, m(|c| addref(c.arg(0)))),
        ("Release", 1, m(|c| release(c.arg(0)))),
        ("GetDevice", 2, m(|c| {
            put(c.arg(1), device::object());
            D3D_OK
        })),
        ("SetPrivateData", 5, m(|_| D3D_OK)),
        ("GetPrivateData", 4, m(|_| D3DERR_NOTAVAILABLE)),
        ("FreePrivateData", 2, m(|_| D3D_OK)),
        ("SetPriority", 2, m(|_| 0)),
        ("GetPriority", 1, m(|_| 0)),
        ("PreLoad", 1, m(|_| 0)),
        ("GetType", 1, m(move |_| kind as u64)),
    ]
}

fn lock_rect(l: &Level, fmt: u32, out: u32, rect: u32) {
    let mut at = l.mem();
    if rect != 0 {
        let (x, y) = unsafe { (mem::read_u32(rect), mem::read_u32(rect + 4)) };
        at += match format(fmt) {
            Some(f) if f.bytes == 0 => (y / 4) * l.pitch + (x / 4) * f.block,
            Some(f) => y * l.pitch + x * f.bytes,
            None => y * l.pitch + x * 4,
        };
    }
    unsafe {
        mem::write_u32(out, l.pitch);
        mem::write_u32(out + 4, at);
    }
}

fn surface_desc(out: u32, fmt: u32, usage: u32, l: &Level) {
    for (i, v) in [fmt, 1, usage, 0, l.size, 0, l.w, l.h].into_iter().enumerate() {
        unsafe { mem::write_u32(out + 4 * i as u32, v) };
    }
}

pub fn create_texture(cpu: &mut dyn Cpu, w: u32, h: u32, levels: u32, usage: u32, fmt: u32) -> u32 {
    let full = 32 - w.max(h).max(1).leading_zeros();
    let n = if levels == 0 { full } else { levels.min(full) };
    let levels: Vec<Level> = (0..n).map(|i| level(fmt, (w >> i).max(1), (h >> i).max(1))).collect();
    let mut methods = resource(3);
    methods.extend(vec![
        ("SetLOD", 2, m(|_| 0)),
        ("GetLOD", 1, m(|_| 0)),
        ("GetLevelCount", 1, m(|c| with(c.arg(0), |o| if let Obj::Texture(t) = o { t.levels.len() as u64 } else { 0 }).unwrap_or(0))),
        ("GetLevelDesc", 3, m(|c| {
            with(c.arg(0), |o| match o {
                Obj::Texture(t) => match t.levels.get(c.arg(1) as usize) {
                    Some(l) => {
                        surface_desc(c.arg(2), t.fmt, 0, l);
                        D3D_OK
                    }
                    None => D3DERR_INVALIDCALL,
                },
                _ => D3DERR_INVALIDCALL,
            })
            .unwrap_or(D3DERR_INVALIDCALL)
        })),
        ("GetSurfaceLevel", 3, m(|c| {
            let (tex, lv) = (c.arg(0), c.arg(1) as usize);
            let fmt = with(tex, |o| if let Obj::Texture(t) = o { (lv < t.levels.len()).then_some(t.fmt) } else { None }).flatten();
            let Some(fmt) = fmt else { return D3DERR_INVALIDCALL };
            addref(tex);
            let s = surface(c.cpu, Surface { fmt, of: Some((tex, lv)), own: None, refs: 1, usage: 0 });
            put(c.arg(2), s);
            D3D_OK
        })),
        ("LockRect", 5, m(|c| {
            with(c.arg(0), |o| match o {
                Obj::Texture(t) => match t.levels.get(c.arg(1) as usize) {
                    Some(l) => {
                        lock_rect(l, t.fmt, c.arg(2), c.arg(3));
                        D3D_OK
                    }
                    None => D3DERR_INVALIDCALL,
                },
                _ => D3DERR_INVALIDCALL,
            })
            .unwrap_or(D3DERR_INVALIDCALL)
        })),
        ("UnlockRect", 2, m(|c| {
            with(c.arg(0), |o| {
                if let Obj::Texture(t) = o {
                    t.dirty = true;
                }
            });
            D3D_OK
        })),
        ("AddDirtyRect", 2, m(|c| {
            with(c.arg(0), |o| {
                if let Obj::Texture(t) = o {
                    t.dirty = true;
                }
            });
            D3D_OK
        })),
    ]);
    let v = vtable(cpu, "IDirect3DTexture8", methods);
    let (at, _) = object(v);
    add(at, Obj::Texture(Texture { fmt, levels, gl: 0, dirty: true, refs: 1 }));
    let _ = usage;
    at
}

pub fn surface(cpu: &mut dyn Cpu, s: Surface) -> u32 {
    let mut methods: Vec<Method> = resource(1).into_iter().take(7).collect();
    methods.extend(vec![
        ("GetContainer", 3, m(|_| E_NOINTERFACE)),
        ("GetDesc", 2, m(|c| {
            let (fmt, usage, of, own) = match with(c.arg(0), |o| match o {
                Obj::Surface(s) => Some((s.fmt, s.usage, s.of, s.own.as_ref().map(|l| (l.w, l.h, l.size, l.pitch, l.mem)))),
                _ => None,
            })
            .flatten()
            {
                Some(x) => x,
                None => return D3DERR_INVALIDCALL,
            };
            let l = match (own, of) {
                (Some((w, h, size, pitch, mem)), _) => Level { mem, picture: None, pitch, w, h, size },
                (None, Some((t, lv))) => match with(t, |o| match o {
                    Obj::Texture(t) => t.levels.get(lv).map(|l| (l.w, l.h, l.size, l.pitch, l.mem)),
                    _ => None,
                })
                .flatten()
                {
                    Some((w, h, size, pitch, mem)) => Level { mem, picture: None, pitch, w, h, size },
                    None => return D3DERR_INVALIDCALL,
                },
                _ => return D3DERR_INVALIDCALL,
            };
            surface_desc(c.arg(1), fmt, usage, &l);
            D3D_OK
        })),
        ("LockRect", 4, m(|c| {
            let r = with(c.arg(0), |o| match o {
                Obj::Surface(s) => match (&s.own, s.of) {
                    (Some(l), _) => {
                        lock_rect(l, s.fmt, c.arg(1), c.arg(2));
                        None
                    }
                    (None, Some(of)) => Some((of, s.fmt)),
                    _ => None,
                },
                _ => None,
            })
            .flatten();
            if let Some(((t, lv), fmt)) = r {
                with(t, |o| {
                    if let Obj::Texture(t) = o
                        && let Some(l) = t.levels.get_mut(lv) {
                            lock_rect(l, fmt, c.arg(1), c.arg(2));
                            l.picture = crate::game::pictures::place(l.mem, l.w, l.h, fmt);
                        }
                });
            }
            D3D_OK
        })),
        ("UnlockRect", 1, m(|c| {
            if let Some(Some((t, _))) = with(c.arg(0), |o| if let Obj::Surface(s) = o { s.of } else { None }) {
                with(t, |o| {
                    if let Obj::Texture(t) = o {
                        t.dirty = true;
                    }
                });
            }
            D3D_OK
        })),
    ]);
    let v = vtable(cpu, "IDirect3DSurface8", methods);
    let (at, _) = object(v);
    add(at, Obj::Surface(s));
    at
}

/// A surface of its own memory (an image surface, a render target, the
/// back buffer as the game sees it).
pub fn own_surface(cpu: &mut dyn Cpu, w: u32, h: u32, fmt: u32, usage: u32) -> u32 {
    surface(cpu, Surface { fmt, of: None, own: Some(level(fmt, w, h)), refs: 1, usage })
}

pub fn create_buffer(cpu: &mut dyn Cpu, index: bool, size: u32, usage: u32, fvf_or_format: u32) -> u32 {
    log::debug!("{} buffer: {size} bytes, usage {usage:#x}, {fvf_or_format:#x}", if index { "index" } else { "vertex" });
    let mut methods = resource(if index { 6 } else { 5 });
    methods.extend(vec![
        ("Lock", 5, m(|c| {
            if with(c.arg(0), |o| matches!(o, Obj::Vertices(_))) == Some(true) {
                super::gpu::skin::over();
            }
            // (offset, size, BYTE** data, flags)
            let p = with(c.arg(0), |o| match o {
                Obj::Vertices(b) | Obj::Indices(b) => {
                    b.dirty = true;
                    b.mem + c.arg(1)
                }
                _ => 0,
            })
            .unwrap_or(0);
            put(c.arg(3), p);
            if p == 0 { D3DERR_INVALIDCALL } else { D3D_OK }
        })),
        ("Unlock", 1, m(|_| D3D_OK)),
        ("GetDesc", 2, m(move |c| {
            with(c.arg(0), |o| {
                if let Obj::Vertices(b) | Obj::Indices(b) = o {
                    let v = if index { vec![b.fvf_or_format, 6, b.usage, 0, b.size] } else { vec![0, 5, b.usage, 0, b.size, b.fvf_or_format] };
                    for (i, x) in v.into_iter().enumerate() {
                        unsafe { mem::write_u32(c.arg(1) + 4 * i as u32, x) };
                    }
                }
            });
            D3D_OK
        })),
    ]);
    let v = vtable(cpu, if index { "IDirect3DIndexBuffer8" } else { "IDirect3DVertexBuffer8" }, methods);
    let (at, _) = object(v);
    let b = Buffer { mem: heap::alloc(size.max(4)), size, fvf_or_format, usage, refs: 1, dirty: true };
    add(at, if index { Obj::Indices(b) } else { Obj::Vertices(b) });
    at
}

pub fn addref_any(at: u32) {
    addref(at);
}

pub fn release_any(at: u32) {
    release(at);
}

/// Binds a texture to the active unit, its changed levels uploaded first.
pub fn bind(at: u32) -> bool {
    use crate::gl;
    with(at, |o| {
        let Obj::Texture(t) = o else { return false };
        if t.gl == 0 {
            gl::GenTextures(1, &mut t.gl);
        }
        gl::BindTexture(gl::TEXTURE_2D, t.gl);
        if t.dirty {
            t.dirty = false;
            let Some(f) = format(t.fmt) else { return true };
            gl::PixelStorei(0x0CF5, 1); // GL_UNPACK_ALIGNMENT
            gl::TexParameteri(gl::TEXTURE_2D, 0x813D, t.levels.len() as i32 - 1); // GL_TEXTURE_MAX_LEVEL
            if std::env::var_os("WC3RUN_TEXLOG").is_some() {
                let l = &t.levels[0];
                let d = unsafe { mem::slice(l.mem(), l.size) };
                let nz = d.iter().filter(|&&b| b != 0).count();
                let alpha = if t.fmt == 21 { d.chunks(4).filter(|p| p[3] != 0).count() } else { 0 };
                log::info!("upload {at:#x}: format {:#x} {}x{} {} levels, {nz} of {} bytes not 0, {alpha} pixels with alpha", t.fmt, l.w, l.h, t.levels.len(), l.size);
            }
            for (i, l) in t.levels.iter().enumerate() {
                let p = l.mem() as usize as *const u8;
                if f.bytes == 0 {
                    gl::CompressedTexImage2D(gl::TEXTURE_2D, i as i32, f.internal, l.w as i32, l.h as i32, 0, l.size as i32, p);
                } else {
                    gl::TexImage2D(gl::TEXTURE_2D, i as i32, f.internal as i32, l.w as i32, l.h as i32, 0, f.format, f.kind, p);
                }
            }
        }
        true
    })
    .unwrap_or(false)
}
