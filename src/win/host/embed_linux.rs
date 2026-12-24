//! The game in a window of the host's (Linux): a program that runs the
//! game in its own process (the launcher, GTK) gives its window's surface
//! and where in it the game goes ([`super::embed_linux`]); the game draws
//! in a surface of its own there, the host's input passing through it.
//!
//! - **Wayland:** a subsurface of the host's (`wl_subcompositor`, on the
//!   host's own connection), desynchronized (the game's frames shown as
//!   they come), its input region empty (the host's surface gets the
//!   pointer: the host's widget there takes it), its size in the host's
//!   logical pixels by `wp_viewporter` (the game's buffer its own pixels).
//! - **X11:** a child window of the host's, selecting no events (they go
//!   on to the host's window).
//!
//! The host's events are taken at each of the game's pumps by the host's
//! function (GTK: its main context's iterations, on the main thread, the
//! game's), and its widget's events given to the game by
//! [`super::embed_mouse`] and the others.

use raw_window_handle::{RawDisplayHandle, RawWindowHandle};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::{Mutex, OnceLock};

/// The host's window: its system's handles.
#[derive(Clone, Copy, Debug)]
pub enum Kind {
    /// `wl_display*`, the window's `wl_surface*`.
    Wayland { display: usize, surface: usize },
    /// Xlib's `Display*`, the window's XID.
    X11 { display: usize, window: u64 },
}

/// Where the game goes in the host's window, and how the host's events
/// are taken.
#[derive(Clone, Copy, Debug)]
pub struct Parent {
    pub kind: Kind,
    /// The game's place in the window's surface, its size: logical pixels.
    pub at: (i32, i32),
    pub size: (f64, f64),
    /// Physical pixels a logical one.
    pub scale: f64,
    /// The screen's size in physical pixels.
    pub screen: (u32, u32),
    /// The host's events taken (none waited for).
    pub pump: fn(),
}

static PARENT: OnceLock<Parent> = OnceLock::new();

pub fn set(p: Parent) {
    let _ = PARENT.set(p);
}

pub fn parent() -> Option<&'static Parent> {
    PARENT.get()
}

/// The game's pixels: the logical size times the scale.
pub fn pixels(p: &Parent) -> (u32, u32) {
    ((p.size.0 * p.scale).round().max(1.0) as u32, (p.size.1 * p.scale).round().max(1.0) as u32)
}

/// The surface the game draws in, once made.
enum Surface {
    Wayland(wayland::Sub),
    X11 { xlib: x11_dl::xlib::Xlib, display: usize, window: u64 },
}

// SAFETY: made and used on the main thread (the game's and the host's);
// the lock only keeps it.
unsafe impl Send for Surface {}

static SURFACE: Mutex<Option<Surface>> = Mutex::new(None);

/// The game's surface made in the host's window (once).
pub fn created() -> Result<(), String> {
    let p = parent().ok_or("no host window")?;
    let mut s = SURFACE.lock().unwrap();
    if s.is_some() {
        return Ok(());
    }
    let px = pixels(p);
    *s = Some(match p.kind {
        Kind::Wayland { display, surface } => Surface::Wayland(wayland::Sub::new(display, surface, p.at, p.size)?),
        Kind::X11 { display, window } => {
            let xlib = x11_dl::xlib::Xlib::open().map_err(|e| e.to_string())?;
            let d = display as *mut x11_dl::xlib::Display;
            let (x, y) = ((p.at.0 as f64 * p.scale).round() as i32, (p.at.1 as f64 * p.scale).round() as i32);
            let w = unsafe { (xlib.XCreateSimpleWindow)(d, window, x, y, px.0, px.1, 0, 0, 0) };
            unsafe {
                (xlib.XMapWindow)(d, w);
                (xlib.XFlush)(d);
            }
            Surface::X11 { xlib, display, window: w }
        }
    });
    log::info!("the game's surface in the host's window ({:?}): at {:?}, {:?} logical, {}x{} pixels", p.kind, p.at, p.size, px.0, px.1);
    Ok(())
}

/// The game's surface moved in the host's window (logical pixels; the
/// host's next frame shows it there).
pub fn move_to(x: i32, y: i32) {
    let Some(p) = parent() else { return };
    match SURFACE.lock().unwrap().as_ref() {
        Some(Surface::Wayland(s)) => s.move_to(x, y),
        Some(Surface::X11 { xlib, display, window }) => unsafe {
            let d = *display as *mut x11_dl::xlib::Display;
            (xlib.XMoveWindow)(d, *window, (x as f64 * p.scale).round() as i32, (y as f64 * p.scale).round() as i32);
            (xlib.XFlush)(d);
        },
        None => {}
    }
}

/// The game's place in the host's window now: another than it was made at
/// once the host's window is (the whole screen).
static NOW: Mutex<Option<(f64, f64)>> = Mutex::new(None);

/// The place's size (logical pixels).
pub fn size() -> (f64, f64) {
    NOW.lock().unwrap().or(parent().map(|p| p.size)).unwrap_or((1.0, 1.0))
}

/// The game's surface put elsewhere in the host's window, another size
/// (logical pixels): the game drawn as large as fits.
pub fn resize(at: (i32, i32), size: (f64, f64)) {
    let Some(p) = parent() else { return };
    *NOW.lock().unwrap() = Some(size);
    let px = pixels(&Parent { size, ..*p });
    match SURFACE.lock().unwrap().as_ref() {
        Some(Surface::Wayland(s)) => s.resize(at, size),
        Some(Surface::X11 { xlib, display, window }) => unsafe {
            let d = *display as *mut x11_dl::xlib::Display;
            (xlib.XMoveResizeWindow)(d, *window, (at.0 as f64 * p.scale).round() as i32, (at.1 as f64 * p.scale).round() as i32, px.0, px.1);
            (xlib.XFlush)(d);
        },
        None => {}
    }
    super::surface_is(px);
}

/// The surface's handles for the GPU, its size in pixels.
pub fn handles() -> Result<(RawWindowHandle, RawDisplayHandle, (u32, u32)), String> {
    created()?;
    let p = parent().ok_or("no host window")?;
    let s = SURFACE.lock().unwrap();
    let nn = |v: usize| NonNull::new(v as *mut c_void).ok_or("a null handle");
    Ok(match s.as_ref().ok_or("no surface")? {
        Surface::Wayland(sub) => (
            RawWindowHandle::Wayland(raw_window_handle::WaylandWindowHandle::new(nn(sub.surface_ptr())?)),
            RawDisplayHandle::Wayland(raw_window_handle::WaylandDisplayHandle::new(nn(sub.display)?)),
            pixels(p),
        ),
        Surface::X11 { display, window, .. } => (
            RawWindowHandle::Xlib(raw_window_handle::XlibWindowHandle::new(*window as _)),
            RawDisplayHandle::Xlib(raw_window_handle::XlibDisplayHandle::new(Some(nn(*display)?), 0)),
            pixels(p),
        ),
    })
}

/// The host's events taken.
pub fn pump() {
    if let Some(p) = parent() {
        (p.pump)();
    }
}

mod wayland {
    use wayland_backend::client::{Backend, ObjectId};
    use wayland_client::globals::{GlobalListContents, registry_queue_init};
    use wayland_client::protocol::{wl_compositor::WlCompositor, wl_region::WlRegion, wl_registry::WlRegistry, wl_subcompositor::WlSubcompositor, wl_subsurface::WlSubsurface, wl_surface::WlSurface};
    use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, delegate_noop};
    use wayland_protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter};

    /// Our objects' events: none we need.
    pub struct State;

    impl Dispatch<WlRegistry, GlobalListContents> for State {
        fn event(_: &mut Self, _: &WlRegistry, _: <WlRegistry as Proxy>::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
    }
    delegate_noop!(State: ignore WlCompositor);
    delegate_noop!(State: ignore WlSubcompositor);
    delegate_noop!(State: ignore WlSurface);
    delegate_noop!(State: ignore WlSubsurface);
    delegate_noop!(State: ignore WlRegion);
    delegate_noop!(State: WpViewporter);
    delegate_noop!(State: WpViewport);

    /// The game's subsurface of the host's surface, on the host's
    /// connection (its own queue).
    pub struct Sub {
        pub display: usize,
        conn: Connection,
        parent: WlSurface,
        surface: WlSurface,
        sub: WlSubsurface,
        viewport: Option<WpViewport>,
        _queue: EventQueue<State>,
    }

    impl Sub {
        pub fn new(display: usize, parent: usize, at: (i32, i32), size: (f64, f64)) -> Result<Sub, String> {
            // SAFETY: the host's display, alive while the process is.
            let backend = unsafe { Backend::from_foreign_display(display as *mut _) };
            let conn = Connection::from_backend(backend);
            let (globals, queue) = registry_queue_init::<State>(&conn).map_err(|e| format!("Wayland's globals: {e}"))?;
            let qh = queue.handle();
            let compositor: WlCompositor = globals.bind(&qh, 1..=4, ()).map_err(|e| format!("wl_compositor: {e}"))?;
            let subcompositor: WlSubcompositor = globals.bind(&qh, 1..=1, ()).map_err(|e| format!("wl_subcompositor: {e}"))?;
            let viewporter: Option<WpViewporter> = globals.bind(&qh, 1..=1, ()).ok();
            // SAFETY: the host's surface, a wl_surface, alive with its window.
            let id = unsafe { ObjectId::from_ptr(WlSurface::interface(), parent as *mut _) }.map_err(|e| format!("the host's surface: {e}"))?;
            let parent = WlSurface::from_id(&conn, id).map_err(|e| format!("the host's surface: {e}"))?;
            let surface = compositor.create_surface(&qh, ());
            let sub = subcompositor.get_subsurface(&surface, &parent, &qh, ());
            sub.set_position(at.0, at.1);
            sub.set_desync();
            // The pointer the host's: its widget under the game takes it.
            let region = compositor.create_region(&qh, ());
            surface.set_input_region(Some(&region));
            region.destroy();
            let viewport = viewporter.as_ref().map(|v| {
                let vp = v.get_viewport(&surface, &qh, ());
                vp.set_destination(size.0.round() as i32, size.1.round() as i32);
                vp
            });
            if viewport.is_none() {
                log::warn!("no wp_viewporter: the game's pixels shown as the screen's");
            }
            surface.commit();
            // The subsurface and its place are the host's surface's state:
            // applied at its commit, and a toolkit commits only when it
            // draws something new (GTK: maybe never again). Committed here,
            // on the main thread between the host's frames (no state of its
            // half made then): its buffer kept as it is.
            parent.commit();
            conn.flush().map_err(|e| e.to_string())?;
            Ok(Sub { display, conn, parent, surface, sub, viewport, _queue: queue })
        }

        pub fn surface_ptr(&self) -> usize {
            self.surface.id().as_ptr() as usize
        }

        pub fn resize(&self, at: (i32, i32), size: (f64, f64)) {
            // (Its size with the game's next frame, the first of that size.)
            if let Some(v) = &self.viewport {
                v.set_destination(size.0.round() as i32, size.1.round() as i32);
            }
            self.move_to(at.0, at.1);
        }

        pub fn move_to(&self, x: i32, y: i32) {
            self.sub.set_position(x, y);
            self.parent.commit();
            let _ = self.conn.flush();
        }
    }
}
