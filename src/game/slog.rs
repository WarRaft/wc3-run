//! Storm.dll's logs (1.26a: SLogVWrite #553, SLogCreate #542, SLogClose
//! #541, SLogFlush #545, SLog543 #543, SLogWrite #548,
//! SLogDump #544, SLogSetDirectory #585, SLogGetDirectory #586, SLog587, and
//! under them what they call of SLog.cpp) in Rust: Storm's steps as its code takes them;
//! what they call of the system (the logs' locks, the file's creation and
//! writing, the time, the debugger's output) and of the C library
//! (vsprintf, wsprintfA) through Storm's imports, its string functions
//! (SStrCopy, SStrPack: ours) by their addresses, in the same order.
//!
//! A log (SLogCreate #542: its handle a number counted from 1) is a record
//! of 0x10124 bytes (VirtualAlloc) in one of four lists by the handle's
//! low two bits, each with its lock (0x18 bytes at 0x150552a8, the
//! lists' heads at 0x15055294): +0 its handle, +4 the next, +8 its file's
//! name (0x104), +0x10c the file (-1: not opened yet), +0x110 its flags
//! (4: appended to), +0x114 what its buffer holds, +0x118 how much of it
//! the debugger was given, +0x11c its indent, +0x120 a time before each
//! line (on at its creation), +0x124 its buffer (0x10000, written to the
//! file at 0xc000).

use crate::cpu::{Call, Cpu};
use crate::mem;
use std::sync::Arc;

/// The logs' lists (a word each) and their locks (0x18 bytes each).
const LISTS: u32 = 0x1505_5294;
const LOCKS: u32 = 0x1505_52A8;
/// The logs' folder (SLogSetDirectory #585) and its lock.
const FOLDER: u32 = 0x1505_5178;
const FOLDER_LOCK: u32 = 0x1505_527C;
/// The time before a line, made at most once a tick: the tick, its text,
/// its length.
const TICK: u32 = 0x1505_5350;
const TIME_TEXT: u32 = 0x1505_5310;
const TIME_LEN: u32 = 0x1505_5308;
/// "%u/%u %02u:%02u:%02u.%03u  " and "\r\n", "\\".
const TIME_FORMAT: u32 = 0x1504_3AE8;
const NEW_LINE: u32 = 0x1504_336C;
const BACKSLASH: u32 = 0x1504_3748;
/// Each line given to the debugger too (not 0).
const TO_DEBUGGER: u32 = 0x1505_770C;
/// Storm's imports.
const ENTER: u32 = 0x1504_10F8;
const LEAVE: u32 = 0x1504_10E8;
const CREATE_FILE: u32 = 0x1504_114C;
const SET_FILE_POINTER: u32 = 0x1504_11B4;
const WRITE_FILE: u32 = 0x1504_1148;
const FLUSH_FILE_BUFFERS: u32 = 0x1504_10D0;
const CREATE_DIRECTORY: u32 = 0x1504_1190;
const GET_MODULE_HANDLE: u32 = 0x1504_1114;
const GET_MODULE_FILE_NAME: u32 = 0x1504_1104;
const GET_TICK_COUNT: u32 = 0x1504_1174;
const GET_LOCAL_TIME: u32 = 0x1504_112C;
const OUTPUT_DEBUG_STRING: u32 = 0x1504_11B8;
const VSPRINTF: u32 = 0x1504_125C;
const WSPRINTF: u32 = 0x1504_13E8;
const VIRTUAL_ALLOC: u32 = 0x1504_10CC;
const VIRTUAL_FREE: u32 = 0x1504_10C8;
const CLOSE_HANDLE: u32 = 0x1504_1138;
const SET_LAST_ERROR: u32 = 0x1504_119C;
const GET_LAST_ERROR: u32 = 0x1504_110C;
/// Storm's last error.
const ERROR: u32 = 0x1504_C008;
/// The logs' locks made (0x15023800: 1; their end 0).
const READY: u32 = 0x1505_5170;
/// The last log's handle.
const LAST: u32 = 0x1505_5174;
/// "" (the end of "    %s").
const EMPTY: u32 = 0x1504_15FF;
/// SErrSetLastError.
const SET_ERROR: u32 = 0x1501_5720;
/// SStrCopy(to, from, max), SStrPack(to, from, max).
const STR_COPY: u32 = 0x1503_3CE0;
const STR_PACK: u32 = 0x1503_3F20;
/// SLogDump's texts: "%04x: ", "%02x ", "   ", "  ", "%c", " ", ".".
const DUMP_OFFSET: u32 = 0x1504_3B1C;
const DUMP_HEX: u32 = 0x1504_3B14;
const DUMP_NO_HEX: u32 = 0x1504_3B10;
const DUMP_GAP: u32 = 0x1504_3B0C;
const DUMP_CHAR: u32 = 0x1504_3B08;
const DUMP_SPACE: u32 = 0x1504_3B04;
const DUMP_DOT: u32 = 0x1504_390C;

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

fn rb(at: u32) -> u8 {
    unsafe { mem::slice(at, 1)[0] }
}

fn wb(at: u32, v: u8) {
    unsafe { mem::write(at, &[v]) }
}

fn import(cpu: &mut dyn Cpu, slot: u32, args: &[u32]) -> u32 {
    let f = rd(slot);
    cpu.call(f, args)
}

fn len(at: u32) -> u32 {
    crate::win::msvcr80::bytes(at).len() as u32
}

/// The first `c` in the string at `s` (SStrChr), its address; 0 none.
fn chr(s: u32, c: u8) -> u32 {
    let b = crate::win::msvcr80::bytes(s);
    b.iter().position(|&x| x == c).map_or(0, |i| s + i as u32)
}

/// The last (SStrChrR).
fn chr_r(s: u32, c: u8) -> u32 {
    let b = crate::win::msvcr80::bytes(s);
    b.iter().rposition(|&x| x == c).map_or(0, |i| s + i as u32)
}

fn lock(bucket: u32) -> u32 {
    LOCKS + bucket * 0x18
}

/// The log of handle `h` (0x15022f00, not made): its record with its
/// list's lock held, or none.
fn find(cpu: &mut dyn Cpu, h: u32) -> Option<u32> {
    find_or_make(cpu, h, false)
}

/// The log of handle `h` (0x15022f00): its record with its list's lock
/// held; none there and `make`: a record made (VirtualAlloc, 0x10124
/// bytes: its handle, no next, no name, no file, nothing held) at its
/// list's end; else (or none made) the lock let go, none.
fn find_or_make(cpu: &mut dyn Cpu, h: u32, make: bool) -> Option<u32> {
    if h == 0 {
        return None;
    }
    let bucket = h & 3;
    import(cpu, ENTER, &[lock(bucket)]);
    let mut slot = LISTS + 4 * bucket;
    while rd(slot) != 0 {
        let r = rd(slot);
        if rd(r) == h {
            return Some(r);
        }
        slot = r + 4;
    }
    if make {
        let r = import(cpu, VIRTUAL_ALLOC, &[0, 0x10124, 0x1000, 4]);
        wr(slot, r);
        if r != 0 {
            wr(r, h);
            wr(r + 4, 0);
            wb(r + 8, 0);
            wr(r + 0x10C, u32::MAX);
            wr(r + 0x114, 0);
            wr(r + 0x118, 0);
            return Some(r);
        }
    }
    import(cpu, LEAVE, &[lock(bucket)]);
    None
}

/// Where a path's root ends (0x15022d20): '/' 1; "X:" 2, "X:\" 3; "\\host\share\"
/// its length; else 0.
fn root(path: u32) -> u32 {
    if rb(path) == b'/' {
        return 1;
    }
    let n = len(path);
    if n < 2 {
        return 0;
    }
    if rb(path + 1) == b':' {
        return 2 + (rb(path + 2) == b'\\') as u32;
    }
    if rb(path) != b'\\' || rb(path + 1) != b'\\' {
        return 0;
    }
    // Past two backslashes more (one missing: Storm reads from address 1
    // then; its length here).
    let mut at = path + 2;
    for _ in 0..2 {
        let c = chr(at, b'\\');
        if c == 0 {
            return n;
        }
        at = c + 1;
    }
    at - path
}

/// The folders of a file's path made (0x15022d90): the path cut after
/// its last '\' or '/' (not into its root), its '/' made '\', each folder
/// from the root's on made (CreateDirectoryA), the last too.
fn make_folders(cpu: &mut dyn Cpu, path: u32) {
    let buf = crate::win::heap::alloc(0x108);
    cpu.call(STR_COPY, &[buf, path, 0x104]);
    let last = chr_r(buf, b'\\').max(chr_r(buf, b'/'));
    if last != 0 {
        let r = buf + root(buf);
        if last < r {
            wb(r, 0);
        } else {
            wb(last + 1, 0);
        }
    }
    let from = buf + root(buf);
    let mut s = chr(from, b'/');
    while s != 0 {
        wb(s, b'\\');
        s = chr(s + 1, b'/');
    }
    let mut s = chr(from, b'\\');
    while s != 0 {
        wb(s, 0);
        import(cpu, CREATE_DIRECTORY, &[buf, 0]);
        wb(s, b'\\');
        s = chr(s + 1, b'\\');
    }
    import(cpu, CREATE_DIRECTORY, &[buf, 0]);
    crate::win::heap::free(buf);
}

/// A log's file's path (0x15023150): its name when it has a drive or a
/// '\'; else in the logs' folder, or the program's.
fn path_of(cpu: &mut dyn Cpu, name: u32, buf: u32, size: u32) -> u32 {
    if rb(name) == 0 || rb(name + 1) == b':' || chr(name, b'\\') != 0 {
        return name;
    }
    import(cpu, ENTER, &[FOLDER_LOCK]);
    if rb(FOLDER) != 0 {
        let n = cpu.call(STR_COPY, &[buf, FOLDER, size]);
        cpu.call(STR_COPY, &[buf + n, name, size.wrapping_sub(n)]);
    } else {
        let module = import(cpu, GET_MODULE_HANDLE, &[0]);
        import(cpu, GET_MODULE_FILE_NAME, &[module, buf, size]);
        let last = chr_r(buf, b'\\');
        if last != 0 {
            wb(last, 0);
        }
        cpu.call(STR_PACK, &[buf, BACKSLASH, size]);
        cpu.call(STR_PACK, &[buf, name, size]);
    }
    import(cpu, LEAVE, &[FOLDER_LOCK]);
    buf
}

/// A log's file opened (0x15023200): its folders made, created (or
/// opened to be appended to: flags & 4).
fn open(cpu: &mut dyn Cpu, flags: u32, name: u32, out: u32) -> bool {
    if name == 0 || rb(name) == 0 {
        wr(out, u32::MAX);
        return false;
    }
    let buf = crate::win::heap::alloc(0x108);
    let path = path_of(cpu, name, buf, 0x104);
    let append = (flags >> 2) & 1;
    make_folders(cpu, path);
    let h = import(cpu, CREATE_FILE, &[path, 0x4000_0000, 3, 0, append * 2 + 2, 0x80, 0]);
    wr(out, h);
    let ok = h != u32::MAX;
    if ok && append != 0 {
        import(cpu, SET_FILE_POINTER, &[h, 0, 0, 2]);
    }
    crate::win::heap::free(buf);
    ok
}

/// The time before a line (0x15023000): its text made again when the tick
/// changed; given (`put`) or as many spaces.
fn time(cpu: &mut dyn Cpu, r: u32, put: bool) {
    if rd(r + 0x120) == 0 {
        return;
    }
    let tick = import(cpu, GET_TICK_COUNT, &[]);
    let n = if tick != rd(TICK) {
        wr(TICK, tick);
        let st = crate::win::heap::alloc(16);
        import(cpu, GET_LOCAL_TIME, &[st]);
        let w = |k: u32| unsafe { u16::from_le_bytes([mem::slice(st + k, 1)[0], mem::slice(st + k + 1, 1)[0]]) } as u32;
        let args = [TIME_TEXT, TIME_FORMAT, w(2), w(6), w(8), w(0xA), w(0xC), w(0xE)];
        crate::win::heap::free(st);
        import(cpu, WSPRINTF, &args);
        let n = len(TIME_TEXT);
        wr(TIME_LEN, n);
        n
    } else {
        rd(TIME_LEN)
    };
    let at = r + 0x124 + rd(r + 0x114);
    if put {
        let t = unsafe { mem::slice(TIME_TEXT, n + 1) }.to_vec();
        unsafe { mem::write(at, &t) };
    } else {
        unsafe { mem::write(at, &vec![b' '; n as usize]) };
        wb(at + n, 0);
    }
    wr(r + 0x114, rd(r + 0x114) + n);
}

/// The indent (0x15022fb0): +0x11c spaces, at most 0x80.
fn indent(r: u32) {
    let n = rd(r + 0x11C) as i32;
    if n <= 0 {
        return;
    }
    let n = n.min(0x80) as u32;
    let at = r + 0x124 + rd(r + 0x114);
    unsafe { mem::write(at, &vec![b' '; n as usize]) };
    wb(at + n, 0);
    wr(r + 0x114, rd(r + 0x114) + n);
}

/// The buffer written to the file (0x15022eb0) and the file's flushed.
fn flush(cpu: &mut dyn Cpu, r: u32) {
    let n = rd(r + 0x114);
    if n == 0 {
        return;
    }
    let written = crate::win::heap::alloc(4);
    import(cpu, WRITE_FILE, &[rd(r + 0x10C), r + 0x124, n, written, 0]);
    crate::win::heap::free(written);
    import(cpu, FLUSH_FILE_BUFFERS, &[rd(r + 0x10C)]);
    wr(r + 0x114, 0);
    wr(r + 0x118, 0);
}

/// `SLogVWrite(log, format, va_list)`: a line in the log (its file
/// opened at the first; one that can't be: its name forgotten, nothing
/// written), after its time and indent, "\r\n" after it; given to the
/// debugger when Storm does; the buffer written at 0xc000.
pub fn write(cpu: &mut dyn Cpu, log: u32, format: u32, args: u32) {
    let Some(r) = find(cpu, log) else { return };
    let bucket = log & 3;
    if rd(r + 0x10C) == u32::MAX && !open(cpu, rd(r + 0x110), r + 8, r + 0x10C) {
        wb(r + 8, 0);
        import(cpu, LEAVE, &[lock(bucket)]);
        return;
    }
    time(cpu, r, true);
    indent(r);
    let at = r + 0x124 + rd(r + 0x114);
    import(cpu, VSPRINTF, &[at, format, args]);
    wr(r + 0x114, rd(r + 0x114) + len(at));
    let end = r + 0x124 + rd(r + 0x114);
    let nl = unsafe { mem::slice(NEW_LINE, 3) }.to_vec();
    unsafe { mem::write(end, &nl) };
    wr(r + 0x114, rd(r + 0x114) + 2);
    if rd(TO_DEBUGGER) != 0 {
        import(cpu, OUTPUT_DEBUG_STRING, &[r + 0x124 + rd(r + 0x118)]);
    }
    let n = rd(r + 0x114);
    wr(r + 0x118, n);
    if n >= 0xC000 {
        flush(cpu, r);
    }
    import(cpu, LEAVE, &[lock(bucket)]);
}

/// `SLogDump(log, data, size)` (#544, 0x15023410): the bytes as lines
/// of 8, each after its time's room (spaces) and indent: "%04x: ", each
/// byte "%02x " (past the end three spaces), two more after each 4th,
/// then each byte as itself (0x20-0x7e), '.' (others) or ' ' (0, past
/// the end), one more ' ' after each byte 3 of 8 in; "\r\n". Its file
/// opened as SLogVWrite's; given to the debugger when Storm does; the
/// buffer written at 0xc000 after all of it.
fn dump(cpu: &mut dyn Cpu, log: u32, data: u32, size: u32) {
    let Some(r) = find(cpu, log) else { return };
    let bucket = log & 3;
    if rd(r + 0x10C) == u32::MAX && !open(cpu, rd(r + 0x110), r + 8, r + 0x10C) {
        wb(r + 8, 0);
        import(cpu, LEAVE, &[lock(bucket)]);
        return;
    }
    let end = |r: u32| r + 0x124 + rd(r + 0x114);
    let grow = |r: u32, n: u32| wr(r + 0x114, rd(r + 0x114).wrapping_add(n));
    let mut start = 0u32;
    while start < size {
        time(cpu, r, false);
        indent(r);
        import(cpu, WSPRINTF, &[end(r), DUMP_OFFSET, start]);
        grow(r, len(end(r)));
        let stop = start.wrapping_add(8);
        let mut i = start;
        while i < stop {
            if i < size {
                import(cpu, WSPRINTF, &[end(r), DUMP_HEX, rb(data.wrapping_add(i)) as u32]);
                grow(r, len(end(r)));
            } else {
                let n = cpu.call(STR_COPY, &[end(r), DUMP_NO_HEX, 0x7FFF_FFFF]);
                grow(r, n);
            }
            if i & 3 == 3 {
                let n = cpu.call(STR_COPY, &[end(r), DUMP_GAP, 0x7FFF_FFFF]);
                grow(r, n);
            }
            i += 1;
        }
        let mut i = start;
        while i < stop {
            let b = if i < size { Some(rb(data.wrapping_add(i))) } else { None };
            match b {
                Some(b) if b.wrapping_sub(0x20) <= 0x5E => {
                    import(cpu, WSPRINTF, &[end(r), DUMP_CHAR, b as u32]);
                    grow(r, len(end(r)));
                }
                b => {
                    let text = if matches!(b, Some(b) if b != 0) { DUMP_DOT } else { DUMP_SPACE };
                    let n = cpu.call(STR_COPY, &[end(r), text, 0x7FFF_FFFF]);
                    grow(r, n);
                }
            }
            if i & 7 == 3 {
                let n = cpu.call(STR_COPY, &[end(r), DUMP_SPACE, 0x7FFF_FFFF]);
                grow(r, n);
            }
            i += 1;
        }
        let nl = unsafe { mem::slice(NEW_LINE, 3) }.to_vec();
        unsafe { mem::write(end(r), &nl) };
        grow(r, 2);
        start = stop;
    }
    if rd(TO_DEBUGGER) != 0 {
        import(cpu, OUTPUT_DEBUG_STRING, &[r + 0x124 + rd(r + 0x118)]);
    }
    let n = rd(r + 0x114);
    wr(r + 0x118, n);
    if n >= 0xC000 {
        flush(cpu, r);
    }
    import(cpu, LEAVE, &[lock(bucket)]);
}

fn dump_r(c: &mut Call) -> u64 {
    let (log, data, size) = (c.arg(0), c.arg(1), c.arg(2));
    dump(c.cpu, log, data, size);
    0
}

fn check_dump(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_writes(cpu, 2)
}

pub const DUMP: super::Replacement = super::Replacement {
    eax: false,
    name: "SLogDump",
    at: 0x1502_3410,
    starts: &[0x53, 0x56, 0x57, 0x8B, 0x7C, 0x24, 0x10, 0x6A, 0x00, 0x8D, 0x5C, 0x24, 0x14],
    pop: 12,
    handler: dump_r,
    check: Some(check_dump),
};

fn vwrite(c: &mut Call) -> u64 {
    let (log, format, args) = (c.arg(0), c.arg(1), c.arg(2));
    write(c.cpu, log, format, args);
    0
}

/// `SLogCreate(name, flags, log*)` (#542, 0x15023310): no log* or an
/// empty name, error 0x57 and 0; log* 0; flag 2: no name (and flag 1
/// off); flag 1: its file opened now (not: 0); the next handle, its
/// record made, the file's handle, the name (SStrCopy, 0x104), the
/// flags, the time on, no indent; 1. No record (no memory): log* 0, 0
/// (the file opened left as it is). A null name: read (a fault), as
/// Storm reads its first byte first.
fn create(cpu: &mut dyn Cpu, name: u32, flags: u32, out: u32) -> Option<u32> {
    if name == 0 {
        return Some(super::fault_read(cpu, 0));
    }
    if out == 0 {
        cpu.call(SET_ERROR, &[0x57]);
        return Some(0);
    }
    wr(out, 0);
    if rb(name) == 0 {
        cpu.call(SET_ERROR, &[0x57]);
        return Some(0);
    }
    let (name, flags) = if flags & 2 != 0 { (EMPTY, flags & !1) } else { (name, flags) };
    let mut file = u32::MAX;
    if flags & 1 != 0 {
        let slot = crate::win::heap::alloc(4);
        let ok = open(cpu, flags, name, slot);
        file = rd(slot);
        crate::win::heap::free(slot);
        if !ok {
            return Some(0);
        }
    }
    let h = rd(LAST).wrapping_add(1);
    wr(LAST, h);
    wr(out, h);
    let Some(r) = find_or_make(cpu, h, true) else {
        wr(out, 0);
        return Some(0);
    };
    wr(r + 0x10C, file);
    cpu.call(STR_COPY, &[r + 8, name, 0x104]);
    wr(r + 0x110, flags);
    wr(r + 0x120, 1);
    wr(r + 0x11C, 0);
    import(cpu, LEAVE, &[lock(h & 3)]);
    Some(1)
}

fn create_r(c: &mut Call) -> u64 {
    let a = [c.arg(0), c.arg(1), c.arg(2)];
    create(c.cpu, a[0], a[1], a[2]).unwrap_or(0) as u64
}

/// `SLogClose(log)` (#541, 0x150232c0): the logs' locks not made,
/// nothing; its record found: its buffer written and its file closed
/// (when opened), the record out of its list (0x150230f0) and freed
/// (VirtualFree). EAX: 0 (no log), else what letting the lock go gave.
fn close(cpu: &mut dyn Cpu, log: u32, eax: u32) -> u32 {
    if rd(READY) == 0 {
        return eax;
    }
    let Some(r) = find(cpu, log) else { return 0 };
    if rd(r + 0x10C) != u32::MAX {
        flush(cpu, r);
        import(cpu, CLOSE_HANDLE, &[rd(r + 0x10C)]);
    }
    let bucket = log & 3;
    let mut slot = LISTS + 4 * bucket;
    while rd(slot) != 0 && rd(slot) != r {
        slot = rd(slot) + 4;
    }
    if rd(slot) == r {
        wr(slot, rd(r + 4));
        import(cpu, VIRTUAL_FREE, &[r, 0, 0x8000]);
    }
    import(cpu, LEAVE, &[lock(bucket)])
}

fn close_r(c: &mut Call) -> u64 {
    let (log, eax) = (c.arg(0), c.eax);
    close(c.cpu, log, eax) as u64
}

/// `SLogFlush(log)` (#545, 0x150236f0): its buffer written to its file
/// (when opened: SLog_Flush). EAX: 0 (no log), else what letting the
/// lock go gave.
fn flush_log(cpu: &mut dyn Cpu, log: u32) -> u32 {
    let Some(r) = find(cpu, log) else { return 0 };
    if rd(r + 0x10C) != u32::MAX {
        flush(cpu, r);
    }
    import(cpu, LEAVE, &[lock(log & 3)])
}

/// Every log flushed (0x15023740, SErrDisplayError's first step): each
/// list under its lock, each log with a file and something held written
/// and flushed.
pub(super) fn flush_all(cpu: &mut dyn Cpu) {
    for bucket in 0..4 {
        import(cpu, ENTER, &[lock(bucket)]);
        let mut r = rd(LISTS + 4 * bucket);
        while r != 0 {
            if rd(r + 0x10C) != u32::MAX && rd(r + 0x114) != 0 {
                flush(cpu, r);
            }
            r = rd(r + 4);
        }
        import(cpu, LEAVE, &[lock(bucket)]);
    }
}

fn flush_r(c: &mut Call) -> u64 {
    let log = c.arg(0);
    flush_log(c.cpu, log) as u64
}

/// `SLog543(log, on)` (#543, 0x15023a20): its time before each line on
/// or off (+0x120). EAX as SLogFlush's.
fn set_time(cpu: &mut dyn Cpu, log: u32, on: u32) -> u32 {
    let Some(r) = find(cpu, log) else { return 0 };
    wr(r + 0x120, on);
    import(cpu, LEAVE, &[lock(log & 3)])
}

fn set_time_r(c: &mut Call) -> u64 {
    let (log, on) = (c.arg(0), c.arg(1));
    set_time(c.cpu, log, on) as u64
}

/// SLogFlush's and SLog543's: two logs made by Storm in a folder of
/// ours (their files opened at their creation or not, appended to or
/// not), each step done to one by Storm's and to the other by ours: a
/// buffer held (none, some, much) flushed, the time set (0, 1, any
/// word), a handle of no log: what's returned, the records' fields, the
/// buffer's bytes; at the end the files the same.
fn check_flush_time(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let storm = crate::loader::find("storm.dll").ok_or("no Storm")?;
    let export = |n: u32| crate::loader::export(storm, &format!("#{n}")).ok_or(format!("Storm has no #{n}"));
    let (create, close, set_folder) = (export(542)?, export(541)?, export(585)?);
    let (s_flush, s_time) = (super::original_of(FLUSH.name).ok_or("no original")?, super::original_of(TIME.name).ok_or("no original")?);
    let dir = std::env::temp_dir().join(format!("wc3run-slogf-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let guest_dir = crate::win::fs::guest(&dir);
    let kept_folder = unsafe { mem::slice(FOLDER, 0x104) }.to_vec();
    let folder = crate::win::new_cstr(&format!("{guest_dir}\\"));
    cpu.call(set_folder, &[folder]);
    let scratch = crate::win::heap::alloc(0x10);
    let mut fl = super::softfloat::Floats(0x5EED_0545_0000_0001);
    let mut n = 0;
    let result = (|| -> Result<(), String> {
        for (k, flags) in [1u32, 0, 5, 1].into_iter().enumerate() {
            let mut handles = [0u32; 2];
            let mut files = Vec::new();
            for (j, side) in ["s", "o"].iter().enumerate() {
                let host = dir.join(format!("{side}{k}.log"));
                if flags & 4 != 0 {
                    std::fs::write(&host, b"before\r\n").map_err(|e| e.to_string())?;
                }
                files.push(host);
                let name = crate::win::new_cstr(&format!("{side}{k}.log"));
                if cpu.call(create, &[name, flags, scratch]) == 0 {
                    return Err(format!("log {k}: Storm made none"));
                }
                handles[j] = rd(scratch);
                crate::win::heap::free(name);
            }
            let rec = |h: u32| -> u32 {
                let mut r = rd(LISTS + 4 * (h & 3));
                while r != 0 && rd(r) != h {
                    r = rd(r + 4);
                }
                r
            };
            let recs = [rec(handles[0]), rec(handles[1])];
            for t in 0..500 {
                let held: Vec<u8> = (0..[0, 1 + fl.bits() % 40, 0x1000 + fl.bits() % 0x8000][fl.bits() as usize % 3]).map(|i| b'a' + ((i + t) % 26) as u8).collect();
                let flushing = fl.bits() % 2 == 0;
                let on = [0, 1, fl.bits()][fl.bits() as usize % 3];
                let no_log = fl.bits() % 10 == 0;
                let mut seen = Vec::new();
                for j in 0..2 {
                    let r = recs[j];
                    if flushing && !held.is_empty() {
                        unsafe { mem::write(r + 0x124 + rd(r + 0x114), &held) };
                        wr(r + 0x114, rd(r + 0x114) + held.len() as u32);
                        wr(r + 0x118, rd(r + 0x114));
                    }
                    let h = if no_log { 0x7777_0000 + j as u32 } else { handles[j] };
                    let ret = match (flushing, j) {
                        (true, 0) => cpu.call(s_flush, &[h]),
                        (true, _) => flush_log(cpu, h),
                        (false, 0) => cpu.call(s_time, &[h, on]),
                        (false, _) => set_time(cpu, h, on),
                    };
                    let f: Vec<u32> = [0x110, 0x114, 0x118, 0x11C, 0x120].iter().map(|&o| rd(r + o)).collect();
                    let body = unsafe { mem::slice(r + 0x124, rd(r + 0x114).min(0x10000)) }.to_vec();
                    seen.push((ret, f, body));
                }
                // The buffer kept under 0xc000 (a flush not asked for:
                // written when the file's opened, else dropped).
                for &r in &recs {
                    if rd(r + 0x114) > 0x8000 {
                        if rd(r + 0x10C) != u32::MAX {
                            flush(cpu, r);
                        } else {
                            wr(r + 0x114, 0);
                            wr(r + 0x118, 0);
                        }
                    }
                }
                if seen[0] != seen[1] {
                    return Err(format!("log {k} (flags {flags}), step {t} (flush {flushing}, time {on:#x}, {} held, no log {no_log}): Storm's {:x?} {} bytes, ours {:x?} {} bytes", held.len(), (seen[0].0, &seen[0].1), seen[0].2.len(), (seen[1].0, &seen[1].1), seen[1].2.len()));
                }
                n += 1;
            }
            for h in handles {
                cpu.call(close, &[h]);
            }
            let (a, b) = (std::fs::read(&files[0]).ok(), std::fs::read(&files[1]).ok());
            if a != b {
                return Err(format!("log {k}: the files differ ({:?} / {:?} bytes)", a.map(|v| v.len()), b.map(|v| v.len())));
            }
        }
        Ok(())
    })();
    unsafe { mem::write(FOLDER, &kept_folder) };
    crate::win::heap::free(folder);
    crate::win::heap::free(scratch);
    std::fs::remove_dir_all(&dir).ok();
    result.map(|_| n)
}

/// `SLogWrite(log, format, ...)` (#548, 0x15023b80, cdecl): SLogVWrite
/// with the arguments after the format.
fn write_r(c: &mut Call) -> u64 {
    let (log, format, args) = (c.arg(0), c.arg(1), c.esp + 12);
    write(c.cpu, log, format, args);
    0
}

thread_local! {
    /// What the stand-ins saw: (0 the tick asked, 1 the time, 2 the
    /// debugger's line) and its argument.
    static SEEN: std::cell::RefCell<Vec<(u32, Vec<u8>)>> = const { std::cell::RefCell::new(Vec::new()) };
    static NOW: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Storm's and ours writing the same lines into two logs made by Storm
/// (SLogCreate), in a folder of ours (SLogSetDirectory, names with folders
/// to make, '/' and '\', one absolute, one appended to, one opened at its
/// creation): their time on and off (the tick and the time stand-ins: a
/// tick that moves or not), indents below 0, to 0x80 and past it, the
/// debugger given each line or not (a stand-in noting them), lines of
/// every length (the buffer written at 0xc000), handles of no log: the
/// records (but the file's handle and name's folder), what the debugger
/// was given and at the end the files the same.
pub fn check(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_writes(cpu, 0)
}

/// SLogWrite's: SLogVWrite's, Storm's SLogWrite given the arguments
/// themselves.
fn check_write(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_writes(cpu, 1)
}

/// `mode`: 0 SLogVWrite's, 1 SLogWrite's, 2 SLogDump's (bytes of any
/// value, 0 to 200 of them, given instead of the line).
fn check_writes(cpu: &mut dyn Cpu, mode: u8) -> Result<usize, String> {
    let varargs = mode == 1;
    let storm = crate::loader::find("storm.dll").ok_or("no Storm")?;
    let export = |n: u32| crate::loader::export(storm, &format!("#{n}")).ok_or(format!("Storm has no #{n}"));
    let (create, close, set_folder) = (export(542)?, export(541)?, export(585)?);
    let original = super::original_of([VWRITE.name, WRITE.name, DUMP.name][mode as usize]).ok_or("no original")?;
    // Ours as the game calls it (its arguments on the stack).
    let ours_write = cpu.thunk(0, Arc::new(write_r)).map_err(|e| e.to_string())?;
    let dir = std::env::temp_dir().join(format!("wc3run-slog{}-{}", ["", "w", "d"][mode as usize], std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let guest_dir = crate::win::fs::guest(&dir);
    let tick = cpu.thunk(0, Arc::new(|_c: &mut Call| {
        SEEN.with(|s| s.borrow_mut().push((0, Vec::new())));
        NOW.get() as u64
    }));
    let local_time = cpu.thunk(4, Arc::new(|c: &mut Call| {
        let t = NOW.get();
        let st: [u16; 8] = [2026, 12, 5, (t % 28 + 1) as u16, (t / 7 % 24) as u16, (t / 3 % 60) as u16, (t % 60) as u16, (t * 7 % 1000) as u16];
        let b: Vec<u8> = st.iter().flat_map(|w| w.to_le_bytes()).collect();
        unsafe { mem::write(c.arg(0), &b) };
        SEEN.with(|s| s.borrow_mut().push((1, Vec::new())));
        0
    }));
    let debugger = cpu.thunk(4, Arc::new(|c: &mut Call| {
        SEEN.with(|s| s.borrow_mut().push((2, crate::win::msvcr80::bytes(c.arg(0)).to_vec())));
        0
    }));
    let (tick, local_time, debugger) = (tick.map_err(|e| e.to_string())?, local_time.map_err(|e| e.to_string())?, debugger.map_err(|e| e.to_string())?);
    let slots = [(GET_TICK_COUNT, tick), (GET_LOCAL_TIME, local_time), (OUTPUT_DEBUG_STRING, debugger)];
    let kept_slots: Vec<u32> = slots.iter().map(|&(s, _)| rd(s)).collect();
    for &(s, t) in &slots {
        wr(s, t);
    }
    let kept = (rd(TO_DEBUGGER), unsafe { mem::slice(FOLDER, 0x104) }.to_vec());
    let folder = crate::win::new_cstr(&format!("{guest_dir}\\"));
    cpu.call(set_folder, &[folder]);
    let mut fl = super::softfloat::Floats(if mode == 2 { 0x5EED_0544_0000_0001 } else { 0x5EED_0553_0000_0001 });
    let mut n = 0;
    let scratch = crate::win::heap::alloc(0x400);
    let text = crate::win::heap::alloc(0x3000);
    let result = (|| -> Result<(), String> {
        // A name with no '\\' is in the logs' folder; one with is a path
        // as it is (from the current folder: absolute ones here).
        let names = [("{side}one.log", 0), ("{abs}\\{side}\\a\\two/deep.log", 0), ("{side}plain.log", 1), ("{abs}\\{side}\\both.log", 4)];
        for &(name, flags) in names.iter() {
            // Storm's s, ours o.
            let mut handles = [0u32; 2];
            let mut files = Vec::new();
            for (j, side) in ["s", "o"].iter().enumerate() {
                let full = name.replace("{side}", side).replace("{abs}", &guest_dir);
                let host = dir.join(name.replace("{side}", side).replace("{abs}\\", "").replace('\\', "/"));
                if flags == 4 {
                    std::fs::create_dir_all(host.parent().unwrap()).ok();
                    std::fs::write(&host, b"before\r\n").map_err(|e| e.to_string())?;
                }
                files.push(host);
                let (cname, out) = (crate::win::new_cstr(&full), crate::win::heap::alloc(4));
                cpu.call(create, &[cname, flags, out]);
                handles[j] = rd(out);
                crate::win::heap::free(cname);
                crate::win::heap::free(out);
            }
            let rec = |h: u32| -> u32 {
                let mut r = rd(LISTS + 4 * (h & 3));
                while r != 0 && rd(r) != h {
                    r = rd(r + 4);
                }
                r
            };
            let (rs, ro) = (rec(handles[0]), rec(handles[1]));
            if rs == 0 || ro == 0 {
                return Err(format!("{name}: Storm made no log"));
            }
            for t in 0..700 {
                let indent = match fl.bits() % 5 {
                    0 => (fl.bits() % 7) as i32 - 3,
                    1 => 0x7F + (fl.bits() % 4) as i32,
                    _ => (fl.bits() % 6) as i32,
                };
                let timed = (fl.bits() % 3 != 0) as u32;
                let to_debugger = (fl.bits() % 4 == 0) as u32;
                if fl.bits() % 3 == 0 {
                    NOW.set(NOW.get() + 1 + fl.bits() % 2000);
                }
                // A line: a format with %s %d %x %c, its arguments; long ones too.
                let long = fl.bits() % 10 == 0;
                let s: Vec<u8> = (0..if long { 0x800 + fl.bits() % 0x2000 } else { fl.bits() % 40 }).map(|i| b'a' + ((i + fl.bits()) % 26) as u8).collect();
                unsafe {
                    mem::write(text, &s);
                    mem::write(text + s.len() as u32, &[0]);
                }
                let format: &[u8] = [b"%s %d|%x %c".as_slice(), b"plain", b"", b"%5d%%%s"][fl.bits() as usize % 4];
                unsafe {
                    mem::write(scratch, format);
                    mem::write(scratch + format.len() as u32, &[0]);
                }
                let va = scratch + 0x100;
                let a = [text, fl.bits(), fl.bits(), b'A' as u32 + fl.bits() % 26];
                let a = if format.starts_with(b"%5d") { [fl.bits(), text, 0, 0] } else { a };
                for (i, v) in a.iter().enumerate() {
                    wr(va + 4 * i as u32, *v);
                }
                wr(TO_DEBUGGER, to_debugger);
                let no_log = fl.bits() % 25 == 0;
                let dump_size = if fl.bits() % 12 == 0 { 0 } else { fl.bits() % 201 };
                if mode == 2 {
                    let b: Vec<u8> = (0..dump_size).map(|_| fl.bits() as u8).collect();
                    unsafe { mem::write(text, &b) };
                }
                let mut runs = Vec::new();
                let tick_before = rd(TICK);
                for (j, &r) in [rs, ro].iter().enumerate() {
                    wr(r + 0x11C, indent as u32);
                    wr(r + 0x120, timed);
                    let h = if no_log { 0x7777_0000 + j as u32 * 4 } else { handles[j] };
                    // The same tick before each (its time made again by each).
                    wr(TICK, tick_before);
                    if mode == 2 {
                        let dsize = dump_size;
                        if j == 0 {
                            cpu.call(original, &[h, text, dsize]);
                        } else {
                            dump(cpu, h, text, dsize);
                        }
                    } else if varargs {
                        cpu.call(if j == 0 { original } else { ours_write }, &[h, scratch, a[0], a[1], a[2], a[3]]);
                    } else if j == 0 {
                        cpu.call(original, &[h, scratch, va]);
                    } else {
                        write(cpu, h, scratch, va);
                    }
                    let mut f: Vec<u32> = [0x110, 0x114, 0x118, 0x11C, 0x120].iter().map(|&k| rd(r + k)).collect();
                    f.push((rd(r + 0x10C) != u32::MAX) as u32);
                    let body = unsafe { mem::slice(r + 0x124, rd(r + 0x114) + 1) }.to_vec();
                    runs.push((f, body, SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()))));
                }
                if runs[0] != runs[1] {
                    return Err(format!("{name}, line {t} (indent {indent}, time {timed}, debugger {to_debugger}, {} bytes): Storm's {:x?} {:?}, ours {:x?} {:?}", s.len(), runs[0].0, runs[0].2.len(), runs[1].0, runs[1].2.len()));
                }
                n += 1;
            }
            for h in handles {
                cpu.call(close, &[h]);
            }
            match (std::fs::read(&files[0]), std::fs::read(&files[1])) {
                (Ok(a), Ok(b)) if a == b && !a.is_empty() => {}
                (a, b) => return Err(format!("{name}: the files differ ({:?} / {:?} bytes)", a.map(|v| v.len()), b.map(|v| v.len()))),
            }
        }
        Ok(())
    })();
    for (&(s, _), &v) in slots.iter().zip(&kept_slots) {
        wr(s, v);
    }
    wr(TO_DEBUGGER, kept.0);
    unsafe { mem::write(FOLDER, &kept.1) };
    for p in [folder, scratch, text] {
        crate::win::heap::free(p);
    }
    std::fs::remove_dir_all(&dir).ok();
    result.map(|_| n)
}

/// `SLogGetDirectory(buffer, size)` (#586, 0x150237d0): under the
/// folder's lock, the logs' folder copied out as SStrCopy copies (at most
/// size - 1 and a NUL). A null buffer: SStrCopy's (Storm's error).
fn get_directory(cpu: &mut dyn Cpu, buf: u32, size: u32) {
    import(cpu, ENTER, &[FOLDER_LOCK]);
    if buf == 0 {
        cpu.call(STR_COPY, &[buf, FOLDER, size]);
    } else if size != 0 {
        let s = crate::win::msvcr80::bytes(FOLDER);
        let n = s.len().min(size as usize - 1);
        unsafe {
            mem::write(buf, &s[..n]);
            mem::write(buf + n as u32, &[0]);
        }
    }
    import(cpu, LEAVE, &[FOLDER_LOCK]);
}

fn get_directory_r(c: &mut Call) -> u64 {
    let (buf, size) = (c.arg(0), c.arg(1));
    get_directory(c.cpu, buf, size);
    0
}

/// `SLogSetDirectory(path)` (#585, 0x15023980): under the folder's lock
/// the path copied in (SStrCopy, 0x104 bytes: 0x103 at most); shorter than
/// 0x103 and its last byte (the byte before the folder for an empty one)
/// not a backslash: one put after. A null path: SStrCopy's error 0x57,
/// the folder not copied (0 long: its byte before looked at).
fn set_directory(cpu: &mut dyn Cpu, path: u32) -> Option<()> {
    import(cpu, ENTER, &[FOLDER_LOCK]);
    let n = if path == 0 {
        cpu.call(SET_ERROR, &[0x57]);
        0
    } else {
        let s = crate::win::msvcr80::bytes(path);
        let n = s.len().min(0x103);
        unsafe {
            mem::write(FOLDER, &s[..n]);
            mem::write(FOLDER + n as u32, &[0]);
        }
        n
    };
    let n = n as u32;
    if n < 0x103 && unsafe { mem::slice(FOLDER + n - 1, 1)[0] } != b'\\' {
        unsafe { mem::write(FOLDER + n, b"\\\0") };
    }
    import(cpu, LEAVE, &[FOLDER_LOCK]);
    Some(())
}

fn set_directory_r(c: &mut Call) -> u64 {
    let path = c.arg(0);
    set_directory(c.cpu, path);
    0
}

/// SLogSetDirectory's: paths (empty, with and without a backslash at the
/// end, slashes, of 0x101-0x104 and 300 bytes, made up), the folder and
/// the byte before it made up before: the folder's 0x104 bytes and the
/// byte before, Storm's error (the folder put back after).
fn check_set_directory(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(SET_DIRECTORY.name).ok_or("no original")?;
    let kept = unsafe { mem::slice(FOLDER - 1, 0x105) }.to_vec();
    let buf = crate::win::heap::alloc(0x200);
    let mut fl = super::softfloat::Floats(0x5EED_0585_0000_0001);
    let n = 2000;
    let mut r = Ok(n);
    for t in 0..n {
        let path: Vec<u8> = match fl.bits() % 8 {
            0 => vec![],
            1 => b"C:\\Games\\WC3\\Logs\\".to_vec(),
            2 => b"C:/Games/WC3/Logs/".to_vec(),
            3 => vec![b'L'; [0x101, 0x102, 0x103, 0x104, 300][fl.bits() as usize % 5]],
            4 => {
                let mut v = vec![b'x'; 0x101 + fl.bits() as usize % 4];
                let l = v.len();
                v[l - 1] = b'\\';
                v
            }
            _ => (0..fl.bits() % 40).map(|_| [b'a', b'\\', b'/', b'.', 0xC1, b'Z'][fl.bits() as usize % 6]).collect(),
        };
        let before: Vec<u8> = (0..0x105).map(|_| if fl.bits() % 4 == 0 { b'\\' } else { fl.bits() as u8 | 1 }).collect();
        let run = |cpu: &mut dyn Cpu, ours: bool| {
            unsafe {
                mem::write(buf, &path);
                mem::write(buf + path.len() as u32, &[0]);
                mem::write(FOLDER - 1, &before);
            }
            wr(ERROR, 0xDEAD);
            // Now and then a null path.
            let p = if path.len() % 7 == 3 { 0 } else { buf };
            if ours {
                set_directory(cpu, p);
            } else {
                cpu.call(original, &[p]);
            }
            (rd(ERROR), unsafe { mem::slice(FOLDER - 1, 0x105) }.to_vec())
        };
        let (theirs, ours) = (run(cpu, false), run(cpu, true));
        if theirs != ours {
            let at = theirs.1.iter().zip(&ours.1).position(|(a, b)| a != b);
            r = Err(format!("SLogSetDirectory case {t} ({} bytes): Storm's error {:#x}, ours {:#x}; the folder differs at {at:?}", path.len(), theirs.0, ours.0));
            break;
        }
    }
    unsafe { mem::write(FOLDER - 1, &kept) };
    crate::win::heap::free(buf);
    r
}

pub const SET_DIRECTORY: super::Replacement = super::Replacement {
    eax: false,
    name: "SLogSetDirectory",
    at: 0x1502_3980,
    starts: &[0x68, 0x7C, 0x52, 0x05, 0x15, 0xFF, 0x15, 0xF8, 0x10, 0x04, 0x15, 0x8B, 0x44, 0x24, 0x04],
    pop: 4,
    handler: set_directory_r,
    check: Some(check_set_directory),
};

/// SLogGetDirectory's: folders (none, short, long, of 0x103), sizes
/// around their length (0, 1, cut, exact, more), a null buffer: the
/// buffer's bytes and Storm's error (the folder put back after).
fn check_get_directory(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(GET_DIRECTORY.name).ok_or("no original")?;
    let kept = unsafe { mem::slice(FOLDER, 0x104) }.to_vec();
    let buf = crate::win::heap::alloc(0x200);
    let folders: Vec<Vec<u8>> = vec![vec![], b"C:\\Games\\WC3\\Logs".to_vec(), b"x".to_vec(), vec![b'L'; 0x103]];
    let mut fl = super::softfloat::Floats(0x5EED_0586_0000_0001);
    let mut r = Ok(0);
    'all: for f in &folders {
        unsafe {
            mem::write(FOLDER, &[0; 0x104]);
            mem::write(FOLDER, f);
        }
        let l = f.len() as u32;
        for size in [0, 1, 2, l.max(1) - 1, l, l + 1, 0x104, 0x200, 1 + fl.bits() % 0x200] {
            for b in [buf, 0] {
                let run = |cpu: &mut dyn Cpu, ours: bool| {
                    unsafe { mem::write(buf, &[0xAA; 0x200]) };
                    wr(ERROR, 0xDEAD);
                    if ours {
                        get_directory(cpu, b, size);
                    } else {
                        cpu.call(original, &[b, size]);
                    }
                    (rd(ERROR), unsafe { mem::slice(buf, 0x200) }.to_vec())
                };
                let (theirs, ours) = (run(cpu, false), run(cpu, true));
                if theirs != ours {
                    r = Err(format!("SLogGetDirectory({} bytes of folder, buffer {b:#x}, size {size}): Storm's error {:#x}, ours {:#x}; buffers {}", f.len(), theirs.0, ours.0, if theirs.1 == ours.1 { "the same" } else { "differ" }));
                    break 'all;
                }
                r = r.map(|n| n + 1);
            }
        }
    }
    unsafe { mem::write(FOLDER, &kept) };
    crate::win::heap::free(buf);
    r
}

pub const GET_DIRECTORY: super::Replacement = super::Replacement {
    eax: false,
    name: "SLogGetDirectory",
    at: 0x1502_37D0,
    starts: &[0x68, 0x7C, 0x52, 0x05, 0x15, 0xFF, 0x15, 0xF8, 0x10, 0x04, 0x15],
    pop: 8,
    handler: get_directory_r,
    check: Some(check_get_directory),
};

pub const VWRITE: super::Replacement = super::Replacement {
    eax: false,
    name: "SLogVWrite",
    at: 0x1502_3A60,
    starts: &[0x53, 0x56, 0x57, 0x8B, 0x7C, 0x24, 0x10],
    pop: 12,
    handler: vwrite,
    check: Some(check),
};

/// SLogCreate's and SLogClose's: each case a log made and closed four
/// ways (Storm's both, ours both, one of each), the last handle the same
/// before each: names (in the logs' folder, absolute with folders to
/// make, empty), flags (1 opened now, 2 no name, 4 appended to, unused
/// ones), log* given or not, a buffer held at the close (written to its
/// file), the logs' locks not made (the close nothing), handles of no
/// log: what's returned, log*, the record (its place in its list, its
/// fields), Storm's error and the system's, the lists after the close,
/// the file's bytes.
fn check_create_close(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let storm = crate::loader::find("storm.dll").ok_or("no Storm")?;
    let set_folder = crate::loader::export(storm, "#585").ok_or("Storm has no #585")?;
    let (s_create, s_close) = (super::original_of(CREATE.name).ok_or("no original")?, super::original_of(CLOSE.name).ok_or("no original")?);
    let dir = std::env::temp_dir().join(format!("wc3run-slogc-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let guest_dir = crate::win::fs::guest(&dir);
    let kept_folder = unsafe { mem::slice(FOLDER, 0x104) }.to_vec();
    let folder = crate::win::new_cstr(&format!("{guest_dir}\\"));
    cpu.call(set_folder, &[folder]);
    let scratch = crate::win::heap::alloc(0x400);
    let mut fl = super::softfloat::Floats(0x5EED_0542_0000_0001);
    let n = 2000;
    let first = rd(LAST);
    let result = (|| -> Result<(), String> {
        for t in 0..n {
            let rel = [format!("plain{}.log", t % 3), format!("sub{}\\in/deep.log", t % 2), String::new(), "x.log".into(), "in/slash.log".into()][fl.bits() as usize % 5].clone();
            // (A name with a '\\' and no drive is from the current
            // folder, the game's: absolute here.)
            let absolute = !rel.is_empty() && (fl.bits() % 2 == 0 || rel.contains('\\'));
            let name = if absolute { format!("{guest_dir}\\abs\\{rel}") } else { rel.clone() };
            let host = if absolute { dir.join("abs").join(rel.replace('\\', "/")) } else { dir.join(rel.replace('\\', "/")) };
            let flags = match fl.bits() % 3 {
                0 => fl.bits() % 0x20,
                _ => [0, 1, 2, 3, 4, 5][fl.bits() as usize % 6],
            };
            let given = fl.bits() % 20 != 0;
            let held: Vec<u8> = (0..[0, 5, 300][fl.bits() as usize % 3]).map(|i| b'a' + (i % 26) as u8).collect();
            let ready = fl.bits() % 10 != 0;
            let other = fl.bits() % 10 == 0;
            let base = rd(LAST);
            let pairing = 1 + fl.bits() as usize % 3;
            let mut seen = Vec::new();
            for way in [0usize, pairing] {
                let (ours_create, ours_close) = (way & 1 != 0, way & 2 != 0);
                let _ = std::fs::remove_file(&host);
                if flags & 4 != 0 && !name.is_empty() {
                    std::fs::create_dir_all(host.parent().unwrap()).ok();
                    std::fs::write(&host, b"before\r\n").map_err(|e| e.to_string())?;
                }
                wr(LAST, base);
                unsafe {
                    mem::write(scratch, name.as_bytes());
                    mem::write(scratch + name.len() as u32, &[0]);
                }
                let out = scratch + 0x3F0;
                wr(out, 0xAAAA);
                wr(ERROR, 0xDEAD);
                import(cpu, SET_LAST_ERROR, &[0xBEEF]);
                let o = if given { out } else { 0 };
                let r = if ours_create { create(cpu, scratch, flags, o).ok_or("ours declined")? } else { cpu.call(s_create, &[scratch, flags, o]) };
                let h = rd(out);
                let mut f = vec![r, if given { h.wrapping_sub(base) } else { 0 }, rd(ERROR), import(cpu, GET_LAST_ERROR, &[])];
                let mut name_got = Vec::new();
                let record = if r != 0 && given {
                    let mut at = 0;
                    let mut x = rd(LISTS + 4 * (h & 3));
                    while x != 0 && rd(x) != h {
                        x = rd(x + 4);
                        at += 1;
                    }
                    if x == 0 {
                        return Err(format!("case {t}: no record of {h:#x}"));
                    }
                    f.extend([at, rd(x + 4), (rd(x + 0x10C) != u32::MAX) as u32, rd(x + 0x110), rd(x + 0x114), rd(x + 0x118), rd(x + 0x11C), rd(x + 0x120)]);
                    name_got = crate::win::msvcr80::bytes(x + 8).to_vec();
                    unsafe { mem::write(x + 0x124, &held) };
                    wr(x + 0x114, held.len() as u32);
                    Some(x)
                } else {
                    None
                };
                let target = if other { 0x7777_0000 + (fl.bits() % 2) } else if record.is_some() { h } else { 0 };
                if !ready {
                    wr(READY, 0);
                }
                wr(ERROR, 0xDEAD);
                import(cpu, SET_LAST_ERROR, &[0xBEEF]);
                if ours_close {
                    close(cpu, target, 0);
                } else {
                    cpu.call(s_close, &[target]);
                }
                wr(READY, 1);
                f.extend([rd(ERROR), import(cpu, GET_LAST_ERROR, &[])]);
                let mut lists = Vec::new();
                for b in 0..4 {
                    let mut x = rd(LISTS + 4 * b);
                    while x != 0 {
                        lists.push(rd(x).wrapping_sub(base));
                        x = rd(x + 4);
                    }
                }
                // What the close left (not ready, another handle): Storm's.
                if record.is_some() && (!ready || other) {
                    cpu.call(s_close, &[h]);
                }
                let bytes = std::fs::read(&host).ok();
                seen.push((f, name_got, lists, bytes));
            }
            if seen[0] != seen[1] {
                return Err(format!("case {t} ({name:?}, flags {flags:#x}, log* given {given}, {} held, ready {ready}, another {other}, way {pairing}): Storm's {:x?}, ours {:x?}", held.len(), seen[0], seen[1]));
            }
            let _ = std::fs::remove_file(&host);
        }
        Ok(())
    })();
    wr(LAST, rd(LAST).max(first));
    wr(READY, 1);
    unsafe { mem::write(FOLDER, &kept_folder) };
    crate::win::heap::free(folder);
    crate::win::heap::free(scratch);
    std::fs::remove_dir_all(&dir).ok();
    result.map(|_| n)
}

pub const CREATE: super::Replacement = super::Replacement {
    eax: false,
    name: "SLogCreate",
    at: 0x1502_3310,
    starts: &[0x51, 0x8B, 0x44, 0x24, 0x08, 0x8A, 0x00, 0xF6, 0xD8],
    pop: 12,
    handler: create_r,
    check: Some(check_create_close),
};

pub const CLOSE: super::Replacement = super::Replacement {
    eax: false,
    name: "SLogClose",
    at: 0x1502_32C0,
    starts: &[0x83, 0x3D, 0x70, 0x51, 0x05, 0x15, 0x00],
    pop: 4,
    handler: close_r,
    check: Some(check_create_close),
};

pub const FLUSH: super::Replacement = super::Replacement {
    eax: false,
    name: "SLogFlush",
    at: 0x1502_36F0,
    starts: &[0x53, 0x57, 0x8B, 0x7C, 0x24, 0x0C, 0x6A, 0x00, 0x8D, 0x5C, 0x24, 0x10, 0xE8, 0xFF, 0xF7],
    pop: 4,
    handler: flush_r,
    check: Some(check_flush_time),
};

pub const TIME: super::Replacement = super::Replacement {
    eax: false,
    name: "SLog543",
    at: 0x1502_3A20,
    starts: &[0x53, 0x57, 0x8B, 0x7C, 0x24, 0x0C, 0x6A, 0x00, 0x8D, 0x5C, 0x24, 0x10, 0xE8, 0xCF, 0xF4],
    pop: 8,
    handler: set_time_r,
    check: Some(check_flush_time),
};

pub const WRITE: super::Replacement = super::Replacement {
    eax: false,
    name: "SLogWrite",
    at: 0x1502_3B80,
    starts: &[0x8B, 0x4C, 0x24, 0x08, 0x8B, 0x54, 0x24, 0x04, 0x8D, 0x44, 0x24, 0x0C],
    pop: 0,
    handler: write_r,
    check: Some(check_write),
};

/// `SLog587()` (#587, 0x15023840): whether the logs' locks are made
/// (0x15055170, SLog_Init's 1).
fn ready(_: &mut Call) -> u64 {
    rd(READY) as u64
}

/// Storm's and ours with the word 0, 1 and anything: EAX the same; the
/// word put back.
fn check_ready(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(READY_R.name).ok_or("no original")?;
    let ours = cpu.thunk(0, Arc::new(ready)).map_err(|e| e.to_string())?;
    let kept = rd(READY);
    let mut fl = super::softfloat::Floats(0x5EED_0587_0000_0001);
    let n = 1000;
    let mut r = Ok(n);
    for i in 0..n {
        let v = [0, 1, fl.bits()][i % 3];
        wr(READY, v);
        let (theirs, o) = (cpu.call(original, &[]), cpu.call(ours, &[]));
        if theirs != o {
            r = Err(format!("SLog587 with {v:#x}: Storm's {theirs:#x}, ours {o:#x}"));
            break;
        }
    }
    wr(READY, kept);
    r
}

pub const READY_R: super::Replacement = super::Replacement {
    eax: false,
    name: "SLog587",
    at: 0x1502_3840,
    starts: &[0xA1, 0x70, 0x51, 0x05, 0x15, 0xC3],
    pop: 0,
    handler: ready,
    check: Some(check_ready),
};
