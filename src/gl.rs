//! The host's OpenGL functions (legacy profile), typed, looked up the
//! first time each is called (once there's a context).

#![allow(non_snake_case, clippy::too_many_arguments)]

use std::sync::OnceLock;

macro_rules! gl {
    ($($name:ident($($a:ident: $t:ty),*) $(-> $r:ty)?;)*) => {$(
        pub fn $name($($a: $t),*) $(-> $r)? {
            static P: OnceLock<usize> = OnceLock::new();
            let p = *P.get_or_init(|| crate::win::host::gl_proc(concat!("gl", stringify!($name))));
            assert!(p != 0, concat!("no gl", stringify!($name)));
            let f: extern "C" fn($($t),*) $(-> $r)? = unsafe { std::mem::transmute(p) };
            f($($a),*)
        }
    )*};
}

gl! {
    Enable(cap: u32);
    Disable(cap: u32);
    Clear(mask: u32);
    ClearColor(r: f32, g: f32, b: f32, a: f32);
    ClearDepth(d: f64);
    ClearStencil(s: i32);
    Viewport(x: i32, y: i32, w: i32, h: i32);
    Scissor(x: i32, y: i32, w: i32, h: i32);
    DepthRange(n: f64, f: f64);
    MatrixMode(m: u32);
    LoadIdentity();
    LoadMatrixf(m: *const f32);
    MultMatrixf(m: *const f32);
    Ortho(l: f64, r: f64, b: f64, t: f64, n: f64, f: f64);
    DepthFunc(f: u32);
    DepthMask(m: u8);
    AlphaFunc(f: u32, r: f32);
    BlendFunc(s: u32, d: u32);
    CullFace(m: u32);
    FrontFace(m: u32);
    ShadeModel(m: u32);
    PolygonMode(f: u32, m: u32);
    PolygonOffset(f: f32, u: f32);
    ColorMask(r: u8, g: u8, b: u8, a: u8);
    Fogi(p: u32, v: i32);
    Fogf(p: u32, v: f32);
    Fogfv(p: u32, v: *const f32);
    Lightfv(l: u32, p: u32, v: *const f32);
    Lightf(l: u32, p: u32, v: f32);
    LightModelfv(p: u32, v: *const f32);
    LightModeli(p: u32, v: i32);
    Materialfv(f: u32, p: u32, v: *const f32);
    Materialf(f: u32, p: u32, v: f32);
    ColorMaterial(f: u32, m: u32);
    GenTextures(n: i32, t: *mut u32);
    DeleteTextures(n: i32, t: *const u32);
    BindTexture(target: u32, t: u32);
    TexImage2D(target: u32, level: i32, internal: i32, w: i32, h: i32, border: i32, format: u32, kind: u32, data: *const u8);
    CompressedTexImage2D(target: u32, level: i32, internal: u32, w: i32, h: i32, border: i32, size: i32, data: *const u8);
    TexParameteri(target: u32, p: u32, v: i32);
    TexParameterf(target: u32, p: u32, v: f32);
    TexEnvi(target: u32, p: u32, v: i32);
    TexEnvf(target: u32, p: u32, v: f32);
    TexEnvfv(target: u32, p: u32, v: *const f32);
    PixelStorei(p: u32, v: i32);
    ActiveTexture(t: u32);
    ClientActiveTexture(t: u32);
    EnableClientState(a: u32);
    DisableClientState(a: u32);
    VertexPointer(size: i32, kind: u32, stride: i32, p: *const u8);
    NormalPointer(kind: u32, stride: i32, p: *const u8);
    ColorPointer(size: i32, kind: u32, stride: i32, p: *const u8);
    SecondaryColorPointer(size: i32, kind: u32, stride: i32, p: *const u8);
    TexCoordPointer(size: i32, kind: u32, stride: i32, p: *const u8);
    DrawArrays(mode: u32, first: i32, count: i32);
    DrawElements(mode: u32, count: i32, kind: u32, p: *const u8);
    Color4f(r: f32, g: f32, b: f32, a: f32);
    ReadPixels(x: i32, y: i32, w: i32, h: i32, format: u32, kind: u32, p: *mut u8);
    ClipPlane(p: u32, eq: *const f64);
    GetError() -> u32;
}

pub const TEXTURE_2D: u32 = 0x0DE1;
pub const TEXTURE0: u32 = 0x84C0;
pub const MODELVIEW: u32 = 0x1700;
pub const PROJECTION: u32 = 0x1701;
pub const TEXTURE: u32 = 0x1702;
