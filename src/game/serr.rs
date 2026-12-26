//! Storm's SErr.cpp in Rust: SErrGetErrorStr (#462), SErrGetLastError
//! (#463), SErrIsDisplayingError (#563), SErrDisplayError (#461; its
//! report and dumps in `sdump`), SErrRegisterHandler (#469),
//! SErrUnregisterHandler (#470), SErrSetLastError (#465),
//! SErrSetLogTitleString (#565), SErrCatchUnhandledExceptions (#567) with
//! Storm's filter (0x15016880), Storm460, Storm471, Storm568,
//! StormGetInstance (#302), SMsgSetDefaultWindow (#517).
//!
//! An error's text by the system's FormatMessageA: from the module of its
//! facility (code >> 16 & 0xfff) when one is registered for it (Storm's
//! list at 0x1504bffc: { u16 facility, module, next }; Storm's own
//! 0x510, 0x876, 0x878, registered the first time), else the system's.
//! Storm's lock (its critical section, made at the first use as Storm
//! makes it), the system's calls through Storm's imports.

use crate::cpu::{Call, Cpu};
use crate::mem;
use std::sync::Arc;

/// Once: a counter from -1 (InterlockedIncrement to 0 makes the locks).
const ONCE: u32 = 0x1504_95B0;
const LOCK: u32 = 0x1504_BFD8;
const LOCK2: u32 = 0x1504_BFBC;
/// The facilities' list, and whether Storm's are registered.
const LIST: u32 = 0x1504_BFFC;
const REGISTERED: u32 = 0x1504_C000;
/// Storm's module (its instance).
pub(super) const MODULE: u32 = 0x1505_8E34;
const ERROR: u32 = 0x1504_C008;

const INTERLOCKED_INCREMENT: u32 = 0x1504_1130;
const INTERLOCKED_DECREMENT: u32 = 0x1504_1128;
const INITIALIZE_CS: u32 = 0x1504_10FC;
const ENTER: u32 = 0x1504_10F8;
const LEAVE: u32 = 0x1504_10E8;
const GET_PROCESS_HEAP: u32 = 0x1504_1188;
const HEAP_ALLOC: u32 = 0x1504_1184;
const FORMAT_MESSAGE: u32 = 0x1504_1194;
const SET_LAST_ERROR: u32 = 0x1504_119C;

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write(at, &v.to_le_bytes()) }
}

fn import(cpu: &mut dyn Cpu, slot: u32, args: &[u32]) -> u32 {
    let f = rd(slot);
    cpu.call(f, args)
}

/// A facility's module put at the list's end (0x15014d00): Storm's.
fn register(cpu: &mut dyn Cpu, facility: u16) {
    let mut at = LIST;
    while rd(at) != 0 {
        at = rd(at) + 8;
    }
    let heap = import(cpu, GET_PROCESS_HEAP, &[]);
    let node = import(cpu, HEAP_ALLOC, &[heap, 4, 0xC]);
    wr(at, node);
    unsafe { mem::write(node, &facility.to_le_bytes()) };
    wr(rd(at) + 4, rd(MODULE));
    wr(rd(at) + 8, 0);
}

/// `SErrGetErrorStr(code, buffer, size)`: the text into the buffer (its
/// first byte 0 before), FormatMessageA's result as 1 or 0; no buffer or
/// size, Storm's error 0x57 and 0.
pub fn error_str(cpu: &mut dyn Cpu, code: u32, buffer: u32, size: u32) -> u32 {
    if buffer == 0 || size == 0 {
        wr(ERROR, 0x57);
        import(cpu, SET_LAST_ERROR, &[0x57]);
        return 0;
    }
    if import(cpu, INTERLOCKED_INCREMENT, &[ONCE]) == 0 {
        import(cpu, INITIALIZE_CS, &[LOCK]);
        import(cpu, INITIALIZE_CS, &[LOCK2]);
    } else {
        import(cpu, INTERLOCKED_DECREMENT, &[ONCE]);
    }
    import(cpu, ENTER, &[LOCK]);
    if rd(REGISTERED) == 0 {
        wr(REGISTERED, 1);
        for f in [0x510, 0x876, 0x878] {
            register(cpu, f);
        }
    }
    let facility = (code >> 16 & 0xFFF) as u16;
    let mut node = rd(LIST);
    let mut module = 0;
    while node != 0 {
        if unsafe { mem::slice(node, 2) } == facility.to_le_bytes() {
            module = rd(node + 4);
            break;
        }
        node = rd(node + 8);
    }
    import(cpu, LEAVE, &[LOCK]);
    unsafe { mem::write(buffer, &[0]) };
    let flags = if module != 0 { 0x800 } else { 0x1000 };
    (import(cpu, FORMAT_MESSAGE, &[flags, module, code, 0x400, buffer, size, 0]) != 0) as u32
}

fn get_error_str(c: &mut Call) -> u64 {
    let (code, buffer, size) = (c.arg(0), c.arg(1), c.arg(2));
    error_str(c.cpu, code, buffer, size) as u64
}

thread_local! {
    static SEEN: std::cell::RefCell<Vec<Vec<u32>>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Storm's and ours with the system's calls stand-ins that note them
/// (InterlockedIncrement and Decrement on the counter, HeapAlloc giving
/// places in a page, FormatMessageA giving 0 or not), from the same
/// state: the counter, registered or not, a list made up in the page
/// (facilities met or not), codes of those facilities and others, no
/// buffer, no size. What's returned, the calls, the page, Storm's globals
/// and error the same.
fn check(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(GET_ERROR_STR.name).ok_or("no original")?;
    let page = mem::map(0, 0x2000, false).map_err(|e| e.to_string())?;
    let note = |v: Vec<u32>| SEEN.with(|s| s.borrow_mut().push(v));
    let next = Arc::new(std::sync::atomic::AtomicU32::new(0));
    let n2 = next.clone();
    let mk = |cpu: &mut dyn Cpu, pop: u16, f: Arc<dyn Fn(&mut Call) -> u64 + Send + Sync>| cpu.thunk(pop, f).map_err(|e| e.to_string());
    let stands = [
        (INTERLOCKED_INCREMENT, mk(cpu, 4, Arc::new(move |c: &mut Call| {
            let v = rd(c.arg(0)).wrapping_add(1);
            wr(c.arg(0), v);
            note(vec![0, c.arg(0)]);
            v as u64
        }))?),
        (INTERLOCKED_DECREMENT, mk(cpu, 4, Arc::new(move |c: &mut Call| {
            let v = rd(c.arg(0)).wrapping_sub(1);
            wr(c.arg(0), v);
            note(vec![1, c.arg(0)]);
            v as u64
        }))?),
        (INITIALIZE_CS, mk(cpu, 4, Arc::new(move |c: &mut Call| {
            note(vec![2, c.arg(0)]);
            0
        }))?),
        (ENTER, mk(cpu, 4, Arc::new(move |c: &mut Call| {
            note(vec![3, c.arg(0)]);
            0
        }))?),
        (LEAVE, mk(cpu, 4, Arc::new(move |c: &mut Call| {
            note(vec![4, c.arg(0)]);
            0
        }))?),
        (GET_PROCESS_HEAP, mk(cpu, 0, Arc::new(move |_c: &mut Call| {
            note(vec![5]);
            0x5150
        }))?),
        (HEAP_ALLOC, mk(cpu, 12, Arc::new(move |c: &mut Call| {
            note(vec![6, c.arg(0), c.arg(1), c.arg(2)]);
            (page + 0x1000 + 0x10 * n2.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) as u64
        }))?),
        (FORMAT_MESSAGE, mk(cpu, 28, Arc::new(move |c: &mut Call| {
            let a: Vec<u32> = (0..7).map(|i| c.arg(i)).collect();
            note([vec![7], a.clone()].concat());
            (a[2] % 3 != 0) as u64 * 17
        }))?),
        (SET_LAST_ERROR, mk(cpu, 4, Arc::new(move |c: &mut Call| {
            note(vec![8, c.arg(0)]);
            0
        }))?),
    ];
    let kept_slots: Vec<u32> = stands.iter().map(|&(s, _)| rd(s)).collect();
    for &(s, t) in &stands {
        wr(s, t);
    }
    let globals = [ONCE, REGISTERED, LIST, ERROR];
    let kept: Vec<u32> = globals.iter().map(|&g| rd(g)).collect();
    let mut fl = super::softfloat::Floats(0x5EED_0462_0000_0001);
    let n = 20_000;
    let mut r = Ok(n);
    for i in 0..n {
        unsafe { mem::write(page, &[0xAA; 0x2000]) };
        // A list of up to 5 nodes in the page, facilities from a few.
        let facilities = [0x510u16, 0x876, 0x878, 0, 7, 0xFFF];
        let len = fl.bits() % 6;
        let mut head = 0;
        for k in (0..len).rev() {
            let node = page + 0x100 + 0x10 * k;
            unsafe { mem::write(node, &facilities[fl.bits() as usize % 6].to_le_bytes()) };
            wr(node + 4, if fl.bits() % 4 == 0 { 0 } else { 0x0600_0000 + fl.bits() % 0x100 });
            wr(node + 8, head);
            head = node;
        }
        let state = [[u32::MAX, 0, 5][fl.bits() as usize % 3], fl.bits() % 2, head, 0xDEAD];
        let code = match fl.bits() % 3 {
            0 => (facilities[fl.bits() as usize % 6] as u32) << 16 | fl.bits() % 0x100 | (fl.bits() % 2) << 31,
            1 => fl.bits() % 0x2000,
            _ => fl.bits(),
        };
        let buffer = if fl.bits() % 10 == 0 { 0 } else { page + 0x800 };
        let size = if fl.bits() % 10 == 0 { 0 } else { fl.bits() % 0x400 };
        // Each from the same page (the list in it) and globals.
        let before: Vec<u8> = unsafe { mem::slice(page, 0x2000) }.to_vec();
        let run = |cpu: &mut dyn Cpu, ours: bool| {
            unsafe { mem::write(page, &before) };
            for (&g, &v) in globals.iter().zip(&state) {
                wr(g, v);
            }
            next.store(0, std::sync::atomic::Ordering::Relaxed);
            let e = if ours { error_str(cpu, code, buffer, size) } else { cpu.call(original, &[code, buffer, size]) };
            let after = (e, globals.iter().map(|&g| rd(g)).collect::<Vec<u32>>(), SEEN.with(|s| std::mem::take(&mut *s.borrow_mut())));
            (after, unsafe { mem::slice(page, 0x2000) }.to_vec())
        };
        let (theirs, t_list) = run(cpu, false);
        let (ours, o_list) = run(cpu, true);
        if theirs != ours || t_list != o_list {
            let at = t_list.iter().zip(&o_list).position(|(x, y)| x != y);
            r = Err(format!("case {i}: SErrGetErrorStr({code:#x}, {buffer:#x}, {size:#x}) from {state:x?}: Storm's {} {:x?} {:x?}, ours {} {:x?} {:x?}; the page differs at {at:x?}", theirs.0, theirs.1, theirs.2, ours.0, ours.1, ours.2));
            break;
        }
    }
    for (&(s, _), &v) in stands.iter().zip(&kept_slots) {
        wr(s, v);
    }
    for (&g, &v) in globals.iter().zip(&kept) {
        wr(g, v);
    }
    mem::unmap(page);
    r
}

pub const GET_ERROR_STR: super::Replacement = super::Replacement {
    eax: false,
    name: "SErrGetErrorStr",
    at: 0x1501_5AF0,
    starts: &[0x53, 0x8B, 0x5C, 0x24, 0x0C, 0x55],
    pop: 12,
    handler: get_error_str,
    check: Some(check),
};

/// `SErrGetLastError()` (#463, 0x15015610): Storm's last error (what
/// SErrSetLastError stored, not the system's).
fn get_last_error(_c: &mut Call) -> u64 {
    rd(ERROR) as u64
}

/// Storm's and ours on errors stored there: anything.
fn check_last_error(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(GET_LAST_ERROR.name).ok_or("no original")?;
    let kept = rd(ERROR);
    let mut fl = super::softfloat::Floats(0x5EED_0463_0000_0001);
    let n = 1000;
    let mut r = Ok(n);
    for _ in 0..n {
        let e = if fl.bits() % 4 == 0 { fl.bits() % 0x100 } else { fl.bits() };
        wr(ERROR, e);
        let theirs = cpu.call(original, &[]);
        let ours = rd(ERROR);
        if theirs != ours {
            r = Err(format!("SErrGetLastError with {e:#x}: Storm's {theirs:#x}, ours {ours:#x}"));
            break;
        }
    }
    wr(ERROR, kept);
    r
}

/// Whether Storm's error is being shown (SErrDisplayError's, 0x1504bfd4).
const DISPLAYING: u32 = 0x1504_BFD4;

/// `SErrIsDisplayingError()` (#563, 0x15015620): its word.
fn is_displaying(_c: &mut Call) -> u64 {
    rd(DISPLAYING) as u64
}

/// SErrIsDisplayingError's: 1000 words made up (put back after).
fn check_displaying(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(IS_DISPLAYING.name).ok_or("no original")?;
    let kept = rd(DISPLAYING);
    let mut fl = super::softfloat::Floats(0x5EED_0563_0000_0001);
    let n = 1000;
    let mut r = Ok(n);
    for _ in 0..n {
        let v = if fl.bits() % 2 == 0 { fl.bits() % 2 } else { fl.bits() };
        wr(DISPLAYING, v);
        let theirs = cpu.call(original, &[]);
        let ours = rd(DISPLAYING);
        if theirs != ours {
            r = Err(format!("SErrIsDisplayingError with {v:#x}: Storm's {theirs:#x}, ours {ours:#x}"));
            break;
        }
    }
    wr(DISPLAYING, kept);
    r
}

pub const IS_DISPLAYING: super::Replacement = super::Replacement {
    eax: false,
    name: "SErrIsDisplayingError",
    at: 0x1501_5620,
    starts: &[0xA1, 0xD4, 0xBF, 0x04, 0x15, 0xC3],
    pop: 0,
    handler: is_displaying,
    check: Some(check_displaying),
};

pub const GET_LAST_ERROR: super::Replacement = super::Replacement {
    eax: false,
    name: "SErrGetLastError",
    at: 0x1501_5610,
    starts: &[0xA1, 0x08, 0xC0, 0x04, 0x15, 0xC3],
    pop: 0,
    handler: get_last_error,
    check: Some(check_last_error),
};

/// Storm is ending (SErrDisplayError's, before TerminateProcess): no more
/// errors shown.
const ENDING: u32 = 0x1504_C004;
/// Storm's empty string.
const NO_TEXT: u32 = 0x1504_15FF;
/// LoadStringA's buffer for Storm's texts.
const TEXT: u32 = 0x1504_C1A0;
/// No dumps when set; the exception's record (SErrReportResourceLeak's ...
/// the handler's: { record*, context* }), taken; the build's word; no
/// minidump when set.
const NO_DUMPS: u32 = 0x1505_7710;
const EXCEPTION: u32 = 0x1504_BFB8;
const BUILD: u32 = 0x1504_C198;
const NO_MINIDUMP: u32 = 0x1504_C194;
/// The error handlers' list: { _, next, handler(code, text, file, line, description) }.
const HANDLERS: u32 = 0x1504_95BC;

const GET_ERROR_STR_AT: u32 = 0x1501_5AF0;
const STR_COPY: u32 = 0x1503_3CE0;
const STR_CHR_R: u32 = 0x1503_3C30;
const STR_PRINTF: u32 = 0x1503_4150;
const DEFAULT_WINDOW: u32 = 0x1502_6410;
const DEFAULT_WINDOW_IS: u32 = 0x1505_73A0;
/// Storm's steps of the dumps (ours in `sdump`; these where
/// check_display puts its stand-ins): dbghelp loaded, the stack's return
/// addresses, a path under Errors\, Error.txt written, its dumps,
/// dbghelp let go (whether a minidump can be made), the minidump, dbghelp
/// let go, a debugger there, the break into it.
const DBGHELP_LOAD: u32 = 0x1500_2890;
const STACK_WALK: u32 = 0x1500_2BB0;
const ERRORS_PATH: u32 = 0x1501_4FD0;
const ERROR_TXT: u32 = 0x1501_5120;
const DUMPS: u32 = 0x1500_2A20;
const DBGHELP_RELEASE: u32 = 0x1500_2EA0;
const MINIDUMP: u32 = 0x1500_2E10;
const DBGHELP_FREE: u32 = 0x1500_28A0;
const DEBUGGER: u32 = 0x1501_4E20;
const BREAK: u32 = 0x1501_4D50;

const GET_MODULE_FILE_NAME: u32 = 0x1504_1104;
const FIND_FIRST_FILE: u32 = 0x1504_1160;
const FIND_CLOSE: u32 = 0x1504_1164;
const OUTPUT_DEBUG_STRING: u32 = 0x1504_11B8;
const LOAD_STRING: u32 = 0x1504_13EC;
const GET_LOCAL_TIME: u32 = 0x1504_112C;
const CREATE_FILE: u32 = 0x1504_114C;
const SET_FILE_POINTER: u32 = 0x1504_11B4;
const WRITE_FILE: u32 = 0x1504_1148;
const CLOSE_HANDLE: u32 = 0x1504_1138;
const IS_WINDOW: u32 = 0x1504_13C0;
const IS_WINDOW_VISIBLE: u32 = 0x1504_13C8;
const MESSAGE_BOX: u32 = 0x1504_1354;
const GET_VERSION: u32 = 0x1504_11B0;
const GET_CURRENT_PROCESS: u32 = 0x1504_1110;
const GET_EXIT_CODE_PROCESS: u32 = 0x1504_11AC;
const TERMINATE_PROCESS: u32 = 0x1504_11A8;

fn text_of(cpu: &mut dyn Cpu, n: u32) -> u32 {
    super::sdump::text_of(cpu, n)
}

thread_local! {
    /// check_display's: Storm's steps of SErrDisplayError called at their
    /// addresses (where its stand-ins are), for both sides.
    static STOOD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn stood() -> bool {
    STOOD.with(|s| s.get())
}

/// The lock `cs` entered (0x15014db0), the two made the first time.
fn enter_made(cpu: &mut dyn Cpu, cs: u32) {
    if import(cpu, INTERLOCKED_INCREMENT, &[ONCE]) == 0 {
        import(cpu, INITIALIZE_CS, &[LOCK]);
        import(cpu, INITIALIZE_CS, &[LOCK2]);
    } else {
        import(cpu, INTERLOCKED_DECREMENT, &[ONCE]);
    }
    import(cpu, ENTER, &[cs]);
}

/// Storm's resource `id` into its buffer, else `own`'s text.
fn resource(cpu: &mut dyn Cpu, id: u32, own: u32) -> u32 {
    let instance = rd(MODULE);
    if import(cpu, LOAD_STRING, &[instance, id, TEXT, 0x100]) != 0 { TEXT } else { rd(own) }
}

fn len(p: u32) -> u32 {
    crate::win::msvcr80::bytes(p).len() as u32
}

/// `SErrDisplayError(code, file, line, description, recoverable,
/// exit code)` (#461, 0x15015e40): Storm's fatal error. None while it's
/// ending or showing one (0). Else: the logs flushed; the program's name
/// (its file's, without its extension); the error's text (Storm's text 0
/// of none); a class's name for a file at lines -2 and -3; "file(line) :
/// error n: text" to the debugger; the message (texts 1, 2, then by the
/// line: 4 function, 5 object, 6 handle, 0xb file, 0xe exception for -1
/// to -5, else 3 file and line; 7 expression for 0x85100000 else 8; then
/// 9-0xd by a debugger there and recoverable). Dumps unless 0x15057710:
/// the exception's record taken, a summary of 0x30 bytes appended to
/// Errors\CrashSummaries.bin, Crash/Error.txt with its dumps, a minidump
/// when dbghelp can and 0x1504c194 isn't set. Under the lock: the
/// handlers in turn (one returning 0 answers as the default button),
/// else the message box (the default window when it's there and
/// visible). Break (a debugger): Storm's break, 1; keep running: 1; else
/// ending, the process terminated with the exit code (not on NT when the
/// process has already exited), 0.
///
/// `own`: where it was called from (the return address, the caller's EBP
/// and ESP), the frames' start without the exception's context.
fn display_error(cpu: &mut dyn Cpu, a: [u32; 6], own: [u32; 3]) -> u32 {
    use super::sdump;
    let st = stood();
    let (code, line, recoverable, exit_code) = (a[0], a[2], a[4], a[5]);
    CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if rd(ENDING) != 0 || rd(DISPLAYING) != 0 {
        return 0;
    }
    wr(DISPLAYING, 1);
    super::slog::flush_all(cpu);
    let frame = crate::win::heap::alloc(0x1000);
    let (exe, title, find, errstr, demangled) = (frame, frame + 0x108, frame + 0x210, frame + 0x350, frame + 0x450);
    let (msg, path, time, rec, written, cell, dmp, slot) = (frame + 0x550, frame + 0xD50, frame + 0xE58, frame + 0xE68, frame + 0xE98, frame + 0xE9C, frame + 0xEA0, frame + 0xFA8);
    let end = path;
    unsafe {
        mem::write(exe, &[0]);
        mem::write(title, &[0]);
    }
    import(cpu, GET_MODULE_FILE_NAME, &[0, exe, 0x104]);
    unsafe { mem::write(find, &[0u8; 0x140]) };
    let h = import(cpu, FIND_FIRST_FILE, &[exe, find]);
    if h != 0 {
        import(cpu, FIND_CLOSE, &[h]);
    }
    cpu.call(STR_COPY, &[title, find + 0x2C, 0x104]);
    if crate::hook::call_fast(cpu, STR_CHR_R, title, b'.' as u32, &[]) != 0 {
        let dot = crate::hook::call_fast(cpu, STR_CHR_R, title, b'.' as u32, &[]);
        unsafe { mem::write(dot, &[0]) };
    }
    unsafe { mem::write(errstr, &[0]) };
    cpu.call(GET_ERROR_STR_AT, &[code, errstr, 0x100]);
    if unsafe { mem::slice(errstr, 1) }[0] == 0 {
        let f = text_of(cpu, 0);
        cpu.call(STR_PRINTF, &[errstr, 0x100, f, code & 0xFFFF, code]);
    }
    let mut file = a[1];
    let named = |f: u32| f != 0 && unsafe { mem::slice(f, 1) }[0] != 0;
    if named(file) && (line == 0xFFFF_FFFE || line == 0xFFFF_FFFD) && sdump::class_name(cpu, demangled, file, 0x100) != 0 {
        file = demangled;
    }
    let mut p = msg;
    if file != 0 {
        p += cpu.call(STR_COPY, &[msg, file, 0x800]);
    }
    if (line as i32) > 0 {
        cpu.call(STR_PRINTF, &[p, end - p, 0x1504_35B0, line]);
        p += len(p);
    }
    cpu.call(STR_PRINTF, &[p, end - p, 0x1504_35A0, code & 0xFFFF]);
    p += len(p);
    cpu.call(STR_COPY, &[p, errstr, end - p]);
    import(cpu, OUTPUT_DEBUG_STRING, &[msg]);
    let f = resource(cpu, 0x5101, 0x1504_32EC);
    cpu.call(STR_PRINTF, &[msg, 0x800, f, errstr]);
    p = msg + len(msg);
    let f = resource(cpu, 0x5102, 0x1504_32F0);
    cpu.call(STR_PRINTF, &[p, end - p, f, exe]);
    p += len(p);
    if named(file) {
        let n = match line as i32 {
            -5 => 0xE,
            -4 => 0xB,
            -3 => 6,
            -2 => 5,
            -1 => 4,
            _ => 3,
        };
        let f = text_of(cpu, n);
        if n == 3 {
            cpu.call(STR_PRINTF, &[p, end - p, f, file, line]);
        } else {
            cpu.call(STR_PRINTF, &[p, end - p, f, file]);
        }
        p += len(p);
    }
    let description = if a[3] == 0 { NO_TEXT } else { a[3] };
    let f = text_of(cpu, if code == 0x8510_0000 { 7 } else { 8 });
    cpu.call(STR_PRINTF, &[p, end - p, f, description]);
    p += len(p);
    if rd(NO_DUMPS) == 0 {
        if st {
            cpu.call(DBGHELP_LOAD, &[]);
        } else {
            sdump::dbghelp_load(cpu);
        }
        enter_made(cpu, LOCK2);
        let record = rd(EXCEPTION);
        wr(EXCEPTION, 0);
        import(cpu, LEAVE, &[LOCK2]);
        let context = if record != 0 { rd(record + 4) } else { 0 };
        import(cpu, GET_LOCAL_TIME, &[time]);
        unsafe { mem::write(rec, &[0u8; 0x30]) };
        wr(rec, 1);
        wr(rec + 4, rd(BUILD));
        if record != 0 {
            wr(rec + 8, rd(rd(record)));
            wr(rec + 0xC, rd(rd(record) + 0xC));
        }
        if st {
            crate::hook::call_fast(cpu, STACK_WALK, (context == 0) as u32, context, &[rec + 0x10, 8]);
            crate::hook::call_regs(cpu, ERRORS_PATH, crate::hook::Regs32 { esi: path, edi: 0, ..Default::default() }, &[0x1504_33B0, 0x1504_33C0, 0x104]);
        } else {
            sdump::stack_walk(cpu, (context == 0) as u32, context, rec + 0x10, 8, own);
            sdump::errors_path(cpu, path, 0, 0x1504_33B0, 0x1504_33C0, 0x104);
        }
        let h = import(cpu, CREATE_FILE, &[path, 0x4000_0000, 3, 0, 4, 0x80, 0]);
        if h != u32::MAX {
            if import(cpu, SET_FILE_POINTER, &[h, 0, 0, 2]) != u32::MAX {
                import(cpu, WRITE_FILE, &[h, rec, 0x30, written, 0]);
            }
            import(cpu, CLOSE_HANDLE, &[h]);
        }
        let name = if context != 0 { 0x1504_3598 } else { 0x1504_3590 };
        let h = if st { crate::hook::call_fast(cpu, ERROR_TXT, name, time, &[msg]) } else { sdump::error_txt(cpu, name, time, msg) };
        if h != u32::MAX {
            let skip = if context != 0 { 0 } else { 2 };
            if st {
                crate::hook::call_fast(cpu, DUMPS, 0x4_0001, sdump::WRITER, &[h, skip, context]);
            } else {
                sdump::dumps(cpu, 0x4_0001, sdump::Out { writer: sdump::WRITER, ctx: h }, skip, context, own);
            }
            import(cpu, CLOSE_HANDLE, &[h]);
        }
        let can = if st { cpu.call(DBGHELP_RELEASE, &[]) != 0 } else { sdump::dbghelp_release(cpu) };
        if can && rd(NO_MINIDUMP) == 0 {
            if st {
                crate::hook::call_regs(cpu, ERRORS_PATH, crate::hook::Regs32 { esi: dmp, edi: time, ..Default::default() }, &[name, 0x1504_358C, 0x104]);
            } else {
                sdump::errors_path(cpu, dmp, time, name, 0x1504_358C, 0x104);
            }
            let h = import(cpu, CREATE_FILE, &[dmp, 0x4000_0000, 3, 0, 2, 0x80, 0]);
            if h != u32::MAX {
                wr(cell, sdump::TITLE);
                if st {
                    crate::hook::call_fast(cpu, MINIDUMP, h, record, &[1, cell]);
                } else {
                    sdump::minidump(cpu, h, record, 1, cell);
                }
                import(cpu, CLOSE_HANDLE, &[h]);
            }
        }
        if st {
            cpu.call(DBGHELP_FREE, &[]);
        } else {
            sdump::dbghelp_drop(cpu);
        }
    }
    // The question, the box's style, and what its answers mean: break,
    // keep running (0 none), the default.
    let debugger = (if st { cpu.call(DEBUGGER, &[]) } else { sdump::debugger(cpu) }) != 0;
    let (n, style, icon, ok, keep, brk) = match (debugger, recoverable != 0) {
        (true, true) => (0xD, 0x103, 0x30, 7, 2, 6),
        (true, false) => (0xC, 0x104, 0x10, 7, 0, 6),
        (false, true) => (0xA, 0x101, 0x30, 2, 1, 0),
        (false, false) => (9, 0, 0x10, 1, 0, 0),
    };
    let f = text_of(cpu, n);
    cpu.call(STR_COPY, &[p, f, end - p]);
    if import(cpu, INTERLOCKED_INCREMENT, &[ONCE]) == 0 {
        import(cpu, INITIALIZE_CS, &[LOCK]);
        import(cpu, INITIALIZE_CS, &[LOCK2]);
    } else {
        import(cpu, INTERLOCKED_DECREMENT, &[ONCE]);
    }
    import(cpu, ENTER, &[LOCK]);
    let style = style | icon | 0x5_2000;
    let default = if keep != 0 { keep } else { ok };
    let mut answer = None;
    let mut handler = rd(HANDLERS);
    while (handler as i32) > 0 {
        if cpu.call(rd(handler + 8), &[code, errstr, file, line, description]) == 0 {
            answer = Some(default);
            break;
        }
        handler = rd(handler + 4);
    }
    let answer = match answer {
        Some(a) => a,
        None => {
            // SMsgGetDefaultWindow (0x15026410): Storm's word.
            let mut window = if st { cpu.call(DEFAULT_WINDOW, &[]) } else { rd(DEFAULT_WINDOW_IS) };
            if window != 0 && (import(cpu, IS_WINDOW, &[window]) == 0 || import(cpu, IS_WINDOW_VISIBLE, &[window]) == 0) {
                window = 0;
            }
            import(cpu, MESSAGE_BOX, &[window, msg, title, style])
        }
    };
    import(cpu, LEAVE, &[LOCK]);
    // Storm's break (0x15014d50): an empty __try in 1.26a, nothing done.
    let r = if answer == brk {
        if st {
            cpu.call(BREAK, &[]);
        }
        1
    } else if answer == keep {
        1
    } else {
        wr(ENDING, 1);
        let exited = (import(cpu, GET_VERSION, &[]) as i32) < 0 && {
            let process = import(cpu, GET_CURRENT_PROCESS, &[]);
            import(cpu, GET_EXIT_CODE_PROCESS, &[process, slot]) != 0 && rd(slot) != 0x103
        };
        if !exited {
            let process = import(cpu, GET_CURRENT_PROCESS, &[]);
            import(cpu, TERMINATE_PROCESS, &[process, exit_code]);
        }
        0
    };
    wr(DISPLAYING, 0);
    crate::win::heap::free(frame);
    r
}

/// SErrDisplayError's calls (ours), for the checks of what calls it.
static CALLS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// `f` run as if an error were being shown (SErrDisplayError, ours for
/// the while, returning 0 at once), and how many times SErrDisplayError
/// was called meanwhile: for checking code that ends in Storm's fatal
/// error.
pub fn quietly<R>(f: impl FnOnce() -> R) -> (R, u32) {
    let was = rd(DISPLAYING);
    wr(DISPLAYING, 1);
    let before = CALLS.load(std::sync::atomic::Ordering::Relaxed);
    let r = super::with_on(DISPLAY.name, f);
    let n = CALLS.load(std::sync::atomic::Ordering::Relaxed) - before;
    wr(DISPLAYING, was);
    (r, n)
}

fn display_error_r(c: &mut Call) -> u64 {
    let a = [c.arg(0), c.arg(1), c.arg(2), c.arg(3), c.arg(4), c.arg(5)];
    let own = [rd(c.esp), c.ebp, c.esp + 4];
    display_error(c.cpu, a, own) as u64
}

thread_local! {
    /// SErrDisplayError's test: the calls noted, and what the stand-ins answer.
    static NOTED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    static ANSWERS: std::cell::RefCell<Answers> = std::cell::RefCell::new(Answers::default());
}

/// What SErrDisplayError's stand-ins answer (by the call's turn where
/// there are more).
#[derive(Default, Clone, Debug)]
struct Answers {
    created: Vec<u32>,
    moved: u32,
    error_txt: u32,
    minidump: u32,
    debugger: u32,
    window: u32,
    is_window: u32,
    visible: u32,
    answer: u32,
    version: u32,
    exit_ok: u32,
    exit_code: u32,
    handlers: Vec<u32>,
}

fn text(p: u32) -> String {
    if p == 0 { "(null)".into() } else { String::from_utf8_lossy(crate::win::msvcr80::bytes(p)).into_owned() }
}

fn note(s: String) {
    NOTED.with(|n| n.borrow_mut().push(s));
}

/// SErrDisplayError's: Storm's and ours with stand-ins noting the calls
/// (strings by their text, the summary's and the time's bytes) for the
/// system's (OutputDebugStringA, GetLocalTime, CreateFileA, SetFilePointer,
/// WriteFile, CloseHandle, IsWindow, IsWindowVisible, MessageBoxA,
/// GetVersion, GetCurrentProcess, GetExitCodeProcess, TerminateProcess:
/// their import slots) and Storm's dumps and window (their first bytes:
/// a jump), answering as each case says; handlers of the case's; from the
/// same globals (ending, showing, no dumps, the exception's record made
/// up or none, the build, no minidump, the locks). Codes (0x85100000,
/// Storm's, the system's, none known), files (none, empty, a class's
/// descriptor, long), lines -6 to 2 and more, descriptions (none, empty,
/// long), recoverable or not: what's returned, the calls, the globals.
fn check_display(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(DISPLAY.name).ok_or("no original")?;
    let page = mem::map(0, 0x4000, false).map_err(|e| e.to_string())?;
    let mut made: Vec<(u32, u16, Arc<dyn Fn(&mut Call) -> u64 + Send + Sync>)> = Vec::new();
    // The system's.
    made.push((OUTPUT_DEBUG_STRING, 4, Arc::new(|c: &mut Call| {
        note(format!("OutputDebugStringA {:?}", text(c.arg(0))));
        0
    })));
    made.push((GET_LOCAL_TIME, 4, Arc::new(|c: &mut Call| {
        note("GetLocalTime".into());
        unsafe { mem::write(c.arg(0), &[0xE2, 0x07, 12, 0, 6, 0, 19, 0, 13, 0, 37, 0, 5, 0, 0x2A, 0]) };
        0
    })));
    made.push((CREATE_FILE, 28, Arc::new(|c: &mut Call| {
        let k = NOTED.with(|n| n.borrow().iter().filter(|s| s.starts_with("CreateFileA")).count());
        note(format!("CreateFileA {:?} {:x} {:x} {:x} {:x} {:x} {:x}", text(c.arg(0)), c.arg(1), c.arg(2), c.arg(3), c.arg(4), c.arg(5), c.arg(6)));
        ANSWERS.with(|a| a.borrow().created.get(k).copied().unwrap_or(u32::MAX)) as u64
    })));
    made.push((SET_FILE_POINTER, 16, Arc::new(|c: &mut Call| {
        note(format!("SetFilePointer {:x} {:x} {:x} {:x}", c.arg(0), c.arg(1), c.arg(2), c.arg(3)));
        ANSWERS.with(|a| a.borrow().moved) as u64
    })));
    made.push((WRITE_FILE, 20, Arc::new(|c: &mut Call| {
        let b = unsafe { mem::slice(c.arg(1), c.arg(2).min(0x100)) }.to_vec();
        note(format!("WriteFile {:x} {b:x?} {:x} {:x}", c.arg(0), c.arg(2), c.arg(4)));
        wr(c.arg(3), c.arg(2));
        1
    })));
    made.push((CLOSE_HANDLE, 4, Arc::new(|c: &mut Call| {
        note(format!("CloseHandle {:x}", c.arg(0)));
        1
    })));
    made.push((IS_WINDOW, 4, Arc::new(|c: &mut Call| {
        note(format!("IsWindow {:x}", c.arg(0)));
        ANSWERS.with(|a| a.borrow().is_window) as u64
    })));
    made.push((IS_WINDOW_VISIBLE, 4, Arc::new(|c: &mut Call| {
        note(format!("IsWindowVisible {:x}", c.arg(0)));
        ANSWERS.with(|a| a.borrow().visible) as u64
    })));
    made.push((MESSAGE_BOX, 16, Arc::new(|c: &mut Call| {
        note(format!("MessageBoxA {:x} {:?} {:?} {:x}", c.arg(0), text(c.arg(1)), text(c.arg(2)), c.arg(3)));
        ANSWERS.with(|a| a.borrow().answer) as u64
    })));
    made.push((GET_VERSION, 0, Arc::new(|_: &mut Call| {
        note("GetVersion".into());
        ANSWERS.with(|a| a.borrow().version) as u64
    })));
    made.push((GET_CURRENT_PROCESS, 0, Arc::new(|_: &mut Call| {
        note("GetCurrentProcess".into());
        0xFFFF_FFFF
    })));
    made.push((GET_EXIT_CODE_PROCESS, 8, Arc::new(|c: &mut Call| {
        note(format!("GetExitCodeProcess {:x}", c.arg(0)));
        let a = ANSWERS.with(|a| a.borrow().clone());
        wr(c.arg(1), a.exit_code);
        a.exit_ok as u64
    })));
    made.push((TERMINATE_PROCESS, 8, Arc::new(|c: &mut Call| {
        note(format!("TerminateProcess {:x} {:x}", c.arg(0), c.arg(1)));
        1
    })));
    let mut slots = Vec::new();
    for (slot, pop, f) in made.drain(..) {
        let t = cpu.thunk(pop, f).map_err(|e| e.to_string())?;
        slots.push((slot, rd(slot)));
        wr(slot, t);
    }
    // Storm's own (stage one: called as they are; here stand-ins).
    let mut stood: Vec<(u32, u16, Arc<dyn Fn(&mut Call) -> u64 + Send + Sync>)> = Vec::new();
    stood.push((DBGHELP_LOAD, 0, Arc::new(|_: &mut Call| {
        note("dbghelp load".into());
        1
    })));
    stood.push((STACK_WALK, 8, Arc::new(|c: &mut Call| {
        note(format!("stack walk {:x} {:x} {:x}", c.ecx, c.edx, c.arg(1)));
        for k in 0..c.arg(1).min(8) {
            wr(c.arg(0) + 4 * k, 0x1500_0000 + k);
        }
        c.arg(1) as u64
    })));
    stood.push((ERRORS_PATH, 12, Arc::new(|c: &mut Call| {
        let time = if c.edi != 0 { format!("{:x?}", unsafe { mem::slice(c.edi, 16) }) } else { "none".into() };
        note(format!("errors path {:?} {:?} {:x} {time}", text(c.arg(0)), text(c.arg(1)), c.arg(2)));
        let p = format!("C:\\Errors\\{}.{}\0", text(c.arg(0)), text(c.arg(1)));
        unsafe { mem::write(c.esi, p.as_bytes()) };
        0
    })));
    stood.push((ERROR_TXT, 4, Arc::new(|c: &mut Call| {
        note(format!("Error.txt {:?} {:x?} {:?}", text(c.ecx), unsafe { mem::slice(c.edx, 16) }, text(c.arg(0))));
        ANSWERS.with(|a| a.borrow().error_txt) as u64
    })));
    stood.push((DUMPS, 12, Arc::new(|c: &mut Call| {
        note(format!("dumps {:x} {:x} {:x} {:x} {:x}", c.ecx, c.edx, c.arg(0), c.arg(1), c.arg(2)));
        0
    })));
    stood.push((DBGHELP_RELEASE, 0, Arc::new(|_: &mut Call| {
        note("dbghelp release".into());
        ANSWERS.with(|a| a.borrow().minidump) as u64
    })));
    stood.push((MINIDUMP, 8, Arc::new(|c: &mut Call| {
        note(format!("minidump {:x} {:x} {:x} {:x}", c.ecx, c.edx, c.arg(0), rd(c.arg(1))));
        1
    })));
    stood.push((DBGHELP_FREE, 0, Arc::new(|_: &mut Call| {
        note("dbghelp free".into());
        0
    })));
    stood.push((DEBUGGER, 0, Arc::new(|_: &mut Call| {
        note("debugger".into());
        ANSWERS.with(|a| a.borrow().debugger) as u64
    })));
    stood.push((BREAK, 0, Arc::new(|_: &mut Call| {
        note("break".into());
        0
    })));
    stood.push((DEFAULT_WINDOW, 0, Arc::new(|_: &mut Call| {
        note("default window".into());
        ANSWERS.with(|a| a.borrow().window) as u64
    })));
    STOOD.with(|s| s.set(true));
    let mut kept = Vec::new();
    for (at, pop, f) in stood.drain(..) {
        let t = cpu.thunk(pop, f).map_err(|e| e.to_string())?;
        let mut j = [0xE9, 0, 0, 0, 0];
        j[1..].copy_from_slice(&t.wrapping_sub(at + 5).to_le_bytes());
        kept.push((at, unsafe { mem::slice(at, 5) }.to_vec()));
        unsafe { mem::write(at, &j) };
    }
    // Handlers: each notes its call and answers the case's.
    let mut handlers = Vec::new();
    for k in 0..3usize {
        let t = cpu
            .thunk(20, Arc::new(move |c: &mut Call| {
                note(format!("handler {k} {:x} {:?} {:?} {:x} {:?}", c.arg(0), text(c.arg(1)), text(c.arg(2)), c.arg(3), text(c.arg(4))));
                ANSWERS.with(|a| a.borrow().handlers.get(k).copied().unwrap_or(1)) as u64
            }))
            .map_err(|e| e.to_string())?;
        handlers.push(t);
    }
    let globals = [ENDING, DISPLAYING, NO_DUMPS, EXCEPTION, BUILD, NO_MINIDUMP, HANDLERS, ONCE, ERROR];
    let kept_globals: Vec<u32> = globals.iter().map(|&g| rd(g)).collect();
    let kept_locks = unsafe { mem::slice(LOCK2, LOCK + 0x18 - LOCK2) }.to_vec();
    let mut fl = super::softfloat::Floats(0x5EED_0461_0000_0001);
    let long = "w".repeat(3000);
    let files = ["", ".?AUThing@@", ".?AVCWidget_@@", ".?AU", "storm\\SErr.cpp", long.as_str()];
    let descriptions = ["", "something broke", long.as_str()];
    let n = 3000;
    let mut r = Ok(n);
    for t in 0..n {
        let code = [0x8510_0000, 0x8510_0083, 0x8510_006E, 0x8876_0001, 0x8000_4005, 5, 0, fl.bits()][fl.bits() as usize % 8];
        let file = if fl.bits() % 6 == 0 { None } else { Some(files[fl.bits() as usize % files.len()]) };
        let line = match fl.bits() % 4 {
            0 => fl.bits(),
            1 => [0x7FFF_FFFF, 0, 1, 2, 123][fl.bits() as usize % 5],
            _ => ((fl.bits() % 9) as i32 - 6) as u32,
        };
        let description = if fl.bits() % 5 == 0 { None } else { Some(descriptions[fl.bits() as usize % descriptions.len()]) };
        let recoverable = fl.bits() % 2;
        let exit_code = fl.bits();
        let state = [
            (fl.bits() % 16 == 0) as u32,
            (fl.bits() % 16 == 0) as u32,
            (fl.bits() % 3 == 0) as u32,
            fl.bits() % 3,
            fl.bits(),
            fl.bits() % 2,
            fl.bits() % 4,
        ];
        let a = Answers {
            created: (0..2).map(|_| if fl.bits() % 4 == 0 { u32::MAX } else { 0x100 + fl.bits() % 0x100 }).collect(),
            moved: if fl.bits() % 4 == 0 { u32::MAX } else { 0x30 },
            error_txt: if fl.bits() % 3 == 0 { u32::MAX } else { 0x200 },
            minidump: fl.bits() % 2,
            debugger: (fl.bits() % 3 == 0) as u32,
            window: if fl.bits() % 2 == 0 { 0 } else { 0x0001_0010 },
            is_window: (fl.bits() % 3 != 0) as u32,
            visible: (fl.bits() % 3 != 0) as u32,
            answer: [1, 2, 6, 7, 0, 3][fl.bits() as usize % 6],
            version: if fl.bits() % 2 == 0 { 0x8000_0A04 } else { 0x0A28_0105 },
            exit_ok: fl.bits() % 2,
            exit_code: if fl.bits() % 2 == 0 { 0x103 } else { fl.bits() % 4 },
            handlers: (0..3).map(|_| (fl.bits() % 3 != 0) as u32).collect(),
        };
        let run = |cpu: &mut dyn Cpu, ours: bool| -> (u32, Vec<String>, Vec<u32>) {
            ANSWERS.with(|x| *x.borrow_mut() = a.clone());
            NOTED.with(|x| x.borrow_mut().clear());
            unsafe { mem::write(page, &vec![0u8; 0x4000]) };
            let mut at = page;
            let mut put = |s: &str| {
                let p = at;
                unsafe {
                    mem::write(p, s.as_bytes());
                    mem::write(p + s.len() as u32, &[0]);
                }
                at += (s.len() as u32 + 0x10) & !0xF;
                p
            };
            let fp = file.map_or(0, |f| put(f));
            let dp = description.map_or(0, |d| put(d));
            // The exception's record: { record*, context* }, the record
            // its code first, its address at 0xc.
            let er = match state[3] {
                0 => 0,
                k => {
                    let (e, rc, cx) = (page + 0x3000, page + 0x3100, page + 0x3200);
                    wr(rc, 0xC000_0005);
                    wr(rc + 0xC, 0x6F12_3456);
                    wr(e, rc);
                    wr(e + 4, if k == 1 { 0 } else { cx });
                    e
                }
            };
            // Handlers: a list of 0-3 in the page.
            let list = match state[6] {
                0 => 0,
                k => {
                    let mut next = 0;
                    for i in (0..k.min(3)).rev() {
                        let node = page + 0x3400 + 0x10 * i;
                        wr(node + 4, next);
                        wr(node + 8, handlers[i as usize]);
                        next = node;
                    }
                    next
                }
            };
            for (g, v) in [(ENDING, state[0]), (DISPLAYING, state[1]), (NO_DUMPS, state[2]), (EXCEPTION, er), (BUILD, state[4]), (NO_MINIDUMP, state[5]), (HANDLERS, list), (ERROR, 0xDEAD)] {
                wr(g, v);
            }
            let args = [code, fp, line, dp, recoverable, exit_code];
            let r = if ours { display_error(cpu, args, [0; 3]) } else { cpu.call(original, &args) };
            let noted = NOTED.with(|x| std::mem::take(&mut *x.borrow_mut()));
            let g = vec![rd(ENDING), rd(DISPLAYING), rd(EXCEPTION), rd(ERROR), rd(ONCE)];
            (r, noted, g)
        };
        let theirs = run(cpu, false);
        let ours = run(cpu, true);
        if theirs != ours {
            let at = theirs.1.iter().zip(&ours.1).position(|(x, y)| x != y);
            let show = |v: &(u32, Vec<String>, Vec<u32>)| format!("{:#x}, {} calls, {:x?}; at the first difference {:?}", v.0, v.1.len(), v.2, at.and_then(|i| v.1.get(i)).map(|s| s.chars().take(300).collect::<String>()));
            r = Err(format!("SErrDisplayError case {t} ({code:#x}, {:?}, {}, {:?}, {recoverable}, state {state:x?}, {a:?}): Storm's {}; ours {}", file.map(|f| f.chars().take(20).collect::<String>()), line as i32, description.map(|d| d.chars().take(20).collect::<String>()), show(&theirs), show(&ours)));
            break;
        }
    }
    for (g, v) in globals.iter().zip(kept_globals) {
        wr(*g, v);
    }
    unsafe { mem::write(LOCK2, &kept_locks) };
    STOOD.with(|s| s.set(false));
    for (slot, v) in slots {
        wr(slot, v);
    }
    for (at, b) in kept {
        unsafe { mem::write(at, &b) };
    }
    mem::unmap(page);
    // Its steps (`sdump`), each against Storm's.
    let n = r?;
    Ok(n + super::sdump::check(cpu)?)
}

pub const DISPLAY: super::Replacement = super::Replacement {
    eax: false,
    name: "SErrDisplayError",
    at: 0x1501_5E40,
    starts: &[0x81, 0xEC, 0xA4, 0x0E, 0x00, 0x00, 0xA1, 0xF8, 0x9C, 0x04, 0x15],
    pop: 24,
    handler: display_error_r,
    check: Some(check_display),
};

const HEAP_FREE: u32 = 0x1504_11A4;
/// The handlers' list (a TSList): its links' offset, its end's link
/// (prev, next: HANDLERS, the first).
const HANDLERS_LIST: u32 = 0x1504_95B4;
const HANDLERS_END: u32 = 0x1504_95B8;

/// A handler's node taken out of the list and freed (0x15015d00): its
/// neighbours joined, HeapFree on the process heap; the next node (none:
/// 0).
fn delete_handler(cpu: &mut dyn Cpu, node: u32) -> u32 {
    let next = rd(node + 4);
    let next = if (next as i32) <= 0 { 0 } else { next };
    let prev = rd(node);
    if prev != 0 {
        let link = rd(node + 4);
        let at = if (link as i32) > 0 { link.wrapping_add(node.wrapping_sub(rd(prev + 4))) } else { !link };
        wr(at, prev);
        wr(rd(node) + 4, rd(node + 4));
        wr(node, 0);
        wr(node + 4, 0);
    }
    let heap = import(cpu, GET_PROCESS_HEAP, &[]);
    import(cpu, HEAP_FREE, &[heap, 0, node]);
    next
}

/// `SErrUnregisterHandler(handler)` (#470, 0x15016800): under Storm's lock
/// (made at the first use) each of the list's nodes with this handler
/// taken out and freed.
pub fn unregister(cpu: &mut dyn Cpu, handler: u32) {
    if import(cpu, INTERLOCKED_INCREMENT, &[ONCE]) == 0 {
        import(cpu, INITIALIZE_CS, &[LOCK]);
        import(cpu, INITIALIZE_CS, &[LOCK2]);
    } else {
        import(cpu, INTERLOCKED_DECREMENT, &[ONCE]);
    }
    import(cpu, ENTER, &[LOCK]);
    let mut node = rd(HANDLERS);
    if (node as i32) <= 0 {
        node = 0;
    }
    while (node as i32) > 0 {
        node = if rd(node + 8) == handler { delete_handler(cpu, node) } else { rd(node + 4) };
    }
    import(cpu, LEAVE, &[LOCK]);
}

fn unregister_h(c: &mut Call) -> u64 {
    let h = c.arg(0);
    unregister(c.cpu, h);
    0
}

/// Storm's and ours with the system's calls stand-ins that note them
/// (the counter's, the locks', GetProcessHeap, HeapFree), from the same
/// state: the counter, a list of up to 8 nodes made up in a page (their
/// handlers from a few, so none, one or more match), the handler one of
/// them or not. The calls, the page and the list's globals the same.
fn check_unregister(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_handlers(cpu, false)
}

/// The handlers' checks: SErrUnregisterHandler's (above) and
/// SErrRegisterHandler's (1-3 handlers put in one after another, each
/// node from HeapAlloc: a stand-in giving places in the page after the
/// list's; none is never given, Storm writes through a null one).
fn check_handlers(cpu: &mut dyn Cpu, register: bool) -> Result<usize, String> {
    let original = super::original_of(if register { REGISTER.name } else { UNREGISTER.name }).ok_or("no original")?;
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let note = |v: Vec<u32>| SEEN.with(|s| s.borrow_mut().push(v));
    let next = Arc::new(std::sync::atomic::AtomicU32::new(0));
    let n2 = next.clone();
    let mk = |cpu: &mut dyn Cpu, pop: u16, f: Arc<dyn Fn(&mut Call) -> u64 + Send + Sync>| cpu.thunk(pop, f).map_err(|e| e.to_string());
    let stands = [
        (INTERLOCKED_INCREMENT, mk(cpu, 4, Arc::new(move |c: &mut Call| {
            let v = rd(c.arg(0)).wrapping_add(1);
            wr(c.arg(0), v);
            note(vec![0, c.arg(0)]);
            v as u64
        }))?),
        (INTERLOCKED_DECREMENT, mk(cpu, 4, Arc::new(move |c: &mut Call| {
            let v = rd(c.arg(0)).wrapping_sub(1);
            wr(c.arg(0), v);
            note(vec![1, c.arg(0)]);
            v as u64
        }))?),
        (INITIALIZE_CS, mk(cpu, 4, Arc::new(move |c: &mut Call| {
            note(vec![2, c.arg(0)]);
            0
        }))?),
        (ENTER, mk(cpu, 4, Arc::new(move |c: &mut Call| {
            note(vec![3, c.arg(0)]);
            0
        }))?),
        (LEAVE, mk(cpu, 4, Arc::new(move |c: &mut Call| {
            note(vec![4, c.arg(0)]);
            0
        }))?),
        (GET_PROCESS_HEAP, mk(cpu, 0, Arc::new(move |_c: &mut Call| {
            note(vec![5]);
            0x5150
        }))?),
        (HEAP_FREE, mk(cpu, 12, Arc::new(move |c: &mut Call| {
            note(vec![6, c.arg(0), c.arg(1), c.arg(2)]);
            1
        }))?),
        (HEAP_ALLOC, mk(cpu, 12, Arc::new(move |c: &mut Call| {
            note(vec![7, c.arg(0), c.arg(1), c.arg(2)]);
            (page + 0x800 + 0x10 * n2.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) as u64
        }))?),
    ];
    let kept_slots: Vec<u32> = stands.iter().map(|&(s, _)| rd(s)).collect();
    for &(s, t) in &stands {
        wr(s, t);
    }
    let globals = [ONCE, HANDLERS_LIST, HANDLERS_END, HANDLERS];
    let kept: Vec<u32> = globals.iter().map(|&g| rd(g)).collect();
    let handlers = [0x6F00_1000u32, 0x6F00_2000, 0x6F00_3000, 0];
    let mut fl = super::softfloat::Floats(if register { 0x5EED_0469_0000_0001 } else { 0x5EED_0470_0000_0001 });
    let n = 5000;
    let mut r = Ok(n);
    for i in 0..n {
        unsafe { mem::write(page, &[0xAA; 0x1000]) };
        // The list: nodes of 12 bytes in the page, linked as Storm links
        // them (each's prev the last's link, its next the next node or the
        // end's link inverted).
        let len = fl.bits() % 9;
        let nodes: Vec<u32> = (0..len).map(|k| page + 0x100 + 0x20 * k + 4 * (fl.bits() % 4)).collect();
        let mut prev = HANDLERS_END;
        for (k, &node) in nodes.iter().enumerate() {
            wr(node, prev);
            wr(node + 4, nodes.get(k + 1).copied().unwrap_or(!HANDLERS_END));
            wr(node + 8, handlers[fl.bits() as usize % 4]);
            prev = node;
        }
        let state = [[u32::MAX, 0, 3][fl.bits() as usize % 3], 0, prev, nodes.first().copied().unwrap_or(!HANDLERS_END)];
        let handler = if fl.bits() % 8 == 0 { fl.bits() } else { handlers[fl.bits() as usize % 4] };
        let before: Vec<u8> = unsafe { mem::slice(page, 0x1000) }.to_vec();
        let run = |cpu: &mut dyn Cpu, ours: bool| {
            unsafe { mem::write(page, &before) };
            for (&g, &v) in globals.iter().zip(&state) {
                wr(g, v);
            }
            next.store(0, std::sync::atomic::Ordering::Relaxed);
            // SErrRegisterHandler: up to 3 handlers put in, one after another.
            let times = if register { 1 + handler % 3 } else { 1 };
            for k in 0..times {
                let h = handler.wrapping_add(k);
                match (register, ours) {
                    (true, true) => register_handler(cpu, h),
                    (false, true) => unregister(cpu, h),
                    _ => {
                        cpu.call(original, &[h]);
                    }
                }
            }
            let g: Vec<u32> = globals.iter().map(|&g| rd(g)).collect();
            (g, SEEN.with(|s| std::mem::take(&mut *s.borrow_mut())), unsafe { mem::slice(page, 0x1000) }.to_vec())
        };
        let theirs = run(cpu, false);
        let ours = run(cpu, true);
        if theirs != ours {
            let at = theirs.2.iter().zip(&ours.2).position(|(x, y)| x != y);
            r = Err(format!("case {i}: {}({handler:#x}) on {len} nodes from {state:x?}: Storm's {:x?} {:x?}, ours {:x?} {:x?}; the page differs at {at:x?}", if register { "SErrRegisterHandler" } else { "SErrUnregisterHandler" }, theirs.0, theirs.1, ours.0, ours.1));
            break;
        }
    }
    for (&(s, _), &v) in stands.iter().zip(&kept_slots) {
        wr(s, v);
    }
    for (&g, &v) in globals.iter().zip(&kept) {
        wr(g, v);
    }
    mem::unmap(page);
    r
}

/// `SErrRegisterHandler(handler)` (#469, 0x15015c00): under Storm's lock
/// (made at the first use) a node of 12 bytes (HeapAlloc, zeroed) linked
/// first in the handlers' list (unlinked before when it was linked, as
/// Storm's TSList does), its handler at +8.
pub fn register_handler(cpu: &mut dyn Cpu, handler: u32) {
    if import(cpu, INTERLOCKED_INCREMENT, &[ONCE]) == 0 {
        import(cpu, INITIALIZE_CS, &[LOCK]);
        import(cpu, INITIALIZE_CS, &[LOCK2]);
    } else {
        import(cpu, INTERLOCKED_DECREMENT, &[ONCE]);
    }
    import(cpu, ENTER, &[LOCK]);
    let heap = import(cpu, GET_PROCESS_HEAP, &[]);
    let node = import(cpu, HEAP_ALLOC, &[heap, 4, 0xC]);
    if node != 0 {
        wr(node, 0);
        wr(node + 4, 0);
    }
    for o in [0, 4, 8] {
        wr(node + o, 0);
    }
    let link = if node == 0 { HANDLERS_END } else { node };
    let prev = rd(link);
    if prev != 0 {
        let next = rd(link + 4);
        let at = if (next as i32) > 0 { next.wrapping_add(link.wrapping_sub(rd(prev + 4))) } else { !next };
        wr(at, prev);
        wr(rd(link) + 4, rd(link + 4));
        wr(link, 0);
        wr(link + 4, 0);
    }
    wr(link, HANDLERS_END);
    wr(link + 4, rd(HANDLERS));
    let head = rd(HANDLERS);
    let at = if (head as i32) > 0 {
        let mut off = rd(HANDLERS_LIST);
        if (off as i32) < 0 {
            off = HANDLERS_END.wrapping_sub(rd(rd(HANDLERS_END) + 4));
        }
        head.wrapping_add(off)
    } else {
        !head
    };
    wr(at, link);
    wr(HANDLERS, node);
    wr(node + 8, handler);
    import(cpu, LEAVE, &[LOCK]);
}

fn register_h(c: &mut Call) -> u64 {
    let h = c.arg(0);
    register_handler(c.cpu, h);
    0
}

fn check_register(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_handlers(cpu, true)
}

pub const REGISTER: super::Replacement = super::Replacement {
    eax: false,
    name: "SErrRegisterHandler",
    at: 0x1501_5C00,
    starts: &[0x56, 0x57, 0x68, 0xB0, 0x95, 0x04, 0x15, 0xFF, 0x15, 0x30, 0x11, 0x04, 0x15],
    pop: 4,
    handler: register_h,
    check: Some(check_register),
};

pub const UNREGISTER: super::Replacement = super::Replacement {
    eax: false,
    name: "SErrUnregisterHandler",
    at: 0x1501_6800,
    starts: &[0x56, 0x68, 0xB0, 0x95, 0x04, 0x15, 0xFF, 0x15, 0x30, 0x11, 0x04, 0x15],
    pop: 4,
    handler: unregister_h,
    check: Some(check_unregister),
};

/// The title the error box and dumps give (0x80 bytes).
const LOG_TITLE: u32 = 0x1504_C010;

/// `SErrSetLogTitleString(title)` (#565, 0x15015740): the locks made the
/// first time (as SErrGetErrorStr's), under the first the title copied in
/// (SStrCopy, 0x80 bytes: 0x7f at most). A null title: SStrCopy's own
/// (error 0x57, nothing copied).
fn set_log_title(cpu: &mut dyn Cpu, title: u32) {
    if import(cpu, INTERLOCKED_INCREMENT, &[ONCE]) == 0 {
        import(cpu, INITIALIZE_CS, &[LOCK]);
        import(cpu, INITIALIZE_CS, &[LOCK2]);
    } else {
        import(cpu, INTERLOCKED_DECREMENT, &[ONCE]);
    }
    import(cpu, ENTER, &[LOCK]);
    if title == 0 {
        cpu.call(STR_COPY, &[LOG_TITLE, title, 0x80]);
    } else {
        let t = crate::win::msvcr80::bytes(title);
        let n = t.len().min(0x7F);
        let mut v = t[..n].to_vec();
        v.push(0);
        unsafe { mem::write(LOG_TITLE, &v) };
    }
    import(cpu, LEAVE, &[LOCK]);
}

fn set_log_title_r(c: &mut Call) -> u64 {
    let title = c.arg(0);
    set_log_title(c.cpu, title);
    0
}

/// SErrSetLogTitleString's: titles (none, empty, short, of 0x7e-0x81 and
/// 300 bytes, made up) over the title's bytes made up: the 0x84 bytes
/// from it, Storm's error, the once-count (the title put back after).
fn check_set_log_title(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(SET_LOG_TITLE.name).ok_or("no original")?;
    let kept = unsafe { mem::slice(LOG_TITLE, 0x84) }.to_vec();
    let kept_error = rd(ERROR);
    let buf = crate::win::heap::alloc(0x200);
    let mut fl = super::softfloat::Floats(0x5EED_0565_0000_0001);
    let n = 2000;
    let mut r = Ok(n);
    for t in 0..n {
        let title: Option<Vec<u8>> = match fl.bits() % 6 {
            0 => None,
            1 => Some(vec![]),
            2 => Some(b"Warcraft III".to_vec()),
            3 => Some(vec![b't'; [0x7E, 0x7F, 0x80, 0x81, 300][fl.bits() as usize % 5]]),
            _ => Some((0..fl.bits() % 0x90).map(|_| (fl.bits() as u8).max(1)).collect()),
        };
        let before: Vec<u8> = (0..0x84).map(|_| fl.bits() as u8).collect();
        let run = |cpu: &mut dyn Cpu, ours: bool| {
            let p = match &title {
                None => 0,
                Some(v) => {
                    unsafe {
                        mem::write(buf, v);
                        mem::write(buf + v.len() as u32, &[0]);
                    }
                    buf
                }
            };
            unsafe { mem::write(LOG_TITLE, &before) };
            wr(ERROR, 0xDEAD);
            if ours {
                set_log_title(cpu, p);
            } else {
                cpu.call(original, &[p]);
            }
            (rd(ERROR), rd(ONCE), unsafe { mem::slice(LOG_TITLE, 0x84) }.to_vec())
        };
        let (theirs, ours) = (run(cpu, false), run(cpu, true));
        if theirs != ours {
            let at = theirs.2.iter().zip(&ours.2).position(|(a, b)| a != b);
            r = Err(format!("SErrSetLogTitleString case {t} ({:?} bytes): Storm's error {:#x} once {:#x}, ours {:#x} {:#x}; the title differs at {at:?}", title.as_ref().map(|v| v.len()), theirs.0, theirs.1, ours.0, ours.1));
            break;
        }
    }
    unsafe { mem::write(LOG_TITLE, &kept) };
    wr(ERROR, kept_error);
    crate::win::heap::free(buf);
    r
}

pub const SET_LOG_TITLE: super::Replacement = super::Replacement {
    eax: false,
    name: "SErrSetLogTitleString",
    at: 0x1501_5740,
    starts: &[0x68, 0xB0, 0x95, 0x04, 0x15, 0xFF, 0x15, 0x30, 0x11, 0x04, 0x15],
    pop: 4,
    handler: set_log_title_r,
    check: Some(check_set_log_title),
};

/// SetUnhandledExceptionFilter, and Storm's filter (its dumps and box).
const SET_FILTER: u32 = 0x1504_11BC;
const FILTER: u32 = 0x1501_6880;
const GET_MODULE_HANDLE: u32 = 0x1504_1114;
const NTDLL: u32 = 0x1504_33D8;
const UNKNOWN_EXCEPTION: u32 = 0x1504_33C4;
const FMT_EXCEPTION: u32 = 0x1504_35FC;

/// Storm's names of exceptions (0x15015230's switch): the code's.
const EXCEPTIONS: [(u32, u32); 23] = [
    (0x8000_0001, 0x1504_3544),
    (0x8000_0002, 0x1504_3568),
    (0x8000_0003, 0x1504_355C),
    (0x8000_0004, 0x1504_3550),
    (0xC000_0005, 0x1504_3530),
    (0xC000_0006, 0x1504_3448),
    (0xC000_0008, 0x1504_33E4),
    (0xC000_001D, 0x1504_3434),
    (0xC000_0025, 0x1504_3418),
    (0xC000_0026, 0x1504_33F4),
    (0xC000_008C, 0x1504_3518),
    (0xC000_008D, 0x1504_3500),
    (0xC000_008E, 0x1504_34EC),
    (0xC000_008F, 0x1504_34D8),
    (0xC000_0090, 0x1504_34C0),
    (0xC000_0091, 0x1504_34B0),
    (0xC000_0092, 0x1504_34A0),
    (0xC000_0093, 0x1504_3490),
    (0xC000_0094, 0x1504_347C),
    (0xC000_0095, 0x1504_346C),
    (0xC000_0096, 0x1504_3458),
    (0xC000_00FD, 0x1504_3408),
    (0, 0),
];

/// An exception's name into `buf` (0x15015230, `size`): Storm's, else
/// ntdll's message (FormatMessageA), else "unknown exception".
fn exception_name(cpu: &mut dyn Cpu, code: u32, buf: u32, size: u32) {
    if let Some(&(_, name)) = EXCEPTIONS.iter().find(|(c, n)| *c == code && *n != 0) {
        cpu.call(STR_COPY, &[buf, name, size]);
        return;
    }
    let m = import(cpu, GET_MODULE_HANDLE, &[NTDLL]);
    if m == 0 || import(cpu, FORMAT_MESSAGE, &[0xA00, m, code, 0, buf, size, 0]) == 0 {
        cpu.call(STR_COPY, &[buf, UNKNOWN_EXCEPTION, size]);
    }
}

/// Storm's filter of exceptions nothing handles (0x15016880, ours: a
/// thunk in its place): "0x<code> (<name>) at <cs>:<address>" as the
/// file, an access violation's text (Storm's 0xf: where, what, read or
/// written) as the description; the exception's pointers kept for the
/// dumps (0x1504bfb8, unless some are), SErrDisplayError(0x85100084,
/// file, -5, text, not recoverable, exit code 1); 0.
fn filter(c: &mut Call) -> u64 {
    let ptrs = c.arg(0);
    let cpu = &mut *c.cpu;
    let rec = rd(ptrs);
    let code = rd(rec);
    let l = crate::win::heap::alloc(0x280);
    unsafe { mem::write(l, &[0u8; 0x280]) };
    let (name, file, desc, tmp) = (l + 4, l + 0x2C, l + 0x7C, l + 0x17C);
    exception_name(cpu, code, name, 0x28);
    cpu.call(STR_PRINTF, &[file, 0x50, FMT_EXCEPTION, code, name, rd(rd(ptrs + 4) + 0xBC), rd(rec + 0xC)]);
    unsafe { mem::write(desc, &[0]) };
    if code == 0xC000_0005 && rd(rec + 0x10) == 2 {
        let f = resource(cpu, 0x510F, 0x1504_3324);
        cpu.call(STR_COPY, &[tmp, f, 0x100]);
        let what = text_of(cpu, if rd(rec + 0x14) != 0 { 0x11 } else { 0x10 });
        cpu.call(STR_PRINTF, &[desc, 0x100, tmp, rd(rec + 0xC), rd(rec + 0x18), what]);
    }
    enter_made(cpu, LOCK2);
    if rd(EXCEPTION) == 0 {
        wr(EXCEPTION, ptrs);
    }
    import(cpu, LEAVE, &[LOCK2]);
    cpu.call(DISPLAY.at, &[0x8510_0084, file, 0xFFFF_FFFB, desc, 0, 1]);
    crate::win::heap::free(l);
    0
}

/// Our filter's address (a thunk, made once).
fn filter_at(cpu: &mut dyn Cpu) -> u32 {
    static AT: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *AT.get_or_init(|| cpu.thunk(4, Arc::new(filter)).expect("Storm's filter"))
}

/// `SErrCatchUnhandledExceptions()` (#567, 0x15016ae0): Storm's filter
/// (ours) set for exceptions nothing handles; the one before returned.
fn catch_unhandled(c: &mut Call) -> u64 {
    let f = filter_at(c.cpu);
    import(c.cpu, SET_FILTER, &[f]) as u64
}

/// SErrCatchUnhandledExceptions's: filters set before (none, Storm's,
/// made up): what's returned and the filter after (set again to read it;
/// the one before the check put back).
fn check_catch_unhandled(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(CATCH_UNHANDLED.name).ok_or("no original")?;
    let ours_at = cpu.thunk(0, Arc::new(catch_unhandled)).map_err(|e| e.to_string())?;
    let kept = import(cpu, SET_FILTER, &[0]);
    let mut fl = super::softfloat::Floats(0x5EED_0567_0000_0001);
    let n = 200;
    let mut r = Ok(n);
    for t in 0..n {
        let before = match fl.bits() % 3 {
            0 => 0,
            1 => FILTER,
            _ => fl.bits(),
        };
        let run = |cpu: &mut dyn Cpu, f: u32| {
            import(cpu, SET_FILTER, &[before]);
            let ret = cpu.call(f, &[]);
            (ret, import(cpu, SET_FILTER, &[0]))
        };
        let (theirs, mut ours) = (run(cpu, original), run(cpu, ours_at));
        // Ours sets ours in Storm's place.
        if ours.1 == filter_at(cpu) {
            ours.1 = FILTER;
        }
        if theirs != ours {
            r = Err(format!("SErrCatchUnhandledExceptions case {t} (before {before:#x}): Storm's {theirs:x?}, ours {ours:x?}"));
            break;
        }
    }
    import(cpu, SET_FILTER, &[kept]);
    let n = r?;
    Ok(n + check_filter(cpu)?)
}

/// Storm's filter and ours, with stand-ins noting the system's calls
/// (LoadStringA, GetModuleHandleA, FormatMessageA answering as the case
/// says, the locks) and SErrDisplayError (a jump at its address): every
/// code Storm names and others (ntdll's message or none), access
/// violations of two parameters or not, read or written, the exception's
/// pointers kept or some there, the locks made or not: what's returned,
/// the calls with their strings, the kept pointers.
fn check_filter(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let mut made: Vec<(u32, u16, Arc<dyn Fn(&mut Call) -> u64 + Send + Sync>)> = Vec::new();
    made.push((LOAD_STRING, 16, Arc::new(|c: &mut Call| {
        note(format!("LoadStringA {:x} {:x} {:x}", c.arg(0), c.arg(1), c.arg(3)));
        if ANSWERS.with(|a| a.borrow().answer) & 1 == 0 {
            return 0;
        }
        let t = format!("text {:x}: %08X %08X %s\0", c.arg(1));
        unsafe { mem::write(c.arg(2), t.as_bytes()) };
        t.len() as u64 - 1
    })));
    made.push((GET_MODULE_HANDLE, 4, Arc::new(|c: &mut Call| {
        note(format!("GetModuleHandleA {:?}", text(c.arg(0))));
        if ANSWERS.with(|a| a.borrow().answer) & 2 == 0 { 0 } else { 0x7700_0000 }
    })));
    made.push((FORMAT_MESSAGE, 28, Arc::new(|c: &mut Call| {
        note(format!("FormatMessageA {:x} {:x} {:x} {:x} {:x} {:x}", c.arg(0), c.arg(1), c.arg(2), c.arg(3), c.arg(5), c.arg(6)));
        if ANSWERS.with(|a| a.borrow().answer) & 4 == 0 {
            return 0;
        }
        unsafe { mem::write(c.arg(4), b"ntdll's words\0") };
        13
    })));
    for (slot, name) in [(INTERLOCKED_INCREMENT, "inc"), (INTERLOCKED_DECREMENT, "dec")] {
        made.push((slot, 4, Arc::new(move |c: &mut Call| {
            let v = if name == "inc" { rd(c.arg(0)).wrapping_add(1) } else { rd(c.arg(0)).wrapping_sub(1) };
            wr(c.arg(0), v);
            note(format!("{name} {:x} {v:x}", c.arg(0)));
            v as u64
        })));
    }
    for (slot, name) in [(INITIALIZE_CS, "InitializeCriticalSection"), (ENTER, "EnterCriticalSection"), (LEAVE, "LeaveCriticalSection")] {
        made.push((slot, 4, Arc::new(move |c: &mut Call| {
            note(format!("{name} {:x}", c.arg(0)));
            0
        })));
    }
    let mut slots = Vec::new();
    for (slot, pop, f) in made.drain(..) {
        let t = cpu.thunk(pop, f).map_err(|e| e.to_string())?;
        slots.push((slot, rd(slot)));
        wr(slot, t);
    }
    let display = cpu
        .thunk(24, Arc::new(|c: &mut Call| {
            note(format!("SErrDisplayError {:x} {:?} {:x} {:?} {:x} {:x}", c.arg(0), text(c.arg(1)), c.arg(2), text(c.arg(3)), c.arg(4), c.arg(5)));
            0
        }))
        .map_err(|e| e.to_string())?;
    let kept_display = unsafe { mem::slice(DISPLAY.at, 5) }.to_vec();
    let mut j = [0xE9, 0, 0, 0, 0];
    j[1..].copy_from_slice(&display.wrapping_sub(DISPLAY.at + 5).to_le_bytes());
    unsafe { mem::write(DISPLAY.at, &j) };
    let ours_at = filter_at(cpu);
    let kept = [rd(EXCEPTION), rd(ONCE)];
    let kept_text = unsafe { mem::slice(TEXT, 0x100) }.to_vec();
    let mut fl = super::softfloat::Floats(0x5EED_6880_0000_0001);
    let n = 1000usize;
    let mut r = Ok(n);
    for t in 0..n {
        let code = if t < EXCEPTIONS.len() - 1 { EXCEPTIONS[t].0 } else { [0xC000_0005, 0xC000_0007, 0x8000_0000, 0xE06D_7363, fl.bits()][fl.bits() as usize % 5] };
        let params = [2, 2, 1, 0][fl.bits() as usize % 4];
        let rw = fl.bits() % 2;
        let answer = fl.bits() % 8;
        let had = if fl.bits() % 4 == 0 { 0x1234_5678 } else { 0 };
        let once = [0xFFFF_FFFF, 0, 1][fl.bits() as usize % 3];
        let run = |cpu: &mut dyn Cpu, f: u32| {
            ANSWERS.with(|a| a.borrow_mut().answer = answer);
            NOTED.with(|x| x.borrow_mut().clear());
            unsafe { mem::write(page, &[0u8; 0x1000]) };
            let (ptrs, rec, ctx) = (page, page + 0x100, page + 0x200);
            wr(ptrs, rec);
            wr(ptrs + 4, ctx);
            wr(rec, code);
            wr(rec + 0xC, 0x6F12_3456);
            wr(rec + 0x10, params);
            wr(rec + 0x14, rw);
            wr(rec + 0x18, 0x0BAD_F00D);
            wr(ctx + 0xBC, 0x1B);
            wr(EXCEPTION, had);
            wr(ONCE, once);
            let ret = cpu.call(f, &[ptrs]);
            (ret, NOTED.with(|x| std::mem::take(&mut *x.borrow_mut())), rd(EXCEPTION), rd(ONCE))
        };
        let (theirs, ours) = (run(cpu, FILTER), run(cpu, ours_at));
        if theirs != ours {
            r = Err(format!("Storm's filter case {t} ({code:#x}, {params}, {rw}, answers {answer}, had {had:#x}, once {once:#x}): Storm's {theirs:x?}, ours {ours:x?}"));
            break;
        }
    }
    unsafe {
        mem::write(DISPLAY.at, &kept_display);
        mem::write(TEXT, &kept_text);
    }
    wr(EXCEPTION, kept[0]);
    wr(ONCE, kept[1]);
    for (slot, v) in slots {
        wr(slot, v);
    }
    mem::unmap(page);
    r
}

pub const CATCH_UNHANDLED: super::Replacement = super::Replacement {
    eax: false,
    name: "SErrCatchUnhandledExceptions",
    at: 0x1501_6AE0,
    starts: &[0x68, 0x80, 0x68, 0x01, 0x15, 0xFF, 0x15, 0xBC, 0x11, 0x04, 0x15, 0xC3],
    pop: 0,
    handler: catch_unhandled,
    check: Some(check_catch_unhandled),
};

/// A word of SErr's set under its lock by Storm568 (read when an error's
/// shown).
const WORD_568: u32 = 0x1504_C00C;

/// `Storm568(v)` (#568, 0x150157a0): SErr's locks made the first time
/// (its counter from -1), then the word at 0x1504c00c set to `v` under
/// the first.
fn storm568(c: &mut Call) -> u64 {
    let v = c.arg(0);
    if import(c.cpu, INTERLOCKED_INCREMENT, &[ONCE]) == 0 {
        import(c.cpu, INITIALIZE_CS, &[LOCK]);
        import(c.cpu, INITIALIZE_CS, &[LOCK2]);
    } else {
        import(c.cpu, INTERLOCKED_DECREMENT, &[ONCE]);
    }
    import(c.cpu, ENTER, &[LOCK]);
    wr(WORD_568, v);
    import(c.cpu, LEAVE, &[LOCK]);
    0
}

/// `Storm460(v)` (#460, 0x15015810): the build number an error's record
/// takes (0x1504c198) set; `v` left in EAX.
fn storm460(c: &mut Call) -> u64 {
    wr(BUILD, c.arg(0));
    c.arg(0) as u64
}

/// `StormGetInstance()` (#302, 0x15035900): Storm's module.
fn get_instance(_: &mut Call) -> u64 {
    rd(MODULE) as u64
}

/// The three's: each on words of any kind (0, 1, small, any, the top
/// bit), the globals they write and the counter compared (the locks
/// already made, as the game has them), all put back after.
fn check_small(cpu: &mut dyn Cpu, name: &str, handler: fn(&mut Call) -> u64, args: usize, seen: &[u32]) -> Result<usize, String> {
    let original = super::original_of(name).ok_or("no original")?;
    let ours_at = cpu.thunk(4 * args as u16, Arc::new(handler)).map_err(|e| e.to_string())?;
    let kept: Vec<u32> = seen.iter().map(|&g| rd(g)).collect();
    let mut fl = super::softfloat::Floats(0x5EED_0460_0000_0001 ^ args as u64 ^ seen[0] as u64);
    let n = 1000;
    let mut r = Ok(n);
    for t in 0..n {
        let v = [0, 1, fl.bits() % 0x10000, fl.bits(), 0x8000_0000 | fl.bits()][fl.bits() as usize % 5];
        let before = fl.bits();
        let run = |cpu: &mut dyn Cpu, f: u32| {
            for &g in seen {
                if g != ONCE {
                    wr(g, before);
                }
            }
            let ret = cpu.call(f, &[v][..args]);
            let mut out = vec![ret];
            out.extend(seen.iter().map(|&g| rd(g)));
            out
        };
        let (theirs, ours) = (run(cpu, original), run(cpu, ours_at));
        if theirs != ours {
            r = Err(format!("{name} case {t} ({v:#x}): Storm's {theirs:x?}, ours {ours:x?}"));
            break;
        }
    }
    for (&g, v) in seen.iter().zip(kept) {
        wr(g, v);
    }
    r
}

fn check_568(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_small(cpu, STORM_568.name, storm568, 1, &[WORD_568, ONCE])
}

fn check_460(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_small(cpu, STORM_460.name, storm460, 1, &[BUILD])
}

fn check_instance(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_small(cpu, GET_INSTANCE.name, get_instance, 0, &[MODULE])
}

pub const STORM_568: super::Replacement = super::Replacement {
    eax: false,
    name: "Storm568",
    at: 0x1501_57A0,
    starts: &[0x68, 0xB0, 0x95, 0x04, 0x15, 0xFF, 0x15, 0x30, 0x11, 0x04, 0x15],
    pop: 4,
    handler: storm568,
    check: Some(check_568),
};

pub const STORM_460: super::Replacement = super::Replacement {
    eax: false,
    name: "Storm460",
    at: 0x1501_5810,
    starts: &[0x8B, 0x44, 0x24, 0x04, 0xA3, 0x98, 0xC1, 0x04, 0x15, 0xC2, 0x04, 0x00],
    pop: 4,
    handler: storm460,
    check: Some(check_460),
};

pub const GET_INSTANCE: super::Replacement = super::Replacement {
    eax: false,
    name: "StormGetInstance",
    at: 0x1503_5900,
    starts: &[0xA1, 0x34, 0x8E, 0x05, 0x15, 0xC3],
    pop: 0,
    handler: get_instance,
    check: Some(check_instance),
};

const READ_FILE: u32 = 0x1504_1150;
const DELETE_FILE: u32 = 0x1504_11A0;

/// `Storm471(buffer, max, delete)` (#471, 0x15015820): the crash
/// summaries SErrDisplayError adds to (Errors\CrashSummaries.bin, by
/// ERRORS_PATH as it writes it) read back: with a buffer and a max, the
/// file opened to read (shared, as it is) and its 0x30-byte records read
/// in turn, while there's room: one the same as one in the buffer already
/// past its first word (that one's count) counts it up, else it goes at
/// the end with a count of 1; a short read or a failed one ends it. Then
/// with `delete` the file deleted. How many records the buffer has.
fn summaries(cpu: &mut dyn Cpu, buffer: u32, max: u32, delete: u32) -> u32 {
    let path = crate::win::heap::alloc(0x104 + 0x30 + 4);
    let (rec, got) = (path + 0x104, path + 0x104 + 0x30);
    crate::hook::call_regs(cpu, ERRORS_PATH, crate::hook::Regs32 { esi: path, edi: 0, ..Default::default() }, &[0x1504_33B0, 0x1504_33C0, 0x104]);
    let mut n = 0u32;
    if buffer != 0 && max != 0 {
        let h = import(cpu, CREATE_FILE, &[path, 0x8000_0000, 3, 0, 3, 0x80, 0]);
        if h != u32::MAX {
            while n < max {
                if import(cpu, READ_FILE, &[h, rec, 0x30, got, 0]) == 0 || rd(got) != 0x30 {
                    break;
                }
                let found = (0..n).find(|&j| {
                    let e = buffer + 0x30 * j;
                    wr(rec, rd(e));
                    unsafe { mem::slice(e, 0x30) == mem::slice(rec, 0x30) }
                });
                match found {
                    Some(j) => wr(buffer + 0x30 * j, rd(buffer + 0x30 * j).wrapping_add(1)),
                    None => {
                        wr(rec, 1);
                        let r = unsafe { mem::slice(rec, 0x30) }.to_vec();
                        unsafe { mem::write(buffer + 0x30 * n, &r) };
                        n += 1;
                    }
                }
            }
            import(cpu, CLOSE_HANDLE, &[h]);
        }
    }
    if delete != 0 {
        import(cpu, DELETE_FILE, &[path]);
    }
    crate::win::heap::free(path);
    n
}

fn summaries_h(c: &mut Call) -> u64 {
    let (buffer, max, delete) = (c.arg(0), c.arg(1), c.arg(2));
    summaries(c.cpu, buffer, max, delete) as u64
}

thread_local! {
    /// The made-up CrashSummaries.bin (its bytes, how far read), whether
    /// it opens, and a read failing at a turn.
    static SUMMARIES: std::cell::RefCell<(Vec<u8>, usize, bool, usize)> = const { std::cell::RefCell::new((Vec::new(), 0, true, usize::MAX)) };
}

/// Storm471's: Storm's and ours with CreateFileA, ReadFile, CloseHandle
/// and DeleteFileA standing in (noting each call: the path's text, the
/// arguments), the file made up: none, empty, 1 to 40 records of a few
/// kinds (so some are the same past the first word, some differ in one
/// byte anywhere), a tail short of a record, a read failing; buffers of
/// room 0 to 20 records (full of 0xAA before), none; delete or not. What's
/// returned, the calls and the buffer's bytes the same.
fn check_summaries(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(STORM_471.name).ok_or("no original")?;
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let mut made: Vec<(u32, u16, Arc<dyn Fn(&mut Call) -> u64 + Send + Sync>)> = Vec::new();
    made.push((CREATE_FILE, 28, Arc::new(|c: &mut Call| {
        note(format!("CreateFileA {:?} {:x} {:x} {:x} {:x} {:x} {:x}", text(c.arg(0)), c.arg(1), c.arg(2), c.arg(3), c.arg(4), c.arg(5), c.arg(6)));
        SUMMARIES.with(|s| s.borrow_mut().1 = 0);
        if SUMMARIES.with(|s| s.borrow().2) { 0x4711 } else { u32::MAX as u64 }
    })));
    made.push((READ_FILE, 20, Arc::new(|c: &mut Call| {
        note(format!("ReadFile {:x} {:x} {:x}", c.arg(0), c.arg(2), c.arg(4)));
        SUMMARIES.with(|s| {
            let mut s = s.borrow_mut();
            let turn = NOTED.with(|n| n.borrow().iter().filter(|l| l.starts_with("ReadFile")).count()) - 1;
            if turn == s.3 {
                wr(c.arg(3), 0);
                return 0;
            }
            let k = (c.arg(2) as usize).min(s.0.len() - s.1);
            let b = s.0[s.1..s.1 + k].to_vec();
            unsafe { mem::write(c.arg(1), &b) };
            s.1 += k;
            wr(c.arg(3), k as u32);
            1
        })
    })));
    made.push((CLOSE_HANDLE, 4, Arc::new(|c: &mut Call| {
        note(format!("CloseHandle {:x}", c.arg(0)));
        1
    })));
    made.push((DELETE_FILE, 4, Arc::new(|c: &mut Call| {
        note(format!("DeleteFileA {:?}", text(c.arg(0))));
        1
    })));
    let mut slots = Vec::new();
    for (slot, pop, f) in made.drain(..) {
        let t = cpu.thunk(pop, f).map_err(|e| e.to_string())?;
        slots.push((slot, rd(slot)));
        wr(slot, t);
    }
    let mut fl = super::softfloat::Floats(0x5EED_0471_0000_0001);
    let n = 2000;
    let mut r = Ok(n);
    for t in 0..n {
        // The records: a few kinds, each a count, the build, the code,
        // the place, the stack; one in four changed in a byte.
        let kinds: Vec<[u8; 0x30]> = (0..1 + fl.bits() % 4).map(|_| {
            let mut k = [0u8; 0x30];
            for b in k.iter_mut() {
                *b = fl.bits() as u8;
            }
            k
        }).collect();
        let count = match fl.bits() % 8 {
            0 => 0,
            _ => 1 + fl.bits() % 40,
        };
        let mut file = Vec::new();
        for _ in 0..count {
            let mut k = kinds[fl.bits() as usize % kinds.len()];
            k[0..4].copy_from_slice(&fl.bits().to_le_bytes());
            if fl.bits() % 4 == 0 {
                k[4 + fl.bits() as usize % 0x2C] ^= 1 << (fl.bits() % 8);
            }
            file.extend_from_slice(&k);
        }
        if fl.bits() % 5 == 0 {
            file.extend((0..1 + fl.bits() % 0x2F).map(|_| fl.bits() as u8));
        }
        let opens = fl.bits() % 10 != 0;
        let fails = if fl.bits() % 6 == 0 { (fl.bits() % (count + 1)) as usize } else { usize::MAX };
        let max = match fl.bits() % 6 {
            0 => 0,
            _ => fl.bits() % 21,
        };
        let buffer = if fl.bits() % 12 == 0 { 0 } else { page };
        let delete = fl.bits() % 2;
        let run = |cpu: &mut dyn Cpu, ours: bool| {
            unsafe { mem::write(page, &[0xAA; 0x1000]) };
            NOTED.with(|n| n.borrow_mut().clear());
            SUMMARIES.with(|s| *s.borrow_mut() = (file.clone(), 0, opens, fails));
            let ret = if ours { summaries(cpu, buffer, max, delete) } else { cpu.call(original, &[buffer, max, delete]) };
            (ret, NOTED.with(|n| n.borrow().clone()), unsafe { mem::slice(page, 0x1000) }.to_vec())
        };
        let theirs = run(cpu, false);
        let ours = run(cpu, true);
        if theirs != ours {
            let at = theirs.2.iter().zip(&ours.2).position(|(x, y)| x != y);
            r = Err(format!("Storm471 case {t} ({count} records, max {max}, buffer {buffer:#x}, delete {delete}, opens {opens}, fails at {fails}): Storm's {} {:?}, ours {} {:?}; the buffer differs at {at:x?}", theirs.0, theirs.1, ours.0, ours.1));
            break;
        }
    }
    for (slot, v) in slots {
        wr(slot, v);
    }
    mem::unmap(page);
    r
}

pub const STORM_471: super::Replacement = super::Replacement {
    eax: false,
    name: "Storm471",
    at: 0x1501_5820,
    starts: &[0x81, 0xEC, 0x4C, 0x01, 0x00, 0x00, 0xA1, 0xF8, 0x9C, 0x04, 0x15],
    pop: 12,
    handler: summaries_h,
    check: Some(check_summaries),
};

/// `SErrSetLastError(code)` (#465, 0x15015720): Storm's last error
/// (0x1504c008) and the system's (SetLastError, its tail) set; EAX
/// SetLastError's.
fn set_last_error(c: &mut Call) -> u64 {
    let code = c.arg(0);
    wr(ERROR, code);
    import(c.cpu, SET_LAST_ERROR, &[code]) as u64
}

/// SErrSetLastError's: codes of any kind; Storm's error and the system's
/// (GetLastError) after, what's returned; both put back.
fn check_set_last_error(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(SET_LAST.name).ok_or("no original")?;
    let ours_at = cpu.thunk(4, Arc::new(set_last_error)).map_err(|e| e.to_string())?;
    // GetLastError's slot.
    let get_last = rd(0x1504_110C);
    let kept = (rd(ERROR), cpu.call(get_last, &[]));
    let mut fl = super::softfloat::Floats(0x5EED_0465_0000_0001);
    let n = 1000;
    let mut r = Ok(n);
    for t in 0..n {
        let code = [0, 0x57, 2, 0x8510_0000 | fl.bits() % 0x100, fl.bits()][fl.bits() as usize % 5];
        let run = |cpu: &mut dyn Cpu, f: u32| {
            wr(ERROR, 0xDEAD);
            let ret = cpu.call(f, &[code]);
            (ret, rd(ERROR), cpu.call(get_last, &[]))
        };
        let (theirs, ours) = (run(cpu, original), run(cpu, ours_at));
        if theirs != ours {
            r = Err(format!("SErrSetLastError case {t} ({code:#x}): Storm's {theirs:x?}, ours {ours:x?}"));
            break;
        }
    }
    wr(ERROR, kept.0);
    import(cpu, SET_LAST_ERROR, &[kept.1]);
    r
}

pub const SET_LAST: super::Replacement = super::Replacement {
    eax: false,
    name: "SErrSetLastError",
    at: 0x1501_5720,
    starts: &[0x8B, 0x44, 0x24, 0x04, 0xA3, 0x08, 0xC0, 0x04, 0x15, 0x89, 0x44, 0x24, 0x04],
    pop: 4,
    handler: set_last_error,
    check: Some(check_set_last_error),
};

/// `SMsgSetDefaultWindow(window)` (#517, worldedit.exe's): Storm's word
/// the error's message box takes its window from; 1.
fn set_default_window(c: &mut Call) -> u64 {
    wr(DEFAULT_WINDOW_IS, c.arg(0));
    1
}

/// Its word and answer, Storm's and ours, on 1000 windows.
fn check_set_default_window(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(SET_DEFAULT_WINDOW.name).ok_or("no original")?;
    let ours_at = cpu.thunk(4, Arc::new(set_default_window)).map_err(|e| e.to_string())?;
    let kept = rd(DEFAULT_WINDOW_IS);
    let mut fl = super::softfloat::Floats(0x5EED_0517_0000_0001);
    let mut r = Ok(1000);
    for _ in 0..1000 {
        let w = fl.bits();
        let [theirs, ours] = [original, ours_at].map(|f| {
            wr(DEFAULT_WINDOW_IS, !w);
            (cpu.call(f, &[w]), rd(DEFAULT_WINDOW_IS))
        });
        if theirs != ours {
            r = Err(format!("SMsgSetDefaultWindow({w:#x}): Storm's {theirs:x?}, ours {ours:x?}"));
            break;
        }
    }
    wr(DEFAULT_WINDOW_IS, kept);
    r
}

pub const SET_DEFAULT_WINDOW: super::Replacement = super::Replacement {
    eax: false,
    name: "SMsgSetDefaultWindow",
    at: 0x1502_6530,
    starts: &[0x8B, 0x44, 0x24, 0x04, 0xA3, 0xA0, 0x73, 0x05, 0x15],
    pop: 4,
    handler: set_default_window,
    check: Some(check_set_default_window),
};
