//! The system's clipboard (text; arboard), as the game uses it: Ctrl+V
//! in an edit box (Game.dll +0x6e70e0) takes `CF_TEXT`, Ctrl+C and Ctrl+X
//! (+0x6e7160) put it. On Windows that's text of the system's code page,
//! put into the game's text, which is UTF-8, as it is (Cyrillic came out
//! as garbage); here it's UTF-8 both ways.

use super::*;
use std::time::{Duration, Instant};

const CF_TEXT: u32 = 1;

/// How long another program has to answer with its text.
const WAIT: Duration = Duration::from_secs(2);

type Job = Box<dyn FnOnce(&mut Option<arboard::Clipboard>) + Send>;

/// The thread the clipboard is kept on. On X11 and Wayland a text copied
/// is asked of the program it's of, which may be this one (the launcher's
/// window, on the game's thread): so never asked on the game's thread,
/// which takes the window's events meanwhile. It stays: the text put is
/// served while it lives.
fn jobs() -> &'static Mutex<std::sync::mpsc::Sender<Job>> {
    static JOBS: std::sync::OnceLock<Mutex<std::sync::mpsc::Sender<Job>>> = std::sync::OnceLock::new();
    JOBS.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<Job>();
        let run = move || {
            let mut board = None;
            for job in rx {
                if board.is_none() {
                    board = arboard::Clipboard::new().map_err(|e| log::warn!("clipboard: {e}")).ok();
                }
                job(&mut board);
            }
        };
        if let Err(e) = std::thread::Builder::new().name("clipboard".into()).spawn(run) {
            log::warn!("clipboard: {e}");
        }
        Mutex::new(tx)
    })
}

/// What `f` gives of the clipboard, waited for; `None`: no clipboard, or no answer.
fn ask<T: Send + 'static>(f: impl FnOnce(&mut arboard::Clipboard) -> Option<T> + Send + 'static) -> Option<T> {
    let (tx, rx) = std::sync::mpsc::channel();
    let job: Job = Box::new(move |b| {
        let _ = tx.send(b.as_mut().and_then(f));
    });
    jobs().lock().unwrap().send(job).ok()?;
    let end = Instant::now() + WAIT;
    while Instant::now() < end {
        match rx.recv_timeout(Duration::from_millis(5)) {
            Ok(v) => return v,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => super::host::pump(),
            Err(_) => return None,
        }
    }
    log::warn!("clipboard: no answer in {} s", WAIT.as_secs());
    None
}

/// A text's bytes for the game: to its first NUL, one after.
fn c_text(t: &str) -> Vec<u8> {
    t.bytes().take_while(|&b| b != 0).chain([0]).collect()
}

/// The block last given or taken: the clipboard's (the game doesn't free it).
static BLOCK: Mutex<u32> = Mutex::new(0);

fn keep(block: u32) {
    let was = std::mem::replace(&mut *BLOCK.lock().unwrap(), block);
    if was != 0 && was != block {
        heap::free(was);
    }
}

pub fn get(name: &str) -> Imp {
    match name {
        "OpenClipboard" => stdcall(1, |_| 1),
        // What's put next takes the old one's place.
        "CloseClipboard" | "EmptyClipboard" => stdcall(0, |_| 1),
        "IsClipboardFormatAvailable" => stdcall(1, |c| (c.arg(0) == CF_TEXT) as u64),
        "GetClipboardData" => stdcall(1, |c| {
            if c.arg(0) != CF_TEXT {
                return 0;
            }
            // Nothing there, or no text: an error of arboard's.
            let Some(t) = ask(|b| b.get_text().ok()) else { return 0 };
            let t = c_text(&t);
            let at = heap::alloc(t.len() as u32);
            if at != 0 {
                unsafe { mem::write(at, &t) };
                keep(at);
            }
            at as u64
        }),
        "SetClipboardData" => stdcall(2, |c| {
            let (format, at) = (c.arg(0), c.arg(1));
            if format != CF_TEXT || at == 0 {
                return 0;
            }
            let t = String::from_utf8_lossy(&unsafe { mem::slice(at, heap::size(at).unwrap_or(0)) }.iter().copied().take_while(|&b| b != 0).collect::<Vec<u8>>()).into_owned();
            let put = ask(move |b| b.set_text(t).map_err(|e| log::warn!("clipboard: {e}")).ok());
            if put.is_none() {
                return 0;
            }
            keep(at);
            at as u64
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_text_to_its_first_nul() {
        assert_eq!(super::c_text("Привет"), "Привет\0".as_bytes());
        assert_eq!(super::c_text("a\0b"), b"a\0");
        assert_eq!(super::c_text(""), b"\0");
    }
}
