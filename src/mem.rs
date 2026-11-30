//! The guest's memory: its low 4 GB, addressed by `u32`.
//!
//! Every backend keeps the guest's memory at the same host addresses as the
//! guest sees (guest address `a` is host address `a`), so a host pointer to
//! guest memory is `a as *mut T` whatever runs the guest's code.

use std::io;

/// Maps `len` bytes for the guest at `at` (a hint: the system may move it,
/// but never above 4 GB); readable, writable and, if `exec`, executable.
pub fn map(at: u32, len: u32, exec: bool) -> io::Result<u32> {
    let prot = libc::PROT_READ | libc::PROT_WRITE | if exec { libc::PROT_EXEC } else { 0 };
    let p = unsafe {
        libc::mmap(at as usize as *mut _, len as usize, prot, libc::MAP_PRIVATE | libc::MAP_ANON, -1, 0)
    };
    if p == libc::MAP_FAILED {
        return Err(io::Error::last_os_error());
    }
    if p as usize + len as usize > 1 << 32 {
        unsafe { libc::munmap(p, len as usize) };
        return Err(io::Error::other(format!("mapped above 4 GB at {p:?}")));
    }
    Ok(p as usize as u32)
}

/// Copies `bytes` into the guest's memory at `at`.
///
/// # Safety
/// `at..at + bytes.len()` must be mapped and writable.
pub unsafe fn write(at: u32, bytes: &[u8]) {
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), at as usize as *mut u8, bytes.len()) }
}

/// Reads a `u32` from the guest's memory.
///
/// # Safety
/// `at..at + 4` must be mapped.
pub unsafe fn read_u32(at: u32) -> u32 {
    unsafe { (at as usize as *const u32).read_unaligned() }
}
