//! What a fault in guest code was: a guest that reads a null pointer (or
//! anything else the host can't map) stops the process (SIGSEGV; on
//! Windows an access violation), and the system's report has only the
//! registers. This says, before the process
//! goes on to stop as it would: the guest's registers, the instruction's
//! place (`game.dll+0x4de1e0`), and the guest stack's words that are
//! places in loaded modules, most likely return addresses (the game
//! keeps no frame pointers: its stack scanned, not walked).

use crate::{loader, mem};

/// The words of the guest's stack looked at.
const SCAN: u32 = 1024;

/// The registers of the faulting thread, as each system gives them.
struct Regs {
    /// The instruction's place (an ARM64 host's pc).
    rip: u64,
    /// eax, ebx, ecx, edx, esi, edi, ebp, esp (their low halves the guest's);
    /// none on an ARM64 host (the guest there always emulated).
    r: [u64; 8],
}

/// Installs the handler (once, for the process): SIGSEGV, SIGBUS, SIGILL
/// on its own stack (Unix); the unhandled exceptions' filter (Windows).
pub fn install() {
    sys::install()
}

#[cfg(unix)]
mod sys {
    use super::Regs;

    pub fn install() {
        unsafe {
            let size = 256 << 10;
            let stack = libc::mmap(std::ptr::null_mut(), size, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_PRIVATE | libc::MAP_ANON, -1, 0);
            if stack != libc::MAP_FAILED {
                let ss = libc::stack_t { ss_sp: stack, ss_size: size, ss_flags: 0 };
                libc::sigaltstack(&ss, std::ptr::null_mut());
            }
            let mut sa: libc::sigaction = std::mem::zeroed();
            sa.sa_sigaction = on_fault as *const () as usize;
            sa.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK | libc::SA_RESETHAND;
            for sig in [libc::SIGSEGV, libc::SIGBUS, libc::SIGILL] {
                libc::sigaction(sig, &sa, std::ptr::null_mut());
            }
        }
    }

    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    unsafe fn regs(uc: *mut libc::c_void) -> Regs {
        let ss = unsafe { &(*(*(uc as *mut libc::ucontext_t)).uc_mcontext).__ss };
        Regs { rip: ss.__rip, r: [ss.__rax, ss.__rbx, ss.__rcx, ss.__rdx, ss.__rsi, ss.__rdi, ss.__rbp, ss.__rsp] }
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    unsafe fn regs(uc: *mut libc::c_void) -> Regs {
        let g = unsafe { &(*(uc as *mut libc::ucontext_t)).uc_mcontext.gregs };
        let r = |i: i32| g[i as usize] as u64;
        Regs { rip: r(libc::REG_RIP), r: [r(libc::REG_RAX), r(libc::REG_RBX), r(libc::REG_RCX), r(libc::REG_RDX), r(libc::REG_RSI), r(libc::REG_RDI), r(libc::REG_RBP), r(libc::REG_RSP)] }
    }

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    unsafe fn regs(uc: *mut libc::c_void) -> Regs {
        Regs { rip: unsafe { (*(*(uc as *mut libc::ucontext_t)).uc_mcontext).__ss.__pc }, r: [0; 8] }
    }

    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    unsafe fn regs(uc: *mut libc::c_void) -> Regs {
        Regs { rip: unsafe { (*(uc as *mut libc::ucontext_t)).uc_mcontext.pc }, r: [0; 8] }
    }

    /// The host image's offset of a place in it (for atos, addr2line).
    pub fn image_offset(at: u64) -> Option<usize> {
        let mut d: libc::Dl_info = unsafe { std::mem::zeroed() };
        (unsafe { libc::dladdr(at as *const libc::c_void, &mut d) } != 0).then(|| at as usize - d.dli_fbase as usize)
    }

    extern "C" fn on_fault(sig: i32, info: *mut libc::siginfo_t, uc: *mut libc::c_void) {
        let kind = match sig {
            libc::SIGSEGV => "SIGSEGV",
            libc::SIGBUS => "SIGBUS",
            _ => "SIGILL",
        };
        unsafe { super::report(kind, (*info).si_addr() as u64, &regs(uc)) };
        // SA_RESETHAND: returning faults again, now as the system would.
    }
}

#[cfg(windows)]
mod sys {
    use super::Regs;
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::System::Diagnostics::Debug::*;

    pub fn install() {
        unsafe { SetUnhandledExceptionFilter(Some(on_fault)) };
    }

    /// The host image's offset of a place in it.
    pub fn image_offset(at: u64) -> Option<usize> {
        use windows_sys::Win32::System::LibraryLoader::*;
        let mut m = std::ptr::null_mut();
        let ok = unsafe { GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, at as *const u16, &mut m) };
        (ok != 0).then(|| at as usize - m as usize)
    }

    unsafe extern "system" fn on_fault(e: *const EXCEPTION_POINTERS) -> i32 {
        unsafe {
            let (x, c) = (&*(*e).ExceptionRecord, &*(*e).ContextRecord);
            let kind = match x.ExceptionCode {
                EXCEPTION_ACCESS_VIOLATION => "an access violation",
                EXCEPTION_ILLEGAL_INSTRUCTION => "an illegal instruction",
                _ => "an exception",
            };
            // An access violation's second word: the address.
            let at = if x.NumberParameters >= 2 { x.ExceptionInformation[1] as u64 } else { 0 };
            super::report(kind, at, &Regs { rip: c.Rip, r: [c.Rax, c.Rbx, c.Rcx, c.Rdx, c.Rsi, c.Rdi, c.Rbp, c.Rsp] });
        }
        // The system's own handling next (the process ends).
        EXCEPTION_CONTINUE_SEARCH
    }
}

/// A place: a module's and its offset, if the loader can say now.
fn place(addr: u32) -> Option<String> {
    let d = loader::try_describe(addr)?;
    d.contains('+').then_some(d)
}

/// Says what faulted: where, the registers, the emulated guest's state,
/// the guest stack's places.
unsafe fn report(kind: &str, at: u64, regs: &Regs) {
    let ip = regs.rip as u32;
    let guest = regs.rip < 1 << 32;
    let r = regs.r;
    eprintln!(
        "\nwc3-run: {kind} at {} reading or writing {at:#x}{}",
        if guest { place(ip).unwrap_or_else(|| format!("{ip:#x}")) } else { format!("the host's {:#x}", regs.rip) },
        if guest { "" } else { " (not guest code)" }
    );
    if cfg!(target_arch = "x86_64") {
        eprintln!(
            "  eax {:08x} ebx {:08x} ecx {:08x} edx {:08x} esi {:08x} edi {:08x} ebp {:08x} esp {:08x}",
            r[0] as u32, r[1] as u32, r[2] as u32, r[3] as u32, r[4] as u32, r[5] as u32, r[6] as u32, r[7] as u32
        );
    }
    // The host's own fault: where in it (the image's offset) and its stack.
    if !guest {
        if let Some(o) = sys::image_offset(regs.rip) {
            eprintln!("  the host's image +{o:#x}");
        }
        eprintln!("{}", std::backtrace::Backtrace::force_capture());
    }
    if let Some(e) = crate::cpu::emulated().then(crate::cpu::emu::state).flatten() {
        eprintln!("  the emulated guest at {} (from {})", place(e.eip).unwrap_or_else(|| format!("{:#x}", e.eip)), e.trail().iter().map(|&a| place(a).unwrap_or_else(|| format!("{a:#x}"))).collect::<Vec<_>>().join(", "));
        guest_registers(e.r);
    }
    let esp = crate::cpu::emulated().then(crate::cpu::emu::state).flatten().map(|e| e.r[4]).or(guest.then_some(r[7] as u32));
    if let Some(esp) = esp {
        stack_places(esp);
    }
}

/// An exception of the guest's nothing handles (`win::seh`), as a fault is
/// told of: what it is, where, the instructions before it, the registers
/// (in their numbers' order), the stack's places.
pub fn exception(what: &str, at: u32, r: [u32; 8], trail: &[u32]) {
    let named = |a: u32| place(a).unwrap_or_else(|| format!("{a:#x}"));
    eprintln!("\nwc3-run: unhandled {what} at {}{}", named(at), if trail.is_empty() { String::new() } else { format!(" (from {})", trail.iter().map(|&a| named(a)).collect::<Vec<_>>().join(", ")) });
    guest_registers(r);
    stack_places(r[4]);
}

/// The guest's registers, given in their numbers' order.
fn guest_registers(r: [u32; 8]) {
    eprintln!(
        "  eax {:08x} ebx {:08x} ecx {:08x} edx {:08x} esi {:08x} edi {:08x} ebp {:08x} esp {:08x}",
        r[0], r[3], r[1], r[2], r[6], r[7], r[5], r[4]
    );
}

/// What on the guest's stack from `esp` on is a place in a module.
fn stack_places(esp: u32) {
    eprintln!("  the stack's places (most likely return addresses):");
    let mut shown = 0;
    for k in 0..SCAN {
        let a = esp.wrapping_add(k * 4);
        if !(mem::LOW..mem::HIGH - 4).contains(&a) || !mem::readable(a, 4) {
            break;
        }
        let w = unsafe { (a as usize as *const u32).read_unaligned() };
        if let Some(p) = place(w) {
            eprintln!("    [esp+{:#05x}] {p}", k * 4);
            shown += 1;
            if shown == 40 {
                break;
            }
        }
    }
}
