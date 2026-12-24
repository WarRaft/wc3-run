//! Guest threads: each a host thread with a stack and a TEB (two pages:
//! the TEB's, and one for the CPU backend) of its own; the PEB.

use super::sync;
use crate::cpu::{self, Cpu};
use crate::mem;
use std::cell::Cell;
use std::io;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

thread_local! {
    static TEB: Cell<u32> = const { Cell::new(0) };
    static SPAWNED: Cell<bool> = const { Cell::new(false) };
}

static PEB: OnceLock<u32> = OnceLock::new();
static NEXT_ID: AtomicU32 = AtomicU32::new(1);

/// What `GetProcessHeap` gives (any heap handle is the one heap).
pub const PROCESS_HEAP: u32 = 0x0015_0000;

/// The current guest thread's TEB (0: none).
pub fn teb() -> u32 {
    TEB.get()
}

/// The current guest thread's id.
pub fn id() -> u32 {
    unsafe { mem::read_u32(teb() + 0x24) }
}

/// Whether the current thread is one the guest made ([`spawn`]).
pub fn spawned() -> bool {
    SPAWNED.get()
}

fn peb() -> io::Result<u32> {
    if let Some(&p) = PEB.get() {
        return Ok(p);
    }
    let p = mem::map(0, 0x1000, false)?;
    unsafe {
        mem::write_u32(p + 0x18, PROCESS_HEAP);
        // The process' parameters (a C runtime reads their flags as a
        // thread of its own ends): normalized, no more said.
        mem::write_u32(p + 0x10, p + 0x800);
        mem::write_u32(p + 0x800, 0x298);
        mem::write_u32(p + 0x804, 0x298);
        mem::write_u32(p + 0x808, 1);
    }
    Ok(*PEB.get_or_init(|| p))
}

/// A TEB and a stack of `stack` bytes (its lowest page a guard): the TEB,
/// the stack's top.
fn new(stack: u32) -> io::Result<(u32, u32)> {
    let stack = stack.max(0x10000);
    let s = mem::map(0, stack, false)?;
    mem::guard(s, 0x1000);
    let teb = mem::map(0, 0x2000, false)?;
    let top = s + stack;
    unsafe {
        mem::write_u32(teb, 0xFFFF_FFFF); // no SEH frame
        mem::write_u32(teb + 0x04, top);
        mem::write_u32(teb + 0x08, s + 0x1000);
        mem::write_u32(teb + 0x18, teb);
        mem::write_u32(teb + 0x20, std::process::id());
        mem::write_u32(teb + 0x24, NEXT_ID.fetch_add(1, Ordering::Relaxed));
        mem::write_u32(teb + 0x30, peb()?);
    }
    super::tls::thread_made(teb);
    Ok((teb, top - 16))
}

fn enter(cpu: &mut dyn Cpu, teb: u32, top: u32) -> io::Result<()> {
    cpu.thread(teb, top)?;
    // The FPU as Windows starts a thread (53-bit precision, not the
    // host's 64): the game's arithmetic as Windows players get it.
    super::x87::windows_defaults();
    TEB.set(teb);
    Ok(())
}

/// The thread running, its guest's part ended: its stack and TEB given
/// back, as Windows does (a megabyte a thread of the guest's 4 GB).
fn gone() {
    let teb = TEB.replace(0);
    let bottom = unsafe { mem::read_u32(teb + 0x08) } - 0x1000;
    mem::unmap(bottom);
    mem::unmap(teb);
}

/// Makes this host thread the guest's main thread; its TEB.
pub fn main_thread(cpu: &mut dyn Cpu) -> io::Result<u32> {
    let (teb, top) = new(1 << 20)?;
    enter(cpu, teb, top)?;
    Ok(teb)
}

/// The PEB's image base (once the program is loaded).
pub fn set_image_base(base: u32) {
    if let Ok(p) = peb() {
        unsafe { mem::write_u32(p + 0x08, base) }
    }
}

/// A guest thread running `start(param)`, held until resumed if
/// `suspended`: its handle and id.
pub fn spawn(start: u32, param: u32, stack: u32, suspended: bool) -> io::Result<(u32, u32)> {
    let (teb, top) = new(if stack == 0 { 1 << 20 } else { stack })?;
    let id = unsafe { mem::read_u32(teb + 0x24) };
    let handle = sync::new_thread(id, !suspended);
    // The host's stack as the main thread's (8 MB): replacements calling
    // back into the guest nest (`hook::call_fast`, 2048 deep).
    std::thread::Builder::new().name(format!("guest {id}")).stack_size(64 << 20).spawn(move || {
        sync::wait_resumed(handle);
        let mut cpu = cpu::new().expect("the guest");
        enter(&mut cpu, teb, top).expect("a guest thread");
        log::debug!("thread {id} starts at {start:#x}");
        SPAWNED.set(true);
        let code = cpu.call(start, &[param]);
        super::tls::thread_ends(&mut cpu);
        gone();
        log::debug!("thread {id} ends: {code:#x}");
        sync::thread_ended(handle, code);
    })?;
    Ok((handle, id))
}

/// A host thread of ours that runs guest code (a timer, a callback): a
/// guest thread with no handle, `f` given the CPU.
pub fn host(name: String, f: impl FnOnce(&mut dyn Cpu) + Send + 'static) -> io::Result<()> {
    let (teb, top) = new(256 << 10)?;
    std::thread::Builder::new().name(name).stack_size(64 << 20).spawn(move || {
        let mut cpu = cpu::new().expect("the guest");
        enter(&mut cpu, teb, top).expect("a guest thread");
        f(&mut cpu);
        super::tls::thread_ends(&mut cpu);
        gone();
    })?;
    Ok(())
}
