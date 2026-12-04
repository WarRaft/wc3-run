//! user32. Windows themselves come later (a window of the host's); for now
//! what the game asks before it makes one.

use super::window::{self, Msg, Send_};
use super::*;

fn bytes(at: u32) -> Vec<u8> {
    cstr(at).chars().map(|c| c as u8).collect()
}

fn put(at: u32, b: &[u8]) -> u64 {
    unsafe {
        mem::write(at, b);
        mem::write(at + b.len() as u32, &[0]);
    }
    b.len() as u64
}

/// What `GetSystemMetrics` says of the screen: the display's pixels.
pub fn screen() -> (u32, u32) {
    let d = super::host::display();
    (d.width, d.height)
}

pub fn get(name: &str) -> Imp {
    match name {
        "wsprintfA" => cdecl(|c| put(c.arg(0), &msvcr80::format(&bytes(c.arg(1)), c.esp + 12))),
        "wvsprintfA" => stdcall(3, |c| put(c.arg(0), &msvcr80::format(&bytes(c.arg(1)), c.arg(2)))),
        "MessageBoxA" => stdcall(4, |c| {
            log::warn!("MessageBox: {}: {}", cstr(c.arg(2)), cstr(c.arg(1)));
            1
        }),
        "CharUpperA" | "CharLowerA" => {
            let up = name == "CharUpperA";
            stdcall(1, move |c| {
                let p = c.arg(0);
                if p < 0x10000 {
                    let ch = p as u8;
                    return if up { ch.to_ascii_uppercase() } else { ch.to_ascii_lowercase() } as u64;
                }
                let mut b = bytes(p);
                if up { b.make_ascii_uppercase() } else { b.make_ascii_lowercase() }
                put(p, &b);
                p as u64
            })
        }
        "GetSystemMetrics" => stdcall(1, |c| match c.arg(0) {
            0 | 16 | 78 => screen().0 as u64,
            1 | 17 | 79 => screen().1 as u64,
            43 => 3, // mouse buttons
            36 | 37 | 68 | 69 => 4, // SM_CX/CYDOUBLECLK, SM_CX/CYDRAG: Windows' 4
            19 => 1, // mouse present
            _ => 0,
        }),
        "GetKeyState" | "GetAsyncKeyState" => stdcall(1, |c| if super::host::key_down(c.arg(0) & 0xFF) { 0x8000 } else { 0 }),
        "EnumDisplayDevicesA" => stdcall(4, |c| {
            if c.arg(1) != 0 {
                return 0;
            }
            let d = c.arg(2);
            unsafe { mem::write(d + 4, &[0u8; 420]) };
            put_cstr(d + 4, 32, "\\\\.\\DISPLAY1");
            put_cstr(d + 36, 128, "wc3-run");
            unsafe { mem::write_u32(d + 164, 0x5) };
            1
        }),
        "ShowCursor" => stdcall(1, |c| if c.arg(0) != 0 { 1 } else { 0 }),
        "SystemParametersInfoA" => stdcall(4, |_| 0),
        "LoadStringA" => stdcall(4, |c| {
            put_cstr(c.arg(2), c.arg(3), "");
            0
        }),
        "GetDoubleClickTime" => stdcall(0, |_| 500),
        "GetCaretBlinkTime" => stdcall(0, |_| 530),

        // Classes and windows
        "RegisterClassA" | "RegisterClassExA" => {
            let ex = name.ends_with("ExA");
            stdcall(1, move |c| {
                let a = c.arg(0);
                let o = if ex { 4 } else { 0 };
                let r = |i: u32| unsafe { mem::read_u32(a + o + 4 * i) };
                let class = window::Class { style: r(0), proc_: r(1), extra: r(3), instance: r(4), cursor: r(6) };
                let n = window::class_name(r(9));
                log::debug!("RegisterClass({n}) style {:#x} proc {}", class.style, loader::describe(class.proc_));
                window::register(n, class) as u64
            })
        }
        "UnregisterClassA" => stdcall(2, |c| window::unregister(&window::class_name(c.arg(0))) as u64),
        "CreateWindowExA" => stdcall(12, |c| {
            let cname = window::class_name(c.arg(1));
            let Some(class) = window::class(&cname) else {
                log::warn!("CreateWindowEx: no class {cname}");
                set_last_error(1407);
                return 0;
            };
            let d = |v: u32, def: i32| if v == 0x8000_0000 { def } else { v as i32 };
            // CW_USEDEFAULT's size: the game's (host::display: the display's
            // pixels; the game takes its size from its window's).
            let (gw, gh) = super::host::display().game;
            let (x, y, w, h) = (d(c.arg(4), 0), d(c.arg(5), 0), d(c.arg(6), gw as i32), d(c.arg(7), gh as i32));
            let style = c.arg(3);
            let hwnd = window::add(window::Window {
                class: cname.clone(),
                proc_: class.proc_,
                thread: thread::id(),
                parent: c.arg(8),
                style: style & !0x1000_0000,
                ex_style: c.arg(0),
                rect: (x, y, x + w, y + h),
                visible: false,
                user: 0,
                id: c.arg(9),
                instance: c.arg(10),
                extra: vec![0; class.extra.div_ceil(4) as usize],
                title: cstr(c.arg(2)),
            });
            log::info!("CreateWindowEx({cname}, {:?}) {w}x{h} → {hwnd:#x}", cstr(c.arg(2)));
            // A host window for each top-level window but the one the game
            // covers the screen with while it starts (`BlockingWindow`).
            if c.arg(8) == 0 && style & 0x4000_0000 == 0 && cname != "blockingwindow" {
                super::host::create_window(hwnd, w as u32, h as u32, &cstr(c.arg(2)));
            }
            let cs = heap::alloc(48);
            let v = [c.arg(11), c.arg(10), c.arg(9), c.arg(8), h as u32, w as u32, y as u32, x as u32, style, c.arg(2), c.arg(1), c.arg(0)];
            let b: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
            unsafe { mem::write(cs, &b) };
            if c.send(hwnd, 0x81, 0, cs) == 0 {
                log::warn!("WM_NCCREATE refused");
                window::remove(hwnd);
                return 0;
            }
            if c.send(hwnd, 0x01, 0, cs) as i32 == -1 {
                window::remove(hwnd);
                return 0;
            }
            heap::free(cs);
            c.send(hwnd, 0x05, 0, (h as u32) << 16 | w as u32);
            if style & 0x1000_0000 != 0 {
                window::change(hwnd, |w| w.visible = true);
                c.send(hwnd, 0x18, 1, 0);
            }
            hwnd as u64
        }),
        "DestroyWindow" => stdcall(1, |c| {
            let h = c.arg(0);
            if window::window(h).is_none() {
                return 0;
            }
            c.send(h, 0x02, 0, 0);
            c.send(h, 0x82, 0, 0);
            window::remove(h);
            super::host::destroy_window(h);
            1
        }),
        "DefWindowProcA" | "NtdllDefWindowProc_A" => stdcall(4, |c| {
            let (h, msg) = (c.arg(0), c.arg(1));
            match msg {
                0x81 => 1,                      // WM_NCCREATE
                0x10 => {                       // WM_CLOSE
                    c.send(h, 0x02, 0, 0);
                    window::remove(h);
                    0
                }
                _ => 0,
            }
        }),
        "CallWindowProcA" => stdcall(5, |c| c.cpu.call(c.arg(0), &[c.arg(1), c.arg(2), c.arg(3), c.arg(4)]) as u64),
        "ShowWindow" => stdcall(2, |c| {
            let (h, show) = (c.arg(0), c.arg(1) != 0);
            let was = window::window(h).map(|w| w.visible).unwrap_or(false);
            window::change(h, |w| w.visible = show);
            if was != show {
                c.send(h, 0x18, show as u32, 0);
            }
            was as u64
        }),
        "UpdateWindow" | "InvalidateRect" | "ValidateRect" | "RedrawWindow" => stdcall(if name == "UpdateWindow" { 1 } else if name == "RedrawWindow" { 4 } else { 3 }, |_| 1),
        "GetWindowLongA" => stdcall(2, |c| {
            let Some(w) = window::window(c.arg(0)) else { return 0 };
            (match c.arg(1) as i32 {
                -4 => w.proc_,
                -6 => w.instance,
                -8 => w.parent,
                -12 => w.id,
                -16 => w.style | if w.visible { 0x1000_0000 } else { 0 },
                -20 => w.ex_style,
                -21 => w.user,
                i if i >= 0 => w.extra.get(i as usize / 4).copied().unwrap_or(0),
                _ => 0,
            }) as u64
        }),
        "SetWindowLongA" => stdcall(3, |c| {
            let (i, v) = (c.arg(1) as i32, c.arg(2));
            let mut old = 0;
            window::change(c.arg(0), |w| {
                let slot = match i {
                    -4 => &mut w.proc_,
                    -12 => &mut w.id,
                    -16 => &mut w.style,
                    -20 => &mut w.ex_style,
                    -21 => &mut w.user,
                    i if i >= 0 && (i as usize / 4) < w.extra.len() => &mut w.extra[i as usize / 4],
                    _ => return,
                };
                old = std::mem::replace(slot, v);
            });
            old as u64
        }),
        "GetClientRect" => stdcall(2, |c| {
            let Some(w) = window::window(c.arg(0)) else { return 0 };
            let (l, t, r, b) = w.rect;
            let v = [0, 0, r - l, b - t];
            let b: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
            unsafe { mem::write(c.arg(1), &b) };
            1
        }),
        "GetWindowRect" => stdcall(2, |c| {
            let r = window::window(c.arg(0)).map(|w| w.rect).unwrap_or((0, 0, screen().0 as i32, screen().1 as i32));
            let v = [r.0, r.1, r.2, r.3];
            let b: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
            unsafe { mem::write(c.arg(1), &b) };
            1
        }),
        // WINDOWPLACEMENT (44 bytes): shown normally (SW_SHOWNORMAL), no
        // min or max position (-1), the normal rectangle its window's. The
        // game asks it as it leaves a game by its window closed (to save
        // the window's place).
        "GetWindowPlacement" => stdcall(2, |c| {
            let r = window::window(c.arg(0)).map(|w| w.rect).unwrap_or((0, 0, screen().0 as i32, screen().1 as i32));
            let v: [i32; 11] = [44, 0, 1, -1, -1, -1, -1, r.0, r.1, r.2, r.3];
            let b: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
            unsafe { mem::write(c.arg(1), &b) };
            1
        }),
        "AdjustWindowRect" | "AdjustWindowRectEx" => stdcall(if name == "AdjustWindowRect" { 3 } else { 4 }, |_| 1),
        "SetWindowPos" => stdcall(7, |c| {
            let (h, x, y, cx, cy, f) = (c.arg(0), c.arg(2) as i32, c.arg(3) as i32, c.arg(4) as i32, c.arg(5) as i32, c.arg(6));
            let mut size = None;
            window::change(h, |w| {
                let (mut l, mut t, mut r, mut b) = w.rect;
                if f & 2 == 0 {
                    (r, b) = (r - l + x, b - t + y);
                    (l, t) = (x, y);
                }
                if f & 1 == 0 {
                    (r, b) = (l + cx, t + cy);
                    size = Some((cx, cy));
                }
                w.rect = (l, t, r, b);
                if f & 0x40 != 0 {
                    w.visible = true;
                }
                if f & 0x80 != 0 {
                    w.visible = false;
                }
            });
            if let Some((cx, cy)) = size {
                c.send(h, 0x05, 0, (cy as u32) << 16 | cx as u32 & 0xFFFF);
            }
            1
        }),
        "MoveWindow" => stdcall(6, |c| {
            let (x, y, w, h) = (c.arg(1) as i32, c.arg(2) as i32, c.arg(3) as i32, c.arg(4) as i32);
            window::change(c.arg(0), |win| win.rect = (x, y, x + w, y + h));
            c.send(c.arg(0), 0x05, 0, (h as u32) << 16 | w as u32 & 0xFFFF);
            1
        }),
        "ScreenToClient" | "ClientToScreen" => {
            let sign = if name == "ScreenToClient" { -1 } else { 1 };
            stdcall(2, move |c| {
                let (l, t) = window::window(c.arg(0)).map(|w| (w.rect.0, w.rect.1)).unwrap_or((0, 0));
                unsafe {
                    let x = mem::read_u32(c.arg(1)) as i32 + sign * l;
                    let y = mem::read_u32(c.arg(1) + 4) as i32 + sign * t;
                    mem::write_u32(c.arg(1), x as u32);
                    mem::write_u32(c.arg(1) + 4, y as u32);
                }
                1
            })
        }
        // The screen's: the game's window's client area where Windows has it
        // (the game centres its window and takes it away again).
        "GetCursorPos" => stdcall(1, |c| {
            let (x, y) = super::host::cursor();
            let (l, t) = window::window(super::host::shown_window()).map(|w| (w.rect.0, w.rect.1)).unwrap_or((0, 0));
            let (x, y) = (x + l, y + t);
            log::trace!("GetCursorPos = {x}, {y}");
            unsafe {
                mem::write_u32(c.arg(0), x as u32);
                mem::write_u32(c.arg(0) + 4, y as u32);
            }
            1
        }),
        "SetCursorPos" => stdcall(2, |c| {
            let (l, t) = window::window(super::host::shown_window()).map(|w| (w.rect.0, w.rect.1)).unwrap_or((0, 0));
            log::debug!("SetCursorPos({}, {}), the window at {l}, {t}", c.arg(0) as i32, c.arg(1) as i32);
            super::host::set_cursor(c.arg(0) as i32 - l, c.arg(1) as i32 - t);
            1
        }),
        "ClipCursor" => stdcall(1, |_| 1),
        "SetCursor" | "DestroyCursor" | "DestroyIcon" => stdcall(1, |_| 0),
        "LoadCursorA" | "LoadIconA" => stdcall(2, |c| 0x6000 + (c.arg(1) & 0xFFF) as u64),
        "LoadImageA" => stdcall(6, |c| 0x6000 + (c.arg(1) & 0xFFF) as u64),
        "SetFocus" => stdcall(1, |c| {
            let old = window::set_focus(c.arg(0));
            if old != c.arg(0) {
                if old != 0 {
                    c.send(old, 0x08, c.arg(0), 0);
                }
                c.send(c.arg(0), 0x07, old, 0);
            }
            old as u64
        }),
        "GetFocus" => stdcall(0, |_| window::focus() as u64),
        "SetActiveWindow" | "SetForegroundWindow" | "BringWindowToTop" => stdcall(1, move |c| {
            let old = window::set_active(c.arg(0));
            if old != c.arg(0) {
                c.send(c.arg(0), 0x1C, 1, 0); // WM_ACTIVATEAPP
                c.send(c.arg(0), 0x06, 1, old); // WM_ACTIVATE
            }
            old as u64
        }),
        "GetActiveWindow" | "GetForegroundWindow" => stdcall(0, |_| window::active() as u64),
        "SetCapture" => stdcall(1, |c| window::set_capture(c.arg(0)) as u64),
        "ReleaseCapture" => stdcall(0, |_| {
            window::set_capture(0);
            1
        }),
        "GetCapture" => stdcall(0, |_| window::capture() as u64),
        "GetDesktopWindow" => stdcall(0, |_| DESKTOP as u64),
        "GetTopWindow" => stdcall(1, |_| window::windows().first().copied().unwrap_or(0) as u64),
        "GetWindow" => stdcall(2, |_| 0),
        "GetParent" => stdcall(1, |c| window::window(c.arg(0)).map(|w| w.parent).unwrap_or(0) as u64),
        "IsWindow" => stdcall(1, |c| window::window(c.arg(0)).is_some() as u64),
        "IsWindowVisible" => stdcall(1, |c| window::window(c.arg(0)).is_some_and(|w| w.visible) as u64),
        "IsIconic" | "IsZoomed" => stdcall(1, |_| 0),
        "IsWindowEnabled" => stdcall(1, |_| 1),
        "EnableWindow" => stdcall(2, |_| 0),
        "FindWindowA" => stdcall(2, |c| {
            let (class, title) = (c.arg(0), c.arg(1));
            let class = (class != 0).then(|| window::class_name(class));
            let title = (title != 0).then(|| cstr(title));
            window::windows()
                .into_iter()
                .find(|&h| {
                    let w = window::window(h).unwrap();
                    class.as_ref().is_none_or(|n| *n == w.class) && title.as_ref().is_none_or(|t| *t == w.title)
                })
                .unwrap_or(0) as u64
        }),
        "GetWindowThreadProcessId" => stdcall(2, |c| {
            if c.arg(1) != 0 {
                unsafe { mem::write_u32(c.arg(1), std::process::id()) };
            }
            window::window(c.arg(0)).map(|w| w.thread).unwrap_or(1) as u64
        }),
        "SetWindowTextA" => stdcall(2, |c| {
            let t = cstr(c.arg(1));
            super::host::set_title(c.arg(0), &t);
            window::change(c.arg(0), |w| w.title = t) as u64
        }),
        "GetWindowTextA" => stdcall(3, |c| put_cstr(c.arg(1), c.arg(2), &window::window(c.arg(0)).map(|w| w.title).unwrap_or_default()) as u64),
        "RegisterWindowMessageA" => stdcall(1, |c| {
            static NEXT: Mutex<u32> = Mutex::new(0xC100);
            let _ = c;
            let mut n = NEXT.lock().unwrap();
            *n += 1;
            *n as u64
        }),

        // Messages
        "PeekMessageA" => stdcall(5, |c| {
            super::host::pump();
            match window::next(c.arg(1), c.arg(2), c.arg(3), c.arg(4) & 1 != 0, false) {
                Some(m) => {
                    window::write_msg(c.arg(0), &m);
                    1
                }
                None => 0,
            }
        }),
        "GetMessageA" => stdcall(4, |c| {
            super::host::pump();
            let m = window::next(c.arg(1), c.arg(2), c.arg(3), true, true).unwrap_or_default();
            window::write_msg(c.arg(0), &m);
            (m.msg != 0x12) as u64
        }),
        "TranslateMessage" => stdcall(1, |_| 0),
        "DispatchMessageA" => stdcall(1, |c| {
            let m = window::read_msg(c.arg(0));
            if m.msg == 0x113 && m.lparam != 0 {
                return c.cpu.call(m.lparam, &[m.hwnd, m.msg, m.wparam, super::host::ticks() as u32]) as u64;
            }
            c.send(m.hwnd, m.msg, m.wparam, m.lparam) as u64
        }),
        "SendMessageA" => stdcall(4, |c| c.send(c.arg(0), c.arg(1), c.arg(2), c.arg(3)) as u64),
        "PostMessageA" => stdcall(4, |c| window::post(Msg { hwnd: c.arg(0), msg: c.arg(1), wparam: c.arg(2), lparam: c.arg(3) }, None) as u64),
        "PostThreadMessageA" => stdcall(4, |c| window::post(Msg { hwnd: 0, msg: c.arg(1), wparam: c.arg(2), lparam: c.arg(3) }, Some(c.arg(0))) as u64),
        "PostQuitMessage" => stdcall(1, |c| {
            window::post(Msg { hwnd: 0, msg: 0x12, wparam: c.arg(0), lparam: 0 }, None);
            0
        }),
        "SetTimer" => stdcall(4, |c| window::set_timer(c.arg(0), c.arg(1), c.arg(2), c.arg(3)) as u64),
        "KillTimer" => stdcall(2, |c| window::kill_timer(c.arg(0), c.arg(1)) as u64),
        "SetWindowsHookExA" => stdcall(4, |_| 0x7000),
        "UnhookWindowsHookEx" => stdcall(1, |_| 1),
        "CallNextHookEx" => stdcall(4, |_| 0),

        // Painting (the game draws with Direct3D: these do nothing)
        "BeginPaint" => stdcall(2, |c| {
            unsafe { mem::write(c.arg(1), &[0u8; 64]) };
            unsafe { mem::write_u32(c.arg(1), DC + c.arg(0)) };
            (DC + c.arg(0)) as u64
        }),
        "EndPaint" => stdcall(2, |_| 1),
        "FillRect" => stdcall(3, |_| 1),
        "GetDC" | "GetWindowDC" => stdcall(1, |c| (DC + c.arg(0)) as u64),
        "GetDCEx" => stdcall(3, |c| (DC + c.arg(0)) as u64),
        "ReleaseDC" => stdcall(2, |_| 1),

        // Display
        "EnumDisplaySettingsA" => stdcall(3, |c| {
            if c.arg(1) > 0 && c.arg(1) != 0xFFFF_FFFF && c.arg(1) != 0xFFFF_FFFE {
                return 0;
            }
            let d = c.arg(2);
            unsafe {
                mem::write(d + 36, &156u16.to_le_bytes());
                mem::write_u32(d + 40, 0x5C_0000);
                mem::write_u32(d + 104, 32);
                mem::write_u32(d + 108, screen().0);
                mem::write_u32(d + 112, screen().1);
                mem::write_u32(d + 120, 60);
            }
            1
        }),
        "ChangeDisplaySettingsA" => stdcall(2, |_| 0),
        _ => None,
    }
}

const DESKTOP: u32 = 0x10000;
/// A window's DC: this plus its HWND.
const DC: u32 = super::opengl32::DC_BASE;

