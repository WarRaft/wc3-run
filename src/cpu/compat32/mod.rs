//! The guest run natively: an x86-64 host switches to a 32-bit code segment
//! (a far return to an LDT selector of its own) and back (a far jump to the
//! 64-bit one). The system's part, making the selectors, is per OS.
//!
//! - Host to guest ([`Cpu::call`]): [`enter32`] saves the host's registers
//!   and stack, loads the guest's segments and far returns to the stub
//!   `ENTRY32` (`call ecx`), which far jumps back to [`back64`].
//! - Guest to host (a thunk): the thunk's stub pushes its number, puts the
//!   TEB in EAX and far jumps to [`thunk64`], which runs the handler on the
//!   host's stack with the guest's ESP, ECX, EDX, then pops the return
//!   address and the arguments `stdcall` pops and far returns to the guest
//!   with EDX:EAX.
//! - Nested: a handler may call guest code again (callbacks); each
//!   [`enter32`] keeps the one before it, and the guest's stack goes on
//!   below where the guest called the thunk.
//! - Threads: each guest thread is a host thread with a TEB of its own
//!   ([`Cpu::thread`]). The host's stack while it runs guest code is kept
//!   in the page after the TEB (`HOST`: past FS's limit, out of the
//!   guest's sight), found from the guest's side through `fs:[0x18]`.
//!
//! One guest per process (its memory is the process's low 4 GB), so the
//! thunks are global and [`Compat32`] a handle.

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

/// The guest's code selector.
static mut CS32: u64 = 0;

/// Where the host's stack is kept: past the TEB's page.
const HOST: u32 = 0x1000;

/// Saves the host's registers, the outer call's saved stack and FS; loads
/// the guest's segments and far returns to `entry32` in the 32-bit segment
/// `cs32`, with `func` in ECX and `stack32` as ESP. Comes back through
/// [`back64`] with EAX.
#[unsafe(naked)]
unsafe extern "C" fn enter32(entry32: u64, func: u64, stack32: u64, cs32: u64, fs: u64, teb: u64) -> u32 {
    std::arch::naked_asm!(
        "push rbx", "push rbp", "push r12", "push r13", "push r14", "push r15",
        "push qword ptr [r9 + {host}]",
        "mov eax, fs",
        "push rax",
        "mov [r9 + {host}], rsp",
        "mov rax, rcx",
        "mov rcx, rsi",
        "mov r9d, {ds}", "mov ds, r9d", "mov es, r9d",
        "mov fs, r8d",
        "mov rsp, rdx",
        "push rax",
        "push rdi",
        "retfq",
        host = const HOST,
        ds = const DS,
    )
}

/// Where the guest's code comes back to (from the stub at `BACK`), the
/// TEB in ECX.
#[unsafe(naked)]
unsafe extern "C" fn back64() {
    std::arch::naked_asm!(
        "mov ecx, ecx",
        "mov rsp, [rcx + {host}]",
        "pop r8",
        "mov fs, r8d",
        "pop qword ptr [rcx + {host}]",
        "pop r15", "pop r14", "pop r13", "pop r12", "pop rbp", "pop rbx",
        "ret",
        host = const HOST,
    )
}

/// What [`dispatch`] gives [`thunk64`]: EDX:EAX, and the bytes of
/// arguments to pop.
#[repr(C)]
struct Ret {
    value: u64,
    pop: u64,
}

/// Where a thunk's stub comes to (from the stub at `THUNK`): the thunk's
/// number pushed, the TEB in EAX. The guest's EBX, ESI, EDI, EBP are kept.
#[unsafe(naked)]
unsafe extern "C" fn thunk64() {
    std::arch::naked_asm!(
        "mov r12d, esp",
        "mov r13d, eax",
        "mov rsp, [r13 + {host}]",
        "and rsp, -16",
        "push rsi", "push rdi", "push rbx", "push rbp",
        "mov edi, [r12]",
        "lea rsi, [r12 + 4]",
        "mov edx, edx",
        "mov ecx, ecx",
        "mov r8, rsp",
        "call {dispatch}",
        "pop rbp", "pop rbx", "pop rdi", "pop rsi",
        "mov r9d, [r12 + 4]",
        "lea r10, [r12 + rdx + 8]",
        "lea rsp, [r10 - 16]",
        "mov [rsp], r9",
        "mov r9, [rip + {cs32}]",
        "mov [rsp + 8], r9",
        "mov rdx, rax",
        "shr rdx, 32",
        "retfq",
        host = const HOST,
        cs32 = sym CS32,
        dispatch = sym dispatch,
    )
}

/// `saved`: the guest's EBP, EBX, EDI, ESI as [`thunk64`] pushed them.
extern "C" fn dispatch(index: u32, esp: u32, edx: u32, ecx: u32, saved: *const u64) -> Ret {
    let r = |i: usize| unsafe { *saved.add(i) } as u32;
    let (ebp, ebx, edi, esi) = (r(0), r(1), r(2), r(3));
    let (handler, pop) = THUNKS.lock().unwrap()[index as usize].clone();
    let teb = THREAD.with_borrow_mut(|t| {
        t.sps.push(esp);
        t.teb
    });
    let eax = unsafe { mem::read_u32(teb + 0x14) };
    let mut cpu = Compat32(());
    let value = handler(&mut Call { esp, eax, ecx, edx, ebx, esi, edi, ebp, cpu: &mut cpu });
    THREAD.with_borrow_mut(|t| t.sps.pop());
    Ret { value, pop: pop as u64 }
}

/// Stubs in the guest's memory (they must be below 4 GB).
const ENTRY32: u32 = 0x00; // 32-bit: call ecx; mov ecx, fs:[0x18]; jmp far CS64:BACK
const BACK: u32 = 0x40; // 64-bit: jump to back64
const THUNK: u32 = 0x80; // 64-bit: jump to thunk64
/// A thunk's stub (32-bit): push index; mov fs:[0x14], eax (the guest's
/// EAX kept in the TEB's ArbitraryUserPointer); mov eax, fs:[0x18]; jmp
/// far CS64:THUNK.
const THUNK_SIZE: u32 = 32;
const THUNKS_SIZE: u32 = 0x40_0000;

static STUBS: std::sync::OnceLock<(u32, u32)> = std::sync::OnceLock::new();
static THUNKS: Mutex<Vec<(Handler, u16)>> = Mutex::new(Vec::new());

/// The host thread's guest thread.
#[derive(Default)]
struct Thread {
    teb: u32,
    fs: u16,
    stack_top: u32,
    /// The guest's ESP at each thunk being handled (innermost last).
    sps: Vec<u32>,
}

thread_local! {
    static THREAD: std::cell::RefCell<Thread> = std::cell::RefCell::default();
}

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
        if STUBS.get().is_none() {
            let stubs = mem::map(0x1000_0000, 0x1000, true)?;
            let thunks = mem::map(0x1001_0000, THUNKS_SIZE, true)?;
            let mut c = vec![0xCC; 0x100];
            let e = ENTRY32 as usize;
            c[e..e + 2].copy_from_slice(&[0xFF, 0xD1]); // call ecx
            c[e + 2..e + 9].copy_from_slice(&[0x64, 0x8B, 0x0D, 0x18, 0, 0, 0]); // mov ecx, fs:[0x18]
            c[e + 9] = 0xEA;
            c[e + 10..e + 14].copy_from_slice(&(stubs + BACK).to_le_bytes());
            c[e + 14..e + 16].copy_from_slice(&CS64.to_le_bytes());
            c[BACK as usize..][..13].copy_from_slice(&jump64(back64 as *const () as u64));
            c[THUNK as usize..][..13].copy_from_slice(&jump64(thunk64 as *const () as u64));
            unsafe {
                mem::write(stubs, &c);
                CS32 = os::ldt(code_descriptor())? as u64;
            }
            let _ = STUBS.set((stubs, thunks));
        }
        Ok(Self(()))
    }
}

impl Cpu for Compat32 {
    fn call(&mut self, addr: u32, args: &[u32]) -> u32 {
        let (teb, fs, top) = THREAD.with_borrow(|t| (t.teb, t.fs, t.sps.last().copied().unwrap_or(t.stack_top)));
        assert!(teb != 0, "no guest thread on this host thread (Cpu::thread)");
        let sp = top - 4 * args.len() as u32;
        let bytes: Vec<u8> = args.iter().flat_map(|a| a.to_le_bytes()).collect();
        let stubs = STUBS.get().unwrap().0;
        unsafe {
            mem::write(sp, &bytes);
            enter32((stubs + ENTRY32) as u64, addr as u64, sp as u64, CS32, fs as u64, teb as u64)
        }
    }

    fn reserve(&mut self, bytes: u32) {
        THREAD.with_borrow_mut(|t| {
            let top = t.sps.last().copied().unwrap_or(t.stack_top);
            t.sps.push(top - bytes);
        });
    }

    fn release(&mut self) {
        THREAD.with_borrow_mut(|t| t.sps.pop());
    }

    fn thread(&mut self, teb: u32, stack_top: u32) -> io::Result<()> {
        let fs = os::ldt(teb_descriptor(teb))?;
        THREAD.with_borrow_mut(|t| *t = Thread { teb, fs, stack_top, sps: Vec::new() });
        #[cfg(target_os = "macos")]
        super::diff::thread(teb);
        Ok(())
    }

    fn thunk(&mut self, pop: u16, handler: Handler) -> io::Result<u32> {
        let mut thunks = THUNKS.lock().unwrap();
        let index = thunks.len() as u32;
        if (index + 1) * THUNK_SIZE > THUNKS_SIZE {
            return Err(io::Error::other("no room for more thunks"));
        }
        let (stubs, base) = *STUBS.get().unwrap();
        let at = base + index * THUNK_SIZE;
        let mut c = [0xCC; THUNK_SIZE as usize];
        c[0] = 0x68; // push index
        c[1..5].copy_from_slice(&index.to_le_bytes());
        c[5..11].copy_from_slice(&[0x64, 0xA3, 0x14, 0, 0, 0]); // mov fs:[0x14], eax
        c[11..17].copy_from_slice(&[0x64, 0xA1, 0x18, 0, 0, 0]); // mov eax, fs:[0x18]
        c[17] = 0xEA;
        c[18..22].copy_from_slice(&(stubs + THUNK).to_le_bytes());
        c[22..24].copy_from_slice(&CS64.to_le_bytes());
        unsafe { mem::write(at, &c) };
        thunks.push((handler, pop));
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
