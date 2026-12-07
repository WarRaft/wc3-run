//! What runs the guest's 32-bit x86 code.
//!
//! The rest of wc3-run sees the processor only through [`Cpu`]: it never
//! jumps into guest code itself or assumes the guest's stack is its own, so
//! a backend can be swapped for another (see the README, "The CPU layer").
//!
//! - [`emu`]: the emulator (interpreted, then compiled): every system.
//! - `compat32` (macOS only): an x86-64 host runs the guest natively in a
//!   32-bit code segment of its own (an LDT entry); the reference the
//!   emulator is checked against (`WC3RUN_CPU=compat32`).

#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
pub mod compat32;
#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
mod diff;
pub mod emu;
#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
pub mod forms;

use crate::mem;
use std::io;
use std::sync::Arc;

/// A host function the guest calls (an import, a hook): what it returns
/// goes to EDX:EAX.
pub type Handler = Arc<dyn Fn(&mut Call) -> u64 + Send + Sync>;

/// A call from the guest to a [`Handler`].
pub struct Call<'a> {
    /// The guest's ESP: the return address, the arguments above it.
    pub esp: u32,
    /// The guest's EAX when it called (some of the game's functions take
    /// a value in it).
    pub eax: u32,
    /// `thiscall`'s `this`, `fastcall`'s first argument.
    pub ecx: u32,
    /// `fastcall`'s second argument.
    pub edx: u32,
    /// The rest of the guest's registers when it called (kept for it: a
    /// handler's changes to these don't go back).
    pub ebx: u32,
    pub esi: u32,
    pub edi: u32,
    pub ebp: u32,
    /// To call guest code back (a callback) while handling this.
    pub cpu: &'a mut dyn Cpu,
}

impl Call<'_> {
    /// The `i`th argument on the stack (from 0).
    pub fn arg(&self, i: u32) -> u32 {
        unsafe { mem::read_u32(self.esp + 4 + 4 * i) }
    }

    /// The first 12 arguments at once (to pass with `cpu` borrowed).
    pub fn args(&self) -> [u32; 12] {
        std::array::from_fn(|i| self.arg(i as u32))
    }
}

pub trait Cpu {
    /// Calls guest code at `addr`, `args` pushed on the guest's stack as
    /// `stdcall`/`cdecl` do (the last one first); what it leaves in EAX.
    fn call(&mut self, addr: u32, args: &[u32]) -> u32;

    /// Makes this host thread run the guest thread whose TEB is `teb`
    /// (what FS points to while the guest runs; two pages: the TEB's and
    /// one for the backend) on the stack whose top is `stack_top`.
    fn thread(&mut self, teb: u32, stack_top: u32) -> io::Result<()>;

    /// Guest code that calls `handler`: its address. `pop`: the bytes of
    /// arguments it pops on return (`stdcall`), 0 for `cdecl`.
    fn thunk(&mut self, pop: u16, handler: Handler) -> io::Result<u32>;

    /// Keeps the `bytes` below where the guest's calls from here start
    /// (a handler's locals where the original has them): calls start
    /// below them till [`Cpu::release`].
    fn reserve(&mut self, bytes: u32);

    /// Ends the last [`Cpu::reserve`].
    fn release(&mut self);
}

/// The backend: the emulator (to be the only one); `WC3RUN_CPU=compat32`
/// compat32 (Intel Macs: the reference the emulator is checked against).
static EMULATED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// Whether the guest is emulated (the FPU then the emulator's, not the
/// host's own: `win/x87.rs`).
pub fn emulated() -> bool {
    *EMULATED.get_or_init(|| !cfg!(all(target_os = "macos", target_arch = "x86_64")) || !std::env::var("WC3RUN_CPU").is_ok_and(|v| v == "compat32"))
}

/// The process's guest on its backend.
pub enum Backend {
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    Compat32(compat32::Compat32),
    Emu(emu::Emu),
}

impl Cpu for Backend {
    fn call(&mut self, addr: u32, args: &[u32]) -> u32 {
        match self {
            #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
            Backend::Compat32(c) => c.call(addr, args),
            Backend::Emu(c) => c.call(addr, args),
        }
    }

    fn thread(&mut self, teb: u32, stack_top: u32) -> io::Result<()> {
        match self {
            #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
            Backend::Compat32(c) => c.thread(teb, stack_top),
            Backend::Emu(c) => c.thread(teb, stack_top),
        }
    }

    fn thunk(&mut self, pop: u16, handler: Handler) -> io::Result<u32> {
        match self {
            #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
            Backend::Compat32(c) => c.thunk(pop, handler),
            Backend::Emu(c) => c.thunk(pop, handler),
        }
    }

    fn reserve(&mut self, bytes: u32) {
        match self {
            #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
            Backend::Compat32(c) => c.reserve(bytes),
            Backend::Emu(c) => c.reserve(bytes),
        }
    }

    fn release(&mut self) {
        match self {
            #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
            Backend::Compat32(c) => c.release(),
            Backend::Emu(c) => c.release(),
        }
    }
}

/// The process's guest, on its backend.
pub fn new() -> io::Result<Backend> {
    mem::reserve()?;
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    if !emulated() {
        diff::install();
        return Ok(Backend::Compat32(compat32::Compat32::new()?));
    }
    Ok(Backend::Emu(emu::Emu::new()?))
}

/// Whether this process runs translated (Rosetta 2 on Apple Silicon).
pub fn translated() -> bool {
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        let mut v: libc::c_int = 0;
        let mut len = std::mem::size_of_val(&v);
        let r = unsafe {
            libc::sysctlbyname(c"sysctl.proc_translated".as_ptr(), &mut v as *mut _ as *mut _, &mut len, std::ptr::null_mut(), 0)
        };
        r == 0 && v == 1
    }
    #[cfg(not(all(target_os = "macos", target_arch = "x86_64")))]
    false
}
