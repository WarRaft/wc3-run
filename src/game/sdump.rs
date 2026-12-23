//! Storm's crash report in Rust: what SErrDisplayError writes when it
//! shows an error (Errors\<time> Error.txt or Crash.txt, a minidump),
//! Storm's steps one by one (0x15001150 … 0x15002ea0, 0x15014cd0 …
//! 0x15015a40). The text: a header (the title, Exe:, Time:, User:,
//! Computer:), the message, then the dumps: the x86 registers, the stack
//! trace by frames (Manual) and by dbghelp's StackWalk with its symbols,
//! the modules loaded (their symbols with 0x800000), the code and the
//! stack in hex, Storm's heap's blocks; each line through a writer (ours:
//! Storm's 0x15014e60, a line into the file; another's: called as
//! Storm calls it). dbghelp.dll as Storm loads it (LoadLibraryA: one in
//! the game's folder, else none: "Couldn't load DBGHELP.DLL"), its
//! functions through the pointers Storm keeps (0x1504ba8c); the minidump
//! written by a thread of its own as Storm's (its start ours). The
//! system's calls through Storm's imports; Storm's replaced functions
//! (SStrCopy, SStrPack, SStrChrR, SStrLen) through their addresses (ours);
//! the format strings Storm's data.
//!
//! Without the exception's context Storm walks its own frames (its EIP,
//! EBP, ESP where it is: frames of Storm's code first, skipped by a count
//! one more): ours start where SErrDisplayError was called from (its
//! return address, the caller's EBP and ESP), the count one less, which
//! comes to the same frames when SErrDisplayError keeps EBP as Storm's
//! does; the stack's hex dump starts at the caller's ESP (Storm's: its own,
//! its locals first).

use crate::cpu::{Call, Cpu};
use crate::hook::call_fast;
use crate::mem;
use std::sync::{Arc, OnceLock};

pub(super) fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

pub(super) fn wr(at: u32, v: u32) {
    unsafe { mem::write(at, &v.to_le_bytes()) }
}

fn wb(at: u32, b: u8) {
    unsafe { mem::write(at, &[b]) }
}

fn byte(at: u32) -> u8 {
    (unsafe { mem::slice(at, 1) })[0]
}

fn len(p: u32) -> u32 {
    crate::win::msvcr80::bytes(p).len() as u32
}

fn import(cpu: &mut dyn Cpu, slot: u32, args: &[u32]) -> u32 {
    let f = rd(slot);
    cpu.call(f, args)
}

/// A block of the guest's for a function's locals (where Storm has them
/// on its stack, at the same offsets: what overruns one runs into the
/// next as in Storm), freed after.
struct Frame(u32);

impl Frame {
    fn new(size: u32) -> Frame {
        let at = crate::win::heap::alloc(size);
        unsafe { mem::write(at, &vec![0u8; size as usize]) };
        Frame(at)
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        crate::win::heap::free(self.0);
    }
}

// Storm's imports (their slots).
pub(super) const DELETE_CS: u32 = 0x1504_10E4;
pub(super) const LEAVE: u32 = 0x1504_10E8;
pub(super) const FREE_LIBRARY: u32 = 0x1504_10EC;
pub(super) const GET_PROC_ADDRESS: u32 = 0x1504_10F0;
pub(super) const LOAD_LIBRARY: u32 = 0x1504_10F4;
pub(super) const ENTER: u32 = 0x1504_10F8;
pub(super) const INITIALIZE_CS: u32 = 0x1504_10FC;
pub(super) const IS_BAD_READ_PTR: u32 = 0x1504_1100;
pub(super) const GET_MODULE_FILE_NAME: u32 = 0x1504_1104;
pub(super) const GET_COMPUTER_NAME: u32 = 0x1504_1108;
pub(super) const GET_LAST_ERROR: u32 = 0x1504_110C;
pub(super) const GET_CURRENT_PROCESS: u32 = 0x1504_1110;
pub(super) const GET_MODULE_HANDLE: u32 = 0x1504_1114;
pub(super) const VIRTUAL_QUERY: u32 = 0x1504_1118;
pub(super) const LSTRCPYN: u32 = 0x1504_111C;
pub(super) const GET_CURRENT_THREAD: u32 = 0x1504_1120;
pub(super) const IS_BAD_WRITE_PTR: u32 = 0x1504_1124;
pub(super) const INTERLOCKED_DECREMENT: u32 = 0x1504_1128;
pub(super) const GET_LOCAL_TIME: u32 = 0x1504_112C;
pub(super) const INTERLOCKED_INCREMENT: u32 = 0x1504_1130;
pub(super) const GET_CURRENT_PROCESS_ID: u32 = 0x1504_1134;
pub(super) const CLOSE_HANDLE: u32 = 0x1504_1138;
pub(super) const WAIT: u32 = 0x1504_113C;
pub(super) const CREATE_THREAD: u32 = 0x1504_1140;
pub(super) const GET_CURRENT_THREAD_ID: u32 = 0x1504_1144;
pub(super) const WRITE_FILE: u32 = 0x1504_1148;
pub(super) const CREATE_FILE: u32 = 0x1504_114C;
pub(super) const GET_FILE_ATTRIBUTES: u32 = 0x1504_118C;
pub(super) const CREATE_DIRECTORY: u32 = 0x1504_1190;
pub(super) const GET_USER_NAME: u32 = 0x1504_1028;
pub(super) const LOAD_STRING: u32 = 0x1504_13EC;
pub(super) const VSNPRINTF: u32 = 0x1504_1288;
pub(super) const STRPBRK: u32 = 0x1504_128C;
pub(super) const QSORT: u32 = 0x1504_12C4;
pub(super) const STRNCPY: u32 = 0x1504_12C8;
pub(super) const STRRCHR: u32 = 0x1504_12CC;
pub(super) const SPRINTF: u32 = 0x1504_12D0;
pub(super) const ISPRINT: u32 = 0x1504_12D4;

// Storm's replaced functions (ours at their addresses).
const STR_CHR_R: u32 = 0x1503_3C30;
const STR_COPY: u32 = 0x1503_3CE0;
const STR_LEN: u32 = 0x1503_3E50;
const STR_PACK: u32 = 0x1503_3F20;
/// SMem399 (#399, War3.exe's, not replaced): Storm's heaps walked, a
/// callback a block.
const SMEM_399: u32 = 0x1503_5970;

// Storm's data.
/// dbghelp as Storm keeps it: the module, a count of its users, then its
/// functions (StackWalk, SymFunctionTableAccess, SymGetLineFromAddr,
/// SymGetModuleBase, SymGetModuleInfo, SymGetOptions, SymGetSymFromAddr,
/// SymInitialize, SymCleanup, SymSetOptions, SymEnumerateModules,
/// SymEnumerateSymbols, MiniDumpWriteDump), 0x1504bac8 whether Storm's
/// SymInitialize was made; its lock.
pub(super) const DBG: u32 = 0x1504_BA8C;
pub(super) const DBG_LOCK: u32 = 0x1504_BA70;
const STACK_WALK_FN: u32 = DBG + 8;
const SYM_FT_ACCESS: u32 = DBG + 0xC;
const SYM_GET_LINE: u32 = DBG + 0x10;
const SYM_MODULE_BASE: u32 = DBG + 0x14;
const SYM_MODULE_INFO: u32 = DBG + 0x18;
const SYM_GET_OPTIONS: u32 = DBG + 0x1C;
const SYM_FROM_ADDR: u32 = DBG + 0x20;
const SYM_INITIALIZE: u32 = DBG + 0x24;
const SYM_SET_OPTIONS: u32 = DBG + 0x2C;
const SYM_ENUM_MODULES: u32 = DBG + 0x30;
const SYM_ENUM_SYMBOLS: u32 = DBG + 0x34;
const MINIDUMP_WRITE: u32 = DBG + 0x38;
/// The dumps' busy count (one at a time: the rest do nothing).
pub(super) const BUSY: u32 = 0x1504_BA88;
/// The log's title (the header's message), Error.txt's path kept after,
/// a callback giving more text (buffer, 0x1450), Storm's leak tracking on.
pub(super) const TITLE: u32 = 0x1504_C010;
pub(super) const LAST_PATH: u32 = 0x1504_C090;
pub(super) const MORE_TEXT: u32 = 0x1504_C00C;
pub(super) const LEAKS: u32 = 0x1505_5358;
/// LoadStringA's buffer, Storm's texts (0x150432e8: a pointer each).
const TEXT: u32 = 0x1504_C1A0;
const TEXTS: u32 = 0x1504_32E8;
const MODULE: u32 = 0x1505_8E34;
/// The month's three letters and a NUL each, January at +4.
const MONTHS: u32 = 0x1504_93FC;
/// Storm's writer of a line into a file (its address: who's given it
/// writes with ours).
pub(super) const WRITER: u32 = 0x1501_4E60;

const DBGHELP_DLL: u32 = 0x1504_15E8;
const DBGHELP_NAMES: [u32; 13] = [0x1504_15DC, 0x1504_15C4, 0x1504_15B0, 0x1504_159C, 0x1504_1588, 0x1504_1578, 0x1504_1564, 0x1504_1554, 0x1504_1548, 0x1504_1538, 0x1504_1524, 0x1504_1510, 0x1504_14FC];
const KERNEL32: u32 = 0x1504_335C;
const IS_DEBUGGER_PRESENT: u32 = 0x1504_3348;
const FMT_S: u32 = 0x1504_15F4;
const FMT_INDENT: u32 = 0x1504_15F8;
pub(super) const EMPTY: u32 = 0x1504_15FF;
const CANT_READ: u32 = 0x1504_1600;
const FMT_HEX4: u32 = 0x1504_1620;
const FMT_ADDR: u32 = 0x1504_1638;
const FMT_FIELD: u32 = 0x1504_1640;
const EXE: u32 = 0x1504_1648;
const FMT_TIME: u32 = 0x1504_1650;
const TIME: u32 = 0x1504_167C;
const USER: u32 = 0x1504_1684;
const UNKNOWN: u32 = 0x1504_168C;
const COMPUTER: u32 = 0x1504_1698;
const FMT_STACK: u32 = 0x1504_16A4;
const FMT_CODE: u32 = 0x1504_16D0;
const MEMORY_DUMP: u32 = 0x1504_16F8;
const FMT_SYMBOL: u32 = 0x1504_1704;
const NO_SYMBOLS: u32 = 0x1504_1728;
const DUMPING_SYMBOLS: u32 = 0x1504_1768;
const FMT_MODULE_UNKNOWN: u32 = 0x1504_177C;
const FMT_MODULE: u32 = 0x1504_1794;
const UNKNOWN_SYMBOL: u32 = 0x1504_17A8;
const UNKNOWN_MODULE: u32 = 0x1504_17BC;
const FMT_FRAME: u32 = 0x1504_17D0;
const FMT_FRAME_LINE: u32 = 0x1504_17E4;
const FMT_FRAME_PARAMS: u32 = 0x1504_1800;
const FMT_FRAME_PARAMS_LINE: u32 = 0x1504_1830;
const NO_SYM: u32 = 0x1504_1868;
const NO_LINE: u32 = 0x1504_1894;
const NO_MODULE_INFO: u32 = 0x1504_18C0;
const FMT_LEAK: u32 = 0x1504_1908;
const NO_MODULES: u32 = 0x1504_1918;
const LOADED_MODULES: u32 = 0x1504_1958;
const WALK_FALSE: u32 = 0x1504_1968;
const WALK_ZERO: u32 = 0x1504_1994;
const NO_INIT: u32 = 0x1504_19D4;
const NO_DBGHELP: u32 = 0x1504_1A0C;
const TRACE_DBGHELP: u32 = 0x1504_1A38;
const FMT_MANUAL: u32 = 0x1504_1A58;
const MANUAL_HEAD: u32 = 0x1504_1A70;
const TRACE_MANUAL: u32 = 0x1504_1A98;
const FMT_SEGMENTS: u32 = 0x1504_1AB0;
const FMT_REGS2: u32 = 0x1504_1B00;
const FMT_REGS1: u32 = 0x1504_1B34;
const REGISTERS: u32 = 0x1504_1B68;
const CRLF: u32 = 0x1504_336C;
const FMT_PATH: u32 = 0x1504_3370;
const FMT_PATH_TIMED: u32 = 0x1504_3378;
const ERRORS_DIR: u32 = 0x1504_339C;
const LOG: u32 = 0x1504_33A4;
pub(super) const TXT: u32 = 0x1504_33AC;
const CLOSE: u32 = 0x1504_3580;
const OPEN: u32 = 0x1504_3584;
const CLASS_ENDS: u32 = 0x1504_3588;

/// Where a dump's lines go: a writer (cdecl: ctx, format, ...) and what
/// it's given first.
#[derive(Clone, Copy)]
pub(super) struct Out {
    pub writer: u32,
    pub ctx: u32,
}

impl Out {
    fn put(self, cpu: &mut dyn Cpu, fmt: u32, args: &[u32]) -> u32 {
        if self.writer == WRITER {
            write_line(cpu, self.ctx, fmt, args)
        } else {
            let mut a = vec![self.ctx, fmt];
            a.extend_from_slice(args);
            cpu.call(self.writer, &a)
        }
    }
}

/// Storm's writer (0x15014e60): the line formatted (_vsnprintf, 0x7fd at
/// most, a NUL put there), "\r\n" packed after (0x800), written to the
/// file `h`; WriteFile's result.
fn write_line(cpu: &mut dyn Cpu, h: u32, fmt: u32, args: &[u32]) -> u32 {
    let f = Frame::new(0x810 + 4 * args.len() as u32);
    let (buf, written, va) = (f.0, f.0 + 0x800, f.0 + 0x808);
    for (k, a) in args.iter().enumerate() {
        wr(va + 4 * k as u32, *a);
    }
    import(cpu, VSNPRINTF, &[buf, 0x7FD, if fmt == 0 { EMPTY } else { fmt }, va]);
    wb(buf + 0x7FD, 0);
    cpu.call(STR_PACK, &[buf, CRLF, 0x800]);
    import(cpu, WRITE_FILE, &[h, buf, len(buf), written, 0])
}

/// `text` written to the file `h` (0x15014f10): "\r\n" first, each "\n"
/// not after a "\r" made "\r\n", "\r\n" at the end unless it ends in "\n".
pub(super) fn write_text(cpu: &mut dyn Cpu, h: u32, text: u32) {
    let s = crate::win::msvcr80::bytes(text);
    let mut b = vec![b'\r', b'\n'];
    let mut prev = 0u8;
    for &c in s {
        if c == b'\n' && prev != b'\r' {
            b.push(b'\r');
        }
        b.push(c);
        prev = c;
    }
    if s.last() != Some(&b'\n') {
        b.extend_from_slice(b"\r\n");
    }
    let f = Frame::new(b.len() as u32 + 8);
    unsafe { mem::write(f.0 + 4, &b) };
    import(cpu, WRITE_FILE, &[h, f.0 + 4, b.len() as u32, f.0, 0]);
}

/// A line of `ch` (0x150012e0): 0x4e of them, or 0x28.
fn rule(cpu: &mut dyn Cpu, out: Out, ch: u8, long: bool) {
    let n = if long { 0x4E } else { 0x28 };
    let f = Frame::new(0x50);
    unsafe { mem::write(f.0, &vec![ch; n as usize]) };
    out.put(cpu, FMT_S, &[f.0]);
}

/// A part's head (0x15001340): an empty line, 40 dashes, the title
/// indented, 40 dashes, an empty line.
fn section(cpu: &mut dyn Cpu, out: Out, title: u32) {
    let f = Frame::new(0x30);
    unsafe { mem::write(f.0, &[b'-'; 0x28]) };
    out.put(cpu, EMPTY, &[]);
    out.put(cpu, FMT_S, &[f.0]);
    out.put(cpu, FMT_INDENT, &[title]);
    out.put(cpu, FMT_S, &[f.0]);
    out.put(cpu, EMPTY, &[]);
}

/// `size` bytes at `at` in hex (0x15001410), 16 a line: "addr: " and four
/// groups, then the characters (isprint, else '.'); a line that can't be
/// read ends it. `star`: a line first marking where `at` is in its row
/// ("* = addr", then the rows from the row's start).
fn hex_dump(cpu: &mut dyn Cpu, out: Out, at: u32, size: u32, star: bool) {
    let f = Frame::new(0x60);
    let line = f.0;
    let mut rows = size >> 4;
    let mut p = at;
    let k = at & 0xF;
    if star {
        unsafe { mem::write(line, &[b' '; 0x4E]) };
        wb(line + 0x4E, 0);
        for (i, c) in [(0, b'*'), (2, b'='), (4, b'a'), (5, b'd'), (6, b'd'), (7, b'r')] {
            wb(line + i, c);
        }
        let q = line + 0xA + 3 * k + (k >> 2);
        wb(q, b'*');
        wb(q + 1, b'*');
        wb(line + 0x3E + k, b'*');
        out.put(cpu, FMT_S, &[line]);
        if k != 0 {
            p -= k;
            rows += 1;
        }
    }
    while rows > 0 {
        let mut q = line + import(cpu, SPRINTF, &[line, FMT_ADDR, p]);
        if import(cpu, IS_BAD_READ_PTR, &[p, 0x10]) != 0 {
            let s = unsafe { mem::slice(CANT_READ, 0x1F) }.to_vec();
            unsafe { mem::write(q, &s) };
            out.put(cpu, FMT_S, &[line]);
            return;
        }
        let b = unsafe { mem::slice(p, 16) }.to_vec();
        for g in 0..4 {
            let x = &b[4 * g..4 * g + 4];
            q += import(cpu, SPRINTF, &[q, FMT_HEX4, x[0] as u32, x[1] as u32, x[2] as u32, x[3] as u32]);
        }
        for i in 0..16u32 {
            let c = byte(p + i);
            let c = if import(cpu, ISPRINT, &[c as u32]) != 0 { byte(p + i) } else { b'.' };
            wb(q + i, c);
        }
        wb(q + 0x10, 0);
        out.put(cpu, FMT_S, &[line]);
        p = p.wrapping_add(0x10);
        rows -= 1;
    }
}

/// "Exe:" and the program's file (0x15001680).
fn exe_line(cpu: &mut dyn Cpu, out: Out) {
    let f = Frame::new(0x108);
    import(cpu, GET_MODULE_FILE_NAME, &[0, f.0, 0x104]);
    out.put(cpu, FMT_FIELD, &[EXE, f.0]);
}

/// "Time:" (0x150016d0): the month's letters, the day, the year, the hour
/// of 12 (0 is 12), minutes, seconds, milliseconds, AM or PM.
fn time_line(cpu: &mut dyn Cpu, out: Out, t: u32) {
    let w = |k: u32| unsafe { mem::read_u16(t + 2 * k) } as u32;
    let hour = w(4) as u16;
    let pm = if hour < 12 { b'A' } else { b'P' } as u32;
    let h12 = if hour > 12 { hour.wrapping_add(0xFFF4) } else if hour == 0 { 12 } else { hour } as u32;
    out.put(cpu, FMT_TIME, &[TIME, MONTHS + 4 * w(1), w(3), w(0), h12, w(5), w(6), w(7), pm]);
}

/// "User:" (0x15001740, GetUserNameA in 0x101) or "Computer:"
/// (0x150017c0, GetComputerNameA in 0x10), "<unknown>" when it fails.
fn name_line(cpu: &mut dyn Cpu, out: Out, user: bool) {
    let f = Frame::new(0x110);
    let (n, buf) = (f.0, f.0 + 4);
    wr(n, if user { 0x101 } else { 0x10 });
    let ok = if user { import(cpu, GET_USER_NAME, &[buf, n]) } else { import(cpu, GET_COMPUTER_NAME, &[buf, n]) };
    if ok == 0 {
        let s = unsafe { mem::slice(UNKNOWN, 10) }.to_vec();
        unsafe { mem::write(buf, &s) };
    }
    out.put(cpu, FMT_FIELD, &[if user { USER } else { COMPUTER }, buf]);
}

/// The header (0x150028f0, one dump at a time): `flags` 0 or odd: the
/// program, the time, the user, the computer (0x3c), the message (2) when
/// there is one; '=' over, the message and an empty line, Exe:, Time: (now
/// when `time` is none), User:, Computer:, '-' under.
pub(super) fn header(cpu: &mut dyn Cpu, flags: u32, out: Out, msg: u32, time: u32) {
    if import(cpu, INTERLOCKED_INCREMENT, &[BUSY]) == 1 {
        let said = msg != 0 && byte(msg) != 0;
        let mut f = flags;
        if f == 0 || f & 1 != 0 {
            f |= 0x3C;
            if said {
                f |= 2;
            }
        }
        rule(cpu, out, b'=', true);
        if f & 2 != 0 && said {
            out.put(cpu, FMT_S, &[msg]);
            out.put(cpu, EMPTY, &[]);
        }
        if f & 4 != 0 {
            exe_line(cpu, out);
        }
        if f & 8 != 0 {
            let now = Frame::new(0x10);
            let t = if time == 0 {
                import(cpu, GET_LOCAL_TIME, &[now.0]);
                now.0
            } else {
                time
            };
            time_line(cpu, out, t);
        }
        if f & 0x20 != 0 {
            name_line(cpu, out, true);
        }
        if f & 0x10 != 0 {
            name_line(cpu, out, false);
        }
        rule(cpu, out, b'-', true);
    }
    import(cpu, INTERLOCKED_DECREMENT, &[BUSY]);
}

/// A path under the program's folder's Errors\ (0x15014fd0) into `out`
/// (`size`): the folder made (left out of the path when it can't be and
/// isn't there), then "<name>.<ext>" or with the time first
/// ("YYYY-MM-DD HH.MM.SS <name>.<ext>"); no name: " Log".
pub(super) fn errors_path(cpu: &mut dyn Cpu, out: u32, time: u32, name: u32, ext: u32, size: u32) {
    let name = if name == 0 { LOG } else { name };
    let f = Frame::new(0x210);
    let (exe, tmp) = (f.0 + 0x108, f.0 + 4);
    import(cpu, GET_MODULE_FILE_NAME, &[0, exe, 0x104]);
    cpu.call(STR_COPY, &[out, exe, size]);
    let slash = call_fast(cpu, STR_CHR_R, out, b'\\' as u32, &[]);
    let end = if slash != 0 {
        wb(slash + 1, 0);
        slash
    } else {
        cpu.call(STR_LEN, &[out]).wrapping_add(out)
    };
    cpu.call(STR_PACK, &[out, ERRORS_DIR, size]);
    if import(cpu, CREATE_DIRECTORY, &[out, 0]) == 0 {
        let e = import(cpu, GET_LAST_ERROR, &[]);
        let there = (e == 0xB7 || e == 5) && {
            let a = import(cpu, GET_FILE_ATTRIBUTES, &[out]);
            a != u32::MAX && a & 0x10 != 0
        };
        if !there {
            wb(end + 1, 0);
        }
    }
    if time == 0 {
        import(cpu, SPRINTF, &[tmp, FMT_PATH, name, ext]);
    } else {
        let w = |k: u32| unsafe { mem::read_u16(time + 2 * k) } as u32;
        import(cpu, SPRINTF, &[tmp, FMT_PATH_TIMED, w(0), w(1), w(3), w(4), w(5), w(6), name, ext]);
    }
    cpu.call(STR_PACK, &[out, tmp, size]);
}

/// Error.txt (0x15015120): Errors\<time> <name>.txt made, the header
/// (Storm's log title its message), the message, the more text a
/// callback gives (0x1504c00c), its path kept (0x1504c090); the file's
/// handle, or -1.
pub(super) fn error_txt(cpu: &mut dyn Cpu, name: u32, time: u32, msg: u32) -> u32 {
    let f = Frame::new(0x120);
    let (now, path) = (f.0, f.0 + 0x10);
    let time = if time == 0 {
        import(cpu, GET_LOCAL_TIME, &[now]);
        now
    } else {
        time
    };
    errors_path(cpu, path, time, name, TXT, 0x104);
    let h = import(cpu, CREATE_FILE, &[path, 0x4000_0000, 3, 0, 2, 0x80, 0]);
    if h == u32::MAX {
        return h;
    }
    header(cpu, 1, Out { writer: WRITER, ctx: h }, TITLE, time);
    write_text(cpu, h, msg);
    let more = rd(MORE_TEXT);
    if more != 0 {
        let b = Frame::new(0x1450);
        cpu.call(more, &[b.0, 0x1450]);
        if byte(b.0) != 0 {
            write_text(cpu, h, b.0);
        }
    }
    cpu.call(STR_COPY, &[LAST_PATH, path, 0x104]);
    h
}

/// "x86 Registers" (0x15002780): the context's.
fn registers(cpu: &mut dyn Cpu, out: Out, c: u32) {
    section(cpu, out, REGISTERS);
    out.put(cpu, FMT_REGS1, &[rd(c + 0xB0), rd(c + 0xA4), rd(c + 0xAC), rd(c + 0xA8), rd(c + 0xA0)]);
    out.put(cpu, FMT_REGS2, &[rd(c + 0x9C), rd(c + 0xB4), rd(c + 0xC4), rd(c + 0xB8), rd(c + 0xC0)]);
    out.put(cpu, FMT_SEGMENTS, &[rd(c + 0xBC), rd(c + 0x98), rd(c + 0x94), rd(c + 0xC8), rd(c + 0x90), rd(c + 0x8C)]);
    out.put(cpu, EMPTY, &[]);
}

/// Where `eip` is (0x15001aa0): its module's file (VirtualQuery's
/// allocation base, the program's when none; "<unknown>" when it can't
/// say) into `name` (`size`), its section (from 1) and the offset in it
/// by the module's section headers (0 0 when none holds it).
fn logical(cpu: &mut dyn Cpu, eip: u32, size: u32, name: u32, section: u32, offset: u32) {
    import(cpu, LSTRCPYN, &[name, UNKNOWN, size]);
    wr(offset, 0);
    wr(section, 0);
    let mbi = Frame::new(0x1C);
    if import(cpu, VIRTUAL_QUERY, &[eip, mbi.0, 0x1C]) == 0 {
        return;
    }
    let mut base = rd(mbi.0 + 4);
    if base == 0 {
        base = import(cpu, GET_MODULE_HANDLE, &[0]);
    }
    if import(cpu, GET_MODULE_FILE_NAME, &[base, name, size]) == 0 {
        import(cpu, LSTRCPYN, &[name, UNKNOWN, size]);
        return;
    }
    if base == 0 || unsafe { mem::read_u16(base) } != 0x5A4D || rd(base + 0x3C) == 0 {
        return;
    }
    let pe = base.wrapping_add(rd(base + 0x3C));
    if rd(pe) != 0x4550 {
        return;
    }
    let n = unsafe { mem::read_u16(pe + 6) } as u32;
    let mut s = pe + 0x18 + unsafe { mem::read_u16(pe + 0x14) } as u32;
    let rva = eip.wrapping_sub(base);
    for i in 0..n {
        let (vs, va, raw) = (rd(s + 8), rd(s + 0xC), rd(s + 0x10));
        let end = va.wrapping_add(raw.max(vs));
        if rva >= va && rva <= end {
            wr(section, i + 1);
            wr(offset, rva - va);
            return;
        }
        s += 0x28;
    }
}

/// The frames' chain from (`eip`, `frame`) (0x15002bb0's and
/// 0x15002680's walk): each frame's next at +0, its return address at +4;
/// ends at a frame not writable, a next not aligned or not above, 100.
/// `f(k, eip, frame)` for each, from the first.
fn walk(cpu: &mut dyn Cpu, mut eip: u32, mut frame: u32, mut f: impl FnMut(&mut dyn Cpu, u32, u32, u32) -> bool) {
    let mut k = 0;
    loop {
        if !f(cpu, k, eip, frame) {
            return;
        }
        if import(cpu, IS_BAD_WRITE_PTR, &[frame, 8]) != 0 {
            return;
        }
        eip = rd(frame + 4);
        let next = rd(frame);
        if next & 3 != 0 || next <= frame || import(cpu, IS_BAD_WRITE_PTR, &[next, 8]) != 0 {
            return;
        }
        frame = next;
        k += 1;
        if k > 99 {
            return;
        }
    }
}

/// "Stack Trace (Manual)" (0x15002680): from `skip` on, each frame's
/// address, frame, section and offset, module.
fn manual_trace(cpu: &mut dyn Cpu, out: Out, eip: u32, frame: u32, skip: u32) {
    section(cpu, out, TRACE_MANUAL);
    out.put(cpu, FMT_S, &[MANUAL_HEAD]);
    out.put(cpu, EMPTY, &[]);
    let f = Frame::new(0x114);
    let (offset, section_at, name) = (f.0 + 4, f.0 + 8, f.0 + 0xC);
    walk(cpu, eip, frame, |cpu, k, eip, frame| {
        if k >= skip {
            logical(cpu, eip, 0x104, name, section_at, offset);
            out.put(cpu, FMT_MANUAL, &[eip, frame, rd(section_at), rd(offset), name]);
        }
        true
    });
}

/// Return addresses into `out` (0x15002bb0, `max` of them): the context's
/// frames, or (none) the frames from `own` (the caller's: Storm's own
/// first, `skip` one more) after `skip`; how many.
pub(super) fn stack_walk(cpu: &mut dyn Cpu, skip: u32, context: u32, out: u32, max: u32, own: [u32; 3]) -> u32 {
    if out == 0 || max == 0 {
        return 0;
    }
    let (eip, frame, skip) = if context != 0 { (rd(context + 0xB8), rd(context + 0xB4), 0) } else { (own[0], own[1], skip) };
    let mut n = 0;
    walk(cpu, eip, frame, |_, k, eip, _| {
        if k >= skip {
            wr(out + 4 * n, eip);
            n += 1;
            if n >= max {
                return false;
            }
        }
        true
    });
    n
}

/// A path's file name (0x15001630): after its last '/', '\' or ':'.
fn base_name(cpu: &mut dyn Cpu, path: u32) -> u32 {
    let mut at = 0u32;
    for c in [b'/', b'\\', b':'] {
        let p = import(cpu, STRRCHR, &[path, c as u32]);
        if p != 0 && p > at {
            at = p;
        }
    }
    if at != 0 { at + 1 } else { path }
}

/// dbghelp loaded (0x15001150): its users counted; the module and its 13
/// functions (all there, else none and the module let go); 1/0.
pub(super) fn dbghelp_load(cpu: &mut dyn Cpu) -> bool {
    wr(DBG + 4, rd(DBG + 4).wrapping_add(1));
    if rd(DBG) != 0 {
        return true;
    }
    import(cpu, INITIALIZE_CS, &[DBG_LOCK]);
    import(cpu, ENTER, &[DBG_LOCK]);
    let m = import(cpu, LOAD_LIBRARY, &[DBGHELP_DLL]);
    if m != 0 {
        let mut all = true;
        for (k, n) in DBGHELP_NAMES.iter().enumerate() {
            let p = import(cpu, GET_PROC_ADDRESS, &[m, *n]);
            wr(DBG + 8 + 4 * k as u32, p);
            // MiniDumpWriteDump, the last, may be missing.
            if p == 0 && k < 12 {
                all = false;
                break;
            }
        }
        if all {
            wr(DBG, m);
            import(cpu, LEAVE, &[DBG_LOCK]);
            return true;
        }
        import(cpu, FREE_LIBRARY, &[m]);
    }
    import(cpu, LEAVE, &[DBG_LOCK]);
    import(cpu, DELETE_CS, &[DBG_LOCK]);
    false
}

/// A user of dbghelp gone (0x150012a0, 0x150028a0): the last one lets the
/// module go.
pub(super) fn dbghelp_drop(cpu: &mut dyn Cpu) {
    let n = rd(DBG + 4).wrapping_sub(1);
    wr(DBG + 4, n);
    if n == 0 {
        import(cpu, ENTER, &[DBG_LOCK]);
        let m = rd(DBG);
        if m != 0 {
            import(cpu, FREE_LIBRARY, &[m]);
            wr(DBG, 0);
        }
        import(cpu, LEAVE, &[DBG_LOCK]);
        import(cpu, DELETE_CS, &[DBG_LOCK]);
    }
}

/// Whether a minidump can be made (0x15002ea0): dbghelp loaded and its
/// MiniDumpWriteDump there (the use given back; failed, the count stays).
pub(super) fn dbghelp_release(cpu: &mut dyn Cpu) -> bool {
    if !dbghelp_load(cpu) {
        return false;
    }
    let r = rd(MINIDUMP_WRITE) != 0;
    dbghelp_drop(cpu);
    r
}

/// SymInitialize with the program's folder (0x15001f20).
fn sym_initialize(cpu: &mut dyn Cpu, process: u32) -> u32 {
    let f = Frame::new(0x108);
    import(cpu, GET_MODULE_FILE_NAME, &[0, f.0, 0x104]);
    let p = call_fast(cpu, STR_CHR_R, f.0, b'\\' as u32, &[]);
    if p != 0 {
        wb(p, 0);
    }
    cpu.call(rd(SYM_INITIALIZE), &[process, f.0, 1])
}

/// An address's module, symbol and line by dbghelp (0x15001ba0): the
/// module's file name into `module` (else "<unknown module>", bit 1), the
/// symbol into `symbol` and the displacement (else "<unknown symbol>" and
/// 0, bit 4), the line's file name into `file` (0x103) and its number
/// (else bit 2; none of the symbol: neither). Storm's locals as Storm has
/// them (`l`, 0x390 bytes).
fn sym_info(cpu: &mut dyn Cpu, file: u32, line_no: u32, addr: u32, module: u32, symbol: u32, disp: u32) -> u32 {
    let l = Frame::new(0x380);
    let l = l.0;
    let (d, line, mi, sym) = (l + 0xC, l + 0x14, l + 0x28, l + 0x264);
    wr(mi, 0x23C);
    let process = import(cpu, GET_CURRENT_PROCESS, &[]);
    let mut r = 0;
    if cpu.call(rd(SYM_MODULE_INFO), &[process, addr, mi]) != 0 {
        let b = base_name(cpu, mi + 0x3C);
        let s = crate::win::msvcr80::bytes(b).to_vec();
        unsafe { mem::write(module, &s) };
        wb(module + s.len() as u32, 0);
    } else {
        let s = unsafe { mem::slice(UNKNOWN_MODULE, 0x11) }.to_vec();
        unsafe { mem::write(module, &s) };
        r = 1;
    }
    wb(file, 0);
    wr(line_no, 0);
    unsafe { mem::write(sym, &[0u8; 0x118]) };
    wr(sym, 0x18);
    wr(sym + 4, addr);
    wr(sym + 0x10, 0x100);
    let process = import(cpu, GET_CURRENT_PROCESS, &[]);
    if cpu.call(rd(SYM_FROM_ADDR), &[process, addr, d, sym]) != 0 {
        let s = crate::win::msvcr80::bytes(sym + 0x14).to_vec();
        unsafe { mem::write(symbol, &s) };
        wb(symbol + s.len() as u32, 0);
        wr(disp, rd(d));
        unsafe { mem::write(line, &[0u8; 0x14]) };
        wr(line, 0x14);
        let process = import(cpu, GET_CURRENT_PROCESS, &[]);
        if cpu.call(rd(SYM_GET_LINE), &[process, addr, d, line]) != 0 {
            let b = base_name(cpu, rd(line + 0xC));
            import(cpu, STRNCPY, &[file, b, 0x103]);
            wb(file + 0x103, 0);
            wr(line_no, rd(line + 8));
        } else {
            r |= 2;
        }
    } else {
        let s = unsafe { mem::slice(UNKNOWN_SYMBOL, 0x11) }.to_vec();
        unsafe { mem::write(symbol, &s) };
        wr(disp, 0);
        r |= 4;
    }
    r
}

/// A frame of dbghelp's walk (0x15001dc0, `sf` its STACKFRAME): what
/// failed (flags' top bit), then the address, module, symbol+offset (the
/// four parameters with 0x40000), the file and line when known.
fn frame_line(cpu: &mut dyn Cpu, out: Out, flags: u32, sf: u32) {
    let l = Frame::new(0x234);
    let l = l.0;
    let (disp, line_no, module, file, symbol) = (l, l + 4, l + 0xC, l + 0x2C, l + 0x130);
    let pc = rd(sf);
    let r = sym_info(cpu, file, line_no, pc, module, symbol, disp);
    for (bit, fmt) in [(1, NO_MODULE_INFO), (2, NO_LINE), (4, NO_SYM)] {
        if r & bit != 0 {
            let e = import(cpu, GET_LAST_ERROR, &[]);
            if (flags as i32) < 0 {
                out.put(cpu, fmt, &[e]);
            }
        }
    }
    let known = byte(file) != 0;
    if flags & 0x4_0000 != 0 {
        let fmt = if known { FMT_FRAME_PARAMS_LINE } else { FMT_FRAME_PARAMS };
        out.put(cpu, fmt, &[pc, module, symbol, rd(disp), rd(sf + 0x34), rd(sf + 0x38), rd(sf + 0x3C), rd(sf + 0x40), file, rd(line_no)]);
    } else {
        let fmt = if known { FMT_FRAME_LINE } else { FMT_FRAME };
        out.put(cpu, fmt, &[pc, module, symbol, rd(disp), file, rd(line_no)]);
    }
}

/// SymEnumerateModules' callback (0x15001910): the module's name (or
/// "<unknown>", 0xff at most) and base into the list (a count, then
/// entries of 0x104: the name, the base at +0x100); on while under 0x100.
fn module_found(c: &mut Call) -> u64 {
    let (name, base, list) = (c.arg(0), c.arg(1), c.arg(2));
    let n = rd(list);
    let e = list + 4 + n * 0x104;
    wr(list, n + 1);
    let name = if name == 0 || byte(name) == 0 { UNKNOWN } else { name };
    import(c.cpu, STRNCPY, &[e, name, 0xFF]);
    wb(e + 0xFF, 0);
    wr(e + 0x100, base);
    (rd(list) < 0x100) as u64
}

/// qsort's compare of two modules by base (0x150018e0).
fn by_base(c: &mut Call) -> u64 {
    let (a, b) = (rd(c.arg(0) + 0x100), rd(c.arg(1) + 0x100));
    (if a > b { 1 } else if a < b { -1i32 as u32 } else { 0 }) as u64
}

/// SymEnumerateSymbols' callback (0x15001970, its context the writer and
/// what it's given): a symbol's line; on.
fn symbol_found(c: &mut Call) -> u64 {
    let (name, addr, size, user) = (c.arg(0), c.arg(1), c.arg(2), c.arg(3));
    let out = Out { writer: rd(user), ctx: rd(user + 4) };
    out.put(c.cpu, FMT_SYMBOL, &[addr, name, size, size]);
    1
}

/// SMem399's callback for a block (0x15002300): its line; what the
/// writer gave.
fn leak_found(c: &mut Call) -> u64 {
    let (user, b) = (c.arg(0), c.arg(1));
    let out = Out { writer: rd(user), ctx: rd(user + 4) };
    out.put(c.cpu, FMT_LEAK, &[rd(b + 0x10), rd(b + 0x14), b + 0x24, rd(b + 0x20)]) as u64
}

fn thunk(cpu: &mut dyn Cpu, cell: &'static OnceLock<u32>, pop: u16, f: fn(&mut Call) -> u64) -> u32 {
    *cell.get_or_init(|| cpu.thunk(pop, Arc::new(f)).expect("a callback of Storm's dumps"))
}

/// A module's line (0x150019a0): its range and image name by dbghelp, or
/// "??????????" and the name given; its symbols with 0x800000.
fn module_line(cpu: &mut dyn Cpu, out: Out, flags: u32, base: u32, name: u32) {
    let l = Frame::new(0x248);
    let l = l.0;
    let mi = l + 8;
    wr(mi, 0x23C);
    let process = import(cpu, GET_CURRENT_PROCESS, &[]);
    if cpu.call(rd(SYM_MODULE_INFO), &[process, base, mi]) != 0 && rd(mi + 8) != 0 {
        out.put(cpu, FMT_MODULE, &[base, base.wrapping_add(rd(mi + 8)), mi + 0x3C]);
    } else {
        out.put(cpu, FMT_MODULE_UNKNOWN, &[base, name]);
    }
    if flags & 0x80_0000 != 0 {
        out.put(cpu, EMPTY, &[]);
        out.put(cpu, DUMPING_SYMBOLS, &[]);
        static CB: OnceLock<u32> = OnceLock::new();
        let cb = thunk(cpu, &CB, 0x10, symbol_found);
        wr(l, out.writer);
        wr(l + 4, out.ctx);
        let process = import(cpu, GET_CURRENT_PROCESS, &[]);
        if cpu.call(rd(SYM_ENUM_SYMBOLS), &[process, base, cb, l]) == 0 {
            let e = import(cpu, GET_LAST_ERROR, &[]);
            out.put(cpu, NO_SYMBOLS, &[e]);
        }
        out.put(cpu, EMPTY, &[]);
    }
}

/// "Stack Trace (Using DBGHELP.DLL)" (0x150023a0): dbghelp loaded and
/// initialized (options | 0x14) or why not; with 0x20000 its StackWalk's
/// frames from `skip` on (each `frame_line`); with 0x400000 the modules
/// (by base); dbghelp's use given back.
fn symbols_trace(cpu: &mut dyn Cpu, out: Out, flags: u32, eip: u32, frame: u32, esp: u32, skip: u32) {
    section(cpu, out, TRACE_DBGHELP);
    let process = import(cpu, GET_CURRENT_PROCESS, &[]);
    'traced: {
        if !dbghelp_load(cpu) {
            let e = import(cpu, GET_LAST_ERROR, &[]);
            out.put(cpu, NO_DBGHELP, &[e]);
            break 'traced;
        }
        let o = cpu.call(rd(SYM_GET_OPTIONS), &[]);
        cpu.call(rd(SYM_SET_OPTIONS), &[o | 0x14]);
        if sym_initialize(cpu, process) == 0 {
            let e = import(cpu, GET_LAST_ERROR, &[]);
            out.put(cpu, NO_INIT, &[e]);
            break 'traced;
        }
        if flags & 0x2_0000 != 0 {
            let thread = import(cpu, GET_CURRENT_THREAD, &[]);
            let sf = Frame::new(0xA4);
            let sf = sf.0;
            for (at, v) in [(0, eip), (8, 3), (0x18, frame), (0x20, 3), (0x24, esp), (0x2C, 3)] {
                wr(sf + at, v);
            }
            for k in 0..100 {
                if cpu.call(rd(STACK_WALK_FN), &[0x14C, process, thread, sf, 0, 0, rd(SYM_FT_ACCESS), rd(SYM_MODULE_BASE), 0]) == 0 {
                    let e = import(cpu, GET_LAST_ERROR, &[]);
                    if (flags as i32) < 0 {
                        out.put(cpu, WALK_FALSE, &[e]);
                    }
                    break;
                }
                if rd(sf) == 0 {
                    if (flags as i32) < 0 {
                        out.put(cpu, WALK_ZERO, &[0]);
                    }
                } else if k >= skip {
                    frame_line(cpu, out, flags, sf);
                }
            }
        }
        if flags & 0x40_0000 == 0 {
            break 'traced;
        }
        out.put(cpu, EMPTY, &[]);
        section(cpu, out, LOADED_MODULES);
        let list = Frame::new(4 + 0x100 * 0x104);
        let list = list.0;
        static FOUND: OnceLock<u32> = OnceLock::new();
        static BY_BASE: OnceLock<u32> = OnceLock::new();
        let found = thunk(cpu, &FOUND, 0xC, module_found);
        let by = thunk(cpu, &BY_BASE, 0, by_base);
        let process = import(cpu, GET_CURRENT_PROCESS, &[]);
        let r = cpu.call(rd(SYM_ENUM_MODULES), &[process, found, list]);
        import(cpu, QSORT, &[list + 4, rd(list), 0x104, by]);
        for i in 0..rd(list) {
            let e = list + 4 + i * 0x104;
            module_line(cpu, out, flags, rd(e + 0x100), e);
        }
        if r == 0 {
            let e = import(cpu, GET_LAST_ERROR, &[]);
            out.put(cpu, NO_MODULES, &[e]);
        }
    }
    dbghelp_drop(cpu);
    out.put(cpu, EMPTY, &[]);
}

/// "Memory Dump" (0x15001830): 0x10 bytes of code at EIP (0x100000), 0x400
/// of the stack at ESP (0x200000, marked where ESP is).
fn memory_dump(cpu: &mut dyn Cpu, out: Out, flags: u32, eip: u32, esp: u32) {
    section(cpu, out, MEMORY_DUMP);
    if flags & 0x10_0000 != 0 {
        out.put(cpu, FMT_CODE, &[0x10, eip]);
        out.put(cpu, EMPTY, &[]);
        hex_dump(cpu, out, eip, 0x10, false);
        out.put(cpu, EMPTY, &[]);
        out.put(cpu, EMPTY, &[]);
    }
    if flags & 0x20_0000 != 0 {
        out.put(cpu, FMT_STACK, &[0x400, esp]);
        out.put(cpu, EMPTY, &[]);
        hex_dump(cpu, out, esp, 0x400, true);
        out.put(cpu, EMPTY, &[]);
        out.put(cpu, EMPTY, &[]);
    }
}

/// Storm's heap's blocks (0x15002330) when it tracks them (0x15055358):
/// SMem399's walk, a line a block, dashes after.
fn leaks(cpu: &mut dyn Cpu, out: Out) {
    if rd(LEAKS) == 0 {
        return;
    }
    static CB: OnceLock<u32> = OnceLock::new();
    let cb = thunk(cpu, &CB, 8, leak_found);
    let l = Frame::new(0x60);
    wr(l.0, out.writer);
    wr(l.0 + 4, out.ctx);
    cpu.call(SMEM_399, &[2, 0, cb, l.0]);
    unsafe { mem::write(l.0 + 8, &[b'-'; 0x4E]) };
    wb(l.0 + 8 + 0x4E, 0);
    out.put(cpu, FMT_S, &[l.0 + 8]);
}

/// The dumps (0x15002a20, one at a time): `flags` 0 or odd: the manual
/// trace, dbghelp's trace and modules, the stack in hex (0x6a0000), with
/// a context its registers and code too; 0x800000 brings 0x400000. From
/// the context's EIP, EBP, ESP (nothing skipped), else from `own` (the
/// caller's, `skip` as given: see the module's doc) without the
/// registers and the code. A long '-' line, the registers, the traces,
/// the memory, a long '-' line, the heap's blocks.
pub(super) fn dumps(cpu: &mut dyn Cpu, flags: u32, out: Out, skip: u32, context: u32, own: [u32; 3]) {
    if import(cpu, INTERLOCKED_INCREMENT, &[BUSY]) == 1 {
        let mut f = flags;
        if f == 0 || f & 1 != 0 {
            f |= 0x6A_0000;
            if context != 0 {
                f |= 0x11_0000;
            }
        }
        if f & 0x80_0000 != 0 {
            f |= 0x40_0000;
        }
        let (eip, ebp, esp, skip) = if context != 0 {
            (rd(context + 0xB8), rd(context + 0xB4), rd(context + 0xC4), 0)
        } else {
            f &= 0xFFEE_FFFF;
            (own[0], own[1], own[2], skip)
        };
        rule(cpu, out, b'-', true);
        if f & 0x1_0000 != 0 && context != 0 {
            registers(cpu, out, context);
        }
        if f & 0x8_0000 != 0 {
            manual_trace(cpu, out, eip, ebp, skip);
        }
        if f & 0x42_0000 != 0 {
            symbols_trace(cpu, out, f, eip, ebp, esp, skip);
        }
        if f & 0x30_0000 != 0 {
            memory_dump(cpu, out, f, eip, esp);
        }
        rule(cpu, out, b'-', true);
        leaks(cpu, out);
    }
    import(cpu, INTERLOCKED_DECREMENT, &[BUSY]);
}

/// The minidump's thread (0x15002cc0, its parameters: the file, the
/// exception's pointers, the thread, the result, the count of strings,
/// the strings): dbghelp loaded, MiniDumpWriteDump (0x40) with the
/// exception's information when there's one and the strings as user
/// streams 0x1000 on (16 at most, a null one left out); the result.
fn minidump_thread(c: &mut Call) -> u64 {
    let p = c.arg(0);
    let cpu = &mut *c.cpu;
    if !dbghelp_load(cpu) {
        wr(p + 0xC, 0);
        return 0;
    }
    let mut r = 0;
    if rd(MINIDUMP_WRITE) != 0 {
        let l = Frame::new(0xE0);
        let (info, exc, streams) = (l.0, l.0 + 8, l.0 + 0x14);
        let pointers = rd(p + 4);
        wr(exc, rd(p + 8));
        wr(exc + 4, pointers);
        wr(exc + 8, 0);
        let mut n = 0;
        for k in 0..rd(p + 0x10) {
            let s = rd(rd(p + 0x14) + 4 * k);
            if s != 0 && n < 0x10 {
                let e = streams + 12 * n;
                wr(e, 0x1000 + n);
                wr(e + 4, len(s) + 1);
                wr(e + 8, s);
                n += 1;
            }
        }
        wr(info, n);
        wr(info + 4, streams);
        let pid = import(cpu, GET_CURRENT_PROCESS_ID, &[]);
        let process = import(cpu, GET_CURRENT_PROCESS, &[]);
        r = cpu.call(rd(MINIDUMP_WRITE), &[process, pid, rd(p), 0x40, if pointers != 0 { exc } else { 0 }, info, 0]);
    }
    dbghelp_drop(cpu);
    wr(p + 0xC, r);
    0
}

/// The minidump (0x15002e10, one at a time): written by a thread of its
/// own (ours), waited for; its result.
pub(super) fn minidump(cpu: &mut dyn Cpu, file: u32, pointers: u32, count: u32, strings: u32) -> u32 {
    let mut r = 0;
    if import(cpu, INTERLOCKED_INCREMENT, &[BUSY]) == 1 {
        static START: OnceLock<u32> = OnceLock::new();
        let start = thunk(cpu, &START, 4, minidump_thread);
        let l = Frame::new(0x20);
        let (id, p) = (l.0, l.0 + 4);
        wr(p, file);
        wr(p + 4, pointers);
        wr(p + 8, import(cpu, GET_CURRENT_THREAD_ID, &[]));
        wr(p + 0x10, count);
        wr(p + 0x14, strings);
        let h = import(cpu, CREATE_THREAD, &[0, 0, start, p, 0, id]);
        if h != 0 {
            import(cpu, WAIT, &[h, u32::MAX]);
            import(cpu, CLOSE_HANDLE, &[h]);
            r = rd(p + 0xC);
        }
    }
    import(cpu, INTERLOCKED_DECREMENT, &[BUSY]);
    r
}

/// Whether a debugger is there (0x15014e20): KERNEL32's IsDebuggerPresent
/// when it has one.
pub(super) fn debugger(cpu: &mut dyn Cpu) -> u32 {
    let m = import(cpu, LOAD_LIBRARY, &[KERNEL32]);
    if m == 0 {
        return 0;
    }
    let f = import(cpu, GET_PROC_ADDRESS, &[m, IS_DEBUGGER_PRESENT]);
    let r = if f != 0 { cpu.call(f, &[]) } else { 0 };
    import(cpu, FREE_LIBRARY, &[m]);
    r
}

/// Storm's text `n` (0x15014cd0): its resource 0x5100 + n in its buffer,
/// else its own.
pub(super) fn text_of(cpu: &mut dyn Cpu, n: u32) -> u32 {
    if import(cpu, LOAD_STRING, &[rd(MODULE), n + 0x5100, TEXT, 0x100]) != 0 { TEXT } else { rd(TEXTS + 4 * n) }
}

/// A class's name out of a type descriptor's (0x15015a40: ".?AU" or such,
/// six characters at least, '?' or '@' after): into `out` (`size`) its
/// name without the underscores before the '?'/'@', then " (", the
/// descriptor's, ")"; 1, else 0.
pub(super) fn class_name(cpu: &mut dyn Cpu, out: u32, s: u32, size: u32) -> u32 {
    if cpu.call(STR_LEN, &[s]) < 6 || byte(s) != b'.' || byte(s + 3) != b'U' {
        return 0;
    }
    if import(cpu, STRPBRK, &[s + 4, CLASS_ENDS]) == 0 {
        return 0;
    }
    cpu.call(STR_COPY, &[out, s + 4, size]);
    let at = import(cpu, STRPBRK, &[out, CLASS_ENDS]);
    if at == 0 {
        return 0;
    }
    wb(at, 0);
    let mut p = at.wrapping_sub(1);
    while p >= out && byte(p) == b'_' {
        wb(p, 0);
        p = p.wrapping_sub(1);
    }
    cpu.call(STR_PACK, &[out, OPEN, size]);
    cpu.call(STR_PACK, &[out, s, size]);
    cpu.call(STR_PACK, &[out, CLOSE, size]);
    1
}

thread_local! {
    /// The check's: the calls noted, what the stand-ins answer.
    static NOTED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    static ANS: std::cell::RefCell<Answers> = std::cell::RefCell::new(Answers::default());
    static WALKED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// What the stand-ins answer in a case.
#[derive(Default, Clone, Debug)]
struct Answers {
    user: u32,
    computer: u32,
    last_error: u32,
    directory: u32,
    attributes: u32,
    created: u32,
    dbghelp: u32,
    missing: u32,
    kernel: u32,
    debugger_fn: u32,
    debugger: u32,
    string: u32,
    query: u32,
    base: u32,
    module_name: u32,
    initialized: u32,
    frames: Vec<u32>,
    module_info: u32,
    symbol: u32,
    line: u32,
    modules: Vec<(u32, u32)>,
    modules_ok: u32,
    symbols_ok: u32,
    minidump: u32,
    thread: u32,
    bad_from: u32,
}

fn note(s: String) {
    NOTED.with(|n| n.borrow_mut().push(s));
}

fn ans() -> Answers {
    ANS.with(|a| a.borrow().clone())
}

fn text(p: u32) -> String {
    if p == 0 { "(null)".into() } else { String::from_utf8_lossy(crate::win::msvcr80::bytes(p)).into_owned() }
}

fn put_str(at: u32, s: &str) {
    unsafe {
        mem::write(at, s.as_bytes());
        mem::write(at + s.len() as u32, &[0]);
    }
}

type Stand = Arc<dyn Fn(&mut Call) -> u64 + Send + Sync>;

/// The dumps' steps, Storm's (at their addresses) and ours, with the
/// system's calls stand-ins that note them (strings by their text, what's
/// written by its bytes) and answer as each case says, dbghelp.dll made
/// up of stand-ins too (its functions found or not, StackWalk's frames,
/// symbols, lines, modules, their symbols, the minidump's streams), the
/// minidump's thread run at once: the header (flags, the message, the
/// time), a path under Errors\ (the folder made or there or not, a time
/// or none), Error.txt (made or not, the more text's callback), the dumps
/// with a context (flags of every part, Storm's writer and a guest's,
/// busy), the return addresses of a context's frames, the minidump,
/// whether one can be made, a debugger, Storm's texts. What's returned,
/// the calls, what's written, Storm's globals the same.
pub(super) fn check(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let page = mem::map(0, 0x8000, false).map_err(|e| e.to_string())?;
    let mk = |cpu: &mut dyn Cpu, pop: u16, f: Stand| cpu.thunk(pop, f).map_err(|e| e.to_string());
    let bad = move |p: u32, n: u32| -> u32 {
        let a = ans();
        let in_page = p >= page && p.wrapping_add(n) <= page + a.bad_from;
        let storm = p >= 0x1500_0000 && p.wrapping_add(n) <= 0x1506_0000;
        (!(in_page || storm)) as u32
    };
    // dbghelp's made up.
    let mut dbg: Vec<(&str, u32)> = Vec::new();
    dbg.push(("StackWalk", mk(cpu, 36, Arc::new(move |c: &mut Call| {
        let sf = c.arg(3);
        note(format!("StackWalk {:x} {:x} {:x} pc {:x} frame {:x} stack {:x} {:x} {} {}", c.arg(0), c.arg(1), c.arg(2), rd(sf), rd(sf + 0x18), rd(sf + 0x24), rd(sf + 8), c.arg(6) != 0, c.arg(7) != 0));
        let k = WALKED.with(|w| w.get());
        WALKED.with(|w| w.set(k + 1));
        match ans().frames.get(k as usize) {
            Some(&pc) => {
                wr(sf, pc);
                for i in 0..4 {
                    wr(sf + 0x34 + 4 * i, pc ^ (i + 1));
                }
                1
            }
            None => 0,
        }
    }))?));
    dbg.push(("SymFunctionTableAccess", mk(cpu, 8, Arc::new(|_: &mut Call| 0))?));
    dbg.push(("SymGetLineFromAddr", mk(cpu, 16, Arc::new(move |c: &mut Call| {
        let line = c.arg(3);
        note(format!("SymGetLineFromAddr {:x} {:x} {:x}", c.arg(1), rd(line), rd(line + 8)));
        if ans().line == 0 {
            return 0;
        }
        put_str(page + 0x7000, if c.arg(1) & 1 == 0 { "D:\\src\\storm\\SErr.cpp" } else { "a.cpp" });
        wr(line + 0xC, page + 0x7000);
        wr(line + 8, c.arg(1) & 0xFFF);
        wr(c.arg(2), 7);
        1
    }))?));
    dbg.push(("SymGetModuleBase", mk(cpu, 8, Arc::new(|_: &mut Call| 0))?));
    dbg.push(("SymGetModuleInfo", mk(cpu, 12, Arc::new(move |c: &mut Call| {
        let mi = c.arg(2);
        note(format!("SymGetModuleInfo {:x} {:x}", c.arg(1), rd(mi)));
        let a = ans();
        if a.module_info == 0 {
            return 0;
        }
        wr(mi + 8, if a.module_info == 2 { 0 } else { 0x4_0000 + (c.arg(1) & 0xF000) });
        put_str(mi + 0x3C, if c.arg(1) & 0x100 == 0 { "C:\\Games\\WC3\\Game.dll" } else { "kernel32" });
        1
    }))?));
    dbg.push(("SymGetOptions", mk(cpu, 0, Arc::new(|_: &mut Call| {
        note("SymGetOptions".into());
        0x200
    }))?));
    dbg.push(("SymGetSymFromAddr", mk(cpu, 16, Arc::new(move |c: &mut Call| {
        let sym = c.arg(3);
        note(format!("SymGetSymFromAddr {:x} {:x} {:x} {:x}", c.arg(1), rd(sym), rd(sym + 4), rd(sym + 0x10)));
        if ans().symbol == 0 {
            return 0;
        }
        put_str(sym + 0x14, if c.arg(1) & 2 == 0 { "SErrDisplayError" } else { "?Thing@@YAXXZ" });
        wr(c.arg(2), c.arg(1) & 0xFF);
        1
    }))?));
    dbg.push(("SymInitialize", mk(cpu, 12, Arc::new(move |c: &mut Call| {
        note(format!("SymInitialize {:x} {:?} {:x}", c.arg(0), text(c.arg(1)), c.arg(2)));
        ans().initialized as u64
    }))?));
    dbg.push(("SymCleanup", mk(cpu, 4, Arc::new(|_: &mut Call| 1))?));
    dbg.push(("SymSetOptions", mk(cpu, 4, Arc::new(|c: &mut Call| {
        note(format!("SymSetOptions {:x}", c.arg(0)));
        0
    }))?));
    dbg.push(("SymEnumerateModules", mk(cpu, 12, Arc::new(move |c: &mut Call| {
        let (cb, user) = (c.arg(1), c.arg(2));
        note("SymEnumerateModules".into());
        let a = ans();
        for (k, (name, base)) in a.modules.iter().enumerate() {
            let p = match name {
                0 => 0,
                1 => {
                    put_str(page + 0x7100 + 0x20 * k as u32, "");
                    page + 0x7100 + 0x20 * k as u32
                }
                _ => {
                    put_str(page + 0x7100 + 0x20 * k as u32, &format!("mod{name}"));
                    page + 0x7100 + 0x20 * k as u32
                }
            };
            let r = c.cpu.call(cb, &[p, *base, user]);
            note(format!("module callback {r}"));
            if r == 0 {
                break;
            }
        }
        a.modules_ok as u64
    }))?));
    dbg.push(("SymEnumerateSymbols", mk(cpu, 16, Arc::new(move |c: &mut Call| {
        let (base, cb, user) = (c.arg(1), c.arg(2), c.arg(3));
        note(format!("SymEnumerateSymbols {base:x}"));
        for k in 0..2 {
            put_str(page + 0x7400, &format!("sym{k}"));
            let r = c.cpu.call(cb, &[page + 0x7400, base + 0x10 * k, 0x20 + k, user]);
            note(format!("symbol callback {r}"));
        }
        ans().symbols_ok as u64
    }))?));
    dbg.push(("MiniDumpWriteDump", mk(cpu, 28, Arc::new(|c: &mut Call| {
        let (exc, info) = (c.arg(4), c.arg(5));
        let e = if exc != 0 { format!("{:x} {:x} {:x}", rd(exc), rd(exc + 4), rd(exc + 8)) } else { "none".into() };
        let mut streams = Vec::new();
        for k in 0..rd(info) {
            let s = rd(info + 4) + 12 * k;
            streams.push(format!("{:x} {:x} {:?}", rd(s), rd(s + 4), text(rd(s + 8))));
        }
        note(format!("MiniDumpWriteDump {:x} {:x} {:x} {:x} [{e}] {streams:?} {:x}", c.arg(0), c.arg(1), c.arg(2), c.arg(3), c.arg(6)));
        ans().minidump as u64
    }))?));
    let names: Vec<(String, u32)> = dbg.iter().map(|(n, t)| (n.to_string(), *t)).collect();
    let is_debugger = mk(cpu, 0, Arc::new(|_: &mut Call| {
        note("IsDebuggerPresent".into());
        ans().debugger as u64
    }))?;
    let mut made: Vec<(u32, u16, Stand)> = Vec::new();
    made.push((GET_MODULE_FILE_NAME, 12, Arc::new(|c: &mut Call| {
        note(format!("GetModuleFileNameA {:x} {:x}", c.arg(0), c.arg(2)));
        let a = ans();
        if c.arg(0) != 0 && a.module_name == 0 {
            return 0;
        }
        let s = if c.arg(0) == 0 { "C:\\Games\\WC3\\war3.exe" } else { "C:\\Games\\WC3\\Storm.dll" };
        let s = if a.module_name == 2 && c.arg(0) == 0 { "war3.exe" } else { s };
        put_str(c.arg(1), s);
        s.len() as u64
    })));
    made.push((GET_USER_NAME, 8, Arc::new(|c: &mut Call| {
        note(format!("GetUserNameA {:x}", rd(c.arg(1))));
        if ans().user == 0 {
            return 0;
        }
        put_str(c.arg(0), "player");
        1
    })));
    made.push((GET_COMPUTER_NAME, 8, Arc::new(|c: &mut Call| {
        note(format!("GetComputerNameA {:x}", rd(c.arg(1))));
        if ans().computer == 0 {
            return 0;
        }
        put_str(c.arg(0), "DESKTOP-1");
        1
    })));
    made.push((GET_LAST_ERROR, 0, Arc::new(|_: &mut Call| ans().last_error as u64)));
    made.push((GET_CURRENT_PROCESS, 0, Arc::new(|_: &mut Call| 0xFFFF_FFFF)));
    made.push((GET_CURRENT_THREAD, 0, Arc::new(|_: &mut Call| 0xFFFF_FFFE)));
    made.push((GET_CURRENT_PROCESS_ID, 0, Arc::new(|_: &mut Call| 0x1234)));
    made.push((GET_CURRENT_THREAD_ID, 0, Arc::new(|_: &mut Call| 0x5678)));
    made.push((GET_MODULE_HANDLE, 4, Arc::new(|c: &mut Call| {
        note(format!("GetModuleHandleA {:x}", c.arg(0)));
        ans().base as u64
    })));
    made.push((VIRTUAL_QUERY, 12, Arc::new(move |c: &mut Call| {
        note(format!("VirtualQuery {:x} {:x}", c.arg(0), c.arg(2)));
        let a = ans();
        if a.query == 0 {
            return 0;
        }
        let base = if a.query == 2 { 0 } else if c.arg(0) >= 0x1500_0000 && c.arg(0) < 0x1506_0000 { 0x1500_0000 } else { page };
        wr(c.arg(1) + 4, base);
        0x1C
    })));
    made.push((LSTRCPYN, 12, Arc::new(|c: &mut Call| {
        let (d, s, n) = (c.arg(0), c.arg(1), c.arg(2));
        let b = crate::win::msvcr80::bytes(s);
        let k = b.len().min(n.saturating_sub(1) as usize);
        let v = b[..k].to_vec();
        unsafe {
            mem::write(d, &v);
            mem::write(d + k as u32, &[0]);
        }
        d as u64
    })));
    made.push((IS_BAD_READ_PTR, 8, Arc::new(move |c: &mut Call| bad(c.arg(0), c.arg(1)) as u64)));
    made.push((IS_BAD_WRITE_PTR, 8, Arc::new(move |c: &mut Call| bad(c.arg(0), c.arg(1)) as u64)));
    made.push((INTERLOCKED_INCREMENT, 4, Arc::new(|c: &mut Call| {
        let v = rd(c.arg(0)).wrapping_add(1);
        wr(c.arg(0), v);
        note(format!("InterlockedIncrement {:x} {v}", c.arg(0)));
        v as u64
    })));
    made.push((INTERLOCKED_DECREMENT, 4, Arc::new(|c: &mut Call| {
        let v = rd(c.arg(0)).wrapping_sub(1);
        wr(c.arg(0), v);
        note(format!("InterlockedDecrement {:x} {v}", c.arg(0)));
        v as u64
    })));
    made.push((GET_LOCAL_TIME, 4, Arc::new(|c: &mut Call| {
        note("GetLocalTime".into());
        unsafe { mem::write(c.arg(0), &[0xE2, 0x07, 12, 0, 6, 0, 19, 0, 0, 0, 37, 0, 5, 0, 0x2A, 0]) };
        0
    })));
    made.push((CREATE_FILE, 28, Arc::new(|c: &mut Call| {
        note(format!("CreateFileA {:?} {:x} {:x} {:x} {:x} {:x} {:x}", text(c.arg(0)), c.arg(1), c.arg(2), c.arg(3), c.arg(4), c.arg(5), c.arg(6)));
        ans().created as u64
    })));
    made.push((WRITE_FILE, 20, Arc::new(|c: &mut Call| {
        let b = unsafe { mem::slice(c.arg(1), c.arg(2).min(0x1000)) };
        note(format!("WriteFile {:x} {:?} {:x} {:x}", c.arg(0), String::from_utf8_lossy(b), c.arg(2), c.arg(4)));
        wr(c.arg(3), c.arg(2));
        1
    })));
    made.push((CLOSE_HANDLE, 4, Arc::new(|c: &mut Call| {
        note(format!("CloseHandle {:x}", c.arg(0)));
        1
    })));
    made.push((CREATE_DIRECTORY, 8, Arc::new(|c: &mut Call| {
        note(format!("CreateDirectoryA {:?} {:x}", text(c.arg(0)), c.arg(1)));
        ans().directory as u64
    })));
    made.push((GET_FILE_ATTRIBUTES, 4, Arc::new(|c: &mut Call| {
        note(format!("GetFileAttributesA {:?}", text(c.arg(0))));
        ans().attributes as u64
    })));
    made.push((LOAD_LIBRARY, 4, Arc::new(|c: &mut Call| {
        let n = text(c.arg(0));
        note(format!("LoadLibraryA {n:?}"));
        let a = ans();
        (if n == "dbghelp.dll" { a.dbghelp } else { a.kernel }) as u64
    })));
    made.push((GET_PROC_ADDRESS, 8, Arc::new(move |c: &mut Call| {
        let n = text(c.arg(1));
        note(format!("GetProcAddress {:x} {n:?}", c.arg(0)));
        let a = ans();
        if n == "IsDebuggerPresent" {
            return if a.debugger_fn != 0 { is_debugger as u64 } else { 0 };
        }
        match names.iter().position(|(m, _)| *m == n) {
            Some(k) if k as u32 + 1 != a.missing => names[k].1 as u64,
            _ => 0,
        }
    })));
    made.push((FREE_LIBRARY, 4, Arc::new(|c: &mut Call| {
        note(format!("FreeLibrary {:x}", c.arg(0)));
        1
    })));
    for (slot, name) in [(INITIALIZE_CS, "InitializeCriticalSection"), (ENTER, "EnterCriticalSection"), (LEAVE, "LeaveCriticalSection"), (DELETE_CS, "DeleteCriticalSection")] {
        made.push((slot, 4, Arc::new(move |c: &mut Call| {
            note(format!("{name} {:x}", c.arg(0)));
            0
        })));
    }
    made.push((CREATE_THREAD, 24, Arc::new(|c: &mut Call| {
        note(format!("CreateThread {:x} {:x} {:x}", c.arg(0), c.arg(1), c.arg(4)));
        if ans().thread == 0 {
            return 0;
        }
        let (start, param, id) = (c.arg(2), c.arg(3), c.arg(5));
        let r = c.cpu.call(start, &[param]);
        note(format!("thread {r:x}"));
        if id != 0 {
            wr(id, 0x99);
        }
        0x77
    })));
    made.push((WAIT, 8, Arc::new(|c: &mut Call| {
        note(format!("WaitForSingleObject {:x} {:x}", c.arg(0), c.arg(1)));
        0
    })));
    made.push((LOAD_STRING, 16, Arc::new(|c: &mut Call| {
        note(format!("LoadStringA {:x} {:x} {:x}", c.arg(0), c.arg(1), c.arg(3)));
        if ans().string == 0 {
            return 0;
        }
        put_str(c.arg(2), "a resource's text");
        17
    })));
    let mut slots = Vec::new();
    for (slot, pop, f) in made.drain(..) {
        let t = cpu.thunk(pop, f).map_err(|e| e.to_string())?;
        slots.push((slot, rd(slot)));
        wr(slot, t);
    }
    // A guest's writer: the line formatted, noted.
    let writer = mk(cpu, 0, Arc::new(|c: &mut Call| {
        let f = Frame::new(0x1000);
        let (fmt, va) = (c.arg(1), c.esp + 12);
        let n = import(c.cpu, VSNPRINTF, &[f.0, 0xFFF, fmt, va]);
        note(format!("writer {:x} {:?}", c.arg(0), text(f.0)));
        n as u64
    }))?;
    let more = mk(cpu, 0, Arc::new(|c: &mut Call| {
        note(format!("more {:x}", c.arg(1)));
        put_str(c.arg(0), if c.arg(1) & 1 == 0 { "more\nlines\r\n" } else { "" });
        0
    }))?;
    // Storm's globals the steps read and write, kept.
    let kept_dbg = unsafe { mem::slice(DBG_LOCK, 0x60) }.to_vec();
    let kept_title = unsafe { mem::slice(MORE_TEXT, 0x188) }.to_vec();
    let kept_text = unsafe { mem::slice(TEXT, 0x100) }.to_vec();
    let kept_leaks = rd(LEAKS);
    let mut fl = super::softfloat::Floats(0x5EED_D0D5_0000_0001);
    let n = 2000;
    let mut r = Ok(n);
    for t in 0..n {
        let kind = t % 9;
        let b = |fl: &mut super::softfloat::Floats, k: u32| (fl.bits() % k == 0) as u32;
        let a = Answers {
            user: 1 - b(&mut fl, 4),
            computer: 1 - b(&mut fl, 4),
            last_error: [0xB7, 5, 2, 126][fl.bits() as usize % 4],
            directory: b(&mut fl, 2),
            attributes: [u32::MAX, 0x10, 0x20][fl.bits() as usize % 3],
            created: if fl.bits() % 4 == 0 { u32::MAX } else { 0x100 + fl.bits() % 0x100 },
            dbghelp: if fl.bits() % 4 == 0 { 0 } else { 0xDB00_0000 },
            missing: if fl.bits() % 3 == 0 { 1 + fl.bits() % 13 } else { 0 },
            kernel: if fl.bits() % 5 == 0 { 0 } else { 0x7C80_0000 },
            debugger_fn: 1 - b(&mut fl, 5),
            debugger: b(&mut fl, 2),
            string: b(&mut fl, 2),
            query: fl.bits() % 3,
            base: [0, 0x1500_0000, page][fl.bits() as usize % 3],
            module_name: fl.bits() % 3,
            initialized: 1 - b(&mut fl, 4),
            frames: (0..fl.bits() % 6).map(|_| if fl.bits() % 5 == 0 { 0 } else { 0x1500_1000 + fl.bits() % 0x3_0000 }).collect(),
            module_info: fl.bits() % 3,
            symbol: 1 - b(&mut fl, 3),
            line: b(&mut fl, 2),
            modules: (0..fl.bits() % 4).map(|_| (fl.bits() % 4, 0x1000_0000 + (fl.bits() % 0x100) * 0x1_0000)).collect(),
            modules_ok: 1 - b(&mut fl, 4),
            symbols_ok: 1 - b(&mut fl, 3),
            minidump: b(&mut fl, 2),
            thread: 1 - b(&mut fl, 5),
            bad_from: [0x8000, 0x3000, 0x2F00, 0x1080][fl.bits() as usize % 4],
        };
        let flags = match fl.bits() % 4 {
            0 => 0,
            1 => 1,
            _ => fl.bits() & 0xFFFF_003F | [0, 0x80_0000, 0x8000_0000, 0x4_0000][fl.bits() as usize % 4],
        };
        let guest = fl.bits() % 3 == 0;
        let busy = (fl.bits() % 10 == 0) as u32;
        let refs = [0, 0, 1, 2][fl.bits() as usize % 4];
        let module = if refs != 0 && fl.bits() % 2 == 0 { 0xDB00_0000 } else { 0 };
        let more_set = fl.bits() % 3 == 0;
        let timed = fl.bits() % 2 == 0;
        let named = fl.bits() % 3;
        let skip = fl.bits() % 4;
        let leaks = (fl.bits() % 20 == 0) as u32;
        let count = fl.bits() % 4;
        let strings_null = fl.bits() % 3;
        let tn = fl.bits() % 0x10;
        let run = |cpu: &mut dyn Cpu, ours: bool| -> (u32, Vec<String>, Vec<u8>, Vec<u8>) {
            ANS.with(|x| *x.borrow_mut() = a.clone());
            NOTED.with(|x| x.borrow_mut().clear());
            WALKED.with(|w| w.set(0));
            unsafe { mem::write(page, &vec![0u8; 0x8000]) };
            unsafe { mem::write(DBG_LOCK, &[0u8; 0x60]) };
            wr(DBG, module);
            wr(DBG + 4, refs);
            if module != 0 {
                for (k, (_, t)) in dbg.iter().enumerate() {
                    wr(DBG + 8 + 4 * k as u32, *t);
                }
            }
            wr(BUSY, busy);
            put_str(TITLE, "Storm's log title");
            wr(MORE_TEXT, if more_set { more } else { 0 });
            wr(LEAKS, leaks);
            // The page: the message, the time, the context, its frames
            // (a chain in the page, then one leaving it), the out place.
            let (msg, time, ctx, out, strings) = (page, page + 0x100, page + 0x1000, page + 0x4000, page + 0x6000);
            put_str(msg, ["", "first\nsecond", "a line\r\nand more\n", "x"][(tn % 4) as usize]);
            unsafe { mem::write(time, &[0xEA, 0x07, 3, 0, 1, 0, 9, 0, (tn * 2) as u8, 0, 5, 0, 59, 0, 7, 0]) };
            for k in 0..8u32 {
                let f = page + 0x2000 + 0x40 * k;
                wr(f, if k == 7 { 0x4000_0000 } else if k == 5 && tn == 3 { f } else { f + 0x40 });
                wr(f + 4, 0x1500_2000 + 0x111 * k);
            }
            for i in 0..0x33 {
                wr(ctx + 4 * i, 0x1111_1111u32.wrapping_mul(i + 1));
            }
            wr(ctx + 0xB8, if tn & 1 == 0 { 0x1500_1234 } else { page + 0x1F8 + tn });
            wr(ctx + 0xB4, page + 0x2000);
            wr(ctx + 0xC4, page + 0x2800 + tn);
            for k in 0..count {
                if strings_null != 1 || k != 1 {
                    put_str(strings + 0x100 + 0x40 * k, &format!("stream {k}"));
                    wr(strings + 4 * k, strings + 0x100 + 0x40 * k);
                }
            }
            let name = [0, 0x1504_3590, 0x1504_3598][named as usize];
            let tm = if timed { time } else { 0 };
            let w = if guest { writer } else { WRITER };
            let r = match (kind, ours) {
                (0, false) => {
                    call_fast(cpu, 0x1500_28F0, flags, w, &[0x300, if tn % 5 == 0 { 0 } else { msg }, tm]);
                    0
                }
                (0, true) => {
                    header(cpu, flags, Out { writer: w, ctx: 0x300 }, if tn % 5 == 0 { 0 } else { msg }, tm);
                    0
                }
                (1, false) => {
                    crate::hook::call_regs(cpu, 0x1501_4FD0, crate::hook::Regs32 { esi: out, edi: tm, ..Default::default() }, &[name, TXT, [0x104, 0x20, 0x10][(tn % 3) as usize]]);
                    0
                }
                (1, true) => {
                    errors_path(cpu, out, tm, name, TXT, [0x104, 0x20, 0x10][(tn % 3) as usize]);
                    0
                }
                (2, false) => call_fast(cpu, 0x1501_5120, name, tm, &[msg]),
                (2, true) => error_txt(cpu, name, tm, msg),
                (3, false) | (4, false) => {
                    call_fast(cpu, 0x1500_2A20, flags, w, &[0x300, skip, ctx]);
                    0
                }
                (3, true) | (4, true) => {
                    dumps(cpu, flags, Out { writer: w, ctx: 0x300 }, skip, ctx, [0; 3]);
                    0
                }
                (5, false) => call_fast(cpu, 0x1500_2BB0, skip, ctx, &[if tn == 9 { 0 } else { out }, [8, 3, 1, 0][(tn % 4) as usize]]),
                (5, true) => stack_walk(cpu, skip, ctx, if tn == 9 { 0 } else { out }, [8, 3, 1, 0][(tn % 4) as usize], [0; 3]),
                (6, false) => call_fast(cpu, 0x1500_2E10, 0x55, if tn & 1 == 0 { 0 } else { ctx }, &[count, strings]),
                (6, true) => minidump(cpu, 0x55, if tn & 1 == 0 { 0 } else { ctx }, count, strings),
                (7, false) => cpu.call(0x1500_2EA0, &[]),
                (7, true) => dbghelp_release(cpu) as u32,
                (_, false) => cpu.call(0x1501_4E20, &[]) ^ crate::hook::call_regs(cpu, 0x1501_4CD0, crate::hook::Regs32 { esi: tn % 0xE, ..Default::default() }, &[]),
                (_, true) => debugger(cpu) ^ text_of(cpu, tn % 0xE),
            };
            let noted = NOTED.with(|x| std::mem::take(&mut *x.borrow_mut()));
            let mut g = unsafe { mem::slice(DBG_LOCK, 0x60) }.to_vec();
            g.extend_from_slice(unsafe { mem::slice(LAST_PATH, 0x104) });
            g.extend_from_slice(unsafe { mem::slice(TEXT, 0x100) });
            let o = unsafe { mem::slice(out, 0x110) }.to_vec();
            (r, noted, g, o)
        };
        let theirs = run(cpu, false);
        let ours = run(cpu, true);
        if theirs != ours {
            let at = theirs.1.iter().zip(&ours.1).position(|(x, y)| x != y).unwrap_or(theirs.1.len().min(ours.1.len()));
            let show = |v: &(u32, Vec<String>, Vec<u8>, Vec<u8>)| {
                format!("{:#x}, {} calls, at the first difference {:?}, out {:?}", v.0, v.1.len(), v.1.get(at).map(|s| s.chars().take(400).collect::<String>()), String::from_utf8_lossy(&v.3[..v.3.iter().position(|&c| c == 0).unwrap_or(0x40)]))
            };
            let gd = theirs.2.iter().zip(&ours.2).position(|(x, y)| x != y);
            r = Err(format!("dumps case {t} (kind {kind}, flags {flags:#x}, guest {guest}, busy {busy}, refs {refs}, module {module:#x}, skip {skip}, tn {tn}, {a:?}): globals differ at {gd:?}; Storm's {}; ours {}", show(&theirs), show(&ours)));
            break;
        }
    }
    unsafe {
        mem::write(DBG_LOCK, &kept_dbg);
        mem::write(MORE_TEXT, &kept_title);
        mem::write(TEXT, &kept_text);
    }
    wr(LEAKS, kept_leaks);
    for (slot, v) in slots {
        wr(slot, v);
    }
    mem::unmap(page);
    r
}
