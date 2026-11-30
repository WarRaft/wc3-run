//! opengl32: the game's GL calls passed to the host's OpenGL. Its pointers
//! (vertex arrays, pixels) are host pointers as they are; only the
//! arguments are moved (`stdcall` on the guest's stack → the host's
//! registers) by each function's signature. The viewport and scissor are
//! scaled to the host window's pixels (Retina).

use super::*;
use std::sync::OnceLock;

/// What each argument is: `i` an int or enum, `p` a pointer, `f` a float,
/// `d` a double (two words); and what comes back: `v` nothing, `i` an
/// int, `b` a GLboolean, `s` a string of the host's (copied to the guest).
fn sig(name: &str) -> Option<(&'static str, char)> {
    Some(match name {
        "glAlphaFunc" => ("if", 'v'),
        "glBindTexture" | "glBlendFunc" | "glColorMaterial" | "glFogi" | "glPixelStorei" | "glLockArraysEXT" => ("ii", 'v'),
        "glClear" | "glDepthFunc" | "glDepthMask" | "glDisable" | "glDisableClientState" | "glDrawBuffer" | "glEnable"
        | "glEnableClientState" | "glMatrixMode" | "glReadBuffer" | "glActiveTextureARB" | "glClientActiveTextureARB"
        | "glShadeModel" | "glCullFace" | "glFrontFace" => ("i", 'v'),
        "glClearColor" => ("ffff", 'v'),
        "glColorPointer" | "glTexCoordPointer" | "glVertexPointer" | "glDrawElements" => ("iiip", 'v'),
        "glNormalPointer" => ("iip", 'v'),
        "glDeleteTextures" | "glGenTextures" | "glGetIntegerv" | "glFogfv" | "glLightModelfv" | "glGetFloatv" => ("ip", 'v'),
        "glDepthRange" => ("dd", 'v'),
        "glFinish" | "glFlush" | "glUnlockArraysEXT" | "glLoadIdentity" => ("", 'v'),
        "glFogf" => ("if", 'v'),
        "glGetString" => ("i", 's'),
        "glGetError" => ("", 'i'),
        "glIsEnabled" => ("i", 'b'),
        "glLightf" => ("iif", 'v'),
        "glLightfv" | "glMaterialfv" | "glTexEnvfv" => ("iip", 'v'),
        "glLoadMatrixf" | "glNormal3fv" | "glMultMatrixf" | "glColor4fv" | "glColor4ubv" => ("p", 'v'),
        "glPolygonOffset" => ("ff", 'v'),
        "glReadPixels" => ("iiiiiip", 'v'),
        "glScissor" | "glViewport" => ("iiii", 'v'),
        "glTexEnvi" | "glTexGeni" | "glTexParameteri" => ("iii", 'v'),
        "glTexEnvf" | "glTexParameterf" => ("iif", 'v'),
        "glTexImage2D" | "glTexSubImage2D" => ("iiiiiiiip", 'v'),
        "glColor4f" => ("ffff", 'v'),
        "glMultiTexCoord2fARB" => ("iff", 'v'),
        "glMultiTexCoord2fvARB" => ("ip", 'v'),
        _ => return None,
    })
}

type Native = extern "C" fn(u64, u64, u64, u64, u64, u64, f64, f64, f64, f64, f64, f64, f64, f64, u64, u64, u64, u64) -> u64;

/// The arguments by kind, as the host's calling convention places them:
/// integers in their registers (then the stack), floats in theirs.
fn call(f: usize, ints: &[u64; 10], fl: &[f64; 8]) -> u64 {
    let f: Native = unsafe { std::mem::transmute(f) };
    f(ints[0], ints[1], ints[2], ints[3], ints[4], ints[5], fl[0], fl[1], fl[2], fl[3], fl[4], fl[5], fl[6], fl[7], ints[6], ints[7], ints[8], ints[9])
}

/// Each function's host address, looked up the first time (once there's
/// a context).
static PROCS: Mutex<Option<HashMap<&'static str, usize>>> = Mutex::new(None);

fn proc_of(name: &'static str) -> usize {
    if let Some(&p) = PROCS.lock().unwrap().get_or_insert_default().get(name) {
        return p;
    }
    let p = host::gl_proc(name);
    if p != 0 {
        PROCS.lock().unwrap().get_or_insert_default().insert(name, p);
    }
    p
}

fn gl(name: &'static str, args: &'static str, ret: char) -> Imp {
    let words = args.chars().map(|c| if c == 'd' { 2 } else { 1 }).sum::<u16>();
    let scaled = matches!(name, "glViewport" | "glScissor" | "glReadPixels");
    stdcall(words, move |c| {
        let f = proc_of(name);
        if f == 0 {
            log::warn!("{name}: not in the host's OpenGL");
            return 0;
        }
        let (mut ints, mut fl) = ([0u64; 10], [0f64; 8]);
        let (mut ni, mut nf, mut w) = (0, 0, 0);
        for k in args.chars() {
            match k {
                'f' => {
                    fl[nf] = f64::from_bits(c.arg(w) as u64);
                    nf += 1;
                    w += 1;
                }
                'd' => {
                    fl[nf] = f64::from_bits(c.arg(w) as u64 | (c.arg(w + 1) as u64) << 32);
                    nf += 1;
                    w += 2;
                }
                _ => {
                    ints[ni] = c.arg(w) as u64;
                    ni += 1;
                    w += 1;
                }
            }
        }
        if scaled {
            let s = host::scale();
            for v in ints.iter_mut().take(4) {
                *v = ((*v as u32 as i32) as f64 * s).round() as i32 as u32 as u64;
            }
        }
        let r = call(f, &ints, &fl);
        match ret {
            'i' => r as u32 as u64,
            'b' => r as u8 as u64,
            's' => {
                static STRINGS: Mutex<Option<HashMap<u32, u32>>> = Mutex::new(None);
                let key = c.arg(0);
                if let Some(&a) = STRINGS.lock().unwrap().get_or_insert_default().get(&key) {
                    return a as u64;
                }
                if r == 0 {
                    return 0;
                }
                let s = unsafe { std::ffi::CStr::from_ptr(r as usize as *const libc::c_char) }.to_string_lossy().to_string();
                log::info!("glGetString({key:#x}) = {s}");
                let a = new_cstr(&s);
                STRINGS.lock().unwrap().get_or_insert_default().insert(key, a);
                a as u64
            }
            _ => 0,
        }
    })
}

/// A DC's window (`GetDC` gives `DC_BASE + hwnd`).
pub const DC_BASE: u32 = 0x1000_0000;
const HGLRC: u32 = 0x8000;

pub fn get(name: &str) -> Imp {
    if let Some((args, ret)) = sig(name) {
        static NAMES: OnceLock<Mutex<Vec<&'static str>>> = OnceLock::new();
        // A name of 'static life for the handler (one leak per function).
        let n: &'static str = {
            let mut v = NAMES.get_or_init(Default::default).lock().unwrap();
            match v.iter().find(|x| **x == name) {
                Some(x) => x,
                None => {
                    let x: &'static str = Box::leak(name.to_string().into_boxed_str());
                    v.push(x);
                    x
                }
            }
        };
        return gl(n, args, ret);
    }
    match name {
        "wglCreateContext" => stdcall(1, |c| match host::gl_create(c.arg(0).wrapping_sub(DC_BASE)) {
            Ok(()) => HGLRC as u64,
            Err(e) => {
                log::error!("wglCreateContext: {e}");
                0
            }
        }),
        "wglMakeCurrent" | "wglDeleteContext" => stdcall(if name == "wglMakeCurrent" { 2 } else { 1 }, |_| 1),
        "wglGetCurrentContext" => stdcall(0, |_| HGLRC as u64),
        "wglGetProcAddress" => stdcall(1, |c| {
            let n = cstr(c.arg(0));
            if sig(&n).is_none() || host::gl_proc(&n) == 0 {
                log::info!("wglGetProcAddress({n}): none");
                return 0;
            }
            import(c.cpu, "opengl32.dll", &n).map(|a| a as u64).unwrap_or(0)
        }),
        "wglSwapLayerBuffers" | "wglSwapBuffers" => stdcall(if name == "wglSwapBuffers" { 1 } else { 2 }, |_| {
            host::gl_swap();
            host::pump_frame();
            1
        }),
        _ => None,
    }
}
