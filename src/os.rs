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
/// the program's header says 64 MB (build.rs), nothing here.
pub fn big_stack() {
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
