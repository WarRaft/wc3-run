//! kernel32's resources (FindResource and the rest: a module's resource
//! directory read where it's loaded) and read-only file mappings
//! (CreateFileMapping, MapViewOfFile: the view a copy of the file's bytes
//! in memory of its own; a mapping to write isn't one we make).

use super::sync::{self, Obj};
use super::*;
use std::io::SeekFrom;

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn rd16(at: u32) -> u32 {
    let b = unsafe { mem::slice(at, 2) };
    u16::from_le_bytes([b[0], b[1]]) as u32
}

/// A module's base (0: the program's).
fn module(h: u32) -> u32 {
    if h == 0 { loader::find("war3.exe").unwrap_or(0x40_0000) } else { h }
}

/// A resource's name or type as FindResource takes it: a number (below
/// 0x10000, or "#n"), else a string (upper case: resources' names are).
enum Name {
    Id(u32),
    Text(String),
}

fn name_of(p: u32) -> Name {
    if p < 0x1_0000 {
        return Name::Id(p);
    }
    let s = cstr(p);
    match s.strip_prefix('#').and_then(|n| n.parse().ok()) {
        Some(n) => Name::Id(n),
        None => Name::Text(s.to_ascii_uppercase()),
    }
}

/// In the directory at `dir` (the resources' start `root`), the entry of
/// `want` (None: the first): its OffsetToData.
fn entry(root: u32, dir: u32, want: Option<&Name>) -> Option<u32> {
    let n = rd16(dir + 12) + rd16(dir + 14);
    (0..n).map(|i| dir + 16 + 8 * i).find_map(|e| {
        let (name, to) = (rd(e), rd(e + 4));
        let ok = match want {
            None => true,
            Some(Name::Id(id)) => name & 0x8000_0000 == 0 && name == *id,
            Some(Name::Text(t)) => {
                name & 0x8000_0000 != 0 && {
                    let s = root + (name & 0x7FFF_FFFF);
                    let len = rd16(s);
                    let text: String = (0..len).map(|k| char::from_u32(rd16(s + 2 + 2 * k)).unwrap_or('?')).collect();
                    text.to_ascii_uppercase() == *t
                }
            }
        };
        ok.then_some(to)
    })
}

/// `FindResourceA(module, name, type)`: the data entry (its address the
/// handle), the first language's.
fn find(h: u32, name: u32, kind: u32) -> u32 {
    let base = module(h);
    let pe = base + rd(base + 0x3C);
    let rva = rd(pe + 24 + 96 + 2 * 8);
    if rva == 0 {
        return 0;
    }
    let root = base + rva;
    let sub = |to: u32| (to & 0x8000_0000 != 0).then(|| root + (to & 0x7FFF_FFFF));
    let found = entry(root, root, Some(&name_of(kind)))
        .and_then(sub)
        .and_then(|d| entry(root, d, Some(&name_of(name))))
        .and_then(sub)
        .and_then(|d| entry(root, d, None))
        .filter(|to| to & 0x8000_0000 == 0)
        .map(|to| root + to);
    found.unwrap_or(0)
}

/// Views made: their address → their size.
static VIEWS: Mutex<Option<HashMap<u32, u32>>> = Mutex::new(None);

pub fn get(name: &str) -> Imp {
    match name {
        "FindResourceA" => stdcall(3, |c| {
            let r = find(c.arg(0), c.arg(1), c.arg(2));
            if r == 0 {
                set_last_error(1813); // ERROR_RESOURCE_TYPE_NOT_FOUND
            }
            r as u64
        }),
        // A resource's data where it's loaded (its handle and its pointer
        // the same, as in Win32).
        "LoadResource" => stdcall(2, |c| if c.arg(1) == 0 { 0 } else { (module(c.arg(0)) + rd(c.arg(1))) as u64 }),
        "LockResource" => stdcall(1, |c| c.arg(0) as u64),
        "SizeofResource" => stdcall(2, |c| if c.arg(1) == 0 { 0 } else { rd(c.arg(1) + 4) as u64 }),
        "FreeResource" => stdcall(1, |_| 0),
        // (file, security, protection, size high, low, name)
        "CreateFileMappingA" => stdcall(6, |c| {
            let protect = c.arg(2) & 0xFF;
            match sync::file(c.arg(0)) {
                Some(f) if protect == 2 => sync::add(Obj::Mapping(f)) as u64, // PAGE_READONLY
                _ => {
                    log::warn!("CreateFileMappingA({:#x}, protection {:#x}): only a file's, read-only", c.arg(0), c.arg(2));
                    set_last_error(5);
                    0
                }
            }
        }),
        // (mapping, access, offset high, low, size)
        "MapViewOfFile" => stdcall(5, |c| {
            let Some(f) = sync::mapping(c.arg(0)) else {
                set_last_error(6);
                return 0;
            };
            if c.arg(1) & 2 != 0 {
                log::warn!("MapViewOfFile: to write, which isn't one we make");
                set_last_error(5);
                return 0;
            }
            let off = (c.arg(2) as u64) << 32 | c.arg(3) as u64;
            let mut f = f.lock().unwrap();
            let size = f.size().unwrap_or(0);
            let len = if c.arg(4) != 0 { c.arg(4) as u64 } else { size.saturating_sub(off) };
            if off > size || len == 0 || len > 0x7000_0000 {
                set_last_error(8);
                return 0;
            }
            let Ok(at) = mem::map(0, (len as u32 + 0xFFF) & !0xFFF, false) else {
                set_last_error(8);
                return 0;
            };
            // Read where it is, the file's pointer left as it was.
            let was = f.seek(SeekFrom::Current(0)).unwrap_or(0);
            let buf = unsafe { std::slice::from_raw_parts_mut(at as usize as *mut u8, len as usize) };
            let _ = f.seek(SeekFrom::Start(off)).and_then(|_| f.read(buf));
            let _ = f.seek(SeekFrom::Start(was));
            VIEWS.lock().unwrap().get_or_insert_default().insert(at, len as u32);
            at as u64
        }),
        "UnmapViewOfFile" => stdcall(1, |c| match VIEWS.lock().unwrap().get_or_insert_default().remove(&c.arg(0)) {
            Some(_) => {
                mem::unmap(c.arg(0));
                1
            }
            None => {
                set_last_error(487);
                0
            }
        }),
        _ => None,
    }
}
