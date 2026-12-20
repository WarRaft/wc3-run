//! kernel32 (and the ntdll functions it forwards to).

use super::sync::{self, Obj};
use super::*;
use std::io::SeekFrom;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Instant, SystemTime};

/// Game.dll's message pump's sleep in the background: where it returns to.
const BACKGROUND_SLEEP: u32 = 0x6F6C_68E8;

static CMDLINE: OnceLock<String> = OnceLock::new();
static START: OnceLock<Instant> = OnceLock::new();

/// The program's command line as the guest sees it (`"C:\...\War3.exe" -window`).
pub fn set_command_line(args: &[String]) {
    let exe = format!("{}\\War3.exe", fs::ROOT);
    let mut s = format!("\"{exe}\"");
    for a in args {
        s.push(' ');
        s.push_str(a);
    }
    let _ = CMDLINE.set(s);
    let _ = START.set(Instant::now());
}

pub fn command_line() -> &'static str {
    CMDLINE.get().map(|s| s.as_str()).unwrap_or("War3.exe")
}

/// Handles of the system's DLLs (`LoadLibrary("d3d8.dll")`): not mapped,
/// only names for `GetProcAddress`.
static SYSTEM_DLLS: Mutex<Vec<String>> = Mutex::new(Vec::new());
const SYSTEM_BASE: u32 = 0x7F00_0000;

fn system_dll(name: &str) -> u32 {
    let n = name.rsplit(['\\', '/']).next().unwrap_or(name).to_ascii_lowercase();
    let n = if n.contains('.') { n } else { n + ".dll" };
    let mut l = SYSTEM_DLLS.lock().unwrap();
    let i = l.iter().position(|x| *x == n).unwrap_or_else(|| {
        l.push(n);
        l.len() - 1
    });
    SYSTEM_BASE + 0x10000 * i as u32
}

fn system_dll_name(h: u32) -> Option<String> {
    let i = h.checked_sub(SYSTEM_BASE)? / 0x10000;
    SYSTEM_DLLS.lock().unwrap().get(i as usize).cloned()
}

/// The DLLs the game asks the system for that we have.
pub fn is_system(name: &str) -> bool {
    let n = name.rsplit(['\\', '/']).next().unwrap_or(name).to_ascii_lowercase();
    let n = n.trim_end_matches(".dll");
    matches!(
        n,
        "kernel32" | "user32" | "gdi32" | "advapi32" | "ntdll" | "msvcr80" | "ws2_32" | "wsock32" | "winmm" | "imm32" | "dsound" | "d3d8"
            | "opengl32" | "ole32" | "shell32" | "comctl32" | "comdlg32" | "version" | "wininet" | "mswsock"
    )
}

fn module_path(h: u32) -> Option<String> {
    let base = if h == 0 { loader::find("war3.exe").or_else(|| loader::find("worldedit.exe"))? } else { h };
    let p = loader::path(base)?;
    Some(format!("{}\\{}", fs::ROOT, p.file_name()?.to_string_lossy()))
}

fn ticks() -> u64 {
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

fn now_filetime() -> u64 {
    fs::filetime(SystemTime::now())
}

/// FILETIME → SYSTEMTIME (UTC).
fn systemtime(at: u32, ft: u64) {
    let secs = (ft / 10_000_000).saturating_sub(11_644_473_600) as i64;
    let ms = (ft / 10_000 % 1000) as u16;
    let days = secs.div_euclid(86400);
    let sod = secs.rem_euclid(86400);
    // civil from days (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    let wd = (days + 4).rem_euclid(7);
    let v: [u16; 8] = [y as u16, m as u16, wd as u16, d as u16, (sod / 3600) as u16, (sod / 60 % 60) as u16, (sod % 60) as u16, ms];
    let b: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
    unsafe { mem::write(at, &b) };
}

/// SYSTEMTIME → FILETIME.
fn from_systemtime(at: u32) -> u64 {
    let r = |i: u32| unsafe { mem::read_u16(at + 2 * i) } as i64;
    let (y, m, d) = (r(0), r(1), r(3));
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let secs = days * 86400 + r(4) * 3600 + r(5) * 60 + r(6);
    ((secs + 11_644_473_600) as u64) * 10_000_000 + r(7) as u64 * 10_000
}

fn put_u64(at: u32, v: u64) {
    unsafe { mem::write(at, &v.to_le_bytes()) }
}

fn atomic(at: u32) -> &'static AtomicU32 {
    unsafe { &*(at as usize as *const AtomicU32) }
}

fn fill_find(at: u32, name: &str, m: &std::fs::Metadata) {
    let mut b = vec![0u8; 320];
    b[0..4].copy_from_slice(&fs::attributes(m).to_le_bytes());
    let ft = |t: std::io::Result<SystemTime>| fs::filetime(t.unwrap_or(SystemTime::UNIX_EPOCH)).to_le_bytes();
    b[4..12].copy_from_slice(&ft(m.created()));
    b[12..20].copy_from_slice(&ft(m.accessed()));
    b[20..28].copy_from_slice(&ft(m.modified()));
    let size = if m.is_dir() { 0 } else { m.len() };
    b[28..32].copy_from_slice(&((size >> 32) as u32).to_le_bytes());
    b[32..36].copy_from_slice(&(size as u32).to_le_bytes());
    let n: Vec<u8> = name.bytes().take(259).collect();
    b[44..44 + n.len()].copy_from_slice(&n);
    unsafe { mem::write(at, &b) };
}

fn next_find(h: u32, at: u32) -> bool {
    match sync::with_find(h, |f| f.left.pop()).flatten() {
        Some((n, m)) => {
            fill_find(at, &n, &m);
            true
        }
        None => {
            set_last_error(ERROR_NO_MORE_FILES);
            false
        }
    }
}

static TLS_USED: Mutex<u64> = Mutex::new(0);

/// An OVERLAPPED's offset (Offset, OffsetHigh at +8, +12).
fn overlapped_offset(ov: u32) -> u64 {
    unsafe { (mem::read_u32(ov + 12) as u64) << 32 | mem::read_u32(ov + 8) as u64 }
}

/// The command line as `GetCommandLineA` gives it (made once).
pub fn command_line_a() -> u32 {
    static AT: OnceLock<u32> = OnceLock::new();
    *AT.get_or_init(|| new_cstr(command_line()))
}

pub fn get(name: &str) -> Imp {
    match name {
        // Critical sections
        "InitializeCriticalSection" | "RtlInitializeCriticalSection" => stdcall(1, |c| {
            sync::init_section(c.arg(0), 0);
            0
        }),
        "DeleteCriticalSection" | "RtlDeleteCriticalSection" => stdcall(1, |_| 0),
        "InitializeCriticalSectionAndSpinCount" => stdcall(2, |c| {
            sync::init_section(c.arg(0), c.arg(1));
            1
        }),
        "EnterCriticalSection" | "RtlEnterCriticalSection" => stdcall(1, |c| {
            sync::CALLER.with(|x| x.set(unsafe { mem::read_u32(c.esp) }));
            sync::enter(c.arg(0), false);
            0
        }),
        "TryEnterCriticalSection" | "RtlTryEnterCriticalSection" => stdcall(1, |c| sync::enter(c.arg(0), true) as u64),
        "LeaveCriticalSection" | "RtlLeaveCriticalSection" => stdcall(1, |c| {
            sync::leave(c.arg(0));
            0
        }),

        // Errors
        "GetLastError" => stdcall(0, |_| last_error() as u64),
        "SetLastError" => stdcall(1, |c| {
            set_last_error(c.arg(0));
            0
        }),
        "SetErrorMode" => stdcall(1, |_| 0),
        // The filter kept, the one before given back (as Windows); not
        // called (exceptions are the emulator's).
        "SetUnhandledExceptionFilter" => stdcall(1, |c| {
            static FILTER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            FILTER.swap(c.arg(0), std::sync::atomic::Ordering::Relaxed) as u64
        }),
        "UnhandledExceptionFilter" => stdcall(1, |_| 0),
        "IsDebuggerPresent" => stdcall(0, |_| 0),
        "OutputDebugStringA" => stdcall(1, |c| {
            log::info!("debug: {}", cstr(c.arg(0)).trim_end());
            0
        }),
        "FormatMessageA" => stdcall(7, |_| 0),

        // The system
        "GetVersion" => stdcall(0, |_| 0x0A28_0105), // XP SP3: 5.1.2600
        "GetVersionExA" => stdcall(1, |c| {
            let at = c.arg(0);
            unsafe {
                for (o, v) in [(4, 5), (8, 1), (12, 2600), (16, 2)] {
                    mem::write_u32(at + o, v);
                }
            }
            put_cstr(at + 20, 128, "Service Pack 3");
            if unsafe { mem::read_u32(at) } >= 156 {
                unsafe { mem::write(at + 148, &[3, 0, 0, 0, 0, 0, 1, 0]) };
            }
            1
        }),
        "GetSystemInfo" => stdcall(1, |c| {
            let v: [u32; 9] = [0, 0x1000, 0x10000, 0x7FFE_FFFF, 0xF, 4, 586, 0x10000, 0x0006_0006];
            let b: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
            unsafe { mem::write(c.arg(0), &b) };
            0
        }),
        "GlobalMemoryStatus" => stdcall(1, |c| {
            let v: [u32; 8] = [32, 30, 0x7FFF_FFFF, 0x6000_0000, 0x7FFF_FFFF, 0x6000_0000, 0x7FFE_0000, 0x7000_0000];
            let b: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
            unsafe { mem::write(c.arg(0), &b) };
            0
        }),
        "IsProcessorFeaturePresent" => stdcall(1, |c| matches!(c.arg(0), 2 | 3 | 6 | 7 | 10) as u64),
        "GetACP" => stdcall(0, |_| 1252),
        "GetOEMCP" => stdcall(0, |_| 437),
        "GetCPInfo" => stdcall(2, |c| {
            let mut b = [0u8; 20];
            b[0] = 1;
            b[4] = b'?';
            unsafe { mem::write(c.arg(1), &b) };
            1
        }),
        "GetUserDefaultLCID" | "GetSystemDefaultLCID" | "GetThreadLocale" => stdcall(0, |_| 0x409),
        "GetSystemDefaultUILanguage" | "GetUserDefaultUILanguage" | "GetUserDefaultLangID" | "GetSystemDefaultLangID" => stdcall(0, |_| 0x409),
        "GetLocaleInfoA" => stdcall(4, |_| 0),
        "GetComputerNameA" => stdcall(2, |c| {
            let n = put_cstr(c.arg(0), unsafe { mem::read_u32(c.arg(1)) }, "WC3RUN");
            unsafe { mem::write_u32(c.arg(1), n) };
            1
        }),
        "GetWindowsDirectoryA" => stdcall(2, |c| put_cstr(c.arg(0), c.arg(1), "C:\\Windows") as u64),
        "GetSystemDirectoryA" => stdcall(2, |c| put_cstr(c.arg(0), c.arg(1), "C:\\Windows\\System32") as u64),
        "GetDriveTypeA" => stdcall(1, |_| 3),
        "GetDiskFreeSpaceA" => stdcall(5, |c| {
            for (i, v) in [(1, 8), (2, 512), (3, 0x0100_0000), (4, 0x0200_0000)] {
                if c.arg(i) != 0 {
                    unsafe { mem::write_u32(c.arg(i), v) };
                }
            }
            1
        }),
        "GetDiskFreeSpaceExA" => stdcall(4, |c| {
            for i in 1..4 {
                if c.arg(i) != 0 {
                    put_u64(c.arg(i), 64 << 30);
                }
            }
            1
        }),
        "GetVolumeInformationA" => stdcall(8, |c| {
            put_cstr(c.arg(1), c.arg(2), "WC3");
            if c.arg(3) != 0 {
                unsafe { mem::write_u32(c.arg(3), 0x1234_5678) };
            }
            if c.arg(4) != 0 {
                unsafe { mem::write_u32(c.arg(4), 255) };
            }
            if c.arg(5) != 0 {
                unsafe { mem::write_u32(c.arg(5), 0x2) };
            }
            put_cstr(c.arg(6), c.arg(7), "NTFS");
            1
        }),
        "GetProfileStringA" => stdcall(5, |c| put_cstr(c.arg(3), c.arg(4), &cstr(c.arg(2))) as u64),

        // The process
        "GetCommandLineA" => stdcall(0, |_| command_line_a() as u64),
        "GetStartupInfoA" => stdcall(1, |c| {
            let mut b = [0u8; 68];
            b[0] = 68;
            unsafe { mem::write(c.arg(0), &b) };
            0
        }),
        "GetEnvironmentStringsW" | "GetEnvironmentStrings" | "GetEnvironmentStringsA" => stdcall(0, |_| heap::alloc(4) as u64),
        "FreeEnvironmentStringsW" | "FreeEnvironmentStringsA" => stdcall(1, |c| heap::free(c.arg(0)) as u64),
        "GetEnvironmentVariableA" => stdcall(3, |c| {
            set_last_error(203);
            let _ = c;
            0
        }),
        "SetEnvironmentVariableA" => stdcall(2, |_| 1),
        "GetCurrentProcess" => stdcall(0, |_| INVALID),
        "GetCurrentThread" => stdcall(0, |_| 0xFFFF_FFFE),
        "GetCurrentProcessId" => stdcall(0, |_| std::process::id() as u64),
        "GetCurrentThreadId" => stdcall(0, |_| thread::id() as u64),
        "ExitProcess" | "TerminateProcess" => stdcall(1, |c| {
            log::info!("ExitProcess({:#x})", c.arg(0));
            super::exit(c.arg(0) as i32)
        }),
        "GetStdHandle" => stdcall(1, |c| {
            static STD: OnceLock<[u32; 3]> = OnceLock::new();
            let h = STD.get_or_init(|| [sync::add(Obj::Other("stdin")), sync::add(Obj::Other("stdout")), sync::add(Obj::Other("stderr"))]);
            match c.arg(0) as i32 {
                -10 => h[0] as u64,
                -11 => h[1] as u64,
                -12 => h[2] as u64,
                _ => INVALID,
            }
        }),
        "GetFileType" => stdcall(1, |c| if sync::file(c.arg(0)).is_some() { 1 } else { 2 }),
        "SetHandleCount" => stdcall(1, |c| c.arg(0) as u64),
        "CloseHandle" => stdcall(1, |c| sync::close(c.arg(0)) as u64),
        "DuplicateHandle" => stdcall(7, |c| {
            if c.arg(3) != 0 {
                unsafe { mem::write_u32(c.arg(3), c.arg(1)) };
            }
            1
        }),

        // Modules
        "GetModuleHandleA" => stdcall(1, |c| {
            if c.arg(0) == 0 {
                return loader::find("war3.exe").unwrap_or(0x400000) as u64;
            }
            let n = cstr(c.arg(0));
            loader::find(&n).map(|b| b as u64).unwrap_or_else(|| if is_system(&n) { system_dll(&n) as u64 } else { 0 })
        }),
        "GetModuleFileNameA" => stdcall(3, |c| match module_path(c.arg(0)) {
            Some(p) => put_cstr(c.arg(1), c.arg(2), &p) as u64,
            None => 0,
        }),
        "LoadLibraryA" | "LoadLibraryExA" => {
            let n = if name == "LoadLibraryA" { 1 } else { 3 };
            stdcall(n, |c| {
                let name = cstr(c.arg(0));
                match loader::load(c.cpu, &name, false) {
                    Ok(Some(b)) => b as u64,
                    Ok(None) if is_system(&name) => system_dll(&name) as u64,
                    Ok(None) => {
                        log::warn!("LoadLibrary({name}): none");
                        set_last_error(126);
                        0
                    }
                    Err(e) => {
                        log::error!("LoadLibrary({name}): {e}");
                        0
                    }
                }
            })
        }
        "FreeLibrary" | "DisableThreadLibraryCalls" => stdcall(1, |_| 1),
        // A C runtime's (a later one a mod brings): the pointer as it is.
        "EncodePointer" | "DecodePointer" | "EncodeSystemPointer" | "DecodeSystemPointer" => stdcall(1, |c| c.arg(0) as u64),
        "GetProcAddress" => stdcall(2, |c| {
            let (h, p) = (c.arg(0), c.arg(1));
            let sym = if p < 0x10000 { format!("#{p}") } else { cstr(p) };
            if let Some(dll) = system_dll_name(h) {
                // One we have none of: NULL, as a Windows without it (who asks so is ready for it).
                return super::import_if_any(c.cpu, &dll, &sym).map(u64::from).unwrap_or_else(|| {
                    log::warn!("GetProcAddress({dll}, {sym}): none");
                    set_last_error(127);
                    0
                });
            }
            loader::export(h, &sym).map(|a| a as u64).unwrap_or_else(|| {
                log::warn!("GetProcAddress({}, {sym}): none", loader::describe(h));
                0
            })
        }),

        // Memory
        "GetProcessHeap" => stdcall(0, |_| thread::PROCESS_HEAP as u64),
        "HeapCreate" => stdcall(3, |_| thread::PROCESS_HEAP as u64),
        "HeapDestroy" => stdcall(1, |_| 1),
        "HeapAlloc" | "RtlAllocateHeap" => stdcall(3, |c| heap::alloc(c.arg(2)) as u64),
        "HeapFree" | "RtlFreeHeap" => stdcall(3, |c| (c.arg(2) == 0 || heap::free(c.arg(2))) as u64),
        "HeapReAlloc" | "RtlReAllocateHeap" => stdcall(4, |c| heap::realloc(c.arg(2), c.arg(3)) as u64),
        "HeapSize" | "RtlSizeHeap" => stdcall(3, |c| heap::size(c.arg(2)).map(|s| s as u64).unwrap_or(INVALID)),
        "HeapValidate" => stdcall(3, |_| 1),
        "GlobalAlloc" | "LocalAlloc" => stdcall(2, |c| heap::alloc(c.arg(1)) as u64),
        "GlobalFree" | "LocalFree" => stdcall(1, |c| {
            heap::free(c.arg(0));
            0
        }),
        // A block's handle is the block: never moved.
        "GlobalLock" => stdcall(1, |c| c.arg(0) as u64),
        "GlobalUnlock" => stdcall(1, |_| 1),
        "GlobalSize" => stdcall(1, |c| heap::size(c.arg(0)).unwrap_or(0) as u64),
        "VirtualAlloc" => stdcall(4, |c| {
            let (at, size, kind) = (c.arg(0), c.arg(1), c.arg(2));
            if at != 0 && kind & 0x2000 == 0 {
                // Committing what was reserved: it's all mapped.
                return (at & !0xFFF) as u64;
            }
            match mem::map(at, size, true) {
                Ok(a) => a as u64,
                Err(e) => {
                    log::warn!("VirtualAlloc({at:#x}, {size:#x}, {kind:#x}): {e}");
                    0
                }
            }
        }),
        "VirtualFree" => stdcall(3, |c| {
            if c.arg(2) & 0x8000 != 0 {
                mem::unmap(c.arg(0));
            }
            1
        }),
        "VirtualProtect" => stdcall(4, |c| {
            if c.arg(3) != 0 {
                unsafe { mem::write_u32(c.arg(3), 0x40) };
            }
            1
        }),

        // Thread-local storage
        "TlsAlloc" => stdcall(0, |_| {
            let mut u = TLS_USED.lock().unwrap();
            match (0..64).find(|i| *u & 1 << i == 0) {
                Some(i) => {
                    *u |= 1 << i;
                    i as u64
                }
                None => INVALID,
            }
        }),
        "TlsFree" => stdcall(1, |c| {
            *TLS_USED.lock().unwrap() &= !(1u64 << (c.arg(0) & 63));
            1
        }),
        "TlsGetValue" => stdcall(1, |c| {
            set_last_error(0);
            unsafe { mem::read_u32(thread::teb() + 0xE10 + 4 * (c.arg(0) & 63)) as u64 }
        }),
        "TlsSetValue" => stdcall(2, |c| {
            unsafe { mem::write_u32(thread::teb() + 0xE10 + 4 * (c.arg(0) & 63), c.arg(1)) };
            1
        }),

        // Interlocked
        "InterlockedIncrement" => stdcall(1, |c| atomic(c.arg(0)).fetch_add(1, Ordering::SeqCst).wrapping_add(1) as u64),
        "InterlockedDecrement" => stdcall(1, |c| atomic(c.arg(0)).fetch_sub(1, Ordering::SeqCst).wrapping_sub(1) as u64),
        "InterlockedExchange" => stdcall(2, |c| atomic(c.arg(0)).swap(c.arg(1), Ordering::SeqCst) as u64),
        "InterlockedExchangeAdd" => stdcall(2, |c| atomic(c.arg(0)).fetch_add(c.arg(1), Ordering::SeqCst) as u64),
        "InterlockedCompareExchange" => stdcall(3, |c| {
            let a = atomic(c.arg(0));
            match a.compare_exchange(c.arg(2), c.arg(1), Ordering::SeqCst, Ordering::SeqCst) {
                Ok(v) | Err(v) => v as u64,
            }
        }),

        // Time
        "GetTickCount" => stdcall(0, |_| ticks() as u32 as u64),
        "QueryPerformanceFrequency" => stdcall(1, |c| {
            put_u64(c.arg(0), 1_000_000);
            1
        }),
        "QueryPerformanceCounter" => stdcall(1, |c| {
            put_u64(c.arg(0), START.get_or_init(Instant::now).elapsed().as_micros() as u64);
            1
        }),
        "GetSystemTimeAsFileTime" => stdcall(1, |c| {
            put_u64(c.arg(0), now_filetime());
            0
        }),
        "GetSystemTime" | "GetLocalTime" => stdcall(1, |c| {
            systemtime(c.arg(0), now_filetime());
            0
        }),
        "FileTimeToLocalFileTime" => stdcall(2, |c| {
            put_u64(c.arg(1), unsafe { (c.arg(0) as usize as *const u64).read_unaligned() });
            1
        }),
        "FileTimeToSystemTime" => stdcall(2, |c| {
            systemtime(c.arg(1), unsafe { (c.arg(0) as usize as *const u64).read_unaligned() });
            1
        }),
        "SystemTimeToFileTime" => stdcall(2, |c| {
            put_u64(c.arg(1), from_systemtime(c.arg(0)));
            1
        }),
        "GetTimeZoneInformation" => stdcall(1, |c| {
            unsafe { mem::write(c.arg(0), &[0u8; 172]) };
            0
        }),
        "Sleep" => stdcall(1, |c| {
            let ms = c.arg(0);
            // Who called the caller: Game.dll's message pump, after its
            // messages, sleeps (+0x6cdea0) while the game is in the
            // background (50 ms a time).
            let up = unsafe { mem::read_u32(c.esp + 8) };
            if ms >= 20 {
                log::trace!("Sleep({ms}) from {}, {}", super::caller(c), loader::describe(up));
            }
            // Not while a map loads: it would take three times as long in
            // the background (macOS may take the focus from a new window).
            let ms = if up == BACKGROUND_SLEEP && super::host::is_loading() { 0 } else { ms };
            let t = std::time::Instant::now();
            if ms == 0 { std::thread::yield_now() } else { std::thread::sleep(std::time::Duration::from_millis(ms as u64)) }
            if std::thread::current().name() == Some("main") {
                super::host::slept(ms, t.elapsed());
            }
            0
        }),
        "SleepEx" => stdcall(2, |c| {
            std::thread::sleep(std::time::Duration::from_millis(c.arg(0) as u64));
            0
        }),

        // Threads and waiting
        "CreateThread" => stdcall(6, |c| match thread::spawn(c.arg(2), c.arg(3), c.arg(1), c.arg(4) & 4 != 0) {
            Ok((h, id)) => {
                if c.arg(5) != 0 {
                    unsafe { mem::write_u32(c.arg(5), id) };
                }
                h as u64
            }
            Err(_) => 0,
        }),
        "ResumeThread" => stdcall(1, |c| {
            sync::change(c.arg(0), |o| {
                if let Obj::Thread { resumed, .. } = o {
                    *resumed = true;
                }
                true
            });
            1
        }),
        "GetThreadPriority" => stdcall(1, |_| 0),
        "SetThreadPriority" => stdcall(2, |_| 1),
        "GetExitCodeThread" => stdcall(2, |c| {
            let mut code = 0x103; // STILL_ACTIVE
            sync::change(c.arg(0), |o| {
                if let Obj::Thread { code: Some(x), .. } = o {
                    code = *x;
                }
                false
            });
            unsafe { mem::write_u32(c.arg(1), code) };
            1
        }),
        "CreateEventA" => stdcall(4, |c| {
            let name = cstr(c.arg(3));
            if let Some(h) = (!name.is_empty()).then(|| sync::named(&name)).flatten() {
                set_last_error(ERROR_ALREADY_EXISTS);
                return h as u64;
            }
            set_last_error(0);
            let h = sync::add_named(&name, Obj::Event { manual: c.arg(1) != 0, set: c.arg(2) != 0 });
            if sync::tracing() {
                log::info!("sync: CreateEvent(manual {}, set {}) = {h:#x} from {}", c.arg(1), c.arg(2), crate::loader::describe(unsafe { mem::read_u32(c.esp) }));
            }
            h as u64
        }),
        "OpenEventA" => stdcall(3, |c| sync::named(&cstr(c.arg(2))).unwrap_or(0) as u64),
        "SetEvent" | "ResetEvent" | "PulseEvent" => {
            let to = name == "SetEvent";
            let api: &'static str = if to { "SetEvent" } else if name == "ResetEvent" { "ResetEvent" } else { "PulseEvent" };
            stdcall(1, move |c| {
                if sync::tracing() {
                    log::info!("sync: {api}({:#x}) from {} thread {:#x}", c.arg(0), crate::loader::describe(unsafe { mem::read_u32(c.esp) }), super::thread::id());
                }
                sync::change(c.arg(0), |o| match o {
                    Obj::Event { set, .. } => {
                        *set = to;
                        true
                    }
                    _ => false,
                }) as u64
            })
        }
        "CreateMutexA" => stdcall(3, |c| {
            let name = cstr(c.arg(2));
            if let Some(h) = (!name.is_empty()).then(|| sync::named(&name)).flatten() {
                set_last_error(ERROR_ALREADY_EXISTS);
                return h as u64;
            }
            set_last_error(0);
            let (owner, count) = if c.arg(1) != 0 { (thread::id(), 1) } else { (0, 0) };
            sync::add_named(&name, Obj::Mutex { owner, count }) as u64
        }),
        "ReleaseMutex" => stdcall(1, |c| {
            let me = thread::id();
            sync::change(c.arg(0), |o| match o {
                Obj::Mutex { owner, count } if *owner == me => {
                    *count -= 1;
                    if *count == 0 {
                        *owner = 0;
                    }
                    true
                }
                _ => false,
            }) as u64
        }),
        "CreateSemaphoreA" => stdcall(4, |c| sync::add_named(&cstr(c.arg(3)), Obj::Semaphore { count: c.arg(1), max: c.arg(2) }) as u64),
        "ReleaseSemaphore" => stdcall(3, |c| {
            let (n, prev) = (c.arg(1), c.arg(2));
            sync::change(c.arg(0), |o| match o {
                Obj::Semaphore { count, max } if *count + n <= *max => {
                    if prev != 0 {
                        unsafe { mem::write_u32(prev, *count) };
                    }
                    *count += n;
                    true
                }
                _ => false,
            }) as u64
        }),
        // (file, existing port, key, threads): a new port, and/or the file
        // joined to it with the key.
        "CreateIoCompletionPort" => stdcall(4, |c| {
            let port = if c.arg(1) != 0 { c.arg(1) } else { sync::add(Obj::Port(Default::default())) };
            if c.arg(0) != 0xFFFF_FFFF {
                sync::join(c.arg(0), port, c.arg(2));
            }
            port as u64
        }),
        "PostQueuedCompletionStatus" => stdcall(4, |c| sync::port_post(c.arg(0), (c.arg(1), c.arg(2), c.arg(3))) as u64),
        "GetQueuedCompletionStatus" => stdcall(5, |c| match sync::port_get(c.arg(0), c.arg(4)) {
            Some((bytes, key, ov, status)) => {
                unsafe {
                    mem::write_u32(c.arg(1), bytes);
                    mem::write_u32(c.arg(2), key);
                    mem::write_u32(c.arg(3), ov);
                }
                if status != 0 {
                    // A failed operation: FALSE with the OVERLAPPED given.
                    set_last_error(status);
                    return 0;
                }
                1
            }
            None => {
                unsafe { mem::write_u32(c.arg(3), 0) };
                set_last_error(sync::WAIT_TIMEOUT);
                0
            }
        }),
        "WaitForSingleObject" => stdcall(2, |c| {
            sync::CALLER.with(|x| x.set(unsafe { mem::read_u32(c.esp) }));
            sync::CALLER_SP.with(|x| x.set(c.esp));
            sync::wait(&[c.arg(0)], false, c.arg(1)) as u64
        }),
        "WaitForSingleObjectEx" => stdcall(3, |c| sync::wait(&[c.arg(0)], false, c.arg(1)) as u64),
        "WaitForMultipleObjects" => stdcall(4, |c| {
            let hs: Vec<u32> = (0..c.arg(0)).map(|i| unsafe { mem::read_u32(c.arg(1) + 4 * i) }).collect();
            sync::CALLER.with(|x| x.set(unsafe { mem::read_u32(c.esp) }));
            sync::CALLER_SP.with(|x| x.set(c.esp));
            sync::wait(&hs, c.arg(2) != 0, c.arg(3)) as u64
        }),

        // Files
        "CreateFileA" => stdcall(7, |c| {
            let name = cstr(c.arg(0));
            let (access, disposition) = (c.arg(1), c.arg(4));
            let path = fs::host(&name);
            let write = access & 0x4000_0000 != 0;
            let mut o = std::fs::OpenOptions::new();
            o.read(true).write(write);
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
                    set_last_error(0);
                    sync::add(Obj::File(Arc::new(Mutex::new(fs::File { f, name: name.clone() })))) as u64
                }
                Err(e) => {
                    log::debug!("CreateFile({name}) → {}: {e}", path.display());
                    set_last_error(if e.kind() == std::io::ErrorKind::AlreadyExists { 80 } else { ERROR_FILE_NOT_FOUND });
                    INVALID
                }
            }
        }),
        "ReadFile" => stdcall(5, |c| {
            let Some(f) = sync::file(c.arg(0)) else {
                set_last_error(ERROR_INVALID_HANDLE);
                return 0;
            };
            let buf = unsafe { std::slice::from_raw_parts_mut(c.arg(1) as usize as *mut u8, c.arg(2) as usize) };
            let ov = c.arg(4);
            let n = {
                let mut f = f.lock().unwrap();
                // With an OVERLAPPED: at its offset (overlapped I/O has no
                // file pointer).
                if ov != 0 {
                    let _ = f.seek(std::io::SeekFrom::Start(overlapped_offset(ov)));
                }
                f.read(buf).unwrap_or(0)
            };
            log::trace!("ReadFile({:#x}, {} bytes, overlapped {ov:#x} at {}) = {n}", c.arg(0), c.arg(2), if ov != 0 { overlapped_offset(ov) } else { 0 });
            if c.arg(3) != 0 {
                unsafe { mem::write_u32(c.arg(3), n as u32) };
            }
            if ov != 0 {
                // Done at once, told as Windows tells an overlapped
                // operation's end: the OVERLAPPED's results, its event, and
                // the file's completion port (a packet even when it
                // completes at once).
                let status = if n == 0 && !buf.is_empty() { 38 } else { 0 }; // ERROR_HANDLE_EOF
                sync::complete(c.arg(0), n as u32, ov, status);
                if status != 0 {
                    set_last_error(status);
                    return 0;
                }
            }
            1
        }),
        "WriteFile" => stdcall(5, |c| {
            let data = unsafe { mem::slice(c.arg(1), c.arg(2)) };
            // WC3RUN_STACK_ON=<part of a name>: who writes it (the return
            // addresses in the game's code on the guest's stack).
            if let (Ok(want), Some(f)) = (std::env::var("WC3RUN_STACK_ON"), sync::file(c.arg(0)))
                && f.lock().unwrap().name.to_ascii_lowercase().contains(&want.to_ascii_lowercase()) {
                    log::info!("WriteFile {} bytes to {}: {}", data.len(), f.lock().unwrap().name, super::guest_stack(c.esp, 200).join(" "));
                }
            let ov = c.arg(4);
            let n = match sync::file(c.arg(0)) {
                Some(f) => {
                    let mut f = f.lock().unwrap();
                    if ov != 0 {
                        let _ = f.seek(std::io::SeekFrom::Start(overlapped_offset(ov)));
                    }
                    f.write(data).unwrap_or(0)
                }
                None if sync::is(c.arg(0), "stdout") || sync::is(c.arg(0), "stderr") => {
                    log::info!("guest: {}", String::from_utf8_lossy(data).trim_end());
                    data.len()
                }
                None => {
                    set_last_error(ERROR_INVALID_HANDLE);
                    return 0;
                }
            };
            log::trace!("WriteFile({:#x}, {} bytes, overlapped {ov:#x} at {}) = {n}", c.arg(0), c.arg(2), if ov != 0 { overlapped_offset(ov) as i64 } else { -1 });
            if c.arg(3) != 0 {
                unsafe { mem::write_u32(c.arg(3), n as u32) };
            }
            if ov != 0 {
                sync::complete(c.arg(0), n as u32, ov, 0);
            }
            1
        }),
        "SetFilePointer" => stdcall(4, |c| {
            let Some(f) = sync::file(c.arg(0)) else { return INVALID };
            let hi = if c.arg(2) != 0 { unsafe { mem::read_u32(c.arg(2)) as i32 as i64 } } else { (c.arg(1) as i32 as i64) >> 32 };
            let off = if c.arg(2) != 0 { hi << 32 | c.arg(1) as i64 } else { c.arg(1) as i32 as i64 };
            let to = match c.arg(3) {
                0 => SeekFrom::Start(off.max(0) as u64),
                1 => SeekFrom::Current(off),
                _ => SeekFrom::End(off),
            };
            match f.lock().unwrap().seek(to) {
                Ok(p) => {
                    if c.arg(2) != 0 {
                        unsafe { mem::write_u32(c.arg(2), (p >> 32) as u32) };
                    }
                    p as u32 as u64
                }
                Err(_) => INVALID,
            }
        }),
        "GetFileSize" => stdcall(2, |c| {
            let Some(f) = sync::file(c.arg(0)) else { return INVALID };
            let s = f.lock().unwrap().size().unwrap_or(0);
            if c.arg(1) != 0 {
                unsafe { mem::write_u32(c.arg(1), (s >> 32) as u32) };
            }
            s as u32 as u64
        }),
        "SetEndOfFile" => stdcall(1, |c| {
            let Some(f) = sync::file(c.arg(0)) else { return 0 };
            let mut f = f.lock().unwrap();
            let p = f.seek(SeekFrom::Current(0)).unwrap_or(0);
            f.f.set_len(p).is_ok() as u64
        }),
        "FlushFileBuffers" => stdcall(1, |_| 1),
        "GetFileTime" => stdcall(4, |c| {
            let Some(f) = sync::file(c.arg(0)) else { return 0 };
            let m = f.lock().unwrap().f.metadata();
            let t = m.and_then(|m| m.modified()).map(fs::filetime).unwrap_or(0);
            for i in 1..4 {
                if c.arg(i) != 0 {
                    put_u64(c.arg(i), t);
                }
            }
            1
        }),
        "GetFileAttributesA" => stdcall(1, |c| match std::fs::metadata(fs::host(&cstr(c.arg(0)))) {
            Ok(m) => fs::attributes(&m) as u64,
            // The folder of Miles's decoders: the game has no sound without
            // it, and Miles is ours (no mss32.dll loaded). A folder's.
            Err(_) if cstr(c.arg(0)).eq_ignore_ascii_case("redist\\miles") && loader::find("mss32.dll").is_none() => 0x10,
            Err(_) => {
                set_last_error(ERROR_FILE_NOT_FOUND);
                INVALID
            }
        }),
        "SetFileAttributesA" => stdcall(2, |_| 1),
        "DeleteFileA" => stdcall(1, |c| std::fs::remove_file(fs::host(&cstr(c.arg(0)))).is_ok() as u64),
        "MoveFileA" => stdcall(2, |c| std::fs::rename(fs::host(&cstr(c.arg(0))), fs::host(&cstr(c.arg(1)))).is_ok() as u64),
        "CopyFileA" => stdcall(3, |c| std::fs::copy(fs::host(&cstr(c.arg(0))), fs::host(&cstr(c.arg(1)))).is_ok() as u64),
        "CreateDirectoryA" => stdcall(2, |c| match std::fs::create_dir_all(fs::host(&cstr(c.arg(0)))) {
            Ok(()) => 1,
            Err(_) => {
                set_last_error(ERROR_ALREADY_EXISTS);
                0
            }
        }),
        "RemoveDirectoryA" => stdcall(1, |c| std::fs::remove_dir(fs::host(&cstr(c.arg(0)))).is_ok() as u64),
        "SetCurrentDirectoryA" => stdcall(1, |c| {
            log::debug!("SetCurrentDirectory({})", cstr(c.arg(0)));
            1
        }),
        "GetCurrentDirectoryA" => stdcall(2, |c| put_cstr(c.arg(1), c.arg(0), fs::ROOT) as u64),
        "GetFullPathNameA" => stdcall(4, |c| {
            let f = fs::full(&cstr(c.arg(0)));
            let n = put_cstr(c.arg(2), c.arg(1), &f);
            if c.arg(3) != 0 {
                let name = f.rfind('\\').map(|i| c.arg(2) + i as u32 + 1).unwrap_or(c.arg(2));
                unsafe { mem::write_u32(c.arg(3), name) };
            }
            n as u64
        }),
        "FindFirstFileA" => stdcall(2, |c| {
            let f = fs::find(&cstr(c.arg(0)));
            log::debug!("FindFirstFile({}) → {} under {}: {} names", cstr(c.arg(0)), fs::full(&cstr(c.arg(0))), fs::host(&cstr(c.arg(0))).display(), f.left.len());
            let h = sync::add(Obj::Find(f));
            if next_find(h, c.arg(1)) {
                h as u64
            } else {
                sync::close(h);
                set_last_error(ERROR_FILE_NOT_FOUND);
                INVALID
            }
        }),
        "FindNextFileA" => stdcall(2, |c| next_find(c.arg(0), c.arg(1)) as u64),
        "FindClose" => stdcall(1, |c| sync::close(c.arg(0)) as u64),

        // Strings
        "MultiByteToWideChar" => stdcall(6, |c| {
            let (src, len, dst, cap) = (c.arg(2), c.arg(3) as i32, c.arg(4), c.arg(5));
            let s: Vec<u8> = if len < 0 { cstr(src).bytes().chain([0]).collect() } else { unsafe { mem::slice(src, len as u32) }.to_vec() };
            if cap == 0 {
                return s.len() as u64;
            }
            let n = s.len().min(cap as usize);
            let w: Vec<u8> = s[..n].iter().flat_map(|&b| (b as u16).to_le_bytes()).collect();
            unsafe { mem::write(dst, &w) };
            n as u64
        }),
        "WideCharToMultiByte" => stdcall(8, |c| {
            let (src, len, dst, cap) = (c.arg(2), c.arg(3) as i32, c.arg(4), c.arg(5));
            let mut w = Vec::new();
            let mut i = 0;
            loop {
                if len >= 0 && i >= len as u32 {
                    break;
                }
                let ch = unsafe { mem::read_u16(src + 2 * i) };
                w.push(if ch < 256 { ch as u8 } else { b'?' });
                i += 1;
                if len < 0 && ch == 0 {
                    break;
                }
            }
            if cap == 0 {
                return w.len() as u64;
            }
            let n = w.len().min(cap as usize);
            unsafe { mem::write(dst, &w[..n]) };
            n as u64
        }),
        "GetStringTypeW" => stdcall(4, |c| {
            for i in 0..c.arg(2) {
                let ch = unsafe { mem::read_u16(c.arg(1) + 2 * i) };
                let b = char::from_u32(ch as u32).unwrap_or('\0');
                let mut t = 0u16;
                if b.is_uppercase() { t |= 1 }
                if b.is_lowercase() { t |= 2 }
                if b.is_ascii_digit() { t |= 4 }
                if b.is_whitespace() { t |= 8 }
                if b.is_ascii_punctuation() { t |= 0x10 }
                if b.is_control() { t |= 0x20 }
                if b == ' ' { t |= 0x40 }
                if b.is_ascii_hexdigit() { t |= 0x80 }
                if b.is_alphabetic() { t |= 0x100 }
                unsafe { mem::write(c.arg(3) + 2 * i, &t.to_le_bytes()) };
            }
            1
        }),
        "LCMapStringW" => stdcall(6, |c| {
            let (flags, src, len, dst, cap) = (c.arg(1), c.arg(2), c.arg(3) as i32, c.arg(4), c.arg(5));
            let n = if len < 0 { (0..).find(|&i| unsafe { mem::read_u16(src + 2 * i) } == 0).unwrap() + 1 } else { len as u32 };
            if cap == 0 {
                return n as u64;
            }
            for i in 0..n.min(cap) {
                let ch = unsafe { mem::read_u16(src + 2 * i) };
                let m = match char::from_u32(ch as u32) {
                    Some(x) if flags & 0x200 != 0 => x.to_uppercase().next().unwrap_or(x) as u32 as u16,
                    Some(x) if flags & 0x100 != 0 => x.to_lowercase().next().unwrap_or(x) as u32 as u16,
                    _ => ch,
                };
                unsafe { mem::write(dst + 2 * i, &m.to_le_bytes()) };
            }
            n.min(cap) as u64
        }),
        "IsBadReadPtr" | "IsBadWritePtr" | "IsBadCodePtr" | "IsBadStringPtr" => stdcall(if name == "IsBadCodePtr" { 1 } else { 2 }, |c| {
            (c.arg(0) != 0 && !mem::readable(c.arg(0), c.arg(1).clamp(1, 4096))) as u64
        }),
        "lstrlenA" => stdcall(1, |c| cstr(c.arg(0)).len() as u64),

        "RaiseException" => stdcall(4, |c| {
            // MSVC's "set thread name" for a debugger: with none, the
            // raiser's own __except takes it at once and goes on.
            if c.arg(0) == 0x406D_1388 {
                let info = c.arg(3);
                if info != 0 && unsafe { mem::read_u32(info) } == 0x1000 {
                    log::debug!("thread named {:?}", cstr(unsafe { mem::read_u32(info + 4) }));
                }
                return 0;
            }
            eprintln!("RaiseException({:#x}) from {}", c.arg(0), super::caller(c));
            std::process::exit(4)
        }),
        _ => None,
    }
}
