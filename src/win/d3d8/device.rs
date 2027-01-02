//! IDirect3DDevice8: its state kept as D3D has it, put into GL before each
//! draw (transforms, render and texture stage states, lights, material).
//!
//! Transforms: D3D's row-major matrices for row vectors read as GL's
//! column-major ones for column vectors are the same; the view is loaded,
//! then the world multiplied. D3D's clip z is 0..1, GL's -1..1: the
//! projection is multiplied by a z fix. Viewports count from the top in
//! the back buffer's pixels, GL's from the bottom in the window's (Retina:
//! times the scale). Winding: both describe the same picture, so what's
//! clockwise on the screen is clockwise to both (y down or up).

use super::res::{self, Obj};
use super::*;
use crate::gl;

const IDENTITY: [f32; 16] = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Light {
    pub(super) raw: [u32; 26],
    pub(super) on: bool,
}

pub(super) struct Dev {
    pub(super) at: u32,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) world: [f32; 16],
    pub(super) view: [f32; 16],
    pub(super) proj: [f32; 16],
    pub(super) tex_m: [[f32; 16]; 8],
    pub(super) viewport: [u32; 6],
    /// Render states by number (D3D8's are below 256), their defaults
    /// till set: read ~60 times a draw.
    pub(super) rs: [u32; 256],
    pub(super) tss: [[u32; 32]; 8],
    pub(super) textures: [u32; 8],
    /// By index: in order (the first eight on are lit).
    pub(super) lights: std::collections::BTreeMap<u32, Light>,
    pub(super) material: [u32; 17],
    pub(super) fvf: u32,
    pub(super) stream: (u32, u32),
    pub(super) indices: (u32, u32),
    pub(super) back: u32,
    pub(super) depth: u32,
    pub(super) state_blocks: u32,
    /// How many times the lights or the view changed (what's lit is kept
    /// till then).
    pub(super) lit_by: u64,
}

static DEV: Mutex<Option<Dev>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Dev) -> R) -> R {
    f(DEV.lock().unwrap().as_mut().expect("a device"))
}

pub(super) fn with_dev<R>(f: impl FnOnce(&Dev) -> R) -> R {
    f(DEV.lock().unwrap().as_ref().expect("a device"))
}

pub(super) fn try_with_dev<R>(f: impl FnOnce(&Dev) -> R) -> Option<R> {
    DEV.lock().unwrap().as_ref().map(f)
}

/// The device object's address (one device).
pub fn object() -> u32 {
    DEV.lock().unwrap().as_ref().map(|d| d.at).unwrap_or(0)
}

fn rs_default(s: u32) -> u32 {
    match s {
        7 => 1,                    // ZENABLE
        8 => 3,                    // FILLMODE solid
        9 => 2,                    // SHADEMODE gouraud
        14 => 1,                   // ZWRITEENABLE
        19 => 2,                   // SRCBLEND one
        20 => 1,                   // DESTBLEND zero
        22 => 3,                   // CULLMODE ccw
        23 => 4,                   // ZFUNC lessequal
        25 => 8,                   // ALPHAFUNC always
        37 => 1f32.to_bits(),      // FOGEND
        38 => 1f32.to_bits(),      // FOGDENSITY
        60 => 0xFFFF_FFFF,         // TEXTUREFACTOR
        136 => 1,                  // CLIPPING
        137 => 1,                  // LIGHTING
        141 => 1,                  // COLORVERTEX
        142 => 1,                  // LOCALVIEWER
        145 => 1,                  // DIFFUSEMATERIALSOURCE color1
        146 => 2,                  // SPECULARMATERIALSOURCE color2
        168 => 0xF,                // COLORWRITEENABLE
        _ => 0,
    }
}

fn tss_default(stage: usize, t: usize) -> u32 {
    match t {
        1 => if stage == 0 { 4 } else { 1 }, // COLOROP modulate / disable
        2 => 2,                                // COLORARG1 texture
        3 => 1,                                // COLORARG2 current
        4 => if stage == 0 { 2 } else { 1 }, // ALPHAOP selectarg1 / disable
        5 => 2,
        6 => 1,
        11 => stage as u32,                    // TEXCOORDINDEX
        13 | 14 | 25 => 1,                     // ADDRESS wrap
        16 | 17 => 1,                          // MAG/MINFILTER point
        21 => 1,
        _ => 0,
    }
}

pub(super) fn rs(d: &Dev, s: u32) -> u32 {
    d.rs.get(s as usize).copied().unwrap_or_else(|| rs_default(s))
}

fn f32_of(v: u32) -> f32 {
    f32::from_bits(v)
}

fn read_m(at: u32) -> [f32; 16] {
    let mut m = [0f32; 16];
    for (i, v) in m.iter_mut().enumerate() {
        *v = f32::from_bits(unsafe { mem::read_u32(at + 4 * i as u32) });
    }
    m
}

fn write_m(at: u32, m: &[f32; 16]) {
    for (i, v) in m.iter().enumerate() {
        unsafe { mem::write_u32(at + 4 * i as u32, v.to_bits()) };
    }
}

/// The view set.
fn look(d: &mut Dev, m: [f32; 16]) {
    if d.view.map(f32::to_bits) != m.map(f32::to_bits) {
        d.view = m;
        d.lit_by += 1;
    }
}

/// A light changed: one off is another only once it's on.
fn light(d: &mut Dev, i: u32, f: impl FnOnce(&mut Light)) {
    let l = d.lights.entry(i).or_default();
    let was = *l;
    f(l);
    if *l != was && (l.on || was.on) {
        d.lit_by += 1;
    }
}

pub(super) fn mul(a: &[f32; 16], b: &[f32; 16]) -> [f32; 16] {
    // Row-major a * b (D3D's order).
    let mut r = [0f32; 16];
    for i in 0..4 {
        for j in 0..4 {
            r[i * 4 + j] = a[i * 4] * b[j] + a[i * 4 + 1] * b[4 + j] + a[i * 4 + 2] * b[8 + j] + a[i * 4 + 3] * b[12 + j];
        }
    }
    r
}

pub(super) fn color(argb: u32) -> [f32; 4] {
    [(argb >> 16 & 0xFF) as f32 / 255.0, (argb >> 8 & 0xFF) as f32 / 255.0, (argb & 0xFF) as f32 / 255.0, (argb >> 24) as f32 / 255.0]
}

/// D3DCAPS8 of a fixed-function device with no shaders (the game then
/// draws with FVFs and skins on the CPU).
pub fn caps(at: u32) {
    let f = |x: f32| x.to_bits();
    let v: [u32; 53] = [
        1, 0, 0x2_0000, 0, 0, 0x8000_0001, 0, 0x90650, 0x8F2, 0x0033_6191, 0xFF, 0x1FFF, 0x1FFF, 0xFF, 0x84208, 0x4405,
        0x0303_0700, 0x0303_0700, 0, 0x3F, 0, 0x1F, 4096, 4096, 0, 8192, 4096, 16, f(1e10), f(-1e8), f(-1e8), f(1e8), f(1e8),
        f(0.0), 0xFF, 8, 0x03FF_FFFF, 8, 4, 0x3B, 8, 6, 0, 0, f(64.0), 0xF_FFFF, 0xF_FFFF, 1, 256, 0, 0, 0, f(0.0),
    ];
    for (i, x) in v.iter().enumerate() {
        unsafe { mem::write_u32(at + 4 * i as u32, *x) };
    }
}

pub fn create(c: &mut Call) -> u64 {
    // (adapter, type, focus window, behavior, D3DPRESENT_PARAMETERS*, out)
    let pp = c.arg(5);
    let r = |i: u32| unsafe { mem::read_u32(pp + 4 * i) };
    let hwnd = if r(6) != 0 { r(6) } else { c.arg(3) };
    let (mut w, mut h) = (r(0), r(1));
    if (w == 0 || h == 0)
        && let Some(win) = window::window(hwnd) {
            (w, h) = ((win.rect.2 - win.rect.0) as u32, (win.rect.3 - win.rect.1) as u32);
        }
    // Direct3D's single precision on the calling thread, unless
    // D3DCREATE_FPU_PRESERVE: Windows players simulate in it.
    if c.arg(4) & 2 == 0 {
        super::super::x87::direct3d();
    }
    log::info!("CreateDevice: behavior {:#x}, FPU control word now {:#x}", c.arg(4), super::super::x87::cw());
    let made = if super::gpu::on() { super::gpu::create(hwnd) } else { host::gl_create(hwnd) };
    if let Err(e) = made {
        log::error!("CreateDevice: {e}");
        return D3DERR_NOTAVAILABLE;
    }
    log::info!("Direct3D 8 device on {hwnd:#x}: {w}x{h}, format {}, windowed {}", r(2), r(7));
    let v = vtable(c.cpu, "IDirect3DDevice8", methods());
    let (at, _) = super::object(v);
    let back = res::own_surface(c.cpu, w, h, 22, 1);
    let depth = res::own_surface(c.cpu, w, h, 75, 2);
    *DEV.lock().unwrap() = Some(Dev {
        at,
        width: w,
        height: h,
        world: IDENTITY,
        view: IDENTITY,
        proj: IDENTITY,
        tex_m: [IDENTITY; 8],
        viewport: [0, 0, w, h, 0, 1f32.to_bits()],
        rs: std::array::from_fn(|s| rs_default(s as u32)),
        tss: std::array::from_fn(|s| std::array::from_fn(|t| tss_default(s, t))),
        textures: [0; 8],
        lights: std::collections::BTreeMap::new(),
        material: [0; 17],
        fvf: 0,
        stream: (0, 0),
        indices: (0, 0),
        back,
        depth,
        state_blocks: 0,
        lit_by: 0,
    });
    put(c.arg(6), at);
    D3D_OK
}

fn viewport(d: &Dev) {
    let s = host::scale();
    let [x, y, w, h, n, f] = d.viewport;
    let gy = d.height as i32 - y as i32 - h as i32;
    gl::Viewport((x as f64 * s) as i32, (gy as f64 * s) as i32, (w as f64 * s) as i32, (h as f64 * s) as i32);
    gl::DepthRange(f32_of(n) as f64, f32_of(f) as f64);
}

fn blend(b: u32) -> u32 {
    match b {
        1 => 0,
        2 => 1,
        3 => 0x0300,
        4 => 0x0301,
        5 => 0x0302,
        6 => 0x0303,
        7 => 0x0304,
        8 => 0x0305,
        9 => 0x0306,
        10 => 0x0307,
        11 => 0x0308,
        _ => 1,
    }
}

fn cmp(f: u32) -> u32 {
    0x200 + f.clamp(1, 8) - 1
}

/// The render states into GL.
fn states(d: &Dev, rhw: bool) {
    let on = |cap: u32, b: bool| if b { gl::Enable(cap) } else { gl::Disable(cap) };
    on(0x0B71, rs(d, 7) != 0); // GL_DEPTH_TEST
    gl::DepthFunc(cmp(rs(d, 23)));
    gl::DepthMask((rs(d, 14) != 0) as u8);
    on(0x0BC0, rs(d, 15) != 0); // GL_ALPHA_TEST
    gl::AlphaFunc(cmp(rs(d, 25)), (rs(d, 24) & 0xFF) as f32 / 255.0);
    on(0x0BE2, rs(d, 27) != 0); // GL_BLEND
    gl::BlendFunc(blend(rs(d, 19)), blend(rs(d, 20)));
    gl::FrontFace(0x0901); // GL_CCW
    match rs(d, 22) {
        2 => {
            gl::Enable(0x0B44);
            gl::CullFace(0x0405) // D3DCULL_CW: the clockwise ones, GL's back
        }
        3 => {
            gl::Enable(0x0B44);
            gl::CullFace(0x0404) // D3DCULL_CCW: the counter-clockwise, GL's front
        }
        _ => gl::Disable(0x0B44),
    }
    gl::ShadeModel(if rs(d, 9) == 1 { 0x1D00 } else { 0x1D01 });
    gl::PolygonMode(0x0408, match rs(d, 8) {
        1 => 0x1B00,
        2 => 0x1B01,
        _ => 0x1B02,
    });
    let cw = rs(d, 168);
    gl::ColorMask((cw & 1 != 0) as u8, (cw & 2 != 0) as u8, (cw & 4 != 0) as u8, (cw & 8 != 0) as u8);
    let bias = rs(d, 47);
    if bias != 0 {
        gl::Enable(0x8037);
        gl::PolygonOffset(0.0, -(bias as f32));
    } else {
        gl::Disable(0x8037);
    }
    // Fog: table (pixel) fog by distance; vertex fog of pretransformed
    // vertices is the specular alpha (not done).
    let fog = rs(d, 28) != 0 && !rhw;
    on(0x0B60, fog);
    if fog {
        let mode = if rs(d, 35) != 0 { rs(d, 35) } else { rs(d, 140) };
        gl::Fogi(0x0B65, match mode {
            1 => 0x0800,
            2 => 0x0801,
            _ => 0x2601,
        });
        gl::Fogf(0x0B63, f32_of(rs(d, 36)));
        gl::Fogf(0x0B64, f32_of(rs(d, 37)));
        gl::Fogf(0x0B62, f32_of(rs(d, 38)));
        gl::Fogfv(0x0B66, color(rs(d, 34)).as_ptr());
    }
}

/// The transforms: pretransformed vertices in the back buffer's pixels
/// (D3D's pixel centres on integers, GL's on halves), else view * world
/// and the projection with its z fixed.
fn transforms(d: &Dev, rhw: bool) {
    gl::MatrixMode(gl::PROJECTION);
    gl::LoadIdentity();
    if rhw {
        let [x, y, w, h, ..] = d.viewport;
        gl::Ortho(x as f64 - 0.5, (x + w) as f64 - 0.5, (y + h) as f64 - 0.5, y as f64 - 0.5, 0.0, -1.0);
        gl::MatrixMode(gl::MODELVIEW);
        gl::LoadIdentity();
        return;
    }
    let fix: [f32; 16] = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 2., 0., 0., 0., -1., 1.];
    gl::MultMatrixf(fix.as_ptr());
    gl::MultMatrixf(d.proj.as_ptr());
    gl::MatrixMode(gl::MODELVIEW);
    gl::LoadMatrixf(d.view.as_ptr());
    lights(d);
    gl::MultMatrixf(d.world.as_ptr());
}

fn lights(d: &Dev) {
    let lit = rs(d, 137) != 0;
    if !lit {
        gl::Disable(0x0B50);
        return;
    }
    gl::Enable(0x0B50); // GL_LIGHTING
    gl::LightModelfv(0x0B53, color(rs(d, 139)).as_ptr()); // ambient
    gl::LightModeli(0x0B51, rs(d, 142) as i32); // local viewer
    let mut n = 0u32;
    let mut on: Vec<&Light> = d.lights.values().filter(|l| l.on).collect();
    on.truncate(8);
    for l in on {
        let gl_l = 0x4000 + n;
        n += 1;
        let r = |i: usize| f32::from_bits(l.raw[i]);
        let v4 = |i: usize| [r(i), r(i + 1), r(i + 2), r(i + 3)];
        gl::Enable(gl_l);
        gl::Lightfv(gl_l, 0x1201, v4(1).as_ptr());
        gl::Lightfv(gl_l, 0x1202, v4(5).as_ptr());
        gl::Lightfv(gl_l, 0x1200, v4(9).as_ptr());
        let (pos, dir) = ([r(13), r(14), r(15)], [r(16), r(17), r(18)]);
        match l.raw[0] {
            3 => {
                gl::Lightfv(gl_l, 0x1203, [-dir[0], -dir[1], -dir[2], 0.0].as_ptr());
                gl::Lightf(gl_l, 0x1206, 180.0);
            }
            t => {
                gl::Lightfv(gl_l, 0x1203, [pos[0], pos[1], pos[2], 1.0].as_ptr());
                gl::Lightf(gl_l, 0x1207, r(21));
                gl::Lightf(gl_l, 0x1208, r(22));
                gl::Lightf(gl_l, 0x1209, r(23));
                if t == 2 {
                    gl::Lightfv(gl_l, 0x1204, dir.as_ptr());
                    gl::Lightf(gl_l, 0x1206, (r(25).to_degrees() / 2.0).clamp(0.0, 90.0));
                    gl::Lightf(gl_l, 0x1205, r(20).clamp(0.0, 128.0));
                } else {
                    gl::Lightf(gl_l, 0x1206, 180.0);
                }
            }
        }
    }
    for i in n..8 {
        gl::Disable(0x4000 + i);
    }
    let r = |i: usize| f32::from_bits(d.material[i]);
    let v4 = |i: usize| [r(i), r(i + 1), r(i + 2), r(i + 3)];
    gl::Materialfv(0x0408, 0x1201, v4(0).as_ptr());
    gl::Materialfv(0x0408, 0x1200, v4(4).as_ptr());
    gl::Materialfv(0x0408, 0x1202, v4(8).as_ptr());
    gl::Materialfv(0x0408, 0x1600, v4(12).as_ptr());
    gl::Materialf(0x0408, 0x1601, r(16).clamp(0.0, 128.0));
}

fn arg_src(a: u32) -> u32 {
    match a & 0xF {
        0 | 4 => 0x8577, // diffuse, specular: primary colour
        1 => 0x8578,     // current: previous
        2 => 0x1702,     // texture
        3 => 0x8576,     // tfactor: constant
        _ => 0x8578,
    }
}

fn arg_op(a: u32, alpha: bool) -> u32 {
    let comp = a & 0x10 != 0;
    if alpha || a & 0x20 != 0 {
        if comp { 0x0303 } else { 0x0302 }
    } else if comp {
        0x0301
    } else {
        0x0300
    }
}

/// One stage's colour or alpha operation as GL's combiner.
fn combine(op: u32, a1: u32, a2: u32, alpha: bool) {
    let (mode_p, src0, opr0, scale_p) = if alpha { (0x8572, 0x8588, 0x8598, 0x0D1C) } else { (0x8571, 0x8580, 0x8590, 0x8573) };
    let set = |i: u32, a: u32| {
        gl::TexEnvi(0x2300, src0 + i, arg_src(a) as i32);
        gl::TexEnvi(0x2300, opr0 + i, arg_op(a, alpha) as i32);
    };
    let (mode, scale) = match op {
        2 => (0x1E01, 1.0),
        3 => (0x1E01, 1.0),
        4 => (0x2100, 1.0),
        5 => (0x2100, 2.0),
        6 => (0x2100, 4.0),
        7 => (0x0104, 1.0),
        8 => (0x8574, 1.0),
        9 => (0x8574, 2.0),
        10 => (0x84E7, 1.0),
        12..=16 => (0x8575, 1.0),
        _ => (0x2100, 1.0),
    };
    gl::TexEnvi(0x2300, mode_p, mode);
    gl::TexEnvf(0x2300, scale_p, scale);
    if op == 3 {
        set(0, a2);
    } else {
        set(0, a1);
        set(1, a2);
    }
    if (12..=16).contains(&op) {
        let s = match op {
            12 => 0x8577,
            13 => 0x1702,
            14 => 0x8576,
            _ => 0x8578,
        };
        gl::TexEnvi(0x2300, src0 + 2, s);
        gl::TexEnvi(0x2300, opr0 + 2, 0x0302);
    }
}

fn filter(f: u32) -> u32 {
    if f >= 2 { 0x2601 } else { 0x2600 }
}

fn address(a: u32) -> i32 {
    match a {
        2 => 0x8370,  // mirrored repeat
        3 => 0x812F,  // clamp to edge
        4 => 0x812D,  // clamp to border
        _ => 0x2901,  // repeat
    }
}

/// The texture stages, as many as are on (a disabled colour op ends them);
/// the texture coordinate sets they read.
fn stages(d: &Dev) -> Vec<u32> {
    let mut sets = Vec::new();
    for s in 0..4usize {
        gl::ActiveTexture(gl::TEXTURE0 + s as u32);
        let t = &d.tss[s];
        if t[1] == 1 {
            gl::Disable(gl::TEXTURE_2D);
            for r in s..4 {
                gl::ActiveTexture(gl::TEXTURE0 + r as u32);
                gl::Disable(gl::TEXTURE_2D);
            }
            break;
        }
        let tex = d.textures[s];
        if tex != 0 && res::bind(tex) {
            gl::Enable(gl::TEXTURE_2D);
            gl::TexParameteri(gl::TEXTURE_2D, 0x2800, filter(t[16]) as i32);
            let min = match (t[17] >= 2, t[18]) {
                (false, 0) => 0x2600,
                (true, 0) => 0x2601,
                (false, 1) => 0x2700,
                (true, 1) => 0x2701,
                (false, _) => 0x2702,
                (true, _) => 0x2703,
            };
            gl::TexParameteri(gl::TEXTURE_2D, 0x2801, min);
            gl::TexParameteri(gl::TEXTURE_2D, 0x2802, address(t[13]));
            gl::TexParameteri(gl::TEXTURE_2D, 0x2803, address(t[14]));
        } else {
            gl::Disable(gl::TEXTURE_2D);
        }
        gl::TexEnvi(0x2300, 0x2200, 0x8570); // GL_COMBINE
        gl::TexEnvfv(0x2300, 0x2201, color(rs(d, 60)).as_ptr());
        combine(t[1], t[2], t[3], false);
        let aop = if t[4] == 1 { 3 } else { t[4] };
        combine(aop, t[5], if t[4] == 1 { 1 } else { t[6] }, true);
        // Texture transform (2 coordinates: D3D's translation in row 3).
        gl::MatrixMode(gl::TEXTURE);
        if t[24] & 0xFF == 2 {
            let m = &d.tex_m[s];
            let g = [m[0], m[1], 0., 0., m[4], m[5], 0., 0., 0., 0., 1., 0., m[8], m[9], 0., 1.];
            gl::LoadMatrixf(g.as_ptr());
        } else {
            gl::LoadIdentity();
        }
        sets.push(t[11] & 0xFFFF);
    }
    gl::ActiveTexture(gl::TEXTURE0);
    sets
}

/// A vertex format's layout: position size (3, or 4 with RHW), offsets
/// of normal, diffuse, specular, texture coordinates (and their sizes),
/// the stride.
struct Layout {
    rhw: bool,
    normal: Option<u32>,
    diffuse: Option<u32>,
    tex: Vec<(u32, i32)>,
    stride: u32,
}

fn layout(fvf: u32) -> Layout {
    let mut o = match fvf & 0xE {
        2 => 12,
        4 => 16,
        6 => 16,
        8 => 20,
        0xA => 24,
        0xC => 28,
        0xE => 32,
        _ => 12,
    };
    let rhw = fvf & 0xE == 4;
    let mut take = |n: u32, b: bool| {
        if b {
            let at = o;
            o += n;
            Some(at)
        } else {
            None
        }
    };
    let normal = take(12, fvf & 0x10 != 0);
    take(4, fvf & 0x20 != 0);
    let diffuse = take(4, fvf & 0x40 != 0);
    take(4, fvf & 0x80 != 0);
    let mut tex = Vec::new();
    for i in 0..(fvf >> 8 & 0xF) {
        let n = match fvf >> (16 + 2 * i) & 3 {
            0 => 2,
            1 => 3,
            2 => 4,
            _ => 1,
        };
        tex.push((o, n));
        o += 4 * n as u32;
    }
    Layout { rhw, normal, diffuse, tex, stride: o }
}

fn prim(kind: u32, count: u32) -> (u32, i32) {
    match kind {
        1 => (0, count as i32),
        2 => (1, 2 * count as i32),
        3 => (3, count as i32 + 1),
        4 => (4, 3 * count as i32),
        5 => (5, count as i32 + 2),
        6 => (6, count as i32 + 2),
        _ => (4, 3 * count as i32),
    }
}

/// Everything set, the vertex arrays pointed at `base` (guest memory).
fn prepare(base: u32, stride: u32) {
    let d = DEV.lock().unwrap();
    let d = d.as_ref().unwrap();
    let l = layout(d.fvf);
    let stride = if stride == 0 { l.stride } else { stride };
    if let Some(t) = std::env::var("WC3RUN_DRAWLOG").ok().and_then(|v| u32::from_str_radix(v.trim_start_matches("0x"), 16).ok())
        && d.textures[0] == t {
            let st: Vec<_> = d.rs.iter().enumerate().filter(|&(k, v)| *v != rs_default(k as u32)).map(|(k, v)| format!("{k}={v:#x}")).collect();
            let m: Vec<String> = d.material.iter().map(|x| format!("{:.2}", f32::from_bits(*x))).collect();
            let v: Vec<String> = (0..16).map(|i| format!("{:.2}", f32::from_bits(unsafe { mem::read_u32(base + 4 * i) }))).collect();
            log::info!("draw tex {t:#x} fvf {:#x} stride {stride} vp {:?} rs [{}] material [{}] tss0 {:?} first vertex {:?} proj {:?} view {:?} world {:?} tex {:?}", d.fvf, d.viewport, st.join(" "), m.join(" "), &d.tss[0][..25], v, d.proj, d.view, d.world, d.tex_m[0]);
        }
    viewport(d);
    states(d, l.rhw);
    transforms(d, l.rhw);
    if l.rhw {
        gl::Disable(0x0B50);
    }
    let sets = stages(d);
    let p = |o: u32| (base + o) as usize as *const u8;
    gl::EnableClientState(0x8074);
    gl::VertexPointer(3, 0x1406, stride as i32, p(0));
    match l.normal {
        Some(o) if !l.rhw => {
            gl::EnableClientState(0x8075);
            gl::NormalPointer(0x1406, stride as i32, p(o));
        }
        _ => gl::DisableClientState(0x8075),
    }
    let lit = rs(d, 137) != 0 && !l.rhw;
    match l.diffuse {
        Some(o) => {
            gl::EnableClientState(0x8076);
            gl::ColorPointer(0x80E1, 0x1401, stride as i32, p(o)); // GL_BGRA
            if lit && rs(d, 141) != 0 && rs(d, 145) == 1 {
                gl::ColorMaterial(0x0408, 0x1201);
                gl::Enable(0x0B57);
            } else {
                gl::Disable(0x0B57);
            }
        }
        None => {
            gl::DisableClientState(0x8076);
            gl::Disable(0x0B57);
            gl::Color4f(1.0, 1.0, 1.0, 1.0);
        }
    }
    for s in 0..4u32 {
        gl::ClientActiveTexture(gl::TEXTURE0 + s);
        match sets.get(s as usize).and_then(|&i| l.tex.get(i as usize)) {
            Some(&(o, n)) => {
                gl::EnableClientState(0x8078);
                gl::TexCoordPointer(n, 0x1406, stride as i32, p(o));
            }
            None => gl::DisableClientState(0x8078),
        }
    }
    gl::ClientActiveTexture(gl::TEXTURE0);
}

fn draw(kind: u32, start: u32, count: u32) {
    if super::gpu::on() {
        return super::gpu::draw(kind, count, super::gpu::Src::Stream { start });
    }
    let (vb, stride) = with(|d| d.stream);
    let base = res::with(vb, |o| if let Obj::Vertices(b) = o { b.mem } else { 0 }).unwrap_or(0);
    if base == 0 {
        return;
    }
    prepare(base, stride);
    let (mode, n) = prim(kind, count);
    gl::DrawArrays(mode, start as i32, n);
}

fn draw_indexed(kind: u32, min: u32, num: u32, start_index: u32, count: u32) {
    if super::gpu::on() {
        return super::gpu::draw(kind, count, super::gpu::Src::Indexed { min, num, start: start_index });
    }
    let ((vb, stride), (ib, basev)) = with(|d| (d.stream, d.indices));
    let vbase = res::with(vb, |o| if let Obj::Vertices(b) = o { b.mem } else { 0 }).unwrap_or(0);
    let ibuf = res::with(ib, |o| if let Obj::Indices(b) = o { Some((b.mem, b.fvf_or_format)) } else { None }).flatten();
    let Some((imem, ifmt)) = ibuf else { return };
    if vbase == 0 {
        return;
    }
    let stride = if stride == 0 { with(|d| layout(d.fvf).stride) } else { stride };
    prepare(vbase + basev * stride, stride);
    let (mode, n) = prim(kind, count);
    let (kind, size) = if ifmt == 102 { (0x1405, 4) } else { (0x1403, 2) };
    gl::DrawElements(mode, n, kind, (imem + start_index * size) as usize as *const u8);
    gl_check("DrawIndexedPrimitive");
}

/// GL's errors logged (WC3RUN_GLCHECK=1: debugging).
fn gl_check(at: &str) {
    if std::env::var_os("WC3RUN_GLCHECK").is_some() {
        loop {
            let e = gl::GetError();
            if e == 0 {
                break;
            }
            log::warn!("GL error {e:#x} at {at}");
        }
    }
}

/// The depth of the whole viewport made the farthest (`frame_cameras`: a
/// model over the world, whatever's nearer there).
pub(crate) fn clear_depth() {
    clear_rects(&[whole_viewport()], 2, 0, 1.0, 0);
}

fn whole_viewport() -> (i32, i32, i32, i32) {
    let v = with(|d| d.viewport);
    (v[0] as i32, v[1] as i32, (v[0] + v[2]) as i32, (v[1] + v[3]) as i32)
}

fn clear(c: &mut Call) -> u64 {
    // (count, rects, flags, color, z, stencil)
    let (n, rects, flags, argb, z, stencil) = (c.arg(1), c.arg(2), c.arg(3), c.arg(4), f32_of(c.arg(5)), c.arg(6));
    let rects: Vec<(i32, i32, i32, i32)> = if n == 0 || rects == 0 {
        vec![whole_viewport()]
    } else {
        (0..n).map(|i| {
            let r = |k: u32| unsafe { mem::read_u32(rects + 16 * i + 4 * k) } as i32;
            (r(0), r(1), r(2), r(3))
        }).collect()
    };
    clear_rects(&rects, flags, argb, z, stencil);
    D3D_OK
}

fn clear_rects(rects: &[(i32, i32, i32, i32)], flags: u32, argb: u32, z: f32, stencil: u32) {
    if super::gpu::on() {
        super::gpu::clear(rects, flags, argb, z);
        return;
    }
    let (h, s) = (with(|d| d.height), host::scale());
    let col = color(argb);
    gl::ClearColor(col[0], col[1], col[2], col[3]);
    gl::ClearDepth(z as f64);
    gl::ClearStencil(stencil as i32);
    gl::ColorMask(1, 1, 1, 1);
    gl::DepthMask(1);
    let mut mask = 0;
    if flags & 1 != 0 {
        mask |= 0x4000;
    }
    if flags & 2 != 0 {
        mask |= 0x100;
    }
    if flags & 4 != 0 {
        mask |= 0x400;
    }
    for &(x0, y0, x1, y1) in rects {
        gl::Enable(0x0C11);
        gl::Scissor((x0 as f64 * s) as i32, ((h as i32 - y1) as f64 * s) as i32, ((x1 - x0) as f64 * s) as i32, ((y1 - y0) as f64 * s) as i32);
        gl::Clear(mask);
        gl::Disable(0x0C11);
    }
}

fn methods() -> Vec<Method> {
    vec![
        ("QueryInterface", 3, m(|_| E_NOINTERFACE)),
        ("AddRef", 1, m(|_| 1)),
        ("Release", 1, m(|_| 0)),
        ("TestCooperativeLevel", 1, m(|_| D3D_OK)),
        ("GetAvailableTextureMem", 1, m(|_| 256 << 20)),
        ("ResourceManagerDiscardBytes", 2, m(|_| D3D_OK)),
        ("GetDirect3D", 2, None),
        ("GetDeviceCaps", 2, m(|c| {
            caps(c.arg(1));
            D3D_OK
        })),
        ("GetDisplayMode", 2, m(|c| {
            let (w, h) = with(|d| (d.width, d.height));
            for (i, v) in [w, h, 60, 22].into_iter().enumerate() {
                unsafe { mem::write_u32(c.arg(1) + 4 * i as u32, v) };
            }
            D3D_OK
        })),
        ("GetCreationParameters", 2, None),
        ("SetCursorProperties", 4, m(|_| D3D_OK)),
        ("SetCursorPosition", 4, m(|_| 0)),
        ("ShowCursor", 2, m(|_| 0)),
        ("CreateAdditionalSwapChain", 3, None),
        ("Reset", 2, m(|c| {
            let pp = c.arg(1);
            let (w, h) = unsafe { (mem::read_u32(pp), mem::read_u32(pp + 4)) };
            with(|d| {
                if w != 0 && h != 0 {
                    (d.width, d.height) = (w, h);
                }
                d.viewport = [0, 0, d.width, d.height, 0, 1f32.to_bits()];
            });
            log::info!("Reset: {w}x{h}");
            D3D_OK
        })),
        ("Present", 5, m(|c| {
            crate::game::join::frame(c.cpu);
            crate::game::loading::frame(c.cpu);
            crate::game::loading::picture();
            crate::game::load_save::frame(c.cpu);
            crate::game::inspector::frame(c.cpu);
            crate::game::frame_cage::frame(c.cpu);
            crate::game::frame_scroll::frame(c.cpu);
            crate::game::frame_hud::frame(c.cpu);
            crate::game::reforged_input::frame(c.cpu);
            crate::game::frame_events::frame(c.cpu);
            crate::game::equipment_panel::frame(c.cpu);
            if super::gpu::on() {
                super::gpu::present();
                return D3D_OK;
            }
            host::gl_swap();
            host::pump_frame();
            D3D_OK
        })),
        ("GetBackBuffer", 4, m(|c| {
            let b = with(|d| d.back);
            res::addref_any(b);
            put(c.arg(3), b);
            D3D_OK
        })),
        ("GetRasterStatus", 2, m(|c| {
            unsafe {
                mem::write_u32(c.arg(1), 0);
                mem::write_u32(c.arg(1) + 4, 0);
            }
            D3D_OK
        })),
        ("SetGammaRamp", 3, m(|_| 0)),
        ("GetGammaRamp", 2, m(|c| {
            let b: Vec<u8> = (0..3).flat_map(|_| (0..256u32).flat_map(|i| ((i * 257) as u16).to_le_bytes())).collect();
            unsafe { mem::write(c.arg(1), &b) };
            0
        })),
        ("CreateTexture", 8, m(|c| {
            // (w, h, levels, usage, format, pool, out)
            if res::format(c.arg(5)).is_none() {
                log::warn!("CreateTexture: format {:#x}", c.arg(5));
                return D3DERR_INVALIDCALL;
            }
            let t = { let a = c.args(); res::create_texture(c.cpu, a[1], a[2], a[3], a[4], a[5]) };
            put(c.arg(7), t);
            D3D_OK
        })),
        ("CreateVolumeTexture", 9, None),
        ("CreateCubeTexture", 7, None),
        ("CreateVertexBuffer", 6, m(|c| {
            let b = { let a = c.args(); res::create_buffer(c.cpu, false, a[1], a[2], a[3]) };
            put(c.arg(5), b);
            D3D_OK
        })),
        ("CreateIndexBuffer", 6, m(|c| {
            let b = { let a = c.args(); res::create_buffer(c.cpu, true, a[1], a[2], a[3]) };
            put(c.arg(5), b);
            D3D_OK
        })),
        ("CreateRenderTarget", 7, None),
        ("CreateDepthStencilSurface", 6, m(|c| {
            let s = { let a = c.args(); res::own_surface(c.cpu, a[1], a[2], a[3], 2) };
            put(c.arg(5), s);
            D3D_OK
        })),
        ("CreateImageSurface", 5, m(|c| {
            let s = { let a = c.args(); res::own_surface(c.cpu, a[1], a[2], a[3], 0) };
            put(c.arg(4), s);
            D3D_OK
        })),
        ("CopyRects", 6, None),
        ("UpdateTexture", 3, None),
        ("GetFrontBuffer", 2, None),
        ("SetRenderTarget", 3, m(|c| {
            let back = with(|d| d.back);
            if c.arg(1) != 0 && c.arg(1) != back {
                log::warn!("SetRenderTarget: not the back buffer (not done)");
            }
            D3D_OK
        })),
        ("GetRenderTarget", 2, m(|c| {
            let b = with(|d| d.back);
            res::addref_any(b);
            put(c.arg(1), b);
            D3D_OK
        })),
        ("GetDepthStencilSurface", 2, m(|c| {
            let b = with(|d| d.depth);
            res::addref_any(b);
            put(c.arg(1), b);
            D3D_OK
        })),
        ("BeginScene", 1, m(|_| {
            crate::game::screen::scene();
            D3D_OK
        })),
        ("EndScene", 1, m(|_| D3D_OK)),
        ("Clear", 7, m(clear)),
        ("SetTransform", 3, m(|c| {
            let mtx = read_m(c.arg(2));
            with(|d| match c.arg(1) {
                2 => look(d, mtx),
                3 => d.proj = mtx,
                256 => d.world = mtx,
                t @ 16..=23 => d.tex_m[(t - 16) as usize] = mtx,
                _ => {}
            });
            D3D_OK
        })),
        ("GetTransform", 3, m(|c| {
            let mtx = with(|d| match c.arg(1) {
                2 => d.view,
                3 => d.proj,
                256 => d.world,
                t @ 16..=23 => d.tex_m[(t - 16) as usize],
                _ => IDENTITY,
            });
            write_m(c.arg(2), &mtx);
            D3D_OK
        })),
        ("MultiplyTransform", 3, m(|c| {
            let mtx = read_m(c.arg(2));
            with(|d| match c.arg(1) {
                2 => look(d, mul(&mtx, &d.view)),
                3 => d.proj = mul(&mtx, &d.proj),
                256 => d.world = mul(&mtx, &d.world),
                _ => {}
            });
            D3D_OK
        })),
        ("SetViewport", 2, m(|c| {
            let v: [u32; 6] = std::array::from_fn(|i| unsafe { mem::read_u32(c.arg(1) + 4 * i as u32) });
            with(|d| d.viewport = v);
            D3D_OK
        })),
        ("GetViewport", 2, m(|c| {
            let v = with(|d| d.viewport);
            for (i, x) in v.iter().enumerate() {
                unsafe { mem::write_u32(c.arg(1) + 4 * i as u32, *x) };
            }
            D3D_OK
        })),
        ("SetMaterial", 2, m(|c| {
            let v: [u32; 17] = std::array::from_fn(|i| unsafe { mem::read_u32(c.arg(1) + 4 * i as u32) });
            with(|d| d.material = v);
            D3D_OK
        })),
        ("GetMaterial", 2, m(|c| {
            let v = with(|d| d.material);
            for (i, x) in v.iter().enumerate() {
                unsafe { mem::write_u32(c.arg(1) + 4 * i as u32, *x) };
            }
            D3D_OK
        })),
        ("SetLight", 3, m(|c| {
            let raw: [u32; 26] = std::array::from_fn(|i| unsafe { mem::read_u32(c.arg(2) + 4 * i as u32) });
            with(|d| light(d, c.arg(1), |l| l.raw = raw));
            D3D_OK
        })),
        ("GetLight", 3, None),
        ("LightEnable", 3, m(|c| {
            with(|d| light(d, c.arg(1), |l| l.on = c.arg(2) != 0));
            D3D_OK
        })),
        ("GetLightEnable", 3, None),
        ("SetClipPlane", 3, m(|_| D3D_OK)),
        ("GetClipPlane", 3, None),
        ("SetRenderState", 3, m(|c| {
            with(|d| {
                if let Some(v) = d.rs.get_mut(c.arg(1) as usize) {
                    *v = c.arg(2);
                }
            });
            D3D_OK
        })),
        ("GetRenderState", 3, m(|c| {
            let v = with(|d| rs(d, c.arg(1)));
            put(c.arg(2), v);
            D3D_OK
        })),
        ("BeginStateBlock", 1, None),
        ("EndStateBlock", 2, None),
        ("ApplyStateBlock", 2, m(|_| D3D_OK)),
        ("CaptureStateBlock", 2, m(|_| D3D_OK)),
        ("DeleteStateBlock", 2, m(|_| D3D_OK)),
        ("CreateStateBlock", 3, m(|c| {
            let n = with(|d| {
                d.state_blocks += 1;
                d.state_blocks
            });
            put(c.arg(2), n);
            D3D_OK
        })),
        ("SetClipStatus", 2, m(|_| D3D_OK)),
        ("GetClipStatus", 2, None),
        ("GetTexture", 3, m(|c| {
            let t = with(|d| d.textures.get(c.arg(1) as usize).copied().unwrap_or(0));
            if t != 0 {
                res::addref_any(t);
            }
            put(c.arg(2), t);
            D3D_OK
        })),
        ("SetTexture", 3, m(|c| {
            let (s, t) = (c.arg(1) as usize, c.arg(2));
            if s < 8 {
                if t != 0 {
                    res::addref_any(t);
                }
                let old = with(|d| std::mem::replace(&mut d.textures[s], t));
                if old != 0 {
                    res::release_any(old);
                }
            }
            D3D_OK
        })),
        ("GetTextureStageState", 4, m(|c| {
            let v = with(|d| d.tss.get(c.arg(1) as usize).and_then(|s| s.get(c.arg(2) as usize)).copied().unwrap_or(0));
            put(c.arg(3), v);
            D3D_OK
        })),
        ("SetTextureStageState", 4, m(|c| {
            with(|d| {
                if let Some(v) = d.tss.get_mut(c.arg(1) as usize).and_then(|s| s.get_mut(c.arg(2) as usize)) {
                    *v = c.arg(3);
                }
            });
            D3D_OK
        })),
        ("ValidateDevice", 2, m(|c| {
            put(c.arg(1), 1);
            D3D_OK
        })),
        ("GetInfo", 4, m(|_| 1)), // S_FALSE
        ("SetPaletteEntries", 3, m(|_| D3D_OK)),
        ("GetPaletteEntries", 3, None),
        ("SetCurrentTexturePalette", 2, m(|_| D3D_OK)),
        ("GetCurrentTexturePalette", 2, None),
        ("DrawPrimitive", 4, m(|c| {
            note_site(c.esp);
            draw(c.arg(1), c.arg(2), c.arg(3));
            D3D_OK
        })),
        ("DrawIndexedPrimitive", 6, m(|c| {
            note_site(c.esp);
            draw_indexed(c.arg(1), c.arg(2), c.arg(3), c.arg(4), c.arg(5));
            D3D_OK
        })),
        ("DrawPrimitiveUP", 5, m(|c| {
            note_site(c.esp);
            // (type, count, data, stride)
            if super::gpu::on() {
                super::gpu::draw(c.arg(1), c.arg(2), super::gpu::Src::Up { data: c.arg(3), stride: c.arg(4) });
                return D3D_OK;
            }
            prepare(c.arg(3), c.arg(4));
            let (mode, n) = prim(c.arg(1), c.arg(2));
            gl::DrawArrays(mode, 0, n);
            D3D_OK
        })),
        ("DrawIndexedPrimitiveUP", 9, m(|c| {
            note_site(c.esp);
            // (type, min index, vertices, count, indices, index format, data, stride)
            if super::gpu::on() {
                let a = c.args();
                super::gpu::draw(a[1], a[4], super::gpu::Src::IndexedUp { min: a[2], num: a[3], indices: a[5], wide: a[6] == 102, data: a[7], stride: a[8] });
                return D3D_OK;
            }
            prepare(c.arg(7), c.arg(8));
            let (mode, n) = prim(c.arg(1), c.arg(4));
            let kind = if c.arg(6) == 102 { 0x1405 } else { 0x1403 };
            gl::DrawElements(mode, n, kind, c.arg(5) as usize as *const u8);
            D3D_OK
        })),
        ("ProcessVertices", 6, None),
        ("CreateVertexShader", 5, m(|_| D3DERR_INVALIDCALL)),
        ("SetVertexShader", 2, m(|c| {
            with(|d| d.fvf = c.arg(1));
            D3D_OK
        })),
        ("GetVertexShader", 2, m(|c| {
            let v = with(|d| d.fvf);
            put(c.arg(1), v);
            D3D_OK
        })),
        ("DeleteVertexShader", 2, m(|_| D3D_OK)),
        ("SetVertexShaderConstant", 4, m(|_| D3D_OK)),
        ("GetVertexShaderConstant", 4, None),
        ("GetVertexShaderDeclaration", 4, None),
        ("GetVertexShaderFunction", 4, None),
        ("SetStreamSource", 4, m(|c| {
            if c.arg(1) == 0 {
                let vb = c.arg(2);
                if vb != 0 {
                    res::addref_any(vb);
                }
                let old = with(|d| std::mem::replace(&mut d.stream, (vb, c.arg(3))).0);
                if old != 0 {
                    res::release_any(old);
                }
            }
            D3D_OK
        })),
        ("GetStreamSource", 4, None),
        ("SetIndices", 3, m(|c| {
            let ib = c.arg(1);
            if ib != 0 {
                res::addref_any(ib);
            }
            let old = with(|d| std::mem::replace(&mut d.indices, (ib, c.arg(2))).0);
            if old != 0 {
                res::release_any(old);
            }
            D3D_OK
        })),
        ("GetIndices", 3, None),
        ("CreatePixelShader", 3, m(|_| D3DERR_INVALIDCALL)),
        ("SetPixelShader", 2, m(|_| D3D_OK)),
        ("GetPixelShader", 2, None),
        ("DeletePixelShader", 2, m(|_| D3D_OK)),
        ("SetPixelShaderConstant", 4, m(|_| D3D_OK)),
        ("GetPixelShaderConstant", 4, None),
        ("GetPixelShaderFunction", 4, None),
        ("DrawRectPatch", 4, None),
        ("DrawTriPatch", 4, None),
        ("DeletePatch", 2, None),
    ]
}

/// The draw's place in the game, for `WC3RUN_DRAWDUMP`: its stage, the
/// return addresses on the guest's stack.
fn note_site(esp: u32) {
    if super::gpu::dumping() {
        let stack = crate::win::guest_stack(esp, 64).into_iter().take(5).collect::<Vec<_>>().join(" ");
        super::gpu::note_site(format!("stage {} from {stack}", crate::game::stages::current()));
    }
}
