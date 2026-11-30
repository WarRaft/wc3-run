//! The Windows API the game calls (`inventory/imports.tsv`), in Rust.
//!
//! Each system function the game imports is a thunk: ours when it's
//! written ([`implemented`]), else one that says it was called and stops.
//! `WC3RUN_TRACE=1` logs every call to ours.

use crate::cpu::{Call, Cpu, Handler};
use crate::{loader, mem};
use std::collections::HashMap;
use std::io;
use std::sync::{Arc, Mutex};

/// Thunks made: `kernel32.dll!GetVersion` → its address.
static IMPORTS: Mutex<Option<HashMap<String, u32>>> = Mutex::new(None);

/// The guest address the game calls for `dll!name` (`name` may be
/// `#ordinal`).
pub fn import(cpu: &mut dyn Cpu, dll: &str, name: &str) -> io::Result<u32> {
    let key = format!("{dll}!{name}");
    if let Some(&a) = IMPORTS.lock().unwrap().get_or_insert_default().get(&key) {
        return Ok(a);
    }
    let (pop, handler) = implemented(dll, name).unwrap_or_else(|| (0, missing(key.clone())));
    let handler = if std::env::var_os("WC3RUN_TRACE").is_some() { traced(key.clone(), handler) } else { handler };
    let a = cpu.thunk(pop, handler)?;
    IMPORTS.lock().unwrap().get_or_insert_default().insert(key, a);
    Ok(a)
}

/// The functions written so far: the bytes of arguments each pops
/// (`stdcall`; the C runtime's are `cdecl`, 0) and the handler.
fn implemented(dll: &str, name: &str) -> Option<(u16, Handler)> {
    let _ = (dll, name);
    None
}

fn caller(c: &Call) -> String {
    loader::describe(unsafe { mem::read_u32(c.esp) })
}

fn missing(key: String) -> Handler {
    Arc::new(move |c| {
        let args: Vec<String> = (0..4).map(|i| format!("{:#x}", c.arg(i))).collect();
        eprintln!("missing: {key}({}, ...) called from {}", args.join(", "), caller(c));
        std::process::exit(3)
    })
}

fn traced(key: String, h: Handler) -> Handler {
    Arc::new(move |c| {
        let from = caller(c);
        let args: Vec<String> = (0..4).map(|i| format!("{:#x}", c.arg(i))).collect();
        let r = h(c);
        eprintln!("{key}({}, ...) = {r:#x} from {from}", args.join(", "));
        r
    })
}

/// The main thread's TEB and the PEB, FS set to the TEB; the TEB's address.
pub fn main_thread(cpu: &mut dyn Cpu) -> io::Result<u32> {
    let teb = mem::map(0x7FFD_E000, 0x1000, false)?;
    let peb = mem::map(0x7FFD_F000, 0x1000, false)?;
    let (limit, top) = cpu.stack();
    unsafe {
        mem::write_u32(teb, 0xFFFF_FFFF); // no SEH frame
        mem::write_u32(teb + 0x04, top);
        mem::write_u32(teb + 0x08, limit);
        mem::write_u32(teb + 0x18, teb);
        mem::write_u32(teb + 0x20, std::process::id());
        mem::write_u32(teb + 0x24, 1); // thread id
        mem::write_u32(teb + 0x30, peb);
    }
    cpu.set_teb(teb)?;
    Ok(teb)
}

/// The PEB's image base (once the program is loaded).
pub fn set_image_base(teb: u32, base: u32) {
    unsafe { mem::write_u32(mem::read_u32(teb + 0x30) + 0x08, base) }
}
