//! What a fault in guest code was: a guest that reads a null pointer (or
//! anything else the host can't map) stops the process with SIGSEGV, and
//! macOS's report has only the registers. This says, before the process
//! goes on to stop as it would: the guest's registers, the instruction's
//! place (`game.dll+0x4de1e0`), and the guest stack's words that are
//! places in loaded modules, most likely return addresses (the game
//! keeps no frame pointers: its stack scanned, not walked).

use crate::{loader, mem};

/// The words of the guest's stack looked at.
const SCAN: u32 = 1024;

/// Installs the handler (once, for the process): SIGSEGV, SIGBUS, SIGILL.
/// It runs on a stack of its own on the thread that installs it, on the
/// faulting one's otherwise.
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

/// A place: a module's and its offset, if the loader can say now.
fn place(addr: u32) -> Option<String> {
    let d = loader::try_describe(addr)?;
    d.contains('+').then_some(d)
}

extern "C" fn on_fault(sig: i32, info: *mut libc::siginfo_t, uc: *mut libc::c_void) {
    unsafe {
        let ss = &(*(*(uc as *mut libc::ucontext_t)).uc_mcontext).__ss;
        let at = (*info).si_addr as usize;
        let ip = ss.__rip as u32;
        let guest = ss.__rip < 1 << 32;
        eprintln!(
            "\nwc3-run: {} at {} reading or writing {at:#x}{}",
            match sig {
                libc::SIGSEGV => "SIGSEGV",
                libc::SIGBUS => "SIGBUS",
                _ => "SIGILL",
            },
            if guest { place(ip).unwrap_or_else(|| format!("{ip:#x}")) } else { format!("the host's {:#x}", ss.__rip) },
            if guest { "" } else { " (not guest code)" }
        );
        eprintln!(
            "  eax {:08x} ebx {:08x} ecx {:08x} edx {:08x} esi {:08x} edi {:08x} ebp {:08x} esp {:08x}",
            ss.__rax as u32, ss.__rbx as u32, ss.__rcx as u32, ss.__rdx as u32, ss.__rsi as u32, ss.__rdi as u32, ss.__rbp as u32, ss.__rsp as u32
        );
        // The host's own fault: where in it (the image's offset, for atos)
        // and its stack.
        if !guest {
            let mut d: libc::Dl_info = std::mem::zeroed();
            if libc::dladdr(ss.__rip as *const libc::c_void, &mut d) != 0 {
                eprintln!("  the host's image +{:#x}", ss.__rip as usize - d.dli_fbase as usize);
            }
            eprintln!("{}", std::backtrace::Backtrace::force_capture());
        }
        if let Some(e) = crate::cpu::emulated().then(crate::cpu::emu::state).flatten() {
            let r = e.r;
            eprintln!("  the emulated guest at {} (from {})", place(e.eip).unwrap_or_else(|| format!("{:#x}", e.eip)), e.trail().iter().map(|&a| place(a).unwrap_or_else(|| format!("{a:#x}"))).collect::<Vec<_>>().join(", "));
            eprintln!(
                "  eax {:08x} ebx {:08x} ecx {:08x} edx {:08x} esi {:08x} edi {:08x} ebp {:08x} esp {:08x}",
                r[0], r[3], r[1], r[2], r[6], r[7], r[5], r[4]
            );
        }
        let esp = crate::cpu::emulated().then(crate::cpu::emu::state).flatten().map(|e| e.r[4]).or(guest.then_some(ss.__rsp as u32));
        if let Some(esp) = esp {
            eprintln!("  the stack's places (most likely return addresses):");
            let mut shown = 0;
            for k in 0..SCAN {
                let a = esp.wrapping_add(k * 4);
                if !(mem::LOW..mem::HIGH - 4).contains(&a) || !mem::readable(a, 4) {
                    break;
                }
                let w = (a as usize as *const u32).read_unaligned();
                if let Some(p) = place(w) {
                    eprintln!("    [esp+{:#05x}] {p}", k * 4);
                    shown += 1;
                    if shown == 40 {
                        break;
                    }
                }
            }
        }
    }
    // SA_RESETHAND: returning faults again, now as the system would.
}
