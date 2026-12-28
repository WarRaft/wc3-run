//! kernel32's files by wide names and by handle; opening one, whichever
//! way it's named. Where a guest's path leads is `fs`'s alone.

use super::nls::{give_wide, wide, wstr};
use super::sync::{self, Obj};
use super::*;
use std::fs::Metadata;
use std::io::{ErrorKind, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const ERROR_ACCESS_DENIED: u32 = 5;
const ERROR_INVALID_PARAMETER: u32 = 87;

fn fail(e: u32) -> u64 {
    set_last_error(e);
    0
}

/// A wide path as `fs` takes it: `\\?\C:\x` is `C:\x`.
fn path_of(at: u32) -> String {
    plain(&wstr(at))
}

fn plain(p: &str) -> String {
    match p.strip_prefix("\\\\?\\") {
        Some(r) if r.as_bytes().get(1) == Some(&b':') => r.to_string(),
        _ => p.to_string(),
    }
}

/// A name that is a device's, not a file's: a pipe or a drive (`\\.\`), a
/// share or a volume (`\\`), the console, the null device. None is there.
fn device(name: &str) -> bool {
    name.starts_with("\\\\") || ["conin$", "conout$", "con", "nul"].iter().any(|d| name.eq_ignore_ascii_case(d))
}

/// What the host said, as Windows says it.
fn error_of(e: &std::io::Error, path: &Path) -> u32 {
    match e.kind() {
        ErrorKind::NotFound | ErrorKind::NotADirectory if path.parent().is_some_and(|p| p.is_dir()) => ERROR_FILE_NOT_FOUND,
        ErrorKind::NotFound | ErrorKind::NotADirectory => ERROR_PATH_NOT_FOUND,
        ErrorKind::AlreadyExists => ERROR_ALREADY_EXISTS,
        ErrorKind::DirectoryNotEmpty => 145,
        ErrorKind::StorageFull => 112,
        _ => ERROR_ACCESS_DENIED,
    }
}

/// CreateFile, whichever way the name came: its handle, or INVALID.
pub fn create(name: &str, access: u32, disposition: u32, flags: u32) -> u64 {
    if let Some(pipe) = crate::mods::pipe(name) {
        set_last_error(0);
        return sync::add(Obj::Pipe(pipe)) as u64;
    }
    if device(name) {
        log::debug!("CreateFile({name}): a device, none here");
        set_last_error(ERROR_FILE_NOT_FOUND);
        return INVALID;
    }
    // GENERIC_WRITE, GENERIC_ALL, or FILE_WRITE_DATA, FILE_APPEND_DATA; one
    // made or emptied is written too, whatever the access.
    let write = access & 0x5000_0006 != 0;
    let path = if write || disposition != 3 {
        let Some(p) = fs::to_write(name) else {
            set_last_error(ERROR_ACCESS_DENIED);
            return INVALID;
        };
        p
    } else {
        fs::host(name)
    };
    let there = path.exists();
    // A folder is opened only by who says so (FILE_FLAG_BACKUP_SEMANTICS).
    if flags & 0x0200_0000 == 0 && path.is_dir() {
        set_last_error(if disposition == 1 { 80 } else { ERROR_ACCESS_DENIED });
        return INVALID;
    }
    let mut o = std::fs::OpenOptions::new();
    o.read(true).write(write);
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::custom_flags(&mut o, flags & 0x0200_0000);
    match disposition {
        1 => o.create_new(true),               // CREATE_NEW
        2 => o.create(true).truncate(true),    // CREATE_ALWAYS
        4 => o.create(true),                   // OPEN_ALWAYS
        5 => o.truncate(true),                 // TRUNCATE_EXISTING
        _ => &mut o,                           // OPEN_EXISTING
    };
    if write && disposition != 3
        && let Some(p) = path.parent() {
            let _ = std::fs::create_dir_all(p);
        }
    match o.open(&path) {
        Ok(f) => {
            log::debug!("CreateFile({name}) → {}", path.display());
            let lower = name.to_ascii_lowercase();
            if !write && (lower.ends_with(".w3x") || lower.ends_with(".w3m")) {
                crate::game::features::map_opened(&path);
            }
            // Said of one that was there, when it needn't have been.
            set_last_error(if there && matches!(disposition, 2 | 4) { ERROR_ALREADY_EXISTS } else { 0 });
            sync::add(Obj::File(Arc::new(Mutex::new(fs::File { f, name: name.to_string() })))) as u64
        }
        Err(e) => {
            log::debug!("CreateFile({name}) → {}: {e}", path.display());
            set_last_error(match e.kind() {
                ErrorKind::AlreadyExists => 80, // ERROR_FILE_EXISTS
                _ => error_of(&e, &path),
            });
            INVALID
        }
    }
}

fn times(m: &Metadata) -> [u64; 3] {
    let t = |t: std::io::Result<SystemTime>| fs::filetime(t.unwrap_or(SystemTime::UNIX_EPOCH));
    [t(m.created()), t(m.accessed()), t(m.modified())]
}

/// What WIN32_FIND_DATA and WIN32_FILE_ATTRIBUTE_DATA begin with: the
/// attributes, the times, the size (its high half first).
fn data(m: &Metadata) -> Vec<u8> {
    let size = if m.is_dir() { 0 } else { m.len() };
    let mut b = fs::attributes(m).to_le_bytes().to_vec();
    b.extend(times(m).iter().flat_map(|t| t.to_le_bytes()));
    b.extend(((size >> 32) as u32).to_le_bytes());
    b.extend((size as u32).to_le_bytes());
    b
}

/// The next match in a WIN32_FIND_DATAW (592 bytes; no short name).
fn next_find(h: u32, at: u32) -> u64 {
    let Some(next) = sync::with_find(h, |f| f.left.pop()) else { return fail(ERROR_INVALID_HANDLE) };
    let Some((name, m)) = next else { return fail(ERROR_NO_MORE_FILES) };
    let mut b = data(&m);
    b.resize(44, 0);
    b.extend(name.encode_utf16().take(259).flat_map(|u| u.to_le_bytes()));
    b.resize(592, 0);
    unsafe { mem::write(at, &b) };
    1
}

/// Windows' `*.*` is every name, one with no dot too.
fn pattern(p: &str) -> String {
    match p.strip_suffix("*.*") {
        Some(d) if d.is_empty() || d.ends_with(['\\', '/']) => format!("{d}*"),
        _ => p.to_string(),
    }
}

fn find_first(pat: &str, at: u32) -> u64 {
    if device(pat) {
        set_last_error(ERROR_PATH_NOT_FOUND);
        return INVALID;
    }
    let f = fs::find(&pattern(pat));
    log::debug!("FindFirstFileW({pat}): {} names", f.left.len());
    if f.left.is_empty() {
        let full = fs::full(pat);
        let dir = full.rsplit_once('\\').map_or("", |d| d.0);
        set_last_error(if fs::host(&format!("{dir}\\")).is_dir() { ERROR_FILE_NOT_FOUND } else { ERROR_PATH_NOT_FOUND });
        return INVALID;
    }
    let h = sync::add(Obj::Find(f));
    next_find(h, at);
    h as u64
}

/// A file's number on its disk: its device and inode, else (Windows, whose
/// own isn't in Rust yet) one made of its path.
fn number(m: &Metadata, path: &Path) -> (u64, u64) {
    #[cfg(unix)]
    {
        let _ = path;
        (std::os::unix::fs::MetadataExt::dev(m), std::os::unix::fs::MetadataExt::ino(m))
    }
    #[cfg(not(unix))]
    {
        use std::hash::{Hash, Hasher};
        let _ = m;
        let mut h = std::hash::DefaultHasher::new();
        path.hash(&mut h);
        (0x1234_5678, h.finish())
    }
}

/// An open file's metadata, its host path, the guest's name for it.
fn opened(h: u32) -> Option<(Metadata, PathBuf, String)> {
    let f = sync::file(h)?;
    let f = f.lock().unwrap();
    Some((f.f.metadata().ok()?, fs::host(&f.name), f.name.clone()))
}

/// A guest path in full, its names as the disk has them (a file opened as
/// `UNITS\x` in the folder `Units`).
fn true_name(name: &str, host: &Path) -> String {
    let full = fs::full(name);
    let mut parts: Vec<String> = full.split('\\').map(str::to_string).collect();
    for (p, h) in parts.iter_mut().rev().zip(host.components().rev()) {
        let h = h.as_os_str().to_string_lossy();
        if !p.eq_ignore_ascii_case(&h) {
            break;
        }
        *p = h.into_owned();
    }
    parts.join("\\")
}

/// GetFinalPathNameByHandle's: by the drive's letter (`\\?\C:\...`), by the
/// device (flag 2), or with no volume (4).
fn final_path(h: u32, flags: u32) -> Option<String> {
    let (_, host, name) = opened(h)?;
    let p = true_name(&name, &host);
    Some(match flags & 7 {
        2 => format!("\\Device\\HarddiskVolume1{}", &p[2..]),
        4 => p[2..].to_string(),
        _ => format!("\\\\?\\{p}"),
    })
}

pub fn get(name: &str) -> Imp {
    match name {
        // (name, access, sharing, security, disposition, flags, template)
        "CreateFileA" => stdcall(7, |c| create(&plain(&cstr(c.arg(0))), c.arg(1), c.arg(4), c.arg(5))),
        "CreateFileW" => stdcall(7, |c| create(&path_of(c.arg(0)), c.arg(1), c.arg(4), c.arg(5))),
        // One folder, in one that's there.
        "CreateDirectoryW" => stdcall(2, |c| {
            let Some(p) = fs::to_write(&path_of(c.arg(0))) else { return fail(ERROR_ACCESS_DENIED) };
            match std::fs::create_dir(&p) {
                Ok(()) => 1,
                Err(e) if e.kind() == ErrorKind::NotFound => fail(ERROR_PATH_NOT_FOUND),
                Err(e) => fail(error_of(&e, &p)),
            }
        }),
        "DeleteFileW" => stdcall(1, |c| {
            let Some(p) = fs::to_write(&path_of(c.arg(0))) else { return fail(ERROR_ACCESS_DENIED) };
            std::fs::remove_file(&p).map_or_else(|e| fail(error_of(&e, &p)), |_| 1)
        }),
        "FindFirstFileW" => stdcall(2, |c| find_first(&path_of(c.arg(0)), c.arg(1))),
        // (name, the data's kind, to, the search's kind, a filter, flags):
        // both kinds of data the same but for the short name, all searches
        // names' ones (as Windows itself: "limit to folders" is advice).
        "FindFirstFileExW" => stdcall(6, |c| find_first(&path_of(c.arg(0)), c.arg(2))),
        "FindNextFileW" => stdcall(2, |c| next_find(c.arg(0), c.arg(1))),
        "GetCurrentDirectoryW" => stdcall(2, |c| give_wide(c.arg(1), c.arg(0), fs::ROOT)),
        "GetFullPathNameW" => stdcall(4, |c| {
            let given = wide(c.arg(0));
            if given.is_empty() {
                return fail(123); // ERROR_INVALID_NAME
            }
            let given = plain(&String::from_utf16_lossy(&given));
            let mut f = fs::full(&given);
            // A slash at the end stays (a folder named as one).
            if given.ends_with(['\\', '/']) && !f.ends_with('\\') {
                f.push('\\');
            }
            let n = give_wide(c.arg(2), c.arg(1), &f);
            if c.arg(3) != 0 && n < c.arg(1) as u64 {
                // Where the last name begins; NULL when there's none.
                let last = f.rfind('\\').map_or(0, |i| i + 1);
                let at = if last == f.len() { 0 } else { c.arg(2) + 2 * f[..last].encode_utf16().count() as u32 };
                unsafe { mem::write_u32(c.arg(3), at) };
            }
            n
        }),
        // C the game's, Z the host's; no other.
        "GetDriveTypeW" => stdcall(1, |c| {
            let p = if c.arg(0) == 0 { fs::ROOT.to_string() } else { fs::full(&path_of(c.arg(0))) };
            if matches!(p.as_bytes()[0].to_ascii_uppercase(), b'C' | b'Z') { 3 } else { 1 }
        }),
        "GetFileAttributesW" => stdcall(1, |c| {
            let p = fs::host(&path_of(c.arg(0)));
            std::fs::metadata(&p).map_or_else(
                |e| {
                    set_last_error(error_of(&e, &p));
                    INVALID
                },
                |m| fs::attributes(&m) as u64,
            )
        }),
        // (name, the data's kind: 0, to)
        "GetFileAttributesExW" => stdcall(3, |c| {
            let name = path_of(c.arg(0));
            if device(&name) {
                return fail(ERROR_FILE_NOT_FOUND);
            }
            let p = fs::host(&name);
            match std::fs::metadata(&p) {
                Ok(m) => {
                    unsafe { mem::write(c.arg(2), &data(&m)) };
                    1
                }
                Err(e) => fail(error_of(&e, &p)),
            }
        }),
        // (file, what of it, to, the size there)
        "GetFileInformationByHandleEx" => stdcall(4, |c| {
            let Some((m, path, name)) = opened(c.arg(0)) else { return fail(ERROR_INVALID_HANDLE) };
            let mut b: Vec<u8> = Vec::new();
            match c.arg(1) {
                // FileBasicInfo: made, read, written, changed; attributes.
                0 => {
                    let [made, read, written] = times(&m);
                    b.extend([made, read, written, written].iter().flat_map(|t| t.to_le_bytes()));
                    b.extend((fs::attributes(&m) as u64).to_le_bytes());
                }
                // FileStandardInfo: the size on the disk, the size, links,
                // to be deleted, a folder.
                1 => {
                    let size = if m.is_dir() { 0 } else { m.len() };
                    b.extend(size.next_multiple_of(4096).to_le_bytes());
                    b.extend(size.to_le_bytes());
                    b.extend(1u32.to_le_bytes());
                    b.extend([0, m.is_dir() as u8, 0, 0]);
                }
                // FileNameInfo: its length in bytes, the name (no drive).
                2 => {
                    let n: Vec<u8> = true_name(&name, &path)[2..].encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
                    b.extend((n.len() as u32).to_le_bytes());
                    b.extend(n);
                }
                // FileAttributeTagInfo: no reparse points here.
                9 => b.extend((fs::attributes(&m) as u64).to_le_bytes()),
                // FileIdInfo: the volume, the file's number (16 bytes).
                18 => {
                    let (volume, file) = number(&m, &path);
                    b.extend(volume.to_le_bytes());
                    b.extend((file as u128).to_le_bytes());
                }
                k => {
                    log::warn!("GetFileInformationByHandleEx: class {k} isn't one we have");
                    return fail(ERROR_INVALID_PARAMETER);
                }
            }
            if (c.arg(3) as usize) < b.len() {
                return fail(24); // ERROR_BAD_LENGTH
            }
            unsafe { mem::write(c.arg(2), &b) };
            1
        }),
        "GetFileSizeEx" => stdcall(2, |c| {
            let Some(f) = sync::file(c.arg(0)) else { return fail(ERROR_INVALID_HANDLE) };
            let s = f.lock().unwrap().size().unwrap_or(0);
            unsafe { mem::write(c.arg(1), &s.to_le_bytes()) };
            1
        }),
        // (file, distance low, high, the new place's address, from)
        "SetFilePointerEx" => stdcall(5, |c| {
            let Some(f) = sync::file(c.arg(0)) else { return fail(ERROR_INVALID_HANDLE) };
            let off = ((c.arg(2) as u64) << 32 | c.arg(1) as u64) as i64;
            let to = match c.arg(4) {
                0 if off >= 0 => SeekFrom::Start(off as u64),
                0 => return fail(131), // ERROR_NEGATIVE_SEEK
                1 => SeekFrom::Current(off),
                2 => SeekFrom::End(off),
                _ => return fail(ERROR_INVALID_PARAMETER),
            };
            let Ok(p) = f.lock().unwrap().seek(to) else { return fail(131) };
            if c.arg(3) != 0 {
                unsafe { mem::write(c.arg(3), &p.to_le_bytes()) };
            }
            1
        }),
        // (file, to, size, flags)
        "GetFinalPathNameByHandleW" => stdcall(4, |c| final_path(c.arg(0), c.arg(3)).map_or_else(|| fail(ERROR_INVALID_HANDLE), |p| give_wide(c.arg(1), c.arg(2), &p))),
        "GetFinalPathNameByHandleA" => stdcall(4, |c| {
            let Some(p) = final_path(c.arg(0), c.arg(3)) else { return fail(ERROR_INVALID_HANDLE) };
            let n = p.chars().count() as u32;
            if c.arg(2) <= n { n as u64 + 1 } else { put_cstr(c.arg(1), c.arg(2), &p) as u64 }
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(plain("\\\\?\\C:\\x"), "C:\\x");
        assert_eq!(plain("\\\\?\\GLOBALROOT\\x"), "\\\\?\\GLOBALROOT\\x");
        for d in ["\\\\.\\pipe\\UjAPI_Warcraft_Server", "\\\\?\\GLOBALROOT\\x", "\\\\server\\x", "CONOUT$", "nul"] {
            assert!(device(d), "{d}");
        }
        assert!(!device("C:\\x") && !device("Maps\\con.w3x"));
        assert_eq!(pattern("Maps\\*.*"), "Maps\\*");
        assert_eq!(pattern("*.*"), "*");
        assert_eq!(pattern("a*.*"), "a*.*");
        assert_eq!(true_name("UNITS\\X.slk", Path::new("/game/Units/x.slk")), "C:\\Warcraft III\\Units\\x.slk");
    }
}
