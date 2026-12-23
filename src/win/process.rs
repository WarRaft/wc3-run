//! kernel32's process: its modules by wide names, its environment, its
//! memory and its threads' registers as a debugger's functions see them.
//!
//! There is one process, the guest's own. Another (its list, one started or
//! opened), a console, a named pipe: none is there, and what asks for one
//! is refused as Windows refuses it. Nothing here reaches the host's.

use super::nls::{give_wide, put_units, wstr};
use super::sync::{self, Obj};
use super::*;
use crate::cpu;
use std::collections::BTreeMap;

const ERROR_ACCESS_DENIED: u32 = 5;
const ERROR_NOT_SUPPORTED: u32 = 50;
const ERROR_INVALID_PARAMETER: u32 = 87;
const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
const ERROR_MOD_NOT_FOUND: u32 = 126;
const ERROR_ENVVAR_NOT_FOUND: u32 = 203;
const ERROR_PARTIAL_COPY: u32 = 299;

/// GetCurrentProcess', GetCurrentThread's.
const PROCESS: u32 = 0xFFFF_FFFF;
const THREAD: u32 = 0xFFFF_FFFE;

fn fail(e: u32) -> u64 {
    set_last_error(e);
    0
}

/// `n` arguments, refused with `e`.
fn refused(n: u16, name: &str, e: u32) -> Imp {
    let name = name.to_string();
    stdcall(n, move |_| {
        log::debug!("{name}: refused ({e})");
        fail(e)
    })
}

/// The guest's environment: its own, empty as it starts (the host's isn't
/// its to read), names upper case → as set and the value.
static ENVIRONMENT: Mutex<BTreeMap<String, (String, String)>> = Mutex::new(BTreeMap::new());

fn environment() -> std::sync::MutexGuard<'static, BTreeMap<String, (String, String)>> {
    ENVIRONMENT.lock().unwrap_or_else(|e| e.into_inner())
}

/// SetEnvironmentVariable: no value takes it away.
fn set_variable(name: &str, value: Option<String>) -> u64 {
    if name.is_empty() || name[1..].contains('=') {
        return fail(ERROR_INVALID_PARAMETER);
    }
    let key = name.to_uppercase();
    match value {
        Some(v) => {
            environment().insert(key, (name.to_string(), v));
        }
        None => {
            environment().remove(&key);
        }
    }
    1
}

/// The strings `name=value`, a NUL after each and one more at the end.
fn environment_block() -> String {
    let e = environment();
    let mut s: String = e.values().map(|(n, v)| format!("{n}={v}\0")).collect();
    if s.is_empty() {
        s.push('\0');
    }
    s.push('\0');
    s
}

/// Whether a process' handle is the guest's own (no other can be had).
fn ours(process: u32) -> bool {
    process == PROCESS
}

/// ReadProcessMemory and WriteProcessMemory (`write`): as much as asked, or
/// nothing.
fn copy(process: u32, there: u32, here: u32, len: u32, done: u32, write: bool) -> u64 {
    if !ours(process) {
        return fail(ERROR_INVALID_HANDLE);
    }
    let ok = len == 0 || mem::readable(there, len) && mem::readable(here, len);
    if ok && len != 0 {
        let (to, from) = if write { (there, here) } else { (here, there) };
        unsafe { mem::copy(to, from, len) };
    }
    if done != 0 {
        unsafe { mem::write_u32(done, if ok { len } else { 0 }) };
    }
    if ok { 1 } else { fail(ERROR_PARTIAL_COPY) }
}

/// Whether a thread's handle is the calling one's.
fn is_current(h: u32) -> bool {
    h == THREAD || sync::thread_id(h) == Some(thread::id())
}

/// GetThreadContext's CONTEXT (x86) of the thread that asks: as it is when
/// the call returns. No debug register is ever set here.
fn context(c: &Call, at: u32) -> u64 {
    let put = |o: u32, v: u32| unsafe { mem::write_u32(at + o, v) };
    let asked = unsafe { mem::read_u32(at) };
    if asked & 0x1_0000 == 0 {
        return fail(ERROR_INVALID_PARAMETER); // not an x86 one
    }
    if asked & 0x10 != 0 {
        for o in (4..0x1C).step_by(4) {
            put(o, 0);
        }
    }
    if asked & 4 != 0 {
        // GS, FS, ES, DS as Windows' 32-bit programs have them.
        for (o, v) in [(0x8C, 0x2B), (0x90, 0x53), (0x94, 0x2B), (0x98, 0x2B)] {
            put(o, v);
        }
    }
    if asked & 2 != 0 {
        for (o, v) in [(0x9C, c.edi), (0xA0, c.esi), (0xA4, c.ebx), (0xA8, c.edx), (0xAC, c.ecx), (0xB0, c.eax)] {
            put(o, v);
        }
    }
    if asked & 1 != 0 {
        let back = unsafe { mem::read_u32(c.esp) };
        for (o, v) in [(0xB4, c.ebp), (0xB8, back), (0xBC, 0x23), (0xC0, 0x202), (0xC4, c.esp + 12), (0xC8, 0x2B)] {
            put(o, v);
        }
    }
    // The floating point's and the extended ones aren't given: said so.
    put(0, asked & !0x28);
    1
}

/// The thread that calls ends with `code` (`ExitThread`).
///
/// Its call from [`thread::spawn`] is made to return: this one goes back to
/// where that one would (the address under its argument, at the top of the
/// stack). With calls of ours between (a callback that ends the thread),
/// those can't be left: the thread is told ended and sleeps for good.
fn exit_thread(c: &mut Call, code: u32) -> u64 {
    let top = unsafe { mem::read_u32(thread::teb() + 4) } - 16 - 8;
    let home = unsafe { mem::read_u32(top) };
    let between = (c.esp + 4..top).step_by(4).any(|a| unsafe { mem::read_u32(a) } == home);
    let handle = sync::thread_handle(thread::id());
    if thread::spawned() && cpu::emulated() && !between {
        unsafe { mem::write_u32(c.esp, home) };
        return code as u64;
    }
    log::debug!("thread {:#x} ends in a callback: asleep from here", thread::id());
    tls::thread_ends(c.cpu);
    if let Some(h) = handle {
        sync::thread_ended(h, code);
    }
    loop {
        std::thread::park();
    }
}

/// The three standard handles, SetStdHandle's in place of ours.
fn std_handles() -> std::sync::MutexGuard<'static, [u32; 3]> {
    static STD: OnceLock<Mutex<[u32; 3]>> = OnceLock::new();
    STD.get_or_init(|| Mutex::new(["stdin", "stdout", "stderr"].map(|n| sync::add(Obj::Other(n))))).lock().unwrap_or_else(|e| e.into_inner())
}

/// STD_INPUT_HANDLE (-10), -11, -12: which of them.
fn std_index(n: u32) -> Option<usize> {
    ((-10i32).wrapping_sub(n as i32) as usize).lt(&3).then(|| (-10 - n as i32) as usize)
}

/// GetModuleHandle: a module loaded, or a system one we have.
pub fn module_handle(name: &str) -> u64 {
    match loader::find(name) {
        Some(b) => b as u64,
        None if is_system(name) => kernel32::system_dll(name) as u64,
        None => fail(ERROR_MOD_NOT_FOUND),
    }
}

fn program() -> u64 {
    loader::find("war3.exe").unwrap_or(0x40_0000) as u64
}

/// LoadLibraryEx: `flags` 0x800 looks only among the system's; one loaded
/// as data (2, 0x20, 0x40) isn't something we do.
fn load_library(c: &mut Call, name: &str, flags: u32) -> u64 {
    if flags & 0x62 != 0 {
        log::warn!("LoadLibraryEx({name}, {flags:#x}): as data, which isn't one we do");
        return fail(ERROR_NOT_SUPPORTED);
    }
    if flags & 0x800 != 0 {
        return if is_system(name) { kernel32::system_dll(name) as u64 } else { fail(ERROR_MOD_NOT_FOUND) };
    }
    kernel32::load_library(c, name)
}

pub fn get(name: &str) -> Imp {
    match name {
        // The program
        "GetCommandLineW" => stdcall(0, |_| {
            static AT: OnceLock<u32> = OnceLock::new();
            *AT.get_or_init(|| {
                let s = kernel32::command_line();
                let n = s.encode_utf16().count() as u32 + 1;
                let at = heap::alloc(2 * n);
                give_wide(at, n, s);
                at
            }) as u64
        }),
        "GetStartupInfoW" => stdcall(1, |c| {
            let mut b = [0u8; 68];
            b[0] = 68;
            unsafe { mem::write(c.arg(0), &b) };
            0
        }),
        "GetEnvironmentStringsW" => stdcall(0, |_| {
            let v: Vec<u16> = environment_block().encode_utf16().collect();
            let at = heap::alloc(2 * v.len() as u32);
            put_units(at, &v);
            at as u64
        }),
        "GetEnvironmentStrings" | "GetEnvironmentStringsA" => stdcall(0, |_| new_cstr(&environment_block()) as u64),
        "FreeEnvironmentStringsW" | "FreeEnvironmentStringsA" => stdcall(1, |c| heap::free(c.arg(0)) as u64),
        "GetEnvironmentVariableW" => stdcall(3, |c| match environment().get(&wstr(c.arg(0)).to_uppercase()) {
            Some((_, v)) => {
                set_last_error(0);
                give_wide(c.arg(1), c.arg(2), v)
            }
            None => fail(ERROR_ENVVAR_NOT_FOUND),
        }),
        "GetEnvironmentVariableA" => stdcall(3, |c| match environment().get(&cstr(c.arg(0)).to_uppercase()) {
            Some((_, v)) => {
                set_last_error(0);
                let n = v.chars().count() as u32;
                if c.arg(2) <= n { n as u64 + 1 } else { put_cstr(c.arg(1), c.arg(2), v) as u64 }
            }
            None => fail(ERROR_ENVVAR_NOT_FOUND),
        }),
        "SetEnvironmentVariableW" => stdcall(2, |c| set_variable(&wstr(c.arg(0)), (c.arg(1) != 0).then(|| wstr(c.arg(1))))),
        "SetEnvironmentVariableA" => stdcall(2, |c| set_variable(&cstr(c.arg(0)), (c.arg(1) != 0).then(|| cstr(c.arg(1))))),
        "OutputDebugStringW" => stdcall(1, |c| {
            log::info!("debug: {}", wstr(c.arg(0)).trim_end());
            0
        }),
        "GetStdHandle" => stdcall(1, |c| match std_index(c.arg(0)) {
            Some(i) => std_handles()[i] as u64,
            None => {
                set_last_error(ERROR_INVALID_HANDLE);
                INVALID
            }
        }),
        "SetStdHandle" => stdcall(2, |c| match std_index(c.arg(0)) {
            Some(i) => {
                std_handles()[i] = c.arg(1);
                1
            }
            None => fail(ERROR_INVALID_HANDLE),
        }),

        // Modules
        "GetModuleHandleW" => stdcall(1, |c| if c.arg(0) == 0 { program() } else { module_handle(&wstr(c.arg(0))) }),
        // (flags, name or an address in it, where its handle goes)
        "GetModuleHandleExW" => stdcall(3, |c| {
            let (flags, name) = (c.arg(0), c.arg(1));
            let h = if name == 0 {
                program()
            } else if flags & 4 != 0 {
                loader::base_of(name).map_or_else(|| fail(ERROR_MOD_NOT_FOUND), u64::from)
            } else {
                module_handle(&wstr(name))
            };
            unsafe { mem::write_u32(c.arg(2), h as u32) };
            (h != 0) as u64
        }),
        // One that doesn't fit is cut, and the size given said full.
        "GetModuleFileNameW" => stdcall(3, |c| {
            let Some(p) = kernel32::module_path(c.arg(0)) else { return fail(ERROR_MOD_NOT_FOUND) };
            let (at, size) = (c.arg(1), c.arg(2));
            let v: Vec<u16> = p.encode_utf16().chain([0]).collect();
            if size == 0 {
                return fail(ERROR_INSUFFICIENT_BUFFER);
            }
            if size as usize >= v.len() {
                set_last_error(0);
                put_units(at, &v);
                return v.len() as u64 - 1;
            }
            put_units(at, &v[..size as usize - 1]);
            put_units(at + 2 * (size - 1), &[0]);
            set_last_error(ERROR_INSUFFICIENT_BUFFER);
            size as u64
        }),
        "LoadLibraryW" => stdcall(1, |c| {
            let n = wstr(c.arg(0));
            load_library(c, &n, 0)
        }),
        "LoadLibraryExW" => stdcall(3, |c| {
            let n = wstr(c.arg(0));
            load_library(c, &n, c.arg(2))
        }),
        // (process, module, MODULEINFO: base, size, entry; its size)
        "K32GetModuleInformation" => stdcall(4, |c| {
            if !ours(c.arg(0)) {
                return fail(ERROR_INVALID_HANDLE);
            }
            let base = if c.arg(1) == 0 { program() as u32 } else { c.arg(1) };
            if loader::base_of(base) != Some(base) {
                return fail(ERROR_INVALID_HANDLE);
            }
            if c.arg(3) < 12 {
                return fail(ERROR_INSUFFICIENT_BUFFER);
            }
            unsafe {
                let pe = base + mem::read_u32(base + 0x3C);
                let entry = mem::read_u32(pe + 0x28);
                for (i, v) in [base, mem::read_u32(pe + 0x50), if entry == 0 { 0 } else { base + entry }].into_iter().enumerate() {
                    mem::write_u32(c.arg(2) + 4 * i as u32, v);
                }
            }
            1
        }),

        // Threads
        "ExitThread" => stdcall(1, |c| {
            let code = c.arg(0);
            exit_thread(c, code)
        }),
        "FreeLibraryAndExitThread" => stdcall(2, |c| {
            let code = c.arg(1);
            exit_thread(c, code)
        }),
        // A running thread can't be stopped from outside it here (its code
        // is the host's as much as the guest's): refused, so who patches
        // code with the others stopped (Detours' DetourUpdateThread, only
        // ever given the current one by what we run) knows it isn't. Itself
        // or one not begun yet, as Windows.
        "SuspendThread" => stdcall(1, |c| {
            let h = if c.arg(0) == THREAD { sync::thread_handle(thread::id()) } else { Some(c.arg(0)) };
            match h.and_then(|h| sync::suspend(h, thread::id())) {
                Some(before) => before as u64,
                None => {
                    set_last_error(ERROR_ACCESS_DENIED);
                    INVALID
                }
            }
        }),
        "GetThreadContext" => stdcall(2, |c| if is_current(c.arg(0)) { context(c, c.arg(1)) } else { fail(ERROR_ACCESS_DENIED) }),
        // The debug registers cleared (they always are); no thread's others.
        "SetThreadContext" => stdcall(2, |c| {
            let at = c.arg(1);
            let r = |o: u32| unsafe { mem::read_u32(at + o) };
            let clear = r(0) & 0x7F == 0x10 && (4..0x1C).step_by(4).all(|o| r(o) == 0);
            if is_current(c.arg(0)) && clear { 1 } else { fail(ERROR_ACCESS_DENIED) }
        }),

        // The process' memory, and other processes
        "ReadProcessMemory" => stdcall(5, |c| copy(c.arg(0), c.arg(1), c.arg(2), c.arg(3), c.arg(4), false)),
        "WriteProcessMemory" => stdcall(5, |c| copy(c.arg(0), c.arg(1), c.arg(2), c.arg(3), c.arg(4), true)),
        // (process, code)
        "TerminateProcess" => stdcall(2, |c| {
            if !ours(c.arg(0)) {
                return fail(ERROR_INVALID_HANDLE);
            }
            log::info!("TerminateProcess({:#x})", c.arg(1));
            super::exit(c.arg(1) as i32)
        }),
        "GetExitCodeProcess" => stdcall(2, |c| {
            if !ours(c.arg(0)) {
                return fail(ERROR_INVALID_HANDLE);
            }
            unsafe { mem::write_u32(c.arg(1), 0x103) }; // STILL_ACTIVE
            1
        }),
        "CreateProcessW" => stdcall(10, |c| {
            log::warn!("CreateProcess({}, {}): refused", wstr(c.arg(0)), wstr(c.arg(1)));
            fail(ERROR_ACCESS_DENIED)
        }),
        "CreateToolhelp32Snapshot" => stdcall(2, |_| {
            log::debug!("CreateToolhelp32Snapshot: refused");
            set_last_error(ERROR_ACCESS_DENIED);
            INVALID
        }),
        "Process32First" | "Process32Next" => refused(2, name, ERROR_INVALID_HANDLE),

        // Pipes
        "CreateNamedPipeA" => stdcall(8, |c| {
            // A mod's own, its launcher (we) at the other end.
            if let Some(p) = crate::mods::pipe(&cstr(c.arg(0))) {
                set_last_error(0);
                return sync::add(sync::Obj::Pipe(p)) as u64;
            }
            log::debug!("CreateNamedPipe({}): refused", cstr(c.arg(0)));
            set_last_error(ERROR_ACCESS_DENIED);
            INVALID
        }),
        // Its launcher is there while it has something to say; no other
        // comes after.
        "ConnectNamedPipe" => stdcall(2, |c| {
            let Some(p) = sync::pipe(c.arg(0)) else {
                set_last_error(ERROR_INVALID_HANDLE);
                return 0;
            };
            while p.is_empty() {
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
            1
        }),
        "DisconnectNamedPipe" => stdcall(1, |c| {
            if sync::pipe(c.arg(0)).is_some() {
                return 1;
            }
            set_last_error(ERROR_INVALID_HANDLE);
            0
        }),
        "SetNamedPipeHandleState" => stdcall(4, |c| {
            if sync::pipe(c.arg(0)).is_some() {
                return 1;
            }
            set_last_error(ERROR_INVALID_HANDLE);
            0
        }),
        // Only how much there is (no one asks for the bytes themselves).
        "PeekNamedPipe" => stdcall(6, |c| {
            let Some(p) = sync::pipe(c.arg(0)) else {
                set_last_error(ERROR_INVALID_HANDLE);
                return 0;
            };
            let n = p.waiting() as u32;
            for (at, v) in [(c.arg(3), 0), (c.arg(4), n), (c.arg(5), n)] {
                if at != 0 {
                    unsafe { mem::write_u32(at, v) };
                }
            }
            1
        }),

        // A console: a window's program has none, and gets none
        "AllocConsole" => refused(0, name, ERROR_ACCESS_DENIED),
        "AttachConsole" => refused(1, name, ERROR_INVALID_HANDLE),
        "GetConsoleWindow" => stdcall(0, |_| 0),
        "GetConsoleMode" => refused(2, name, ERROR_INVALID_HANDLE),
        "GetConsoleOutputCP" => refused(0, name, ERROR_INVALID_HANDLE),
        "SetConsoleCP" | "SetConsoleOutputCP" | "SetConsoleTitleA" => refused(1, name, ERROR_INVALID_HANDLE),
        "ReadConsoleW" | "WriteConsoleW" => refused(5, name, ERROR_INVALID_HANDLE),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_handles_by_number() {
        assert_eq!([-10, -11, -12, -13, -9, 0].map(|n: i32| std_index(n as u32)), [Some(0), Some(1), Some(2), None, None, None]);
    }

    #[test]
    fn the_environment_is_the_guests_own() {
        assert_eq!(environment_block(), "\0\0", "none of the host's");
        set_variable("Path", Some("C:\\x".into()));
        set_variable("a", Some(String::new()));
        assert_eq!(environment_block(), "a=\0Path=C:\\x\0\0");
        set_variable("PATH", None);
        set_variable("A", None);
        assert_eq!(environment_block(), "\0\0");
    }
}
