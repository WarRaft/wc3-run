//! The host's side of the windows: a window of winit's for each top-level
//! window of the game's, their events pumped into the guest's queues (on
//! the main thread, in `PeekMessage`/`GetMessage`, as macOS wants), and
//! OpenGL (macOS only): an `NSOpenGLContext` of the legacy profile (2.1:
//! the fixed-function pipeline the game's OpenGL path draws with; glutin
//! only makes core ones), its functions from `OpenGL.framework`. Elsewhere
//! the game draws by Direct3D 8 on wgpu alone.

use super::window::{self, Msg};

#[cfg(target_os = "macos")]
mod embed;

/// The game shown in a view of the host's (`NSView`, macOS), not a window
/// of its own: set before [`crate::play`]. See `host/embed.rs`.
#[cfg(target_os = "macos")]
pub fn embed(view: *mut std::ffi::c_void) {
    embed::set(view);
}

#[cfg(target_os = "macos")]
fn embedded() -> Option<*mut AnyObject> {
    embed::view()
}

#[cfg(target_os = "linux")]
mod embed_linux;

/// The game shown in a window of the host's (Linux: a Wayland subsurface,
/// an X11 child window), not one of its own: set before [`crate::play`].
/// See `host/embed_linux.rs`.
#[cfg(target_os = "linux")]
pub use embed_linux::{Kind as EmbedKind, Parent as EmbedParent};

#[cfg(target_os = "linux")]
pub fn embed(parent: EmbedParent) {
    embed_linux::set(parent);
}

/// The game's surface moved in the host's window (logical pixels).
#[cfg(target_os = "linux")]
pub fn embed_move(x: i32, y: i32) {
    embed_linux::move_to(x, y);
}

#[cfg(target_os = "linux")]
fn embedded() -> Option<&'static EmbedParent> {
    embed_linux::parent()
}

#[cfg(windows)]
fn embedded() -> Option<()> {
    None
}

/// The game's window a child of a window of the host's (Windows: the
/// launcher's, its HWND), at `at` in its client area, `size` its pixels:
/// set before [`crate::play`]. Its events its own (winit's); the game
/// active while the host's window is the foreground one.
#[cfg(windows)]
pub fn embed_in(parent: isize, at: (i32, i32), size: (u32, u32)) {
    let _ = PARENT.set((parent, at, size));
}

/// The game's child window put elsewhere in the host's (its whole screen,
/// or back): its pixels, at the next turn of the events. The game drawn as
/// large as fits, its picture the size it was made.
#[cfg(windows)]
pub fn embed_resize(at: (i32, i32), size: (u32, u32)) {
    *PLACE.lock().unwrap() = Some((at, size));
}

#[cfg(windows)]
static PLACE: Mutex<Option<((i32, i32), (u32, u32))>> = Mutex::new(None);

/// The same (Linux): logical pixels, at once.
#[cfg(target_os = "linux")]
pub fn embed_resize(at: (i32, i32), size: (f64, f64)) {
    embed_linux::resize(at, size);
}

#[cfg(windows)]
static PARENT: OnceLock<(isize, (i32, i32), (u32, u32))> = OnceLock::new();

/// How often the screen the host's window is on is renewed, times a
/// thousand seconds (Linux: only the host knows; 0: it doesn't either).
#[cfg(target_os = "linux")]
pub fn embed_rate(mhz: u32) {
    rate_is(Some(mhz));
}

/// The host's widget under the game (Linux) gives the game its events:
/// the pointer at `(x, y)` in the widget's logical pixels.
pub fn embed_mouse(x: f64, y: f64) {
    let hwnd = SHOWN.load(Ordering::Relaxed);
    let Some((vw, vh)) = embed_size() else { return };
    if hwnd == 0 {
        return;
    }
    let g = display().game;
    let (sw, sh) = surface_size().unwrap_or(g);
    let (gx, gy) = to_game(x * sw as f64 / vw, y * sh as f64 / vh);
    mouse_moved(hwnd, gx.clamp(0, g.0 as i32 - 1), gy.clamp(0, g.1 as i32 - 1));
}

/// The pointer left the widget: where it was, kept off the edges (at an
/// edge the game scrolls the camera toward it).
pub fn embed_left() {
    if BUTTONS.load(Ordering::Relaxed) != 0 {
        return;
    }
    let g = display().game;
    let (x, y) = cursor();
    CURSOR.0.store(x.clamp(32, (g.0 as i32 - 32).max(32)), Ordering::Relaxed);
    CURSOR.1.store(y.clamp(32, (g.1 as i32 - 32).max(32)), Ordering::Relaxed);
}

/// A mouse button (0 left, 1 right, 2 middle) pressed or let go over the
/// widget.
pub fn embed_button(button: u8, pressed: bool) {
    let hwnd = SHOWN.load(Ordering::Relaxed);
    if hwnd != 0 {
        if pressed {
            input_activates(hwnd);
        }
        mouse_button(hwnd, button, pressed);
    }
}

/// The wheel turned (120 a notch, up positive).
pub fn embed_wheel(d: i32) {
    let hwnd = SHOWN.load(Ordering::Relaxed);
    if hwnd != 0 {
        mouse_wheel(hwnd, d);
    }
}

/// A key (Windows' virtual key) pressed or let go, the text it typed.
pub fn embed_key(vk: u32, pressed: bool, text: Option<&str>) {
    let hwnd = SHOWN.load(Ordering::Relaxed);
    if hwnd != 0 && vk < 256 {
        input_activates(hwnd);
        key(hwnd, vk, pressed, text);
    }
}

/// The host's window became the active one or left it.
pub fn embed_focused(f: bool) {
    let hwnd = SHOWN.load(Ordering::Relaxed);
    if hwnd != 0 {
        focused(hwnd, f);
    }
}

/// The widget's logical size, when the game is in one.
fn embed_size() -> Option<(f64, f64)> {
    #[cfg(target_os = "linux")]
    return embedded().map(|_| embed_linux::size());
    #[cfg(not(target_os = "linux"))]
    None
}

/// The game's sound off or on again (the host's: a launcher hiding the
/// game till its map loads), the game playing it on unheard.
pub fn set_muted(m: bool) {
    super::mss32::MUTED.store(m, Ordering::Relaxed);
}

/// The host asks the game to close (its window's close button, Quit): as
/// the game's window's own close (in a game: "Are you sure ...").
pub fn ask_close() {
    QUIT.store(true, Ordering::Relaxed);
}
#[cfg(target_os = "macos")]
use objc2::rc::Retained;
#[cfg(target_os = "macos")]
use objc2::runtime::AnyObject;
#[cfg(target_os = "macos")]
use objc2::{class, msg_send, msg_send_id};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::platform::pump_events::EventLoopExtPumpEvents;
use winit::window::{Window, WindowId};

static START: OnceLock<Instant> = OnceLock::new();

pub fn ticks() -> u64 {
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

static CURSOR: (AtomicI32, AtomicI32) = (AtomicI32::new(0), AtomicI32::new(0));
static KEYS: [AtomicBool; 256] = [const { AtomicBool::new(false) }; 256];
static BUTTONS: AtomicI32 = AtomicI32::new(0);

/// The last button press (message, when, where) for double clicks.
static LAST_DOWN: Mutex<Option<(u32, Instant, (i32, i32))>> = Mutex::new(None);

/// A press's message: the double click's (WM_xBUTTONDBLCLK, one more than
/// the up's) if the same button was pressed close by within the double
/// click time, and the window's class asks for them (CS_DBLCLKS).
fn press(hwnd: u32, down: u32) -> u32 {
    let at = cursor();
    let now = Instant::now();
    let mut last = LAST_DOWN.lock().unwrap();
    let dbl = matches!(*last, Some((m, t, p)) if m == down && now - t < Duration::from_millis(500) && (p.0 - at.0).abs() <= 4 && (p.1 - at.1).abs() <= 4);
    let wants = window::window(hwnd).and_then(|w| window::class(&w.class)).is_some_and(|c| c.style & 8 != 0);
    log::debug!("press {down:#x} at {at:?}: double {dbl}, class wants them {wants}");
    if dbl && wants {
        *last = None;
        down + 2
    } else {
        *last = Some((down, now, at));
        down
    }
}
/// Physical pixels a logical one (Retina: 2).
static SCALE: Mutex<f64> = Mutex::new(1.0);

/// No `-window`: the game on the whole screen, at the screen's pixels.
static FULLSCREEN: AtomicBool = AtomicBool::new(false);

/// Whether the game runs on the whole screen: its command line had no
/// `-window` (set before [`init`]).
pub fn set_fullscreen(on: bool) {
    FULLSCREEN.store(on, Ordering::Relaxed);
}

/// The size of the game's window asked for, in points, and the place of its
/// top left corner on the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Asked {
    size: Option<(f64, f64)>,
    at: Option<(f64, f64)>,
}

static ASKED: Mutex<Asked> = Mutex::new(Asked { size: None, at: None });

/// Takes `-windowsize W,H` and `-windowpos X,Y` out of the game's arguments
/// (points; the place from the main screen's top left), before [`init`].
/// The game itself has no such.
pub fn window_args(args: &[String]) -> Result<Vec<String>, String> {
    let (rest, asked) = asked_in(args)?;
    *ASKED.lock().unwrap() = asked;
    Ok(rest)
}

fn asked_in(args: &[String]) -> Result<(Vec<String>, Asked), String> {
    let (mut rest, mut asked) = (Vec::new(), Asked::default());
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let size = a.eq_ignore_ascii_case("-windowsize");
        if !size && !a.eq_ignore_ascii_case("-windowpos") {
            rest.push(a.clone());
            continue;
        }
        let v = it.next().and_then(|v| pair(v, ',')).filter(|v| !size || v.0 >= 1.0 && v.1 >= 1.0);
        let v = v.ok_or_else(|| format!("{a} takes two numbers: {a} {}", if size { "800,600" } else { "10,20" }))?;
        *(if size { &mut asked.size } else { &mut asked.at }) = Some(v);
    }
    Ok((rest, asked))
}

fn pair(v: &str, between: char) -> Option<(f64, f64)> {
    let (a, b) = v.split_once(between)?;
    Some((a.trim().parse::<i32>().ok()? as f64, b.trim().parse::<i32>().ok()? as f64))
}

/// The window's size asked for: `WC3RUN_SIZE=WxH`, else `-windowsize`.
fn asked_size() -> Option<(f64, f64)> {
    std::env::var("WC3RUN_SIZE").ok().and_then(|v| pair(&v, 'x')).or(ASKED.lock().unwrap().size)
}

fn asked_place() -> Option<LogicalPosition<f64>> {
    ASKED.lock().unwrap().at.map(|(x, y)| LogicalPosition::new(x, y))
}

/// What Alt+Enter does in a host's window (its whole screen, or back): the
/// host's, called from the events' turn: it only asks its own loop for it.
pub fn on_fullscreen_key(f: fn()) {
    let _ = ON_FULLSCREEN.set(f);
}

static ON_FULLSCREEN: OnceLock<fn()> = OnceLock::new();
/// Alt+Enter in a window of our own: done at the events' turn.
static TOGGLE: AtomicBool = AtomicBool::new(false);

/// The whole screen asked for, or the window back.
fn toggle_fullscreen() {
    match ON_FULLSCREEN.get() {
        Some(f) => f(),
        None => TOGGLE.store(true, Ordering::Relaxed),
    }
}

fn fullscreen() -> bool {
    // In a host's window (the launcher's): its place, never the screen.
    #[cfg(windows)]
    if PARENT.get().is_some() {
        return false;
    }
    FULLSCREEN.load(Ordering::Relaxed) && !background() && embedded().is_none()
}

/// The game's window's back buffer (its pixels when it was made) and its
/// surface now (a window made larger, the whole screen): the buffer drawn
/// in the surface's middle, its proportions kept.
static BUFFER: Mutex<(u32, u32)> = Mutex::new((0, 0));
static SURFACE: Mutex<Option<(u32, u32)>> = Mutex::new(None);

/// The game's window's surface in pixels, once it's not what it was made.
pub fn surface_size() -> Option<(u32, u32)> {
    *SURFACE.lock().unwrap()
}

/// Where the back buffer is drawn in the surface: its corner and how much
/// larger (1 while the window is as it was made).
pub fn view() -> (f64, f64, f64) {
    let (bw, bh) = *BUFFER.lock().unwrap();
    match surface_size() {
        Some((sw, sh)) if bw > 0 && bh > 0 => {
            let zoom = (sw as f64 / bw as f64).min(sh as f64 / bh as f64);
            ((sw as f64 - bw as f64 * zoom) / 2.0, (sh as f64 - bh as f64 * zoom) / 2.0, zoom)
        }
        _ => (0.0, 0.0, 1.0),
    }
}

/// The surface is `size` now (a host's window made larger or smaller).
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn surface_is(size: (u32, u32)) {
    *SURFACE.lock().unwrap() = (size != *BUFFER.lock().unwrap()).then_some(size);
}

/// A point of the game's as the window's (its pixels).
#[cfg(target_os = "macos")]
fn from_game(x: i32, y: i32) -> (f64, f64) {
    let (ox, oy, zoom) = view();
    (ox + (x as f64 + 0.5) * zoom, oy + (y as f64 + 0.5) * zoom)
}

/// A point of the window (its pixels) as the game's.
fn to_game(x: f64, y: f64) -> (i32, i32) {
    let (ox, oy, zoom) = view();
    let s = scale();
    (((x - ox) / zoom / s) as i32, ((y - oy) / zoom / s) as i32)
}

/// The cursor in the game's window (logical pixels).
/// The guest's window the host shows (the game's): where its client area
/// is on the screen, for the cursor's screen position.
static SHOWN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn shown_window() -> u32 {
    SHOWN.load(Ordering::Relaxed)
}

/// The cursor where the game's window puts it: in its client area's pixels.
pub fn set_cursor(x: i32, y: i32) {
    let (x, y) = caged(x, y);
    LIVE.store(false, Ordering::Relaxed);
    CURSOR.0.store(x, Ordering::Relaxed);
    CURSOR.1.store(y, Ordering::Relaxed);
}

/// Whether the game's cursor is where the system's is: its last move came
/// from there, not from the game or a script.
static LIVE: AtomicBool = AtomicBool::new(false);
/// Where the window's inside is on the screen, pixels; a point's pixels.
static INSIDE: Mutex<(f64, f64, f64)> = Mutex::new((0.0, 0.0, 1.0));

/// Where the system's cursor is now, on the screen (any thread): sooner
/// than its event, which waits for the game's next frame. None: not known
/// on this system.
fn system_cursor() -> Option<(f64, f64)> {
    #[cfg(target_os = "macos")]
    {
        #[repr(C)]
        struct Point(f64, f64);
        #[link(name = "ApplicationServices", kind = "framework")]
        unsafe extern "C" {
            fn CGEventCreate(source: *const std::ffi::c_void) -> *const std::ffi::c_void;
            fn CGEventGetLocation(event: *const std::ffi::c_void) -> Point;
            fn CFRelease(what: *const std::ffi::c_void);
        }
        // Safety: an event of its own, let go after.
        unsafe {
            let e = CGEventCreate(std::ptr::null());
            if e.is_null() {
                return None;
            }
            let Point(x, y) = CGEventGetLocation(e);
            CFRelease(e);
            let point = INSIDE.lock().unwrap().2;
            Some((x * point, y * point))
        }
    }
    #[cfg(windows)]
    {
        let mut p = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
        // Safety: writes the one it's given.
        let ok = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p) } != 0;
        ok.then_some((p.x as f64, p.y as f64))
    }
    #[cfg(target_os = "linux")]
    None
}

/// The game's cursor by where the system's is now, its pixels; as the game
/// has it when that's not known, or the cursor is out of the window.
pub fn cursor_now() -> (i32, i32) {
    let had = cursor();
    if !LIVE.load(Ordering::Relaxed) || background() {
        return had;
    }
    let Some((x, y)) = system_cursor() else { return had };
    let (ox, oy, _) = *INSIDE.lock().unwrap();
    let (x, y) = to_game(x - ox, y - oy);
    let (w, h) = display().game;
    if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 { had } else { caged(x, y) }
}

pub fn cursor() -> (i32, i32) {
    (CURSOR.0.load(Ordering::Relaxed), CURSOR.1.load(Ordering::Relaxed))
}

/// Whether a virtual key is down.
pub fn key_down(vk: u32) -> bool {
    KEYS.get(vk as usize).is_some_and(|k| k.load(Ordering::Relaxed))
}

pub fn scale() -> f64 {
    *SCALE.lock().unwrap()
}

#[cfg(target_os = "macos")]
struct Gl {
    context: Retained<AnyObject>,
}

/// `OpenGL.framework`, for the functions' addresses.
#[cfg(target_os = "macos")]
fn framework() -> usize {
    static H: OnceLock<usize> = OnceLock::new();
    *H.get_or_init(|| unsafe { libc::dlopen(c"/System/Library/Frameworks/OpenGL.framework/OpenGL".as_ptr(), libc::RTLD_LAZY) as usize })
}

#[derive(Default)]
struct App {
    windows: HashMap<u32, Window>,
    /// The layers view's window (`WC3RUN_LAYERS`), made with the game's.
    layers: Option<Window>,
    ids: HashMap<WindowId, u32>,
    pending: Vec<(u32, u32, u32, String)>,
    #[cfg(target_os = "macos")]
    gl: Option<Gl>,
}

struct Host {
    /// None: the game in the host's view (`embed`).
    el: Option<EventLoop<()>>,
    app: App,
}

thread_local! {
    static HOST: RefCell<Option<Host>> = const { RefCell::new(None) };
}

/// The display: its size in pixels and its points' scale (a Retina one's
/// 2), and the size the game renders at, in pixels (the window's asked for,
/// `-windowsize`; else 4:3, three quarters of the display's height; on the
/// whole screen the screen's): what it's told (the registry's resolution, the display modes)
/// so that it draws the display's own pixels, its text sharp.
#[derive(Clone, Copy, Debug)]
pub struct Display {
    pub width: u32,
    pub height: u32,
    pub scale: f64,
    pub game: (u32, u32),
}

static DISPLAY: std::sync::OnceLock<Display> = std::sync::OnceLock::new();

/// How often the screen the game's window is on is renewed, in 1000 s; 0:
/// not known.
static RATE: AtomicU32 = AtomicU32::new(0);

/// The same, a second (any thread): 60 till it's known, or where the system
/// doesn't say.
pub fn refresh_rate() -> f64 {
    match RATE.load(Ordering::Relaxed) {
        0 => 60.0,
        r => r as f64 / 1000.0,
    }
}

/// (What no screen has isn't taken: a virtual one may say 0 or 1.)
fn rate_is(mhz: Option<u32>) {
    if let Some(r) = mhz.filter(|r| (20_000..=1_000_000).contains(r))
        && RATE.swap(r, Ordering::Relaxed) != r
    {
        log::info!("the screen's rate: {} a second", refresh_rate());
    }
}

pub fn display() -> Display {
    *DISPLAY.get().unwrap_or(&Display { width: 1920, height: 1080, scale: 1.0, game: (800, 600) })
}

#[cfg(target_os = "macos")]
#[repr(C)]
#[derive(Clone, Copy)]
struct Pair(f64, f64);
#[cfg(target_os = "macos")]
#[repr(C)]
#[derive(Clone, Copy)]
struct Rect(Pair, Pair);
#[cfg(target_os = "macos")]
unsafe impl objc2::Encode for Pair {
    const ENCODING: objc2::Encoding = objc2::Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]);
}
#[cfg(target_os = "macos")]
unsafe impl objc2::Encode for Rect {
    const ENCODING: objc2::Encoding = objc2::Encoding::Struct("CGRect", &[Pair::ENCODING, objc2::Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING])]);
}

/// The main screen (AppKit's): its size in pixels and its scale.
#[cfg(target_os = "macos")]
fn main_screen(_el: &mut EventLoop<()>) -> Option<(u32, u32, f64)> {
    screen()
}

#[cfg(target_os = "macos")]
fn screen() -> Option<(u32, u32, f64)> {
    use objc2::Encode;
    let _ = f64::ENCODING;
    unsafe {
        let screen: *mut AnyObject = msg_send![class!(NSScreen), mainScreen];
        if screen.is_null() {
            return None;
        }
        let scale: f64 = msg_send![screen, backingScaleFactor];
        let frame: Rect = msg_send![screen, frame];
        Some(((frame.1 .0 * scale).round() as u32, (frame.1 .1 * scale).round() as u32, scale))
    }
}

/// The main screen (winit's): its size in pixels and its scale. Monitors
/// are seen from inside the loop only: one turn of it, nothing else done.
#[cfg(not(target_os = "macos"))]
fn main_screen(el: &mut EventLoop<()>) -> Option<(u32, u32, f64)> {
    #[derive(Default)]
    struct Screen(Option<(u32, u32, f64)>);
    impl ApplicationHandler for Screen {
        fn resumed(&mut self, el: &ActiveEventLoop) {
            if let Some(m) = el.primary_monitor().or_else(|| el.available_monitors().next()) {
                let size = m.size();
                self.0 = Some((size.width, size.height, m.scale_factor()));
            }
        }
        fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
    }
    let mut s = Screen::default();
    let _ = el.pump_app_events(Some(Duration::ZERO), &mut s);
    s.0
}

fn find_display(el: Option<&mut EventLoop<()>>) -> Display {
    #[cfg(target_os = "macos")]
    if let Some(v) = embedded() {
        // In the host's view: its pixels.
        let (width, height, scale) = screen().unwrap_or((1920, 1080, 1.0));
        return Display { width, height, scale, game: embed::size(v).1 };
    }
    #[cfg(target_os = "linux")]
    if let Some(p) = embedded() {
        // In the host's window: the place's pixels.
        return Display { width: p.screen.0, height: p.screen.1, scale: p.scale, game: embed_linux::pixels(p) };
    }
    #[cfg(windows)]
    if let Some(&(_, _, game)) = PARENT.get() {
        let (width, height, scale) = el.and_then(main_screen).unwrap_or((1920, 1080, 1.0));
        return Display { width, height, scale, game };
    }
    let (width, height, scale) = el.and_then(main_screen).unwrap_or((1920, 1080, 1.0));
    // No `-window`: the screen's size (the game on the whole of it), the
    // size asked for the window's it goes back to.
    let (pw, ph) = if fullscreen() {
        (width as f64 / scale, height as f64 / scale)
    } else {
        asked_size().unwrap_or_else(|| {
            let h = (height as f64 / scale * 0.75 / 8.0).round() * 8.0;
            (h * 4.0 / 3.0, h)
        })
    };
    let game = ((pw * scale).round() as u32, (ph * scale).round() as u32);
    Display { width, height, scale, game }
}

/// `WC3RUN_BACKGROUND=1`: the game run out of sight (a replay measured,
/// a test) while the computer is used for something else: its window never
/// shown, nor the program in the Dock or brought to the front; no sound;
/// the game not told it's in the background (`WC3RUN_ACTIVE`'s).
pub fn background() -> bool {
    static ON: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var("WC3RUN_BACKGROUND").is_ok_and(|v| v != "0"));
    *ON
}

fn event_loop() -> Result<EventLoop<()>, String> {
    let mut b = EventLoop::builder();
    #[cfg(target_os = "macos")]
    if background() {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        b.with_activation_policy(ActivationPolicy::Prohibited).with_activate_ignoring_other_apps(false);
    }
    b.build().map_err(|e| e.to_string())
}

/// The host's event loop, on the main thread (before the game runs).
pub fn init() -> Result<(), String> {
    let mut el = match embedded() {
        Some(_) => None,
        None => Some(event_loop()?),
    };
    let d = find_display(el.as_mut());
    log::info!("display {}x{} pixels, scale {}; the game at {}x{}", d.width, d.height, d.scale, d.game.0, d.game.1);
    let _ = DISPLAY.set(d);
    let video = "hkcu\\software\\blizzard entertainment\\warcraft iii\\video";
    super::advapi32::set_dword(video, "reswidth", d.game.0);
    super::advapi32::set_dword(video, "resheight", d.game.1);
    super::advapi32::set_dword(video, "colordepth", 32);
    super::advapi32::set_dword(video, "refreshrate", 60);
    // Textures in 32 bits: left to itself the game takes 16 (R5G6B5,
    // A1R5G5B5, A4R4G4B4: gradients and alpha in steps).
    super::advapi32::set_dword(video, "texcolordepth", 32);
    if super::d3d8::own_shadows() {
        // The units' round shadows (the game's option): the sun's are ours.
        super::advapi32::set_dword(video, "unitshadows", 0);
    }
    // WC3RUN_VIDEO=texquality=2,miplevel=0: the game's video options as if set.
    for (k, v) in std::env::var("WC3RUN_VIDEO").unwrap_or_default().split(',').filter_map(|kv| kv.split_once('=')) {
        if let Ok(v) = v.trim().parse() {
            super::advapi32::set_dword(video, k.trim(), v);
        }
    }
    #[cfg(target_os = "macos")]
    if el.is_some() {
        quit_as_close();
        turn::install();
    }
    HOST.with_borrow_mut(|h| *h = Some(Host { el, app: App::default() }));
    Ok(())
}

/// Quit asked of the app (Cmd+Q, the Dock's Quit, a quit Apple event), not
/// yet told the game.
static QUIT: AtomicBool = AtomicBool::new(false);

/// Quitting the app closes the game's window: the game asks as it does on
/// Windows (in a game: "Are you sure you want to exit?") and leaves by
/// itself. AppKit's own quit (`terminate:`) would `exit` the process at
/// once, mid-frame, its threads running. winit's application delegate
/// (set by `EventLoop::new`) is given `applicationShouldTerminate:`: it
/// cancels, and the next pump posts WM_CLOSE.
#[cfg(target_os = "macos")]
fn quit_as_close() {
    extern "C" fn should_terminate(_: *mut AnyObject, _: objc2::runtime::Sel, _: *mut AnyObject) -> usize {
        QUIT.store(true, Ordering::Relaxed);
        0 // NSTerminateCancel
    }
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let delegate: *mut AnyObject = msg_send![app, delegate];
        if delegate.is_null() {
            log::warn!("no application delegate: Cmd+Q quits at once");
            return;
        }
        let cls = objc2::ffi::object_getClass(delegate as *const _) as *mut objc2::ffi::objc_class;
        let imp: unsafe extern "C" fn() = std::mem::transmute(should_terminate as extern "C" fn(*mut AnyObject, objc2::runtime::Sel, *mut AnyObject) -> usize);
        objc2::ffi::class_replaceMethod(cls, objc2::sel!(applicationShouldTerminate:).as_ptr(), Some(imp), c"Q@:@".as_ptr());
    }
}

/// A turn of AppKit's loop as short as the events there are. winit's
/// (`pump_app_events`) is `-[NSApplication run]`, ended by an empty event
/// that it posts each time the loop is about to wait: AppKit asks the window
/// server for the displays to make each, 1-3 ms a turn with nothing to take,
/// and with the mouse moving hundreds of them pile up, 18 ms a turn. In our
/// turns (`OURS`) `run` takes what there is and returns, and the empty
/// events aren't posted; winit hears the same events by the same ways.
#[cfg(target_os = "macos")]
mod turn {
    use super::{class, msg_send, AnyObject};
    use objc2::runtime::{Bool, Sel};
    use std::cell::Cell;
    use std::sync::OnceLock;

    thread_local! {
        pub static OURS: Cell<bool> = const { Cell::new(false) };
    }
    type Run = unsafe extern "C" fn(*mut AnyObject, Sel);
    type Post = unsafe extern "C" fn(*mut AnyObject, Sel, *mut AnyObject, Bool);
    static THEIRS: OnceLock<(Run, Post)> = OnceLock::new();
    /// NSEventTypeApplicationDefined: winit's empty one.
    const APPLICATION_DEFINED: usize = 15;

    unsafe extern "C" fn run(app: *mut AnyObject, sel: Sel) {
        unsafe {
            if !OURS.get() {
                if let Some(t) = THEIRS.get() {
                    t.0(app, sel);
                }
                return;
            }
            super::embed::each_event(app, |ev| {
                let _: () = msg_send![app, sendEvent: ev];
            });
        }
    }

    unsafe extern "C" fn post(app: *mut AnyObject, sel: Sel, ev: *mut AnyObject, first: Bool) {
        unsafe {
            let ty: usize = msg_send![ev, type];
            if OURS.get() && ty == APPLICATION_DEFINED {
                return;
            }
            if let Some(t) = THEIRS.get() {
                t.1(app, sel, ev, first);
            }
        }
    }

    /// Puts them in NSApplication, once (after winit's first turn, which
    /// launches the application).
    pub fn install() {
        use objc2::ffi::{class_getInstanceMethod, method_getImplementation, method_setImplementation};
        unsafe {
            let cls = class!(NSApplication) as *const _ as *const objc2::ffi::objc_class;
            let (r, p) = (class_getInstanceMethod(cls, objc2::sel!(run).as_ptr()), class_getInstanceMethod(cls, objc2::sel!(postEvent:atStart:).as_ptr()));
            let (Some(tr), Some(tp)) = (method_getImplementation(r), method_getImplementation(p)) else { return };
            if THEIRS.set((std::mem::transmute::<unsafe extern "C" fn(), Run>(tr), std::mem::transmute::<unsafe extern "C" fn(), Post>(tp))).is_ok() {
                method_setImplementation(r as *mut _, Some(std::mem::transmute::<Run, unsafe extern "C" fn()>(run)));
                method_setImplementation(p as *mut _, Some(std::mem::transmute::<Post, unsafe extern "C" fn()>(post)));
            }
        }
    }
}

/// Takes the host's events (on the main thread; elsewhere nothing), when
/// no frame has for 50 ms (see [`pump_frame`]).
pub fn pump() {
    pump_after(Duration::from_millis(50));
}

/// At a frame's end (Present, SwapBuffers): the host's events taken each
/// frame (no oftener than 16 ms), not at each of the game's PeekMessage
/// calls; those take them only when no frame has for 50 ms (a loading
/// screen, a dialog).
pub fn pump_frame() {
    pump_after(Duration::from_millis(16));
}

fn pump_after(gap: Duration) {
    thread_local! {
        static LAST: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
    }
    let now = Instant::now();
    if LAST.get().is_some_and(|t| now - t < gap) {
        return;
    }
    HOST.with_borrow_mut(|h| {
        if let Some(h) = h {
            h.app.screen_asked();
            match h.el.as_mut() {
                Some(el) => {
                    // (A window to make waits for winit's `new_events`: AppKit's
                    // own loop calls that.)
                    #[cfg(target_os = "macos")]
                    turn::OURS.set(h.app.pending.is_empty());
                    let _ = el.pump_app_events(Some(Duration::ZERO), &mut h.app);
                    #[cfg(target_os = "macos")]
                    turn::OURS.set(false);
                }
                #[cfg(target_os = "macos")]
                None => embed::pump(SHOWN.load(Ordering::Relaxed)),
                #[cfg(target_os = "linux")]
                None => embed_linux::pump(),
                #[cfg(windows)]
                None => {}
            }
            #[cfg(windows)]
            if PARENT.get().is_some() {
                foreground_check();
            }
            if h.el.is_some() {
                h.app.focus_check();
            }
            h.app.rate_check();
            if QUIT.swap(false, Ordering::Relaxed)
                && let Some(hwnd) = h.app.windows.keys().min().copied().or(Some(SHOWN.load(Ordering::Relaxed)).filter(|&w| w != 0)) {
                    log::info!("quit asked: the game's window closed");
                    window::post(Msg { hwnd, msg: 0x10, wparam: 0, lparam: 0 }, None);
                }
        }
    });
    // From the turn's end: the game's own time between frames counts, not
    // the turn's (a display refresh).
    LAST.set(Some(Instant::now()));
    if std::env::var_os("WC3RUN_FPS").is_some() {
        thread_local! {
            static SPENT: std::cell::Cell<(Duration, u32)> = const { std::cell::Cell::new((Duration::ZERO, 0)) };
        }
        let (t, n) = SPENT.get();
        let (t, n) = (t + now.elapsed(), n + 1);
        if n == 200 {
            log::info!("pumping the host's events: {:.2} ms a time", t.as_secs_f64() * 1000.0 / n as f64);
            SPENT.set((Duration::ZERO, 0));
        } else {
            SPENT.set((t, n));
        }
    }
}

/// A host window for a top-level window of the game's.
pub fn create_window(hwnd: u32, w: u32, h: u32, title: &str) {
    #[cfg(target_os = "macos")]
    if let Some(v) = embedded() {
        // The host's view is the game's window.
        if SHOWN.load(Ordering::Relaxed) == 0 {
            log::info!("the game's window {hwnd:#x} ({w}x{h}) in the host's view, {:?} pixels", embed::size(v).1);
            embed::created(v);
            *BUFFER.lock().unwrap() = embed::size(v).1;
            CURSOR.0.store(w as i32 / 2, Ordering::Relaxed);
            CURSOR.1.store(h as i32 / 2, Ordering::Relaxed);
            window::post(Msg { hwnd, msg: 0x1C, wparam: 1, lparam: 0 }, None);
            window::post(Msg { hwnd, msg: 0x06, wparam: 1, lparam: 0 }, None);
            SHOWN.store(hwnd, Ordering::Relaxed);
        }
        let _ = title;
        return;
    }
    #[cfg(target_os = "linux")]
    if embedded().is_some() {
        // The host's window is the game's.
        if SHOWN.load(Ordering::Relaxed) == 0 {
            if let Err(e) = embed_linux::created() {
                log::error!("the game's surface in the host's window: {e}");
            }
            *BUFFER.lock().unwrap() = display().game;
            log::info!("the game's window {hwnd:#x} ({w}x{h}) in the host's window");
            CURSOR.0.store(w as i32 / 2, Ordering::Relaxed);
            CURSOR.1.store(h as i32 / 2, Ordering::Relaxed);
            window::post(Msg { hwnd, msg: 0x1C, wparam: 1, lparam: 0 }, None);
            window::post(Msg { hwnd, msg: 0x06, wparam: 1, lparam: 0 }, None);
            ACTIVE.store(true, Ordering::Relaxed);
            SHOWN.store(hwnd, Ordering::Relaxed);
        }
        let _ = title;
        return;
    }
    HOST.with_borrow_mut(|x| {
        if let Some(x) = x {
            x.app.pending.push((hwnd, w, h, title.to_string()));
        }
    });
    pump();
}

pub fn destroy_window(hwnd: u32) {
    HOST.with_borrow_mut(|x| {
        if let Some(x) = x
            && let Some(w) = x.app.windows.remove(&hwnd) {
                x.app.ids.remove(&w.id());
            }
    });
}

pub fn set_title(hwnd: u32, title: &str) {
    HOST.with_borrow(|x| {
        if let Some(w) = x.as_ref().and_then(|x| x.app.windows.get(&hwnd)) {
            w.set_title(title);
        }
    });
}

/// `wglCreateContext` and `wglMakeCurrent`: none but on macOS.
#[cfg(not(target_os = "macos"))]
pub fn gl_create(_hwnd: u32) -> Result<(), String> {
    Err("no OpenGL on this system: the game draws by Direct3D 8".into())
}

/// `wglCreateContext` and `wglMakeCurrent` on a window's DC: a context on
/// its host window, made current.
#[cfg(target_os = "macos")]
pub fn gl_create(hwnd: u32) -> Result<(), String> {
    HOST.with_borrow_mut(|x| {
        let x = x.as_mut().ok_or("no host")?;
        if x.app.gl.is_some() {
            return Ok(());
        }
        let (view, size) = match embedded() {
            Some(v) => (v, embed::size(v).1),
            None => {
                let w = x.app.windows.get(&hwnd).ok_or_else(|| format!("no host window for {hwnd:#x}"))?;
                let RawWindowHandle::AppKit(h) = w.window_handle().map_err(|e| e.to_string())?.as_raw() else {
                    return Err("not an AppKit window".into());
                };
                (h.ns_view.as_ptr() as *mut AnyObject, (w.inner_size().width, w.inner_size().height))
            }
        };
        // NSOpenGLPFA: double buffer, colour 24, alpha 8, depth 24, stencil 8,
        // accelerated, profile legacy.
        let attrs: [u32; 14] = [5, 8, 24, 11, 8, 12, 24, 13, 8, 73, 99, 0x1000, 0, 0];
        unsafe {
            let pf: Option<Retained<AnyObject>> = msg_send_id![msg_send_id![class!(NSOpenGLPixelFormat), alloc], initWithAttributes: attrs.as_ptr()];
            let pf = pf.ok_or("no legacy OpenGL pixel format")?;
            let nil: *mut AnyObject = std::ptr::null_mut();
            let ctx: Option<Retained<AnyObject>> = msg_send_id![msg_send_id![class!(NSOpenGLContext), alloc], initWithFormat: &*pf, shareContext: nil];
            let ctx = ctx.ok_or("no OpenGL context")?;
            let _: () = msg_send![view, setWantsBestResolutionOpenGLSurface: true];
            let _: () = msg_send![&*ctx, setView: view];
            let _: () = msg_send![&*ctx, makeCurrentContext];
            // No waiting for the display's refresh at a flush: the game
            // paces itself; a flush that waits makes each turn of AppKit's
            // loop (the host's events, several a frame) last a refresh.
            let interval: i32 = 0;
            let _: () = msg_send![&*ctx, setValues: &interval as *const i32, forParameter: 222isize];
            x.app.gl = Some(Gl { context: ctx });
        }
        log::info!("OpenGL context on {hwnd:#x}: {}x{} pixels", size.0, size.1);
        Ok(())
    })
}

/// A window's handle and its display's (the system's) for a GPU surface,
/// and its size in pixels.
pub fn window_handle(hwnd: u32) -> Result<(RawWindowHandle, RawDisplayHandle, (u32, u32)), String> {
    #[cfg(target_os = "macos")]
    if let Some(v) = embedded() {
        use raw_window_handle::{AppKitDisplayHandle, AppKitWindowHandle};
        let px = embed::size(v).1;
        log::info!("GPU surface on {hwnd:#x}: the host's view, {}x{} pixels", px.0, px.1);
        let h = AppKitWindowHandle::new(std::ptr::NonNull::new(v as *mut std::ffi::c_void).ok_or("no view")?);
        return Ok((RawWindowHandle::AppKit(h), RawDisplayHandle::AppKit(AppKitDisplayHandle::new()), px));
    }
    #[cfg(target_os = "linux")]
    if embedded().is_some() {
        let (h, d, px) = embed_linux::handles()?;
        log::info!("GPU surface on {hwnd:#x}: in the host's window, {}x{} pixels", px.0, px.1);
        return Ok((h, d, px));
    }
    HOST.with_borrow(|x| {
        let x = x.as_ref().ok_or("no host")?;
        let w = x.app.windows.get(&hwnd).ok_or_else(|| format!("no host window for {hwnd:#x}"))?;
        let h = w.window_handle().map_err(|e| e.to_string())?.as_raw();
        let d = w.display_handle().map_err(|e| e.to_string())?.as_raw();
        // The back buffer's size: the window's when it was made (it may
        // be larger by now: the surface follows it at present).
        let size = match *BUFFER.lock().unwrap() {
            (0, _) | (_, 0) => (w.inner_size().width.max(1), w.inner_size().height.max(1)),
            b => b,
        };
        log::info!("GPU surface on {hwnd:#x}: {}x{} pixels", size.0, size.1);
        Ok((h, d, size))
    })
}

/// The layers view's window's title.
pub fn set_layers_title(t: &str) {
    HOST.with_borrow(|x| {
        if let Some(w) = x.as_ref().and_then(|x| x.app.layers.as_ref()) {
            w.set_title(t);
        }
    });
}

/// The layers view's window's handles and size in pixels, once it's there.
pub fn layers_handle() -> Option<(RawWindowHandle, RawDisplayHandle, (u32, u32))> {
    HOST.with_borrow(|x| {
        let w = x.as_ref()?.app.layers.as_ref()?;
        let h = w.window_handle().ok()?.as_raw();
        let d = w.display_handle().ok()?.as_raw();
        let size = w.inner_size();
        Some((h, d, (size.width.max(1), size.height.max(1))))
    })
}

/// A GL function's address (0: none; none but on macOS).
pub fn gl_proc(name: &str) -> usize {
    #[cfg(target_os = "macos")]
    {
        let n = std::ffi::CString::new(name).unwrap();
        unsafe { libc::dlsym(framework() as *mut _, n.as_ptr()) as usize }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = name;
        0
    }
}

/// Where the next replay block goes, for a debugger's watchpoint
/// (`WC3RUN_FINDREPLAY=<frame>`: found then, and SIGTRAP raised).
#[unsafe(no_mangle)]
pub static mut WC3RUN_WATCH: u64 = 0;

/// The replay being recorded in the guest's memory: its turns are blocks
/// 0x1F (or 0x1E) then `22 04` and a checksum. The last of the longest
/// run of them is where the game writes next.
fn find_replay(frame: u64) {
    let Some(at) = std::env::var("WC3RUN_FINDREPLAY").ok().and_then(|v| v.parse::<u64>().ok()) else { return };
    if frame != at {
        return;
    }
    let mut best: Option<(u32, u32)> = None; // (count, end)
    for (s, e) in crate::mem::regions() {
        if !crate::mem::readable(s, 1) {
            continue;
        }
        let b = unsafe { crate::mem::slice(s, e - s) };
        let (mut i, mut run, mut end) = (0usize, 0u32, 0usize);
        while i + 7 < b.len() {
            if b[i] == 0x22 && b[i + 1] == 4 && matches!(b[i + 6], 0x1E | 0x1F) {
                let n = u16::from_le_bytes([b[i + 7], *b.get(i + 8).unwrap_or(&0)]) as usize;
                // The turn after it, and its own checksum after that.
                let next = i + 6 + 3 + n;
                if b.get(next) == Some(&0x22) && b.get(next + 1) == Some(&4) {
                    run += 1;
                    end = next + 6;
                    i = next;
                    continue;
                }
            }
            if run > best.map_or(0, |b| b.0) {
                best = Some((run, s + end as u32));
            }
            run = 0;
            i += 1;
        }
        if run > best.map_or(0, |b| b.0) {
            best = Some((run, s + end as u32));
        }
    }
    match best {
        Some((n, end)) if n > 10 => {
            log::info!("replay in memory: {n} turns, the next block at {end:#x}");
            unsafe { WC3RUN_WATCH = end as u64 };
            // The debugger's stop.
            #[cfg(unix)]
            unsafe {
                libc::raise(libc::SIGTRAP)
            };
            #[cfg(windows)]
            unsafe {
                windows_sys::Win32::System::Diagnostics::Debug::DebugBreak()
            };
        }
        _ => log::warn!("no replay in memory"),
    }
}

/// `WC3RUN_SCRIPT=<frame>:<action>;...`: input as the host window's events
/// give it, at those frames (debugging, tests); `<n>ms:<action>` at the
/// first frame n milliseconds after the first (the frame rate is the
/// machine's, uncapped: times, not frames, for menus); `+<n>ms:<action>`
/// n milliseconds after the map is seen (its loading over, however long;
/// no key is waited for then: no one's there to press it). Actions (the game's pixels:
/// the client area's): `move x y`, `click x y`, `dclick x y`, `rclick x y`, `mclick x y`, `drag x0 y0 x1
/// y1`, `wheel x y <delta>` (120 a notch), `key <VK hex>`, `down <VK hex>` and `up <VK hex>` (held; `down A1`: the right Shift), `type <text>`, `shot <file.bmp>`, `focus <0 or 1>`
/// (the window to the background, what's held let go; to the front), `close` (the
/// window's close button).
///
/// A place's numbers with a point in them are parts of the window (`click
/// 0.5 0.25`). A launcher with the game in its window gives steps as it
/// goes ([`act`]).
fn script(frame: u64) {
    // (when, the action, done)
    static STEPS: OnceLock<Vec<(StepAt, Vec<String>, std::sync::atomic::AtomicBool)>> = OnceLock::new();
    static START: OnceLock<Instant> = OnceLock::new();
    let start = *START.get_or_init(Instant::now);
    let steps = STEPS.get_or_init(|| {
        std::env::var("WC3RUN_SCRIPT")
            .unwrap_or_default()
            .split(';')
            .filter_map(|s| {
                let (f, a) = s.trim().split_once(':')?;
                Some((step_at(f)?, a.split_whitespace().map(String::from).collect(), std::sync::atomic::AtomicBool::new(false)))
            })
            .collect()
    });
    let elapsed = start.elapsed().as_millis() as u64;
    // Releases due (a press's button goes up some frames later, as a
    // hand's does: a press and release in one frame may count as none).
    static UPS: Mutex<Vec<(u64, u32, Msg)>> = Mutex::new(Vec::new());
    UPS.lock().unwrap().retain(|(f, _, m)| {
        if *f <= frame {
            if m.msg == 0x200 {
                CURSOR.0.store(m.lparam as i16 as i32, Ordering::Relaxed);
                CURSOR.1.store((m.lparam >> 16) as i16 as i32, Ordering::Relaxed);
            }
            window::post(*m, None);
            false
        } else {
            true
        }
    });
    let given: Vec<Vec<String>> = std::mem::take(&mut *ACTS.lock().unwrap());
    let seen = SEEN.lock().unwrap().map(|t| t.elapsed().as_millis() as u64);
    let due = steps.iter().filter(|(at, _, done)| {
        let due = match *at {
            StepAt::Frame(n) => n == frame,
            StepAt::Start(ms) => ms <= elapsed,
            StepAt::Map(ms) => seen.is_some_and(|t| ms <= t),
        };
        due && !done.swap(true, Ordering::Relaxed)
    });
    for a in due.map(|(_, a, _)| a).chain(&given) {
        // (The game in a host's window: no window of ours, the one shown.)
        let own = HOST.with_borrow(|x| x.as_ref().and_then(|x| x.app.windows.keys().min().copied()));
        let Some(hwnd) = own.or_else(|| Some(shown_window()).filter(|h| *h != 0)) else { return };
        let g = display().game;
        let n = |i: usize| {
            let Some(v) = a.get(i) else { return 0 };
            if v.contains('.') {
                let of = if i % 2 == 1 { g.0 } else { g.1 };
                return v.parse::<f64>().map_or(0, |v| (v * of as f64) as i32);
            }
            v.parse::<i32>().unwrap_or(0)
        };
        let mv = |x: i32, y: i32, buttons: u32| {
            let (x, y) = caged(x, y);
            LIVE.store(false, Ordering::Relaxed);
            CURSOR.0.store(x, Ordering::Relaxed);
            CURSOR.1.store(y, Ordering::Relaxed);
            window::post(Msg { hwnd, msg: 0x200, wparam: buttons, lparam: (y as u32) << 16 | x as u32 & 0xFFFF }, None);
        };
        let at = |x: i32, y: i32| (y as u32) << 16 | x as u32 & 0xFFFF;
        log::info!("script at frame {frame}: {}", a.join(" "));
        match a.first().map(|s| s.as_str()) {
            Some("move") => mv(n(1), n(2), 0),
            Some("click") | Some("rclick") | Some("mclick") | Some("dclick") => {
                let (down, up, bit) = match a[0].as_str() {
                    "rclick" => (0x204, 0x205, 2),
                    "mclick" => (0x207, 0x208, 0x10),
                    _ => (0x201, 0x202, 1),
                };
                mv(n(1), n(2), 0);
                // Some frames after it's there: a button takes a press only
                // once the mouse is over it, seen at a frame of its own.
                let mut ups = UPS.lock().unwrap();
                let mut later = |k: u64, msg: u32, wparam: u32| ups.push((frame + k, hwnd, Msg { hwnd, msg, wparam, lparam: at(n(1), n(2)) }));
                later(3, press(hwnd, down), bit);
                later(6, up, 0);
                if a[0] == "dclick" {
                    later(9, down, bit);
                    later(12, up, 0);
                }
            }
            Some("drag") => {
                mv(n(1), n(2), 0);
                // A frame each, as a hand's.
                let mut ups = UPS.lock().unwrap();
                let mut later = |k: i32, msg: u32, wparam: u32, lparam: u32| ups.push((frame + k as u64, hwnd, Msg { hwnd, msg, wparam, lparam }));
                later(3, 0x201, 1, at(n(1), n(2)));
                for k in 1..=8 {
                    later(4 + k, 0x200, 1, at(n(1) + (n(3) - n(1)) * k / 8, n(2) + (n(4) - n(2)) * k / 8));
                }
                later(15, 0x202, 0, at(n(3), n(4)));
            }
            Some("wheel") => {
                mv(n(1), n(2), 0);
                window::post(Msg { hwnd, msg: 0x20A, wparam: (n(3) as u32) << 16, lparam: at(n(1), n(2)) }, None);
            }
            Some("key") => {
                let vk = a.get(1).and_then(|v| u32::from_str_radix(v.trim_start_matches("0x"), 16).ok()).unwrap_or(0);
                window::post(Msg { hwnd, msg: 0x100, wparam: vk, lparam: 1 }, None);
                window::post(Msg { hwnd, msg: 0x101, wparam: vk, lparam: 0xC000_0001 }, None);
            }
            // Held till its `up` (`down 12`: Alt, the health bars shown).
            Some(way @ ("down" | "up")) => {
                if let Some(vk) = a.get(1).and_then(|v| u32::from_str_radix(v.trim_start_matches("0x"), 16).ok()).filter(|&v| v < 256) {
                    key(hwnd, vk, way == "down", None);
                }
            }
            // Held together: the last pressed with the ones before it (`chord 11 56`: Ctrl+V).
            Some("chord") => {
                let held: Vec<u32> = a[1..].iter().filter_map(|v| u32::from_str_radix(v.trim_start_matches("0x"), 16).ok()).filter(|&v| v < 256).collect();
                held.iter().for_each(|&vk| key(hwnd, vk, true, None));
                held.iter().rev().for_each(|&vk| key(hwnd, vk, false, None));
            }
            Some("type") => {
                for w in a[1..].join(" ").chars().map(crate::game::typing::wparam) {
                    window::post(Msg { hwnd, msg: 0x102, wparam: w, lparam: 1 }, None);
                }
            }
            // The window to the background (`focus 0`) and to the front again.
            Some("focus") => tell_active(hwnd, n(1) != 0),
            Some("close") => {
                window::post(Msg { hwnd, msg: 0x10, wparam: 0, lparam: 0 }, None);
            }
            Some("dump") => crate::win::d3d8::dump_next(),
            Some("shot") => write_shot(frame, std::path::Path::new(&if a.len() > 1 { a[1..].join(" ") } else { "shot.bmp".into() })),
            _ => log::warn!("script: {:?}?", a),
        }
    }
}

/// When a step of `WC3RUN_SCRIPT` is done: at a frame, milliseconds after
/// the first one, after the map is seen.
#[derive(Clone, Copy, Debug, PartialEq)]
enum StepAt {
    Frame(u64),
    Start(u64),
    Map(u64),
}

/// `120`, `7000ms`, `+2000ms`.
fn step_at(text: &str) -> Option<StepAt> {
    let text = text.trim();
    let (since, rest) = text.strip_prefix('+').map_or((false, text), |r| (true, r));
    match rest.strip_suffix("ms").map(|m| m.trim().parse().ok()) {
        Some(n) if since => n.map(StepAt::Map),
        Some(n) => n.map(StepAt::Start),
        None if since => None,
        None => rest.parse().ok().map(StepAt::Frame),
    }
}

/// Whether `WC3RUN_SCRIPT` has steps since the map is seen: played with
/// no one there.
pub fn scripted() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("WC3RUN_SCRIPT").is_ok_and(|s| s.split(';').any(|x| x.split_once(':').is_some_and(|(at, _)| matches!(step_at(at), Some(StepAt::Map(_)))))))
}

/// When the map played was first seen (its loading over).
static SEEN: Mutex<Option<Instant>> = Mutex::new(None);

/// Steps given as the game runs, done at the next frame.
static ACTS: Mutex<Vec<Vec<String>>> = Mutex::new(Vec::new());

/// One of `WC3RUN_SCRIPT`'s actions, at the next frame (any thread): how a
/// launcher's tests click and look at the game in its window.
pub fn act(step: &str) {
    ACTS.lock().unwrap().push(step.split_whitespace().map(String::from).collect());
}

/// [`act`] with its words given (a path with spaces in it).
pub fn act_words(step: Vec<String>) {
    ACTS.lock().unwrap().push(step);
}

/// Whether the game was last told its window is active.
pub(super) static ACTIVE: AtomicBool = AtomicBool::new(true);

/// Whether the game's window is the one in front (as the game was told).
pub fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

/// A map loading: from its file opened (`game::features::map_opened`) to
/// the first frame drawing a world in perspective (a menu's 3D scene too:
/// a map only shown in a menu loads nothing). Meanwhile the game's sleep
/// in the background isn't slept (`kernel32`'s Sleep).
static LOADING: AtomicBool = AtomicBool::new(false);

/// When the loading began (logged as it ends: how long a map took).
static LOADING_SINCE: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

pub fn loading(on: bool) {
    let was = LOADING.swap(on, Ordering::Relaxed);
    let mut since = LOADING_SINCE.lock().unwrap();
    if on && !was {
        *since = Some(std::time::Instant::now());
    } else if !on && was && let Some(t) = since.take() {
        // (A menu's scene isn't the map: a game joined comes after it.)
        if !crate::game::frames::no_ui() {
            *SEEN.lock().unwrap() = Some(Instant::now());
        }
        log::info!("map loaded in {:.1} s", t.elapsed().as_secs_f64());
    }
}

pub fn is_loading() -> bool {
    LOADING.load(Ordering::Relaxed)
}

/// The main thread's `Sleep`s since the last log: how many, the
/// milliseconds asked for, those slept (`WC3RUN_FPS`).
static SLEPT: std::sync::Mutex<(u64, u64, f64)> = std::sync::Mutex::new((0, 0, 0.0));

pub fn slept(ms: u32, took: Duration) {
    let mut s = SLEPT.lock().unwrap();
    s.0 += 1;
    s.1 += ms as u64;
    s.2 += took.as_secs_f64() * 1000.0;
}

/// The time this thread has worked, ms (not what others took of the
/// processor); 0 where it isn't known.
fn worked() -> f64 {
    #[cfg(unix)]
    {
        let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        // Safety: writes the one it's given.
        if unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) } == 0 {
            return t.tv_sec as f64 * 1e3 + t.tv_nsec as f64 / 1e6;
        }
    }
    0.0
}

/// How even the frames are (`WC3RUN_FPS`): each one's work in the game's
/// thread, those with a step of the game's (25 ms of its time) apart from
/// those between; the time from one to the next.
#[derive(Default)]
struct Even {
    last: Option<(Instant, f64, f64)>,
    work: [Vec<f64>; 2],
    apart: Vec<f64>,
}

impl Even {
    fn frame(&mut self) {
        let (now, work, step) = (Instant::now(), worked(), crate::game::smooth::game_time().unwrap_or(0.0));
        if let Some((t, w, s)) = self.last.replace((now, work, step)) {
            self.work[(step != s) as usize].push(work - w);
            self.apart.push((now - t).as_secs_f64() * 1e3);
        }
    }

    fn told(&mut self) -> String {
        let of = |v: &mut Vec<f64>| {
            v.sort_by(f64::total_cmp);
            let at = |k: f64| v.get((v.len() as f64 * k) as usize).copied().unwrap_or(0.0);
            let s = format!("{} of {:.1} ms, a tenth over {:.1}", v.len(), at(0.5), at(0.9));
            v.clear();
            s
        };
        // Of the screen's pictures: those that have no new frame.
        let rate = refresh_rate();
        let (all, late): (f64, f64) = self.apart.iter().fold((0.0, 0.0), |(a, l), ms| (a + ms, l + (ms * rate / 1000.0 - 1.0).max(0.0)));
        let [between, stepped] = &mut self.work;
        let s = format!(
            "frames with a step: {}; between steps: {}; one to the next {}; {:.0}% of a {rate:.0} Hz screen's pictures had no new one",
            of(stepped),
            of(between),
            of(&mut self.apart),
            100.0 * late / (all * rate / 1000.0).max(1.0)
        );
        s
    }
}

/// Frames a second, logged every 5 seconds (`WC3RUN_FPS=1`).
fn fps(frame: u64) {
    thread_local! {
        static LAST: std::cell::Cell<Option<(Instant, u64)>> = const { std::cell::Cell::new(None) };
    }
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ON.get_or_init(|| std::env::var_os("WC3RUN_FPS").is_some()) {
        return;
    }
    thread_local! {
        static EVEN: std::cell::RefCell<Even> = std::cell::RefCell::default();
    }
    EVEN.with_borrow_mut(|e| e.frame());
    let now = Instant::now();
    match LAST.get() {
        None => LAST.set(Some((now, frame))),
        Some((t, f)) if now - t >= Duration::from_secs(5) => {
            let sl = std::mem::take(&mut *SLEPT.lock().unwrap());
            let [walks, tried, met] = crate::game::platforms::counts();
            if walks > 0 {
                let a = |n: u64| n as f64 / (frame - f).max(1) as f64;
                log::info!("platforms: {:.0} heights a frame, {:.0} models tried, {:.0} met", a(walks), a(tried), a(met));
            }
            let stages: Vec<String> = crate::game::stages::spent().into_iter().map(|(n, ms)| format!("{} {:.2}", crate::win::d3d8::stage_name(n), ms / (frame - f).max(1) as f64)).collect();
            log::info!("the game's thread by stages, ms a frame: {}", stages.join(", "));
            log::info!("{:.1} frames a second; the main thread's Sleep: {} calls, {} ms asked, {:.0} ms slept", (frame - f) as f64 / (now - t).as_secs_f64(), sl.0, sl.1, sl.2);
            log::info!("{}", EVEN.with_borrow_mut(|e| e.told()));
            LAST.set(Some((now, frame)));
        }
        _ => {}
    }
}

/// `WC3RUN_SHOT=<file.bmp>`: frame 100 (or `WC3RUN_SHOT_FRAME`) written
/// there (debugging); and every 100th frame counted in the log.
fn shot(frame: u64) {
    if frame.is_multiple_of(100) {
        log::info!("frame {frame}");
    }
    script(frame);
    find_replay(frame);
    let Some(path) = std::env::var_os("WC3RUN_SHOT") else { return };
    let at = std::env::var("WC3RUN_SHOT_FRAME").ok().and_then(|v| v.parse().ok()).unwrap_or(100);
    if frame == at {
        write_shot(frame, std::path::Path::new(&path));
    }
}

/// Who writes a shot instead of OpenGL's back buffer (the GPU renderer:
/// it reads its back buffer at the frame's end).
static SHOT_HOOK: OnceLock<fn(&std::path::Path)> = OnceLock::new();

pub fn set_shot_hook(f: fn(&std::path::Path)) {
    let _ = SHOT_HOOK.set(f);
}

/// The current frame written as a BMP.
fn write_shot(frame: u64, path: &std::path::Path) {
    if let Some(h) = SHOT_HOOK.get() {
        log::info!("frame {frame}: a shot to {}", path.display());
        return h(path);
    }
    let read = gl_proc("glReadPixels");
    let vp = gl_proc("glGetIntegerv");
    if read == 0 || vp == 0 {
        return;
    }
    let mut v = [0i32; 4];
    let get: extern "C" fn(u32, *mut i32) = unsafe { std::mem::transmute(vp) };
    get(0x0BA2, v.as_mut_ptr()); // GL_VIEWPORT
    let (w, h) = (v[2].max(1) as usize, v[3].max(1) as usize);
    let mut px = vec![0u8; w * h * 4];
    let f: extern "C" fn(i32, i32, i32, i32, u32, u32, *mut u8) = unsafe { std::mem::transmute(read) };
    f(0, 0, w as i32, h as i32, 0x80E1, 0x1401, px.as_mut_ptr()); // BGRA, unsigned byte
    write_bmp(path, w as u32, h as u32, &px, false);
}

/// BGRA pixels written as a 32-bit BMP (`top_down`: the first row the
/// top one, else the bottom one, as GL reads them). Opaque, as the screen
/// is: the frame's alpha is only what the draws left in it (a texture's
/// without blending), and viewers would show it see-through.
pub fn write_bmp(path: &std::path::Path, w: u32, h: u32, px: &[u8], top_down: bool) {
    let mut b = Vec::with_capacity(54 + px.len());
    b.extend(b"BM");
    b.extend(((54 + px.len()) as u32).to_le_bytes());
    b.extend([0u8; 4]);
    b.extend(54u32.to_le_bytes());
    b.extend(40u32.to_le_bytes());
    b.extend((w as i32).to_le_bytes());
    b.extend((if top_down { -(h as i32) } else { h as i32 }).to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(32u16.to_le_bytes());
    b.extend([0u8; 24]);
    b.extend(px.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2], 255]));
    match std::fs::write(path, b) {
        Ok(()) => log::info!("a frame written to {}", path.display()),
        Err(e) => log::error!("WC3RUN_SHOT: {e}"),
    }
}

/// A frame's end, before it's shown: counted, the script's and the
/// shot's steps, the frame rate.
static FRAMES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The frames shown so far.
pub fn frames() -> u64 {
    FRAMES.load(Ordering::Relaxed)
}

/// The thread that shows the frames (the game's main one).
static RENDER_THREAD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn render_thread() -> Option<u32> {
    Some(RENDER_THREAD.load(Ordering::Relaxed)).filter(|&t| t != 0)
}

pub fn frame_tick() {
    RENDER_THREAD.store(super::thread::id(), Ordering::Relaxed);
    let frame = FRAMES.fetch_add(1, Ordering::Relaxed) + 1;
    shot(frame);
    fps(frame);
}

pub fn gl_swap() {
    frame_tick();
    #[cfg(target_os = "macos")]
    HOST.with_borrow(|x| {
        if let Some(gl) = x.as_ref().and_then(|x| x.app.gl.as_ref()) {
            let _: () = unsafe { msg_send![&*gl.context, flushBuffer] };
        }
    });
}

/// Where the cursor is kept (the game's pixels: left, top, right, bottom,
/// all in it), or None (`game::frame_cage`).
static CAGE: Mutex<Option<[i32; 4]>> = Mutex::new(None);

pub fn is_caged() -> bool {
    CAGE.lock().unwrap().is_some()
}

/// A point, or the nearest one in the cage.
fn caged(x: i32, y: i32) -> (i32, i32) {
    match *CAGE.lock().unwrap() {
        Some([l, t, r, b]) => (x.clamp(l, r), y.clamp(t, b)),
        None => (x, y),
    }
}

/// Where the system's cursor is to be put back, at `(x, y)` (or `out` of
/// the window) and caged.
fn out_of_cage(x: i32, y: i32, out: bool) -> Option<(i32, i32)> {
    let at = caged(x, y);
    (is_caged() && (out || at != (x, y))).then_some(at)
}

/// The cursor kept in a rectangle from now on, put in it if it's out.
pub fn cage(to: Option<[i32; 4]>) {
    if std::mem::replace(&mut *CAGE.lock().unwrap(), to) == to {
        return;
    }
    let (x, y) = cursor();
    let hwnd = shown_window();
    if let Some((x, y)) = out_of_cage(x, y, false).filter(|_| hwnd != 0) {
        mouse_moved(hwnd, x, y);
        HOST.with_borrow(|h| {
            if let Some(w) = h.as_ref().and_then(|h| h.app.windows.get(&hwnd)) {
                warp(w, x, y);
            }
        });
    }
}

/// The system's cursor put at the game's `(x, y)`: while the window has
/// the keyboard (else it's another program's).
fn warp(w: &Window, x: i32, y: i32) {
    if w.has_focus() {
        let (s, (ox, oy, zoom)) = (scale(), view());
        let _ = w.set_cursor_position(winit::dpi::PhysicalPosition::new(ox + (x as f64 + 0.5) * s * zoom, oy + (y as f64 + 0.5) * s * zoom));
    }
}

/// The mouse put at `(x, y)` by the game's map (`BlzSetMousePos`), in the
/// window: the system's too while the window has the keyboard; nothing
/// while the game is in the background. A game run out of sight
/// ([`background`]) has its own cursor alone moved.
pub fn put_mouse(x: i32, y: i32) {
    let hwnd = shown_window();
    if hwnd == 0 || !ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    let (w, h) = display().game;
    let (x, y) = caged(x.clamp(0, w as i32 - 1), y.clamp(0, h as i32 - 1));
    LIVE.store(false, Ordering::Relaxed);
    mouse_moved(hwnd, x, y);
    if !background() {
        HOST.with_borrow(|h| {
            if let Some(w) = h.as_ref().and_then(|h| h.app.windows.get(&hwnd)) {
                warp(w, x, y);
            }
        });
    }
}

/// The cursor moved to `(x, y)`, the game's pixels.
fn mouse_moved(hwnd: u32, x: i32, y: i32) {
    let (x, y) = caged(x, y);
    CURSOR.0.store(x, Ordering::Relaxed);
    CURSOR.1.store(y, Ordering::Relaxed);
    window::post(Msg { hwnd, msg: 0x200, wparam: BUTTONS.load(Ordering::Relaxed) as u32, lparam: cursor_lparam() }, None);
}

fn cursor_lparam() -> u32 {
    let (x, y) = cursor();
    (y as u32 & 0xFFFF) << 16 | (x as u32 & 0xFFFF)
}

/// A mouse button (0 left, 1 right, 2 middle) pressed or let go.
fn mouse_button(hwnd: u32, button: u8, pressed: bool) {
    let (down, up, bit, vk) = match button {
        0 => (0x201, 0x202, 1, 1),
        1 => (0x204, 0x205, 2, 2),
        2 => (0x207, 0x208, 0x10, 4),
        _ => return,
    };
    KEYS[vk].store(pressed, Ordering::Relaxed);
    let b = if pressed { BUTTONS.fetch_or(bit, Ordering::Relaxed) | bit } else { BUTTONS.fetch_and(!bit, Ordering::Relaxed) & !bit };
    window::post(Msg { hwnd, msg: if pressed { press(hwnd, down) } else { up }, wparam: b as u32, lparam: cursor_lparam() }, None);
}

/// The wheel turned (120 a notch, up positive).
fn mouse_wheel(hwnd: u32, d: i32) {
    if d != 0 {
        window::post(Msg { hwnd, msg: 0x20A, wparam: (d as u32) << 16 | BUTTONS.load(Ordering::Relaxed) as u32, lparam: cursor_lparam() }, None);
    }
}

/// Shift, Ctrl, Alt by the side (0xA0 to 0xA5): the key Windows tells of,
/// and what of the message's LPARAM says which one it was (Shift's scan
/// code; the extended key's bit).
fn sided(k: u32) -> Option<(u32, u32)> {
    Some(match k {
        0xA0 => (0x10, 0x2A_0000),
        0xA1 => (0x10, 0x36_0000),
        0xA2 => (0x11, 0x1D_0000),
        0xA3 => (0x11, 0x11D_0000),
        0xA4 => (0x12, 0x38_0000),
        0xA5 => (0x12, 0x138_0000),
        _ => return None,
    })
}

/// A virtual key pressed or let go, with the text it typed.
fn key(hwnd: u32, k: u32, pressed: bool, text: Option<&str>) {
    let post = |msg: u32, wparam: u32, lparam: u32| window::post(Msg { hwnd, msg, wparam, lparam }, None);
    let (k, side) = sided(k).unwrap_or((k, 0));
    let was = KEYS[k as usize].swap(pressed, Ordering::Relaxed);
    // Alt+Enter: the whole screen, or the window back; not the game's.
    if k == 0x0D && key_down(0x12) {
        if pressed && !was {
            toggle_fullscreen();
        }
        return;
    }
    let lparam = 1 | side | if pressed { if was { 0x4000_0000 } else { 0 } } else { 0xC000_0000 };
    let alt = key_down(0x12);
    let msg = match (pressed, alt || k == 0x12 || k == 0x79) {
        (true, false) => 0x100,
        (false, false) => 0x101,
        (true, true) => 0x104,
        (false, true) => 0x105,
    };
    post(msg, k, lparam);
    if pressed
        && let Some(t) = text {
            for w in t.chars().map(crate::game::typing::wparam) {
                post(if alt { 0x106 } else { 0x102 }, w, lparam);
            }
        }
}

/// What's held, let go: the window left, the game wouldn't be told of it.
fn let_go(hwnd: u32) {
    for vk in (0..KEYS.len()).filter(|&vk| key_down(vk as u32)) {
        match vk {
            1 => mouse_button(hwnd, 0, false),
            2 => mouse_button(hwnd, 1, false),
            4 => mouse_button(hwnd, 2, false),
            _ => key(hwnd, vk as u32, false, None),
        }
    }
}

/// The window came to the front or left it.
fn focused(hwnd: u32, f: bool) {
    log::info!("host window {hwnd:#x} focused: {f}");
    // WC3RUN_ACTIVE=1: the game never told it's in the background
    // (runs started from a terminal that keeps the focus: tests).
    if !f && (background() || std::env::var_os("WC3RUN_ACTIVE").is_some()) {
        return;
    }
    tell_active(hwnd, f);
}

fn tell_active(hwnd: u32, f: bool) {
    if !f {
        let_go(hwnd);
    }
    ACTIVE.store(f, Ordering::Relaxed);
    window::post(Msg { hwnd, msg: 0x1C, wparam: f as u32, lparam: 0 }, None);
    window::post(Msg { hwnd, msg: 0x06, wparam: f as u32, lparam: 0 }, None);
}

/// A click or a key in a window the game thinks is in the background: on
/// Windows it would be active by then (macOS doesn't always say so: the
/// game slept 50 ms a frame, 12 frames a second, while played).
fn input_activates(hwnd: u32) {
    if !ACTIVE.swap(true, Ordering::Relaxed) {
        log::info!("host window {hwnd:#x}: input while in the background, made active");
        window::post(Msg { hwnd, msg: 0x1C, wparam: 1, lparam: 0 }, None);
        window::post(Msg { hwnd, msg: 0x06, wparam: 1, lparam: 0 }, None);
    }
}

fn vk(code: KeyCode) -> Option<u32> {
    use KeyCode::*;
    Some(match code {
        KeyA => 0x41, KeyB => 0x42, KeyC => 0x43, KeyD => 0x44, KeyE => 0x45, KeyF => 0x46, KeyG => 0x47, KeyH => 0x48,
        KeyI => 0x49, KeyJ => 0x4A, KeyK => 0x4B, KeyL => 0x4C, KeyM => 0x4D, KeyN => 0x4E, KeyO => 0x4F, KeyP => 0x50,
        KeyQ => 0x51, KeyR => 0x52, KeyS => 0x53, KeyT => 0x54, KeyU => 0x55, KeyV => 0x56, KeyW => 0x57, KeyX => 0x58,
        KeyY => 0x59, KeyZ => 0x5A,
        Digit0 => 0x30, Digit1 => 0x31, Digit2 => 0x32, Digit3 => 0x33, Digit4 => 0x34, Digit5 => 0x35, Digit6 => 0x36,
        Digit7 => 0x37, Digit8 => 0x38, Digit9 => 0x39,
        F1 => 0x70, F2 => 0x71, F3 => 0x72, F4 => 0x73, F5 => 0x74, F6 => 0x75, F7 => 0x76, F8 => 0x77, F9 => 0x78,
        F10 => 0x79, F11 => 0x7A, F12 => 0x7B,
        Escape => 0x1B, Enter | NumpadEnter => 0x0D, Space => 0x20, Tab => 0x09, Backspace => 0x08,
        ArrowLeft => 0x25, ArrowUp => 0x26, ArrowRight => 0x27, ArrowDown => 0x28,
        ShiftLeft => 0xA0, ShiftRight => 0xA1, ControlLeft | SuperLeft => 0xA2, ControlRight | SuperRight => 0xA3, AltLeft => 0xA4, AltRight => 0xA5,
        Insert => 0x2D, Delete => 0x2E, Home => 0x24, End => 0x23, PageUp => 0x21, PageDown => 0x22,
        Numpad0 => 0x60, Numpad1 => 0x61, Numpad2 => 0x62, Numpad3 => 0x63, Numpad4 => 0x64, Numpad5 => 0x65,
        Numpad6 => 0x66, Numpad7 => 0x67, Numpad8 => 0x68, Numpad9 => 0x69,
        NumpadMultiply => 0x6A, NumpadAdd => 0x6B, NumpadSubtract => 0x6D, NumpadDecimal => 0x6E, NumpadDivide => 0x6F,
        Minus => 0xBD, Equal => 0xBB, BracketLeft => 0xDB, BracketRight => 0xDD, Backslash => 0xDC, Semicolon => 0xBA,
        Quote => 0xDE, Comma => 0xBC, Period => 0xBE, Slash => 0xBF, Backquote => 0xC0,
        _ => return None,
    })
}

/// The display's scale for a new window: the primary monitor's.
fn win_scale_for(el: &ActiveEventLoop) -> f64 {
    el.primary_monitor().map(|m| m.scale_factor()).unwrap_or(display().scale)
}

impl ApplicationHandler for App {
    fn resumed(&mut self, _: &ActiveEventLoop) {}

    fn new_events(&mut self, el: &ActiveEventLoop, _: winit::event::StartCause) {
        for (hwnd, w, h, title) in std::mem::take(&mut self.pending) {
            // The game's size is in the display's pixels: the window that
            // many pixels (points times the display's scale).
            let s = win_scale_for(el);
            let attrs = Window::default_attributes().with_title(title).with_inner_size(LogicalSize::new(w as f64 / s, h as f64 / s));
            let attrs = if background() { attrs.with_visible(false).with_active(false) } else { attrs };
            let attrs = match asked_place() {
                Some(at) if !fullscreen() => attrs.with_position(at),
                _ => attrs,
            };
            // No `-window`: the whole screen (the game at its pixels).
            let attrs = if fullscreen() { attrs.with_fullscreen(Some(winit::window::Fullscreen::Borderless(el.primary_monitor()))) } else { attrs };
            // Linux: the window is the game's (`org.warraft.Game`, the
            // launcher's desktop entry names it), not "Unknown".
            #[cfg(target_os = "linux")]
            let attrs = {
                use winit::platform::{wayland::WindowAttributesExtWayland, x11::WindowAttributesExtX11};
                let attrs = WindowAttributesExtWayland::with_name(attrs, "org.warraft.Game", "");
                WindowAttributesExtX11::with_name(attrs, "org.warraft.Game", "Warcraft III")
            };
            // Windows: a child of the host's window, there, its pixels.
            #[cfg(windows)]
            let attrs = match PARENT.get() {
                Some(&(parent, at, size)) => {
                    let mut h = raw_window_handle::Win32WindowHandle::new(std::num::NonZeroIsize::new(parent).unwrap_or(std::num::NonZeroIsize::MIN));
                    h.hinstance = None;
                    // SAFETY: the host's window outlives the game's.
                    unsafe { attrs.with_parent_window(Some(RawWindowHandle::Win32(h))) }
                        .with_position(winit::dpi::PhysicalPosition::new(at.0, at.1))
                        .with_inner_size(winit::dpi::PhysicalSize::new(size.0, size.1))
                        .with_decorations(false)
                }
                None => attrs,
            };
            match el.create_window(attrs) {
                Ok(win) => {
                    // (macOS takes the place it's made at for its inside's,
                    // the title above it.)
                    if let Some(at) = asked_place().filter(|_| !fullscreen()) {
                        win.set_outer_position(at);
                    }
                    // The window's pixels to a game's pixel (1 when it got
                    // the size asked).
                    let px = win.inner_size().width as f64 / w.max(1) as f64;
                    *SCALE.lock().unwrap() = px;
                    *BUFFER.lock().unwrap() = (win.inner_size().width.max(1), win.inner_size().height.max(1));
                    *SURFACE.lock().unwrap() = None;
                    log::info!("host window for {hwnd:#x}: {w}x{h}, {}x{} pixels{}", win.inner_size().width, win.inner_size().height, win.outer_position().map(|p| format!(" at {},{}", p.x, p.y)).unwrap_or_default());
                    // A process's new window comes to the front on Windows,
                    // and is told so (the game sleeps 50 ms a frame while
                    // it thinks it's in the background).
                    #[cfg(windows)]
                    if PARENT.get().is_some() {
                        // A child: the keys its (focus_window would bring
                        // a top-level window to the front).
                        if let Ok(RawWindowHandle::Win32(h)) = win.window_handle().map(|h| h.as_raw()) {
                            unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(h.hwnd.get() as _) };
                        }
                    } else if !background() {
                        win.focus_window();
                    }
                    #[cfg(not(windows))]
                    if !background() {
                        win.focus_window();
                    }
                    // The game draws its own cursor (its window class's,
                    // BlizzardCursor.cur, shows nothing): the system's
                    // hidden while it's over the window.
                    win.set_cursor_visible(false);
                    // The cursor where it can't scroll the camera until the
                    // mouse comes (the game scrolls at the window's edges).
                    CURSOR.0.store(w as i32 / 2, Ordering::Relaxed);
                    CURSOR.1.store(h as i32 / 2, Ordering::Relaxed);
                    window::post(Msg { hwnd, msg: 0x1C, wparam: 1, lparam: 0 }, None);
                    window::post(Msg { hwnd, msg: 0x06, wparam: 1, lparam: 0 }, None);
                    self.ids.insert(win.id(), hwnd);
                    SHOWN.store(hwnd, Ordering::Relaxed);
                    self.windows.insert(hwnd, win);
                }
                Err(e) => log::error!("host window: {e}"),
            }
            if crate::win::d3d8::layers::on() && self.layers.is_none() {
                let attrs = Window::default_attributes().with_title("Layers").with_inner_size(LogicalSize::new(960.0, 720.0));
                let attrs = if background() { attrs.with_visible(false).with_active(false) } else { attrs };
                match el.create_window(attrs) {
                    Ok(win) => self.layers = Some(win),
                    Err(e) => log::error!("layers window: {e}"),
                }
            }
        }
    }

    fn window_event(&mut self, _el: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if self.layers.as_ref().is_some_and(|w| w.id() == id) {
            use crate::win::d3d8::layers;
            match event {
                WindowEvent::CloseRequested => self.layers = None,
                WindowEvent::Resized(s) => layers::resized(s.width, s.height),
                WindowEvent::CursorMoved { position, .. } => layers::mouse_moved(position.x, position.y),
                WindowEvent::MouseInput { state, button, .. } => layers::mouse_button(button == MouseButton::Left, state == ElementState::Pressed),
                WindowEvent::MouseWheel { delta, .. } => layers::wheel(match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => (p.y / 40.0) as f32,
                }),
                WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                    if let Some(c) = event.text.as_deref().and_then(|t| t.chars().next()) {
                        layers::key(c);
                    }
                }
                _ => {}
            }
            return;
        }
        let Some(&hwnd) = self.ids.get(&id) else { return };
        match event {
            WindowEvent::CloseRequested => {
                window::post(Msg { hwnd, msg: 0x10, wparam: 0, lparam: 0 }, None);
            }
            // Out of the window: where it was, kept off the edges (outside,
            // or at an edge, the game scrolls the camera toward it).
            WindowEvent::CursorLeft { .. } if is_caged() && self.windows.get(&hwnd).is_some_and(|w| w.has_focus()) => {
                let (x, y) = cursor();
                let (x, y) = caged(x, y);
                warp(&self.windows[&hwnd], x, y);
            }
            WindowEvent::CursorLeft { .. } => {
                if let Some(w) = self.windows.get(&hwnd) {
                    let _ = w;
                    let (bw, bh) = *BUFFER.lock().unwrap();
                    let (sw, sh) = (bw as f64 / scale(), bh as f64 / scale());
                    let (x, y) = cursor();
                    CURSOR.0.store(x.clamp(32, (sw as i32 - 32).max(32)), Ordering::Relaxed);
                    CURSOR.1.store(y.clamp(32, (sh as i32 - 32).max(32)), Ordering::Relaxed);
                }
            }
            // A child's focus (the host's fields take it) isn't the game's
            // being in the background: the host's window's (foreground_check).
            #[cfg(windows)]
            WindowEvent::Focused(_) if PARENT.get().is_some() => {}
            // The layers view's window taking the focus: the game isn't
            // in the background (it would sleep 50 ms a frame).
            WindowEvent::Focused(false) if self.layers.is_some() => {}
            WindowEvent::Focused(f) => focused(hwnd, f),
            WindowEvent::MouseInput { state: winit::event::ElementState::Pressed, .. } | WindowEvent::KeyboardInput { .. } if !ACTIVE.load(Ordering::Relaxed) => {
                input_activates(hwnd);
                self.window_event(_el, id, event);
            }
            // Made larger (the whole screen): the surface that size, the
            // game drawn in its middle.
            WindowEvent::Resized(size) if SHOWN.load(Ordering::Relaxed) == hwnd && size.width > 0 && size.height > 0 => {
                let made = *BUFFER.lock().unwrap();
                *SURFACE.lock().unwrap() = ((size.width, size.height) != made).then_some((size.width, size.height));
            }
            WindowEvent::CursorMoved { position, .. } => {
                let (x, y) = to_game(position.x, position.y);
                mouse_moved(hwnd, x, y);
                if let Some(w) = self.windows.get(&hwnd)
                    && let Ok(p) = w.inner_position()
                {
                    *INSIDE.lock().unwrap() = (p.x as f64, p.y as f64, w.scale_factor());
                    LIVE.store(true, Ordering::Relaxed);
                }
                if let Some((x, y)) = out_of_cage(x, y, false)
                    && let Some(w) = self.windows.get(&hwnd)
                {
                    warp(w, x, y);
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let b = match button {
                    MouseButton::Left => 0,
                    MouseButton::Right => 1,
                    MouseButton::Middle => 2,
                    _ => return,
                };
                mouse_button(hwnd, b, state == ElementState::Pressed);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let d = match delta {
                    MouseScrollDelta::LineDelta(_, y) => (y * 120.0) as i32,
                    MouseScrollDelta::PixelDelta(p) => (p.y * 4.0) as i32,
                };
                mouse_wheel(hwnd, d);
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(code) = event.physical_key else { return };
                let Some(k) = vk(code) else { return };
                key(hwnd, k, event.state == ElementState::Pressed, event.text.as_deref());
            }
            _ => {}
        }
    }
}

impl App {
    /// What was asked for the game's window since the last turn: another
    /// place in the host's (`embed_resize`), the whole screen or back
    /// (Alt+Enter in a window of our own).
    fn screen_asked(&self) {
        let toggle = TOGGLE.swap(false, Ordering::Relaxed);
        #[cfg(windows)]
        let place = PLACE.lock().unwrap().take();
        let Some(w) = self.windows.get(&SHOWN.load(Ordering::Relaxed)) else { return };
        #[cfg(windows)]
        if let Some((at, size)) = place {
            w.set_outer_position(winit::dpi::PhysicalPosition::new(at.0, at.1));
            let _ = w.request_inner_size(winit::dpi::PhysicalSize::new(size.0, size.1));
        }
        if toggle && !background() {
            if w.fullscreen().is_none() {
                w.set_fullscreen(Some(winit::window::Fullscreen::Borderless(w.current_monitor())));
                return;
            }
            w.set_fullscreen(None);
            // Begun on the whole screen: the window asked for, else one three
            // quarters of its height.
            let d = display();
            if fullscreen() {
                let _ = match asked_size() {
                    Some((pw, ph)) => w.request_inner_size(LogicalSize::new(pw, ph)),
                    None => {
                        let h = d.height as f64 * 0.75;
                        w.request_inner_size(winit::dpi::PhysicalSize::new(h * d.game.0 as f64 / d.game.1.max(1) as f64, h))
                    }
                };
                if let Some(at) = asked_place() {
                    w.set_outer_position(at);
                }
            }
        }
    }

    /// The rate of the screen the window is on, asked every 2 seconds: no
    /// event tells that the window is on another one, or its rate changed.
    fn rate_check(&self) {
        thread_local! {
            static NEXT: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
        }
        let hwnd = SHOWN.load(Ordering::Relaxed);
        if hwnd == 0 || NEXT.get().is_some_and(|t| Instant::now() < t) {
            return;
        }
        NEXT.set(Some(Instant::now() + Duration::from_secs(2)));
        #[cfg(target_os = "macos")]
        {
            // (Not winit's: 59.99 is 59 by it.)
            let own = || match self.windows.get(&hwnd)?.window_handle().ok()?.as_raw() {
                RawWindowHandle::AppKit(h) => Some(h.ns_view.as_ptr() as *mut AnyObject),
                _ => None,
            };
            if let Some(r) = embedded().or_else(own).and_then(embed::rate) {
                rate_is(Some(r));
                return;
            }
        }
        // (A window out of sight is on none.)
        if let Some(w) = self.windows.get(&hwnd) {
            rate_is(w.current_monitor().or_else(|| w.primary_monitor()).and_then(|m| m.refresh_rate_millihertz()));
        }
    }

    /// Whether the game's window (one of its own) has the keyboard, asked of
    /// the system each turn, not only told by its events: macOS may say a
    /// new window lost the focus as it got it, and nothing after (the game
    /// then slept 50 ms a frame till a click). It has it: the game active.
    /// It had it and hasn't now: in the background. Not having it alone says
    /// nothing (a click may have made the game active: `input_activates`).
    fn focus_check(&self) {
        thread_local! {
            static HAD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        }
        #[cfg(windows)]
        if PARENT.get().is_some() {
            return;
        }
        let hwnd = SHOWN.load(Ordering::Relaxed);
        let Some(w) = self.windows.get(&hwnd) else { return };
        let has = w.has_focus() && app_active();
        let had = HAD.replace(has);
        let active = ACTIVE.load(Ordering::Relaxed);
        if has && !active || had && !has && active && self.layers.is_none() {
            focused(hwnd, has);
        }
    }
}

/// Whether this program is the one in front (macOS: its window may be the
/// key one while another program is).
fn app_active() -> bool {
    #[cfg(target_os = "macos")]
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        msg_send![app, isActive]
    }
    #[cfg(not(target_os = "macos"))]
    true
}

/// Windows, the game a child of the host's window: active while the host's
/// window is the foreground one (a child's focus goes to the host's fields).
#[cfg(windows)]
fn foreground_check() {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    thread_local! {
        static WAS: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    }
    let hwnd = SHOWN.load(Ordering::Relaxed);
    let Some(&(parent, _, _)) = PARENT.get() else { return };
    if hwnd == 0 {
        return;
    }
    let fg = unsafe { GetForegroundWindow() } as isize == parent;
    if WAS.replace(Some(fg)) != Some(fg) {
        focused(hwnd, fg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_windows_size_and_place_taken_out_of_the_arguments() {
        let args = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        let (rest, asked) = asked_in(&args("-loadfile a.w3x -WindowSize 800,600 -windowpos -10,20 -window")).unwrap();
        assert_eq!(rest, args("-loadfile a.w3x -window"));
        assert_eq!(asked, Asked { size: Some((800.0, 600.0)), at: Some((-10.0, 20.0)) });
        for wrong in ["-windowsize 800", "-windowsize 0,600", "-windowpos", "-windowpos a,b"] {
            assert!(asked_in(&args(wrong)).is_err(), "{wrong}");
        }
    }
}

/// How far the player's clock is from UTC at that time (Unix seconds),
/// seconds.
#[cfg(unix)]
pub fn utc_offset(at: i64) -> i64 {
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let at = at as libc::time_t;
    if unsafe { libc::localtime_r(&at, &mut tm) }.is_null() { 0 } else { tm.tm_gmtoff as i64 }
}

#[cfg(windows)]
pub fn utc_offset(_: i64) -> i64 {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetTimeZoneInformation(to: *mut i32) -> u32;
    }
    // Minutes: UTC's less the clock's; more of the standard time, of the
    // daylight one (its answer: 1, 2).
    let mut zone = [0i32; 43];
    let now = unsafe { GetTimeZoneInformation(zone.as_mut_ptr()) };
    let more = match now {
        1 => zone[21],
        2 => zone[42],
        _ => 0,
    };
    -60 * (zone[0] + more) as i64
}
