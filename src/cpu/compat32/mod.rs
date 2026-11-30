//! The guest run natively: an x86-64 host switches to a 32-bit code segment
//! (a far return to an LDT selector of its own) and back (a far jump to the
//! 64-bit one). The system's part, making the selectors, is per OS.
//!
//! One guest thread for now: the host's stack pointer is kept in one place
//! while the guest runs.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as os;

use super::Cpu;
use crate::mem;
use std::io;

/// The 64-bit user code selector the guest's code jumps back to.
const CS64: u16 = 0x2B;
/// The user data selector (also SS), valid in both modes.
const DS: u16 = 0x23;

static mut SAVED_RSP: u64 = 0;

/// Saves the host's registers and stack, loads the guest's segments and far
/// returns to `entry32` in the 32-bit segment `cs32`, with `func` in ECX
/// and `stack32` as ESP. Comes back through [`back64`] with EAX.
#[unsafe(naked)]
unsafe extern "C" fn enter32(entry32: u64, func: u64, stack32: u64, cs32: u64, fs: u64) -> u32 {
    std::arch::naked_asm!(
        "push rbx", "push rbp", "push r12", "push r13", "push r14", "push r15",
        "mov [rip + {saved}], rsp",
        "mov rax, rcx",
        "mov rcx, rsi",
        "mov r9d, {ds}", "mov ds, r9d", "mov es, r9d",
        "mov fs, r8d",
        "mov rsp, rdx",
        "push rax",
        "push rdi",
        "retfq",
        saved = sym SAVED_RSP,
        ds = const DS,
    )
}

/// Where the guest's code comes back to (from the stub at `BACK`).
#[unsafe(naked)]
unsafe extern "C" fn back64() {
    std::arch::naked_asm!(
        "mov rsp, [rip + {saved}]",
        "xor ecx, ecx", "mov ds, ecx", "mov es, ecx", "mov fs, ecx",
        "pop r15", "pop r14", "pop r13", "pop r12", "pop rbp", "pop rbx",
        "ret",
        saved = sym SAVED_RSP,
    )
}

/// Stubs in the guest's memory (they must be below 4 GB).
const ENTRY32: u32 = 0x00; // 32-bit: call ecx; jmp far CS64:BACK
const BACK: u32 = 0x40; // 64-bit: jump to wc3run_back64
const STACK: u32 = 1 << 20;

pub struct Compat32 {
    stubs: u32,
    stack_top: u32,
    cs32: u16,
    fs: u16,
}

impl Compat32 {
    pub fn new() -> io::Result<Self> {
        let stubs = mem::map(0x1000_0000, 0x1000, true)?;
        let stack = mem::map(0x1010_0000, STACK, false)?;
        let mut c = vec![0xCC; 0x80];
        c[ENTRY32 as usize..][..3].copy_from_slice(&[0xFF, 0xD1, 0xEA]);
        c[ENTRY32 as usize + 3..][..4].copy_from_slice(&(stubs + BACK).to_le_bytes());
        c[ENTRY32 as usize + 7..][..2].copy_from_slice(&CS64.to_le_bytes());
        // jmp far CS64:BACK leaves ECX's upper half undefined; rcx is set anew.
        c[BACK as usize..][..2].copy_from_slice(&[0x48, 0xB9]); // movabs rcx, imm64
        c[BACK as usize + 2..][..8].copy_from_slice(&(back64 as *const () as u64).to_le_bytes());
        c[BACK as usize + 10..][..2].copy_from_slice(&[0xFF, 0xE1]); // jmp rcx
        unsafe { mem::write(stubs, &c) };
        Ok(Self { stubs, stack_top: stack + STACK - 16, cs32: os::ldt(code_descriptor())?, fs: 0 })
    }
}

impl Cpu for Compat32 {
    fn call(&mut self, addr: u32, args: &[u32]) -> u32 {
        let sp = self.stack_top - 4 * args.len() as u32;
        let bytes: Vec<u8> = args.iter().flat_map(|a| a.to_le_bytes()).collect();
        unsafe { mem::write(sp, &bytes) };
        unsafe { enter32((self.stubs + ENTRY32) as u64, addr as u64, sp as u64, self.cs32 as u64, self.fs as u64) }
    }

    fn set_teb(&mut self, teb: u32) -> io::Result<()> {
        self.fs = os::ldt(teb_descriptor(teb))?;
        Ok(())
    }
}

/// A 32-bit segment descriptor, ring 3; `access` 0xFB code, 0xF3 data.
/// `pages`: the limit in 4 KB pages, else in bytes.
fn descriptor(base: u32, limit: u32, pages: bool, access: u8) -> u64 {
    let (b, l) = (base as u64, limit as u64);
    let flags = if pages { 0xC } else { 0x4 };
    (l & 0xFFFF) | (b & 0xFF_FFFF) << 16 | (access as u64) << 40 | (l >> 16 & 0xF) << 48 | flags << 52 | (b >> 24) << 56
}

/// The flat 4 GB code segment.
fn code_descriptor() -> u64 {
    descriptor(0, 0xFFFFF, true, 0xFB)
}

/// FS: the TEB's page, as Windows has it (and Rosetta 2 takes no other).
fn teb_descriptor(teb: u32) -> u64 {
    descriptor(teb, 0xFFF, false, 0xF3)
}
