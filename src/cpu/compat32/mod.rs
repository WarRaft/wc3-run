//! The guest run natively: an x86-64 host switches to a 32-bit code segment
//! (a far return to an LDT selector of its own) and back (a far jump to the
//! 64-bit one). The system's part, making the selectors, is per OS.
//!
//! - Host to guest ([`Cpu::call`]): [`enter32`] saves the host's registers,
//!   loads the guest's segments and far returns to the stub `ENTRY32`
//!   (`call ecx`), which far jumps back to [`back64`].
//! - Guest to host (a thunk): the thunk's stub puts its number in EAX and
//!   far jumps to [`thunk64`], which runs the handler on the host's stack
//!   with the guest's ESP, ECX, EDX, then pops the return address and the
//!   arguments `stdcall` pops and far returns to the guest with EDX:EAX.
//! - Nested: a handler may call guest code again (callbacks); each
//!   [`enter32`] keeps the one before it, and the guest's stack goes on
//!   below where the guest called the thunk.
//!
//! One guest thread for now: the host's stack pointer is kept in one place
//! while the guest runs. One guest per process (its memory is the
//! process's low 4 GB), so the state is global and [`Compat32`] a handle.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as os;

use super::{Call, Cpu, Handler};
use crate::mem;
use std::io;
use std::sync::Mutex;

/// The 64-bit user code selector the guest's code jumps back to.
const CS64: u16 = 0x2B;
/// The user data selector (also SS), valid in both modes.
const DS: u16 = 0x23;

/// The host's stack while the guest runs (the innermost [`enter32`]).
static mut SAVED_RSP: u64 = 0;
/// The guest's code selector.
static mut CS32: u64 = 0;

/// Saves the host's registers, the outer call's saved stack and FS; loads
/// the guest's segments and far returns to `entry32` in the 32-bit segment
/// `cs32`, with `func` in ECX and `stack32` as ESP. Comes back through
/// [`back64`] with EAX.
#[unsafe(naked)]
unsafe extern "C" fn enter32(entry32: u64, func: u64, stack32: u64, cs32: u64, fs: u64) -> u32 {
    std::arch::naked_asm!(
        "push rbx", "push rbp", "push r12", "push r13", "push r14", "push r15",
        "push qword ptr [rip + {saved}]",
        "mov r9d, fs",
        "push r9",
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
        "pop rcx",
        "mov fs, ecx",
        "pop qword ptr [rip + {saved}]",
        "pop r15", "pop r14", "pop r13", "pop r12", "pop rbp", "pop rbx",
        "ret",
        saved = sym SAVED_RSP,
    )
}

/// What [`dispatch`] gives [`thunk64`]: EDX:EAX, and the bytes of
/// arguments to pop.
#[repr(C)]
struct Ret {
    value: u64,
    pop: u64,
}

/// Where a thunk's stub comes to (from the stub at `THUNK`), the thunk's
/// number in EAX. The guest's EBX, ESI, EDI, EBP are kept for it.
#[unsafe(naked)]
unsafe extern "C" fn thunk64() {
    std::arch::naked_asm!(
        "mov r12d, esp",
        "mov rsp, [rip + {saved}]",
        "and rsp, -16",
        "push rsi", "push rdi", "push rbx", "push rbp",
        "mov edi, eax",
        "mov rsi, r12",
        "mov edx, edx",
        "mov ecx, ecx",
        "call {dispatch}",
        "pop rbp", "pop rbx", "pop rdi", "pop rsi",
        "mov r9d, [r12]",
        "lea r10, [r12 + rdx + 4]",
        "lea rsp, [r10 - 16]",
        "mov [rsp], r9",
        "mov r9, [rip + {cs32}]",
        "mov [rsp + 8], r9",
        "mov rdx, rax",
        "shr rdx, 32",
        "retfq",
        saved = sym SAVED_RSP,
        cs32 = sym CS32,
        dispatch = sym dispatch,
    )
}

extern "C" fn dispatch(index: u32, esp: u32, edx: u32, ecx: u32) -> Ret {
    let (handler, pop) = {
        let mut s = STATE.lock().unwrap();
        let s = s.as_mut().expect("compat32 not made");
        s.sps.push(esp);
        s.thunks[index as usize].clone()
    };
    let mut cpu = Compat32(());
    let value = handler(&mut Call { esp, ecx, edx, cpu: &mut cpu });
    STATE.lock().unwrap().as_mut().unwrap().sps.pop();
    Ret { value, pop: pop as u64 }
}

/// Stubs in the guest's memory (they must be below 4 GB).
const ENTRY32: u32 = 0x00; // 32-bit: call ecx; jmp far CS64:BACK
const BACK: u32 = 0x40; // 64-bit: jump to back64
const THUNK: u32 = 0x80; // 64-bit: jump to thunk64
/// A thunk's stub (32-bit): mov eax, index; jmp far CS64:THUNK.
const THUNK_SIZE: u32 = 16;
const THUNKS: u32 = 0x10000;
const STACK: u32 = 1 << 20;

struct State {
    stubs: u32,
    thunks_at: u32,
    stack_top: u32,
    fs: u16,
    thunks: Vec<(Handler, u16)>,
    /// The guest's ESP at each thunk being handled (innermost last).
    sps: Vec<u32>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
static STACK_LIMIT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// A handle on the process's guest.
pub struct Compat32(());

/// `movabs r11, target; jmp r11` (ECX and EDX are the guest's arguments
/// for `thiscall`/`fastcall`, so kept).
fn jump64(target: u64) -> [u8; 13] {
    let mut c = [0x49, 0xBB, 0, 0, 0, 0, 0, 0, 0, 0, 0x41, 0xFF, 0xE3];
    c[2..10].copy_from_slice(&target.to_le_bytes());
    c
}

impl Compat32 {
    /// The process's guest, made the first time.
    pub fn new() -> io::Result<Self> {
        let mut s = STATE.lock().unwrap();
        if s.is_none() {
            let stubs = mem::map(0x1000_0000, 0x1000, true)?;
            let thunks_at = mem::map(0x1001_0000, THUNKS, true)?;
            let stack = mem::map(0x1010_0000, STACK, false)?;
            // The stack's lowest page a guard: overflowing faults.
            unsafe { libc::mprotect(stack as usize as *mut _, 0x1000, libc::PROT_NONE) };
            STACK_LIMIT.store(stack + 0x1000, std::sync::atomic::Ordering::Relaxed);
            let mut c = vec![0xCC; 0x100];
            c[ENTRY32 as usize..][..3].copy_from_slice(&[0xFF, 0xD1, 0xEA]);
            c[ENTRY32 as usize + 3..][..4].copy_from_slice(&(stubs + BACK).to_le_bytes());
            c[ENTRY32 as usize + 7..][..2].copy_from_slice(&CS64.to_le_bytes());
            c[BACK as usize..][..13].copy_from_slice(&jump64(back64 as *const () as u64));
            c[THUNK as usize..][..13].copy_from_slice(&jump64(thunk64 as *const () as u64));
            unsafe {
                mem::write(stubs, &c);
                CS32 = os::ldt(code_descriptor())? as u64;
            }
            *s = Some(State { stubs, thunks_at, stack_top: stack + STACK - 16, fs: 0, thunks: Vec::new(), sps: Vec::new() });
        }
        Ok(Self(()))
    }
}

impl Cpu for Compat32 {
    fn call(&mut self, addr: u32, args: &[u32]) -> u32 {
        let (stubs, top, fs) = {
            let s = STATE.lock().unwrap();
            let s = s.as_ref().unwrap();
            (s.stubs, s.sps.last().copied().unwrap_or(s.stack_top), s.fs)
        };
        let sp = top - 4 * args.len() as u32;
        let bytes: Vec<u8> = args.iter().flat_map(|a| a.to_le_bytes()).collect();
        unsafe {
            mem::write(sp, &bytes);
            enter32((stubs + ENTRY32) as u64, addr as u64, sp as u64, CS32, fs as u64)
        }
    }

    fn set_teb(&mut self, teb: u32) -> io::Result<()> {
        let fs = os::ldt(teb_descriptor(teb))?;
        STATE.lock().unwrap().as_mut().unwrap().fs = fs;
        Ok(())
    }

    fn stack(&self) -> (u32, u32) {
        let top = STATE.lock().unwrap().as_ref().unwrap().stack_top + 16;
        (STACK_LIMIT.load(std::sync::atomic::Ordering::Relaxed), top)
    }

    fn thunk(&mut self, pop: u16, handler: Handler) -> io::Result<u32> {
        let mut s = STATE.lock().unwrap();
        let s = s.as_mut().unwrap();
        let index = s.thunks.len() as u32;
        if (index + 1) * THUNK_SIZE > THUNKS {
            return Err(io::Error::other("no room for more thunks"));
        }
        let at = s.thunks_at + index * THUNK_SIZE;
        let mut c = [0xCC; THUNK_SIZE as usize];
        c[0] = 0xB8;
        c[1..5].copy_from_slice(&index.to_le_bytes());
        c[5] = 0xEA;
        c[6..10].copy_from_slice(&(s.stubs + THUNK).to_le_bytes());
        c[10..12].copy_from_slice(&CS64.to_le_bytes());
        unsafe { mem::write(at, &c) };
        s.thunks.push((handler, pop));
        Ok(at)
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
