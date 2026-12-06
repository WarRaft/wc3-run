//! Files: the guest's Windows paths to the host's.
//!
//! The game's folder is `C:\Warcraft III` (`ROOT`), also the current one;
//! other absolute paths go under a folder of the host's for drive C
//! (`~/.wc3-run/c`); drive Z is the host's whole file system (as Wine
//! has it: `Z:\Users\...`). Names are matched without case, as on
//! Windows.

use std::fs;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub const ROOT: &str = "C:\\Warcraft III";

static GAME: OnceLock<PathBuf> = OnceLock::new();

/// The game's folder (the exe's), `ROOT` for the guest.
pub fn set_game(dir: &Path) {
    let _ = GAME.set(dir.to_path_buf());
}

pub fn game() -> PathBuf {
    GAME.get().cloned().unwrap_or_else(|| PathBuf::from("."))
}

fn drive_c() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    home.join(".wc3-run").join("c")
}

/// A guest path's full Windows form (`C:\Warcraft III\x`).
pub fn full(path: &str) -> String {
    let p = path.replace('/', "\\");
    let p = if p.len() >= 2 && p.as_bytes()[1] == b':' {
        p
    } else if let Some(rest) = p.strip_prefix('\\') {
        format!("C:\\{rest}")
    } else {
        format!("{ROOT}\\{p}")
    };
    // . and ..
    let mut parts: Vec<&str> = Vec::new();
    for c in p.split('\\') {
        match c {
            "" | "." => {}
            ".." => {
                if parts.len() > 1 {
                    parts.pop();
                }
            }
            c => parts.push(c),
        }
    }
    let mut s = parts.join("\\");
    if parts.len() == 1 {
        s.push('\\');
    }
    s
}

/// Guest paths that are other files' (full, upper case → the host's).
static ALIASES: std::sync::Mutex<Vec<(String, PathBuf)>> = std::sync::Mutex::new(Vec::new());

/// From now on the guest's `guest` is the host's `host` (a short name for
/// a file whose path the game can't hold: `game::load_save`).
pub fn alias(guest: &str, host: PathBuf) {
    ALIASES.lock().unwrap().push((full(guest).to_ascii_uppercase(), host));
}

/// A guest path's host path; its parts matched without case where they
/// exist.
pub fn host(path: &str) -> PathBuf {
    let f = full(path);
    if let Some((_, h)) = ALIASES.lock().unwrap().iter().find(|(g, _)| g.eq_ignore_ascii_case(&f)) {
        return h.clone();
    }
    if f.len() >= 2 && f[..2].eq_ignore_ascii_case("Z:") {
        return PathBuf::from(format!("/{}", f[2..].trim_start_matches('\\').replace('\\', "/")));
    }
    let (mut at, rest) = match f.get(..ROOT.len()) {
        Some(r) if r.eq_ignore_ascii_case(ROOT) && matches!(f.as_bytes().get(ROOT.len()), None | Some(b'\\')) => (game(), &f[ROOT.len()..]),
        _ => (drive_c(), f.get(2..).unwrap_or("")),
    };
    for c in rest.split('\\').filter(|c| !c.is_empty()) {
        let exact = at.join(c);
        at = if exact.exists() {
            exact
        } else {
            fs::read_dir(&at)
                .ok()
                .and_then(|d| d.flatten().find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(c)).map(|e| e.path()))
                .unwrap_or(exact)
        };
    }
    at
}

pub struct File {
    pub f: fs::File,
    /// The name the guest opened it by.
    pub name: String,
}

impl File {
    pub fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut n = 0;
        while n < buf.len() {
            match self.f.read(&mut buf[n..])? {
                0 => break,
                k => n += k,
            }
        }
        Ok(n)
    }
    pub fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.f.write_all(buf).map(|_| buf.len())
    }
    pub fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.f.seek(to)
    }
    pub fn size(&self) -> io::Result<u64> {
        Ok(self.f.metadata()?.len())
    }
}

/// `FindFirstFile`'s matches, the next one first.
pub struct Find {
    pub left: Vec<(String, fs::Metadata)>,
}

fn glob(p: &[u8], s: &[u8]) -> bool {
    match (p.first(), s.first()) {
        (None, None) => true,
        (Some(b'*'), _) => glob(&p[1..], s) || (!s.is_empty() && glob(p, &s[1..])),
        (Some(b'?'), Some(_)) => glob(&p[1..], &s[1..]),
        (Some(a), Some(b)) => a.eq_ignore_ascii_case(b) && glob(&p[1..], &s[1..]),
        _ => p.iter().all(|&c| c == b'*'),
    }
}

/// The names matching a guest pattern (`Maps\*.w3x`).
pub fn find(pattern: &str) -> Find {
    let f = full(pattern);
    let (dir, pat) = f.rsplit_once('\\').unwrap_or((".", &f));
    let mut left: Vec<(String, fs::Metadata)> = fs::read_dir(host(dir))
        .map(|d| {
            d.flatten()
                .filter_map(|e| {
                    let n = e.file_name().to_string_lossy().to_string();
                    (glob(pat.as_bytes(), n.as_bytes()) && !n.starts_with("._")).then(|| Some((n, e.metadata().ok()?))).flatten()
                })
                .collect()
        })
        .unwrap_or_default();
    // Windows lists a folder's "." and ".." first (a folder in a drive's
    // root too, but for the root itself), when the pattern takes them.
    let dir_host = host(dir);
    if dir.len() > 3
        && let Ok(m) = fs::metadata(&dir_host) {
            for dot in ["..", "."] {
                if glob(pat.as_bytes(), dot.as_bytes()) {
                    left.push((dot.to_string(), m.clone()));
                }
            }
        }
    let n = left.len();
    let dots = left.split_off(n - left.iter().rev().take_while(|e| e.0.starts_with('.') && e.0.len() <= 2).count());
    left.sort_by_key(|e| std::cmp::Reverse(e.0.to_ascii_lowercase()));
    left.extend(dots);
    Find { left }
}

/// Windows file time (100 ns since 1601) of a system time.
pub fn filetime(t: std::time::SystemTime) -> u64 {
    let d = t.duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    d.as_secs() * 10_000_000 + d.subsec_nanos() as u64 / 100 + 116_444_736_000_000_000
}

pub fn attributes(m: &fs::Metadata) -> u32 {
    if m.is_dir() {
        0x10
    } else if m.permissions().readonly() {
        0x21
    } else {
        0x20 // FILE_ATTRIBUTE_ARCHIVE: what files on NTFS have
    }
}

/// A host path as the guest names it (`Z:\Users\...`).
pub fn guest(path: &Path) -> String {
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    format!("Z:{}", abs.to_string_lossy().replace('/', "\\"))
}
