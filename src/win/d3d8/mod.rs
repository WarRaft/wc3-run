//! Direct3D 8 on the host's OpenGL (its legacy profile: the fixed-function
//! pipeline D3D8's maps onto), as Wine's wined3d does. COM objects live in
//! guest memory (a vtable pointer, then the object's id): each method a
//! thunk, `this` the first argument (`stdcall`). A method not written yet
//! says so and stops, as the system's functions do.
//!
//! The game's vertex and index buffers, textures' pixels, stay in guest
//! memory: GL reads them where they are.

pub(crate) mod device;
mod gpu;
pub use gpu::between;
pub use gpu::LAST_DRAWS;
pub mod layers;
mod lights;
mod res;
pub mod terrain_fog;
pub mod water_look;

use super::*;
use std::sync::atomic::{AtomicU32, Ordering};

/// A map hashed by FxHash: the per-draw maps (objects by address, the
/// GPU's textures, buffers, pipelines, bind groups), SipHash's cost a
/// lookup there being most of a draw's.
pub(super) type FastMap<K, V> = std::collections::HashMap<K, V, rustc_hash::FxBuildHasher>;

/// Shadows of our own (the sun's shadow map): the game's then off.
/// The map's `[graphics]` (`war3map.bni`): its shadows, their strength.
pub use gpu::skin;
pub use gpu::transition;
/// The transition where the script names none.
pub const FADE: &str = "Fade";
pub use gpu::{stage_name, draw_parts, parted, same_triangles, texture_kind, Part, TextureKind, copied, copies, draw_copies, draw_run, keep, kept, same, Drawn, Place, dump_next, settle, shadows_fall, MapGraphics, CONTACT_LENGTH};

pub fn set_map_graphics(g: &MapGraphics) {
    gpu::set_map_graphics(g);
}

pub fn own_shadows() -> bool {
    gpu::shadows_on()
}

pub const D3D_OK: u64 = 0;
pub const D3DERR_INVALIDCALL: u64 = 0x8876_086C;
pub const D3DERR_NOTAVAILABLE: u64 = 0x8876_086A;
pub const E_NOINTERFACE: u64 = 0x8000_4002;

/// A method: its name, its arguments with `this`, its handler (None: not
/// written yet).
pub type Method = (&'static str, u16, Option<Handler>);

pub fn m(f: impl Fn(&mut Call) -> u64 + Send + Sync + 'static) -> Option<Handler> {
    Some(Arc::new(f))
}

/// The vtables made (an interface's once).
static VTABLES: Mutex<Option<HashMap<&'static str, u32>>> = Mutex::new(None);

/// An interface's vtable, made the first time: its methods' thunks.
pub fn vtable(cpu: &mut dyn Cpu, iface: &'static str, methods: Vec<Method>) -> u32 {
    if let Some(&v) = VTABLES.lock().unwrap().get_or_insert_default().get(iface) {
        return v;
    }
    let v = heap::alloc(4 * methods.len() as u32);
    for (i, (name, args, h)) in methods.into_iter().enumerate() {
        let h = h.unwrap_or_else(|| {
            Arc::new(move |c: &mut Call| {
                eprintln!("missing: {iface}::{name}({:#x}, {:#x}, {:#x}, ...) called from {}", c.arg(0), c.arg(1), c.arg(2), super::caller(c));
                std::process::exit(3)
            })
        });
        let h = if std::env::var_os("WC3RUN_TRACE").is_some() {
            let inner = h;
            Arc::new(move |c: &mut Call| {
                let r = inner(c);
                let a: Vec<String> = (0..args as u32).map(|i| format!("{:#x}", c.arg(i))).collect();
                eprintln!("{iface}::{name}({}) = {r:#x}", a.join(", "));
                r
            }) as Handler
        } else {
            h
        };
        let t = cpu.thunk(4 * args, h).expect("a thunk");
        unsafe { mem::write_u32(v + 4 * i as u32, t) };
    }
    VTABLES.lock().unwrap().get_or_insert_default().insert(iface, v);
    v
}

static NEXT_ID: AtomicU32 = AtomicU32::new(1);

/// A COM object in guest memory: [vtable, id]; its address.
pub fn object(vtable: u32) -> (u32, u32) {
    let at = heap::alloc(8);
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    unsafe {
        mem::write_u32(at, vtable);
        mem::write_u32(at + 4, id);
    }
    (at, id)
}

pub fn put(out: u32, v: u32) {
    if out != 0 {
        unsafe { mem::write_u32(out, v) }
    }
}

pub fn get(name: &str) -> Imp {
    match name {
        "Direct3DCreate8" => stdcall(1, |c| {
            let v = vtable(c.cpu, "IDirect3D8", direct3d8());
            object(v).0 as u64
        }),
        _ => None,
    }
}

/// The modes the adapter lists (32-bit).
/// The display modes: the usual ones, the display's own, and the game's
/// (its size in the display's pixels).
fn modes() -> Vec<(u32, u32)> {
    let d = super::host::display();
    let mut m = vec![(640, 480), (800, 600), (1024, 768), (1280, 960), (1600, 1200), (1920, 1080), (d.width, d.height), d.game];
    m.sort();
    m.dedup();
    m
}
const FMT_X8R8G8B8: u32 = 22;

fn direct3d8() -> Vec<Method> {
    vec![
        ("QueryInterface", 3, m(|_| E_NOINTERFACE)),
        ("AddRef", 1, m(|_| 1)),
        ("Release", 1, m(|_| 0)),
        ("RegisterSoftwareDevice", 2, None),
        ("GetAdapterCount", 1, m(|_| 1)),
        ("GetAdapterIdentifier", 4, m(|c| {
            let at = c.arg(3);
            unsafe { mem::write(at, &[0u8; 1068]) };
            put_cstr(at, 512, "wc3-run");
            put_cstr(at + 512, 512, "wc3-run Direct3D 8 on OpenGL");
            unsafe {
                mem::write_u32(at + 1032, 0x1002);
                mem::write_u32(at + 1036, 0x7340);
            }
            D3D_OK
        })),
        ("GetAdapterModeCount", 2, m(|_| modes().len() as u64)),
        ("EnumAdapterModes", 4, m(|c| {
            let Some(&(w, h)) = modes().get(c.arg(2) as usize) else { return D3DERR_INVALIDCALL };
            for (i, v) in [w, h, 60, FMT_X8R8G8B8].into_iter().enumerate() {
                unsafe { mem::write_u32(c.arg(3) + 4 * i as u32, v) };
            }
            D3D_OK
        })),
        ("GetAdapterDisplayMode", 3, m(|c| {
            let (w, h) = user32::screen();
            for (i, v) in [w, h, 60, FMT_X8R8G8B8].into_iter().enumerate() {
                unsafe { mem::write_u32(c.arg(2) + 4 * i as u32, v) };
            }
            D3D_OK
        })),
        ("CheckDeviceType", 6, m(|_| D3D_OK)),
        ("CheckDeviceFormat", 7, m(|c| {
            // (adapter, type, adapter format, usage, resource type, format)
            let (usage, fmt) = (c.arg(4), c.arg(6));
            let depth = matches!(fmt, 71 | 75 | 77 | 80);
            let ok = if usage & 2 != 0 { depth } else { res::format(fmt).is_some() || depth };
            if ok { D3D_OK } else { D3DERR_NOTAVAILABLE }
        })),
        ("CheckDeviceMultiSampleType", 6, m(|c| if c.arg(4) == 0 { D3D_OK } else { D3DERR_NOTAVAILABLE })),
        ("CheckDepthStencilMatch", 6, m(|_| D3D_OK)),
        ("GetDeviceCaps", 4, m(|c| {
            device::caps(c.arg(3));
            D3D_OK
        })),
        ("GetAdapterMonitor", 2, m(|_| 0x1)),
        ("CreateDevice", 7, m(device::create)),
    ]
}
