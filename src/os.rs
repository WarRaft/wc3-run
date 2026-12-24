//! The host system's calls the rest needs, each system's own way behind
//! one face: memory (the guest's range reserved, pages given and taken
//! back, a page made a guard, memory for compiled code). Unix (macOS,
//! Linux) by `mmap`, Windows by `VirtualAlloc`.

use std::io;

#[cfg(unix)]
mod sys {
    use std::io;

    fn prot(exec: bool) -> i32 {
        libc::PROT_READ | libc::PROT_WRITE | if exec { libc::PROT_EXEC } else { 0 }
    }

    fn map(at: usize, len: usize, prot: i32, fixed: bool) -> io::Result<usize> {
        let flags = libc::MAP_PRIVATE | libc::MAP_ANON | if fixed { libc::MAP_FIXED } else { 0 };
        let p = unsafe { libc::mmap(at as *mut _, len, prot, flags, -1, 0) };
        if p == libc::MAP_FAILED { Err(io::Error::last_os_error()) } else { Ok(p as usize) }
    }

    pub fn reserve(at: usize, len: usize) -> bool {
        match map(at, len, libc::PROT_NONE, false) {
            Ok(p) if p == at => true,
            Ok(p) => {
                unsafe { libc::munmap(p as *mut _, len) };
                false
            }
            Err(_) => false,
        }
    }

    pub fn commit(at: usize, len: usize, exec: bool) -> io::Result<()> {
        map(at, len, prot(exec), true).map(|_| ())
    }

    pub fn decommit(at: usize, len: usize) {
        let _ = map(at, len, libc::PROT_NONE, true);
    }

    pub fn guard(at: usize, len: usize) {
        unsafe { libc::mprotect(at as *mut _, len, libc::PROT_NONE) };
    }

    pub fn code(len: usize) -> io::Result<usize> {
        map(0, len, prot(true), false)
    }
}

#[cfg(windows)]
mod sys {
    use std::io;
    use windows_sys::Win32::System::Memory::*;

    fn prot(exec: bool) -> u32 {
        if exec { PAGE_EXECUTE_READWRITE } else { PAGE_READWRITE }
    }

    pub fn reserve(at: usize, len: usize) -> bool {
        let p = unsafe { VirtualAlloc(at as *const _, len, MEM_RESERVE, PAGE_NOACCESS) };
        p as usize == at && !p.is_null()
    }

    /// `at..at + len` in pieces no call may cross: a reservation's end
    /// (the guest's range may be reserved 64 KB at a time).
    fn pieces(at: usize, len: usize) -> impl Iterator<Item = (usize, usize)> {
        const GRANULE: usize = 0x1_0000;
        let end = at + len;
        std::iter::successors(Some(at), move |&a| Some((a / GRANULE + 1) * GRANULE)).take_while(move |&a| a < end).map(move |a| (a, ((a / GRANULE + 1) * GRANULE).min(end) - a))
    }

    pub fn commit(at: usize, len: usize, exec: bool) -> io::Result<()> {
        for (a, n) in pieces(at, len) {
            if unsafe { VirtualAlloc(a as *const _, n, MEM_COMMIT, prot(exec)) }.is_null() {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    }

    pub fn decommit(at: usize, len: usize) {
        for (a, n) in pieces(at, len) {
            unsafe { VirtualFree(a as *mut _, n, MEM_DECOMMIT) };
        }
    }

    pub fn guard(at: usize, len: usize) {
        for (a, n) in pieces(at, len) {
            let mut old = 0;
            unsafe { VirtualProtect(a as *const _, n, PAGE_NOACCESS, &mut old) };
        }
    }

    pub fn code(len: usize) -> io::Result<usize> {
        let p = unsafe { VirtualAlloc(std::ptr::null(), len, MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE) };
        if p.is_null() { Err(io::Error::last_os_error()) } else { Ok(p as usize) }
    }
}

/// `len` bytes at `at` reserved (not usable yet); false if not there
/// exactly (taken, by the system or a library).
pub fn reserve(at: usize, len: usize) -> bool {
    sys::reserve(at, len)
}

/// Reserved pages made usable, zeroed (`exec`: code runs from them too).
pub fn commit(at: usize, len: usize, exec: bool) -> io::Result<()> {
    sys::commit(at, len, exec)
}

/// Pages given back, still reserved (their contents gone).
pub fn decommit(at: usize, len: usize) {
    sys::decommit(at, len)
}

/// Pages made unreadable (a stack's guard).
pub fn guard(at: usize, len: usize) {
    sys::guard(at, len)
}

/// `len` bytes for compiled code (readable, writable, run), anywhere.
pub fn code(len: usize) -> io::Result<usize> {
    sys::code(len)
}

/// Linux: the main thread's stack (where the game runs) as big as the
/// limit when the process started, 8 MB by default, which a replay's deep
/// frees went past (the guest's calls through replaced functions nest
/// there, a host frame each). The limit raised to 64 MB and the process
/// started again with it, once (`WC3RUN_BIG_STACK`). macOS and Windows:
/// the program's header says 64 MB (build.rs).
///
/// Windows: the game's places kept for it ([`room`]).
///
/// Called first of all in `main`, for a program that runs the game; again
/// (`user::run` for a program that did) nothing: the places are taken then,
/// by this very process, and it would start itself again for ever.
pub fn process_ready() {
    static ONCE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if ONCE.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    #[cfg(windows)]
    room::keep();
    #[cfg(target_os = "linux")]
    {
        const WANT: libc::rlim_t = 64 << 20;
        const AGAIN: &str = "WC3RUN_BIG_STACK";
        if std::env::var_os(AGAIN).is_some() {
            return;
        }
        let mut l = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
        if unsafe { libc::getrlimit(libc::RLIMIT_STACK, &mut l) } != 0 || l.rlim_cur == libc::RLIM_INFINITY {
            return;
        }
        let want = if l.rlim_max == libc::RLIM_INFINITY { WANT } else { WANT.min(l.rlim_max) };
        if l.rlim_cur >= want {
            return;
        }
        l.rlim_cur = want;
        if unsafe { libc::setrlimit(libc::RLIMIT_STACK, &l) } != 0 {
            return;
        }
        use std::os::unix::process::CommandExt;
        let Ok(me) = std::env::current_exe() else { return };
        let err = std::process::Command::new(me).args(std::env::args_os().skip(1)).env(AGAIN, "1").exec();
        log::warn!("couldn't start again with a bigger stack: {err}");
    }
}

/// Windows: the addresses the game's own modules must be at (ours in place
/// of their functions are written for them). Windows, or what others put in
/// every process (an overlay, a driver's part, an antivirus), may have taken
/// one before `main`: Game.dll was then elsewhere and crashed as it started.
/// The process is then started again, held before anything's loaded in it
/// but the program itself, the places reserved in it from here, and let go;
/// this one waits for it and ends as it does.
#[cfg(windows)]
mod room {
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::Console::*;
    use windows_sys::Win32::System::Environment::GetCommandLineW;
    use windows_sys::Win32::System::JobObjects::*;
    use windows_sys::Win32::System::Memory::*;
    use windows_sys::Win32::System::Threading::*;

    /// The program's (its headers), Storm.dll's, Game.dll's: from, how much.
    const PLACES: [(usize, usize); 3] = [(0x0040_0000, 0x1_0000), (0x1500_0000, 0x10_0000), (0x6F00_0000, 0x100_0000)];
    /// Set for the process started again.
    const KEPT: &str = "WC3RUN_ROOM";

    fn free(at: usize, len: usize) -> bool {
        let mut a = at;
        while a < at + len {
            let mut m: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
            if unsafe { VirtualQuery(a as *const c_void, &mut m, size_of_val(&m)) } == 0 || m.State != MEM_FREE {
                return false;
            }
            a = m.BaseAddress as usize + m.RegionSize;
        }
        true
    }

    pub fn keep() {
        if std::env::var_os(KEPT).is_some() {
            // SAFETY: the process's first thread, alone yet.
            unsafe { std::env::remove_var(KEPT) };
            for (at, _) in PLACES {
                unsafe { VirtualFree(at as *mut c_void, 0, MEM_RELEASE) };
            }
            let _ = crate::mem::reserve();
            return;
        }
        if PLACES.iter().all(|&(at, len)| free(at, len)) {
            let _ = crate::mem::reserve();
            return;
        }
        // SAFETY: as above.
        unsafe { std::env::set_var(KEPT, "1") };
        // (A new process's stack and heaps are put anywhere: one may be in
        // a place too. Then another.)
        for _ in 0..16 {
            if let Some(code) = again() {
                std::process::exit(code as i32);
            }
        }
        unsafe { std::env::remove_var(KEPT) };
        eprintln!("the game's addresses are taken, and stay so in a process started again");
    }

    /// This program started again with the places reserved, waited for: how
    /// it ended; none: not started, or a place taken in it too.
    fn again() -> Option<u32> {
        unsafe {
            let mut exe = [0u16; 0x8000];
            let n = windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW(std::ptr::null_mut(), exe.as_mut_ptr(), exe.len() as u32);
            if n == 0 || n as usize >= exe.len() {
                return None;
            }
            // (CreateProcessW may write in it.)
            let mut line = Vec::new();
            let mut p = GetCommandLineW();
            while *p != 0 {
                line.push(*p);
                p = p.add(1);
            }
            line.push(0);
            let mut si: STARTUPINFOW = std::mem::zeroed();
            GetStartupInfoW(&mut si);
            si.dwFlags |= STARTF_USESTDHANDLES;
            (si.hStdInput, si.hStdOutput, si.hStdError) = (GetStdHandle(STD_INPUT_HANDLE), GetStdHandle(STD_OUTPUT_HANDLE), GetStdHandle(STD_ERROR_HANDLE));
            let mut pi: PROCESS_INFORMATION = std::mem::zeroed();
            if CreateProcessW(exe.as_ptr(), line.as_mut_ptr(), std::ptr::null(), std::ptr::null(), 1, CREATE_SUSPENDED, std::ptr::null(), std::ptr::null(), &si, &mut pi) == 0 {
                return None;
            }
            let kept = PLACES.iter().all(|&(at, len)| VirtualAllocEx(pi.hProcess, at as *const c_void, len, MEM_RESERVE, PAGE_NOACCESS) as usize == at);
            if !kept {
                TerminateProcess(pi.hProcess, 1);
                CloseHandle(pi.hThread);
                CloseHandle(pi.hProcess);
                return None;
            }
            // Ended with this one (a caller that stops the game stops the
            // process it knows); what it starts itself isn't.
            let job: HANDLE = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            let mut l: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            l.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK;
            SetInformationJobObject(job, JobObjectExtendedLimitInformation, &l as *const _ as *const c_void, size_of_val(&l) as u32);
            AssignProcessToJobObject(job, pi.hProcess);
            // The window it opens may come to the front, as this one's.
            windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(pi.dwProcessId);
            ResumeThread(pi.hThread);
            CloseHandle(pi.hThread);
            WaitForSingleObject(pi.hProcess, INFINITE);
            let mut code = 1;
            GetExitCodeProcess(pi.hProcess, &mut code);
            Some(code)
        }
    }
}
