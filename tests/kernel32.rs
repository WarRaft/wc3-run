//! Windows' functions a mod's DLL and its C runtime call, called as they
//! call them: files by wide names, what a file's version is, a thread's
//! own data and its end, shared memory, what isn't there refused.

use std::path::PathBuf;
use std::sync::{Mutex, Once};
use wc3_run::cpu::{self, Backend, Cpu};
use wc3_run::{mem, win};

struct W {
    cpu: Backend,
    /// Room for what's passed and given.
    m: u32,
    used: u32,
}

static ONE: Mutex<()> = Mutex::new(());

fn folder() -> PathBuf {
    std::env::temp_dir().join(format!("wc3run-kernel32-{}", std::process::id()))
}

impl W {
    fn new() -> W {
        static GAME: Once = Once::new();
        GAME.call_once(|| {
            let _ = std::fs::remove_dir_all(folder());
            std::fs::create_dir_all(folder().join("Maps")).unwrap();
            win::fs::set_game(&folder());
        });
        let mut cpu = cpu::new().unwrap();
        win::thread::main_thread(&mut cpu).unwrap();
        W { cpu, m: mem::map(0, 0x10000, true).unwrap(), used: 0x8000 }
    }

    fn address(&mut self, name: &str) -> u32 {
        let (dll, name) = name.split_once('!').unwrap_or(("kernel32", name));
        win::import_if_any(&mut self.cpu, dll, name).unwrap_or_else(|| panic!("no {name}"))
    }

    fn call(&mut self, name: &str, args: &[u32]) -> u32 {
        let f = self.address(name);
        self.cpu.call(f, args)
    }

    fn error(&mut self) -> u32 {
        self.call("GetLastError", &[])
    }

    fn bytes(&mut self, b: &[u8]) -> u32 {
        let at = self.m + self.used;
        self.used += (b.len() as u32).next_multiple_of(16);
        assert!(self.used < 0x10000);
        unsafe { mem::write(at, b) };
        at
    }

    fn wide(&mut self, s: &str) -> u32 {
        let b: Vec<u8> = s.encode_utf16().chain([0]).flat_map(|u| u.to_le_bytes()).collect();
        self.bytes(&b)
    }

    fn ansi(&mut self, s: &str) -> u32 {
        self.bytes(format!("{s}\0").as_bytes())
    }
}

fn r(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn text(at: u32) -> String {
    let v: Vec<u16> = (0..).map(|i| unsafe { mem::read_u16(at + 2 * i) }).take_while(|&u| u != 0).collect();
    String::from_utf16(&v).unwrap()
}

fn code(b: &[u8]) -> u32 {
    let at = mem::map(0, 0x1000, true).unwrap();
    unsafe { mem::write(at, b) };
    at
}

const INVALID: u32 = u32::MAX;

#[test]
fn files_by_wide_names() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut w = W::new();
    let m = w.m;
    let name = w.wide("Maps\\Карта é.txt");
    // Made, written, its place and size.
    let h = w.call("CreateFileW", &[name, 0xC000_0000, 0, 0, 2, 0x80, 0]);
    assert_ne!(h, INVALID);
    assert!(folder().join("Maps").join("Карта é.txt").is_file());
    let data = w.bytes(b"hello, world");
    assert_eq!(w.call("WriteFile", &[h, data, 12, m, 0]), 1);
    assert_eq!(w.call("SetFilePointerEx", &[h, -5i32 as u32, INVALID, m + 8, 2]), 1);
    assert_eq!((r(m + 8), r(m + 12)), (7, 0));
    assert_eq!(w.call("SetFilePointerEx", &[h, INVALID, INVALID, 0, 0]), 0);
    assert_eq!(w.error(), 131);
    assert_eq!(w.call("GetFileSizeEx", &[h, m + 8]), 1);
    assert_eq!((r(m + 8), r(m + 12)), (12, 0));
    // What it is, by its handle.
    assert_eq!(w.call("GetFileInformationByHandleEx", &[h, 1, m, 24]), 1);
    assert_eq!((r(m + 8), r(m + 16), r(m + 20)), (12, 1, 0));
    assert_eq!(w.call("GetFileInformationByHandleEx", &[h, 0, m, 40]), 1);
    assert_eq!(r(m + 32), 0x20);
    assert_eq!(w.call("GetFileInformationByHandleEx", &[h, 0, m, 39]), 0);
    let n = w.call("GetFinalPathNameByHandleW", &[h, m, 260, 0]);
    assert_eq!(text(m), "\\\\?\\C:\\Warcraft III\\Maps\\Карта é.txt");
    assert_eq!(n as usize, text(m).encode_utf16().count());
    assert_eq!(w.call("GetFinalPathNameByHandleW", &[h, m, 5, 0]), n + 1);
    assert_eq!(w.call("CloseHandle", &[h]), 1);
    // That path opens it again; made anew it can't be.
    let long = w.wide("\\\\?\\C:\\Warcraft III\\maps\\КАРТА é.txt");
    let h = w.call("CreateFileW", &[long, 0x8000_0000, 1, 0, 3, 0, 0]);
    if h != INVALID {
        // (names matched with no case: ASCII letters only, elsewhere the disk's)
        w.call("CloseHandle", &[h]);
    }
    assert_eq!(w.call("CreateFileW", &[name, 0x4000_0000, 0, 0, 1, 0, 0]), INVALID);
    assert_eq!(w.error(), 80);
    assert_eq!(w.call("GetFileAttributesExW", &[name, 0, m]), 1);
    assert_eq!((r(m), r(m + 32)), (0x20, 12));
    // Found, all names by *.*, then no more.
    let pattern = w.wide("Maps\\*.*");
    let f = w.call("FindFirstFileExW", &[pattern, 1, m, 0, 0, 2]);
    assert_ne!(f, INVALID);
    let mut names = vec![text(m + 44)];
    while w.call("FindNextFileW", &[f, m]) == 1 {
        names.push(text(m + 44));
    }
    assert_eq!(w.error(), 18);
    assert_eq!(names, [".", "..", "Карта é.txt"]);
    assert_eq!(w.call("FindClose", &[f]), 1);
    // What isn't there: the file, its folder.
    for (n, e) in [("Maps\\no.txt", 2), ("no\\no.txt", 3), ("\\\\.\\pipe\\UjAPI_Warcraft_Server", 2)] {
        let n = w.wide(n);
        assert_eq!(w.call("CreateFileW", &[n, 0xC000_0000, 0, 0, 3, 0, 0]), INVALID);
        assert_eq!(w.error(), e);
        assert_eq!(w.call("FindFirstFileW", &[n, m]), INVALID);
        if e == 3 {
            assert_eq!(w.error(), e);
        }
    }
    // A folder: made once, in one there; opened only as one.
    let d = w.wide("Maps\\new");
    assert_eq!(w.call("CreateDirectoryW", &[d, 0]), 1);
    assert_eq!(w.call("CreateDirectoryW", &[d, 0]), 0);
    assert_eq!(w.error(), 183);
    let deep = w.wide("no\\new");
    assert_eq!(w.call("CreateDirectoryW", &[deep, 0]), 0);
    assert_eq!(w.error(), 3);
    assert_eq!(w.call("CreateFileW", &[d, 0x80, 7, 0, 3, 0, 0]), INVALID);
    assert_eq!(w.error(), 5);
    let h = w.call("CreateFileW", &[d, 0x80, 7, 0, 3, 0x0200_0000, 0]);
    assert_ne!(h, INVALID);
    assert_eq!(w.call("GetFileInformationByHandleEx", &[h, 0, m, 40]), 1);
    assert_eq!(r(m + 32), 0x10);
    w.call("CloseHandle", &[h]);
    assert_eq!(w.call("DeleteFileW", &[name]), 1);
    assert_eq!(w.call("DeleteFileW", &[name]), 0);
    assert_eq!(w.error(), 2);
    // Paths in full.
    let rel = w.wide("Maps\\..\\x\\y.txt");
    let n = w.call("GetFullPathNameW", &[rel, 260, m, m + 0x1000]);
    assert_eq!(text(m), "C:\\Warcraft III\\x\\y.txt");
    assert_eq!((n as usize, text(r(m + 0x1000)).as_str()), (text(m).len(), "y.txt"));
    assert_eq!(w.call("GetCurrentDirectoryW", &[0, 0]), 16);
    assert_eq!(w.call("GetCurrentDirectoryW", &[260, m]), 15);
}

#[test]
fn a_files_version() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let game = std::env::var("WC3_GAME").unwrap_or_else(|_| "/Volumes/TrascendSSD/Warcraft III (Vanilla)/Warcraft III 1.26a Full (EN)".into());
    let game = PathBuf::from(game);
    if !game.join("game.dll").is_file() || cfg!(windows) {
        eprintln!("no game in {}: nothing checked", game.display());
        return;
    }
    let mut w = W::new();
    for f in ["game.dll", "War3.exe"] {
        let path = win::fs::guest(&game.join(f));
        let name = w.ansi(&path);
        let size = w.call("version!GetFileVersionInfoSizeA", &[name, 0]);
        assert_ne!(size, 0, "{path}");
        let block = win::heap::alloc(size);
        assert_eq!(w.call("version!GetFileVersionInfoA", &[name, 0, size - 1, block]), 0);
        assert_eq!(w.call("version!GetFileVersionInfoA", &[name, 0, size, block]), 1);
        let (at, len) = (w.m, w.m + 4);
        let root = w.ansi("\\");
        assert_eq!(w.call("version!VerQueryValueA", &[block, root, at, len]), 1);
        assert_eq!((r(len), r(r(at))), (52, 0xFEEF_04BD));
        // 1.26.0.6401
        assert_eq!((r(r(at) + 8), r(r(at) + 12)), (0x0001_001A, 0x0000_1901), "{f}");
        let q = w.ansi("\\VarFileInfo\\Translation");
        assert_eq!(w.call("version!VerQueryValueA", &[block, q, at, len]), 1);
        assert_eq!(r(len), 4);
        let t = r(r(at));
        let q = format!("\\StringFileInfo\\{:04x}{:04x}\\ProductName", t & 0xFFFF, t >> 16);
        let a = w.ansi(&q);
        assert_eq!(w.call("version!VerQueryValueA", &[block, a, at, len]), 1, "{q}");
        assert_eq!((win::cstr(r(at)).as_str(), r(len)), ("Warcraft III", 13));
        let u = w.wide(&q);
        assert_eq!(w.call("version!VerQueryValueW", &[block, u, at, len]), 1);
        assert_eq!(text(r(at)), "Warcraft III");
        let q = w.ansi("\\StringFileInfo\\none");
        assert_eq!(w.call("version!VerQueryValueA", &[block, q, at, len]), 0);
    }
    let none = w.ansi("C:\\Warcraft III\\none.dll");
    assert_eq!(w.call("version!GetFileVersionInfoSizeA", &[none, 0]), 0);
    assert_eq!(w.error(), 2);
}

/// `mov eax, f; call eax`.
fn call(f: u32) -> Vec<u8> {
    let mut b = vec![0xB8];
    b.extend(f.to_le_bytes());
    b.extend([0xFF, 0xD0]);
    b
}

#[test]
fn a_threads_own_data_and_its_end() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut w = W::new();
    let m = w.m;
    // A module's thread variables: 42, then zeros.
    for (i, v) in [m + 0x100, m + 0x108, m + 0x200, 0, 8].into_iter().enumerate() {
        unsafe { mem::write_u32(m + 0x40 + 4 * i as u32, v) };
    }
    unsafe { mem::write_u32(m + 0x100, 42) };
    win::tls::module(m, 0x40).unwrap();
    // eax = fs:[0x2C][index]; its first word returned, one added there.
    let mut b = vec![0x64, 0xA1, 0x2C, 0, 0, 0, 0x8B, 0x0D];
    b.extend((m + 0x200).to_le_bytes());
    b.extend([0x8B, 0x0C, 0x88, 0x8B, 0x01, 0xFF, 0x01, 0xC3]);
    let next = code(&b);
    assert_eq!([w.cpu.call(next, &[]), w.cpu.call(next, &[])], [42, 43]);
    // The process' parameters' flags, as a C runtime reads them:
    // fs:[0x18] → +0x30 (the PEB) → +0x10 → +8.
    let flags = code(&[0x64, 0xA1, 0x18, 0, 0, 0, 0x8B, 0x40, 0x30, 0x8B, 0x40, 0x10, 0x8B, 0x40, 0x08, 0xC3]);
    assert_eq!(w.cpu.call(flags, &[]), 1);

    // A fiber-local slot, whose callback notes what it's given.
    let mut b = vec![0x8B, 0x44, 0x24, 0x04, 0xA3];
    b.extend((m + 0x300).to_le_bytes());
    b.extend([0xC2, 0x04, 0x00]);
    let callback = code(&b);
    let slot = w.call("FlsAlloc", &[callback]);
    assert_ne!(slot, INVALID);
    assert_eq!(w.call("FlsSetValue", &[slot, 5]), 1);

    // A thread: its variable noted, its slot set, then calls enough for
    // its code to be compiled, then ExitThread, which doesn't come back.
    let (set, id, exit) = (w.address("FlsSetValue"), w.address("GetCurrentThreadId"), w.address("ExitThread"));
    let mut b = call(next);
    b.push(0xA3);
    b.extend((m + 0x304).to_le_bytes());
    b.extend([0x68, 77, 0, 0, 0, 0x68]);
    b.extend(slot.to_le_bytes());
    b.extend(call(set));
    b.push(0xBE);
    b.extend(300_000u32.to_le_bytes());
    let from = b.len();
    b.extend(call(id));
    b.push(0x4E);
    b.extend([0x75, (from as i32 - b.len() as i32 - 2) as u8]);
    b.extend([0x6A, 7]);
    b.extend(call(exit));
    b.extend([0xC7, 0x05]);
    b.extend((m + 0x308).to_le_bytes());
    b.extend([1, 0, 0, 0, 0xC2, 4, 0]);
    let start = code(&b);
    let h = w.call("CreateThread", &[0, 0, start, 0, 0, 0]);
    assert_eq!(w.call("WaitForSingleObject", &[h, 60_000]), 0);
    assert_eq!(w.call("GetExitCodeThread", &[h, m]), 1);
    assert_eq!([r(m), r(m + 0x300), r(m + 0x304), r(m + 0x308)], [7, 77, 42, 0]);
    // This thread's value still there; the slot freed: given back too.
    assert_eq!(w.call("FlsGetValue", &[slot]), 5);
    assert_eq!(w.call("FlsFree", &[slot]), 1);
    assert_eq!((r(m + 0x300), w.call("FlsGetValue", &[slot])), (5, 0));

    // In a callback (EnumSystemLocalesW's here) it ends too.
    let mut b = vec![0x6A, 9];
    b.extend(call(exit));
    let inner = code(&b);
    let mut b = vec![0x6A, 0, 0x68];
    b.extend(inner.to_le_bytes());
    b.extend(call(w.address("EnumSystemLocalesW")));
    b.extend([0xC2, 4, 0]);
    let start = code(&b);
    let h = w.call("CreateThread", &[0, 0, start, 0, 0, 0]);
    assert_eq!(w.call("WaitForSingleObject", &[h, 60_000]), 0);
    w.call("GetExitCodeThread", &[h, m]);
    assert_eq!(r(m), 9);
}

#[test]
fn the_process_and_what_is_refused() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut w = W::new();
    let m = w.m;
    // Shared memory: the same by its name, gone with its last handle.
    let name = w.ansi("UjAPI_1");
    let a = w.call("CreateFileMappingA", &[INVALID, 0, 4, 0, 0x28, name]);
    assert_eq!(w.error(), 0);
    let b = w.call("CreateFileMappingA", &[INVALID, 0, 4, 0, 0x28, name]);
    assert_eq!(w.error(), 183);
    let (va, vb) = (w.call("MapViewOfFile", &[a, 0xF001F, 0, 0, 0x28]), w.call("MapViewOfFile", &[b, 0xF001F, 0, 0, 0x28]));
    unsafe { mem::write_u32(va, 0x1234) };
    assert_eq!(r(vb), 0x1234);
    for v in [va, vb] {
        assert_eq!(w.call("UnmapViewOfFile", &[v]), 1);
    }
    assert_eq!(w.call("UnmapViewOfFile", &[va]), 0);
    w.call("CloseHandle", &[a]);
    w.call("CloseHandle", &[b]);
    let a = w.call("CreateFileMappingA", &[INVALID, 0, 4, 0, 0x28, name]);
    assert_eq!(w.error(), 0);
    let v = w.call("MapViewOfFile", &[a, 0xF001F, 0, 0, 0]);
    assert_eq!(r(v), 0);

    // Memory: Detours' way (a free place found, taken, made code).
    let at = w.call("VirtualAlloc", &[0, 0x20000, 0x3000, 4]);
    w.call("VirtualFree", &[at, 0, 0x8000]);
    assert_eq!(w.call("VirtualQuery", &[at, m, 28]), 28);
    assert_eq!((r(m), r(m + 16)), (at, 0x10000));
    assert_eq!(w.call("VirtualAlloc", &[at, 0x10000, 0x3000, 0x40]), at);
    assert_eq!(w.call("VirtualProtect", &[at, 0x1000, 0x20, m]), 1);
    assert_eq!(r(m), 0x40);
    w.call("VirtualQuery", &[at + 0x10, m, 28]);
    assert_eq!([r(m), r(m + 4), r(m + 12), r(m + 16), r(m + 20)], [at, at, 0x1000, 0x1000, 0x20]);
    let src = w.bytes(b"abcd");
    assert_eq!(w.call("WriteProcessMemory", &[INVALID, at, src, 4, m]), 1);
    assert_eq!(w.call("ReadProcessMemory", &[INVALID, at, m + 8, 4, m]), 1);
    assert_eq!((r(m), unsafe { mem::slice(m + 8, 4) }), (4, &b"abcd"[..]));
    assert_eq!(w.call("ReadProcessMemory", &[INVALID, 0x10, m + 8, 4, m]), 0);
    assert_eq!((r(m), w.error()), (0, 299));

    // Registers of the thread that asks.
    unsafe { mem::write_u32(m, 0x1_0017) };
    assert_eq!(w.call("GetThreadContext", &[0xFFFF_FFFE, m]), 1);
    assert_eq!((r(m + 4), r(m + 0x18), r(m + 0xBC)), (0, 0, 0x23));
    assert!(mem::readable(r(m + 0xC4), 4));
    assert_eq!(w.call("SetThreadContext", &[0xFFFF_FFFE, m]), 0);

    // Not there, or not to be had.
    for (f, args, answer, error) in [
        ("CreateToolhelp32Snapshot", &[2, 0][..], INVALID, 5),
        ("CreateProcessW", &[0; 10], 0, 5),
        ("CreateNamedPipeA", &[name, 3, 0, 1, 16, 16, 0, 0], INVALID, 5),
        ("PeekNamedPipe", &[4, 0, 0, 0, 0, 0], 0, 6),
        ("AllocConsole", &[], 0, 5),
        ("AttachConsole", &[INVALID], 0, 6),
        ("GetConsoleMode", &[4, m], 0, 6),
        ("SuspendThread", &[0x7777], INVALID, 5),
        ("GetExitCodeProcess", &[0x7777, m], 0, 6),
        ("TerminateProcess", &[0x7777, 0], 0, 6),
        ("user32!BlockInput", &[1], 0, 5),
    ] {
        w.call("SetLastError", &[0]);
        assert_eq!((w.call(f, args), w.error()), (answer, error), "{f}");
    }

    // Modules, as a C runtime looks for them.
    for (n, there) in [("kernel32", true), ("KERNEL32.DLL", true), ("api-ms-win-core-fibers-l1-1-1", false), ("mscoree.dll", false), ("dbghelp.dll", false)] {
        let n = w.wide(n);
        for (f, args) in [("LoadLibraryExW", vec![n, 0, 0x800]), ("GetModuleHandleW", vec![n])] {
            w.call("SetLastError", &[0]);
            let h = w.call(f, &args);
            assert_eq!((h != 0, w.error()), (there, if there { 0 } else { 126 }), "{f}");
        }
    }
    let k = w.wide("kernel32");
    let k = w.call("GetModuleHandleW", &[k]);
    for (n, there) in [("FlsAlloc", true), ("InitializeCriticalSectionEx", true), ("LCMapStringEx", true), ("GetTempPath2W", false), ("AppPolicyGetProcessTerminationMethod", false)] {
        let n = w.ansi(n);
        assert_eq!(w.call("GetProcAddress", &[k, n]) != 0, there);
    }
    let (n, v) = (w.wide("UJ"), w.wide("значение"));
    assert_eq!(w.call("GetEnvironmentVariableW", &[n, m, 64]), 0);
    assert_eq!(w.error(), 203);
    assert_eq!(w.call("SetEnvironmentVariableW", &[n, v]), 1);
    assert_eq!((w.call("GetEnvironmentVariableW", &[n, m, 64]), text(m).as_str()), (8, "значение"));
    assert_eq!(w.call("GetEnvironmentVariableW", &[n, m, 8]), 9);
    // The processor: SSE2 there, a fast fail not.
    assert_eq!([10, 23].map(|f| w.call("IsProcessorFeaturePresent", &[f])), [1, 0]);
}

#[test]
fn lists_and_locales() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut w = W::new();
    let m = w.m;
    w.call("InitializeSListHead", &[m]);
    assert_eq!(w.call("InterlockedPushEntrySList", &[m, m + 0x20]), 0);
    assert_eq!(w.call("InterlockedPushEntrySList", &[m, m + 0x30]), m + 0x20);
    assert_eq!(w.call("QueryDepthSList", &[m]), 2);
    assert_eq!(w.call("InterlockedFlushSList", &[m]), m + 0x30);
    assert_eq!((r(m + 0x30), w.call("InterlockedFlushSList", &[m])), (m + 0x20, 0));

    // UTF-8 to wide, sizes asked first; what doesn't fit is an error.
    let s = w.ansi("Юж");
    assert_eq!(w.call("MultiByteToWideChar", &[65001, 0, s, INVALID, 0, 0]), 3);
    assert_eq!(w.call("MultiByteToWideChar", &[65001, 0, s, INVALID, m, 64]), 3);
    assert_eq!(text(m), "Юж");
    assert_eq!(w.call("MultiByteToWideChar", &[65001, 0, s, INVALID, m, 2]), 0);
    assert_eq!(w.error(), 122);
    assert_eq!(w.call("MultiByteToWideChar", &[932, 0, s, INVALID, m, 64]), 0);
    let en = w.wide("en-US");
    let s = w.wide("Юж a");
    assert_eq!(w.call("LCMapStringEx", &[en, 0x200, s, INVALID, m, 64, 0, 0, 0]), 5);
    assert_eq!(text(m), "ЮЖ A");
    let t = w.wide("юЖ A");
    assert_eq!(w.call("CompareStringEx", &[en, 1, s, INVALID, t, INVALID, 0, 0, 0]), 2);
    assert_eq!(w.call("GetLocaleInfoEx", &[en, 0x2000_1004, m, 2]), 2);
    assert_eq!(r(m), 1252);
    assert_eq!(w.call("GetLocaleInfoEx", &[en, 0x0E, m, 8]), 2);
    assert_eq!(text(m), ".");
    let ru = w.wide("ru-RU");
    assert_eq!(w.call("GetLocaleInfoEx", &[ru, 0x0E, m, 8]), 0);
}

#[test]
fn windows_and_keys() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut w = W::new();
    let m = w.m;
    let class = w.ansi("Warcraft III");
    unsafe { mem::write(m, &[0; 40]) };
    unsafe { mem::write_u32(m + 36, class) };
    assert_ne!(w.call("user32!RegisterClassA", &[m]), 0);
    let win = win::window::Window {
        class: "warcraft iii".into(),
        proc_: 0,
        thread: 0,
        parent: 0,
        style: 0,
        ex_style: 0,
        rect: (0, 0, 800, 600),
        visible: true,
        user: 0,
        id: 0,
        instance: 0,
        extra: Vec::new(),
        title: "Warcraft III".into(),
    };
    let h = win::window::add(win);
    assert_eq!(w.call("user32!GetClassNameA", &[h, m, 64]), 12);
    assert_eq!(win::cstr(m), "Warcraft III");
    // The callback notes the window and its argument, and says stop.
    let mut b = vec![0x8B, 0x44, 0x24, 0x04, 0xA3];
    b.extend((m + 0x80).to_le_bytes());
    b.extend([0x8B, 0x44, 0x24, 0x08, 0xA3]);
    b.extend((m + 0x84).to_le_bytes());
    b.extend([0x31, 0xC0, 0xC2, 8, 0]);
    let f = code(&b);
    assert_eq!(w.call("user32!EnumWindows", &[f, 99]), 0);
    assert_eq!((r(m + 0x80), r(m + 0x84)), (h, 99));
    let monitor = w.call("user32!MonitorFromWindow", &[h, 2]);
    unsafe { mem::write_u32(m, 72) };
    assert_eq!(w.call("user32!GetMonitorInfoA", &[monitor, m]), 1);
    assert_eq!((r(m + 4), r(m + 36), win::cstr(m + 40).as_str()), (0, 1, "\\\\.\\DISPLAY1"));
    assert!(r(m + 12) > 0 && r(m + 16) > 0);
    for (key, kind, to) in [(b'A' as u32, 0, 0x1E), (0x1E, 1, b'A' as u32), (0x70, 0, 0x3B), (0xBA, 2, b';' as u32), (0x36, 1, 0x10), (0x36, 3, 0xA1), (0x26, 0, 0x48), (0x7B, 0, 0x58), (0x58, 1, 0x7B), (0xFF, 0, 0)] {
        assert_eq!(w.call("user32!MapVirtualKeyA", &[key, kind]), to, "{key:#x} {kind}");
    }
}
