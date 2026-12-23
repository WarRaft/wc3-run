//! version.dll: a file's version, read from its resources (a mod asks which
//! Game.dll it is in by it: 1.26.0.6401).
//!
//! The block given is the resource as it is in the file, its texts UTF-16,
//! and as many bytes after it: the ANSI functions' texts are put there (a
//! text's place moved by the block's length), so they live as long as the
//! block, as Windows' do.

use super::nls::wstr;
use super::*;
use crate::pe;
use std::path::PathBuf;
use std::time::SystemTime;

const RT_VERSION: u32 = 16;

fn u16_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?) as usize)
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// The version resource of a PE file: the first of its names, the first of
/// its languages.
fn resource(file: &[u8]) -> Option<&[u8]> {
    let pe = pe::parse(file).ok()?;
    let place = |rva: u32| {
        let s = pe.sections.iter().find(|s| rva >= s.va && rva - s.va < s.raw_size)?;
        Some((s.raw + rva - s.va) as usize)
    };
    let root = place(pe.dirs.get(2).filter(|d| d.0 != 0)?.0)?;
    // A directory's entry of that number (none: the first): where it leads.
    let entry = |dir: usize, want: Option<u32>| {
        let n = u16_at(file, dir + 12)? + u16_at(file, dir + 14)?;
        (0..n).map(|i| dir + 16 + 8 * i).find(|&e| want.is_none() || u32_at(file, e) == want).and_then(|e| u32_at(file, e + 4))
    };
    let sub = |to: u32| (to & 0x8000_0000 != 0).then_some(root + (to & 0x7FFF_FFFF) as usize);
    let names = sub(entry(root, Some(RT_VERSION))?)?;
    let languages = sub(entry(names, None)?)?;
    let data = root + entry(languages, None).filter(|to| to & 0x8000_0000 == 0)? as usize;
    let (at, size) = (place(u32_at(file, data)?)?, u32_at(file, data + 4)? as usize);
    file.get(at..at + size)
}

/// A node of the block: its key, value (its place, its length in bytes,
/// whether it's text) and where its children are.
struct Node {
    key: String,
    value: usize,
    len: usize,
    text: bool,
    children: usize,
    end: usize,
}

fn node(b: &[u8], at: usize) -> Option<Node> {
    let (len, value_len, text) = (u16_at(b, at)?, u16_at(b, at + 2)?, u16_at(b, at + 4)? == 1);
    if len < 6 {
        return None;
    }
    let end = (at + len).min(b.len());
    let key: Vec<u16> = (at + 6..end).step_by(2).map_while(|i| u16_at(b, i)).take_while(|&u| u != 0).map(|u| u as u16).collect();
    let value = (at + 6 + 2 * key.len() + 2).next_multiple_of(4);
    let bytes = if text { 2 * value_len } else { value_len }.min(end.saturating_sub(value));
    Some(Node { key: String::from_utf16_lossy(&key), value, len: bytes, text, children: (value + bytes).next_multiple_of(4), end })
}

/// The node a path names (`\StringFileInfo\040904B0\FileVersion`; `\` the
/// block itself), keys with no case.
fn find(b: &[u8], path: &str) -> Option<Node> {
    let mut n = node(b, 0)?;
    for want in path.split('\\').filter(|p| !p.is_empty()) {
        let mut at = n.children;
        n = loop {
            if at >= n.end {
                return None;
            }
            let child = node(b, at)?;
            at = child.end.next_multiple_of(4);
            if child.key.eq_ignore_ascii_case(want) {
                break child;
            }
        };
    }
    Some(n)
}

/// A file's version block, by the guest's name for it: a loaded module's
/// (named with no folder), else the path's.
fn block(name: &str) -> Option<Vec<u8>> {
    let named = (!name.contains(['\\', '/'])).then(|| loader::find(name).and_then(loader::path)).flatten();
    let path = named.unwrap_or_else(|| fs::host(name));
    let Ok(m) = std::fs::metadata(&path) else {
        set_last_error(ERROR_FILE_NOT_FOUND);
        return None;
    };
    // Read once while the file stays the same: UjAPI asks of Game.dll (12
    // MB) hundreds of times as it starts.
    static READ: Mutex<Vec<(PathBuf, Option<SystemTime>, u64, Option<Vec<u8>>)>> = Mutex::new(Vec::new());
    let (time, len) = (m.modified().ok(), m.len());
    let mut read = READ.lock().unwrap_or_else(|e| e.into_inner());
    let i = read.iter().position(|r| r.0 == path && r.1 == time && r.2 == len).unwrap_or_else(|| {
        let file = std::fs::read(&path).unwrap_or_default();
        let found = resource(&file).filter(|r| node(r, 0).is_some_and(|n| n.key == "VS_VERSION_INFO")).map(<[u8]>::to_vec);
        read.retain(|r| r.0 != path);
        read.push((path, time, len, found));
        read.len() - 1
    });
    if read[i].3.is_none() {
        set_last_error(1812); // ERROR_RESOURCE_DATA_NOT_FOUND
    }
    read[i].3.clone()
}

/// The size told for a block: its bytes, and the ANSI texts' room.
fn size(block: &[u8]) -> usize {
    2 * block.len().next_multiple_of(4)
}

/// VerQueryValue on the guest's block: where the value is and its length
/// (a text's in characters, its NUL too).
fn query(at: u32, path: &str, wide: bool) -> Option<(u32, u32)> {
    let len = unsafe { mem::read_u16(at) } as u32;
    let b = unsafe { mem::slice(at, len) };
    let n = find(b, path)?;
    if !n.text {
        return Some((at + n.value as u32, n.len as u32));
    }
    if wide {
        return Some((at + n.value as u32, n.len as u32 / 2));
    }
    let text: Vec<u16> = (0..n.len / 2).map_while(|i| u16_at(b, n.value + 2 * i)).take_while(|&u| u != 0).map(|u| u as u16).collect();
    // Half the text's own size at most: it can't reach the next one's.
    let to = at + len.next_multiple_of(4) + n.value as u32;
    let s = String::from_utf16_lossy(&text);
    Some((to, put_cstr(to, n.len as u32 / 2 + 1, &s) + 1))
}

pub fn get(name: &str) -> Imp {
    let wide = name.ends_with('W');
    let text = move |at: u32| if wide { wstr(at) } else { cstr(at) };
    match name {
        // (file, a DWORD made 0)
        "GetFileVersionInfoSizeA" | "GetFileVersionInfoSizeW" => stdcall(2, move |c| {
            if c.arg(1) != 0 {
                unsafe { mem::write_u32(c.arg(1), 0) };
            }
            block(&text(c.arg(0))).map_or(0, |b| size(&b) as u64)
        }),
        // (file, 0, the room's size, the room)
        "GetFileVersionInfoA" | "GetFileVersionInfoW" => stdcall(4, move |c| {
            let Some(mut b) = block(&text(c.arg(0))) else { return 0 };
            b.resize(size(&b), 0);
            if (c.arg(2) as usize) < b.len() {
                set_last_error(122); // ERROR_INSUFFICIENT_BUFFER
                return 0;
            }
            unsafe { mem::write(c.arg(3), &b) };
            1
        }),
        // (block, path, the value's address there, its length there)
        "VerQueryValueA" | "VerQueryValueW" => stdcall(4, move |c| {
            let found = query(c.arg(0), &text(c.arg(1)), wide);
            let (at, len) = found.unwrap_or((0, 0));
            unsafe {
                mem::write_u32(c.arg(2), at);
                if c.arg(3) != 0 {
                    mem::write_u32(c.arg(3), len);
                }
            }
            if found.is_none() {
                set_last_error(1813); // ERROR_RESOURCE_TYPE_NOT_FOUND
            }
            found.is_some() as u64
        }),
        _ => None,
    }
}
