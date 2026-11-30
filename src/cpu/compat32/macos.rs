//! macOS: the LDT entries come from `i386_set_ldt`, which macOS allows a
//! 64-bit process since 10.15 (for Wine); the GDT's 32-bit user code
//! selector (0x1B) faults. Rosetta 2 emulates the call, but not its
//! automatic allocation ("i386_set_ldt(kLdtAutoAlloc) not supported"), so
//! the entries' numbers are ours.
//!
//! The program must leave the low 4 GB free: built with a small
//! `__PAGEZERO`, its image above 4 GB and not position independent (build.rs).

use super::descriptor;
use std::io;
use std::sync::atomic::{AtomicI32, Ordering};

unsafe extern "C" {
    fn i386_set_ldt(start_sel: i32, descs: *const u64, num_sels: i32) -> i32;
}

/// The next LDT entry of ours (the first ones left to the system).
static NEXT: AtomicI32 = AtomicI32::new(16);

/// Sets an LDT entry of ours; its selector (LDT, ring 3).
fn ldt(d: u64) -> io::Result<u16> {
    let i = NEXT.fetch_add(1, Ordering::Relaxed);
    let i = unsafe { i386_set_ldt(i, &d, 1) };
    if i < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok((i as u16) << 3 | 7)
}

pub fn code_selector() -> io::Result<u16> {
    ldt(descriptor(0, 0xFB))
}

pub fn data_selector(base: u32) -> io::Result<u16> {
    ldt(descriptor(base, 0xF3))
}
