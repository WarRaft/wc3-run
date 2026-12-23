//! What each guest thread has of its own by a module's asking: a module's
//! `__declspec(thread)` variables (its TLS directory: a block a thread,
//! found by `fs:[0x2C]` and the module's index), and kernel32's fiber-local
//! slots (a C runtime's data for a thread, freed by its callback as the
//! thread ends). No fibers here: a thread is one.

use super::*;

/// The threads' array of blocks (what TEB+0x2C points to), in the TEB's
/// page after its TlsAlloc slots, to the page's end.
const BLOCKS: u32 = 0xF10;
const MAX_MODULES: usize = 60;
/// The fiber-local slots' values, in the TEB's room nothing here uses.
const FLS: u32 = 0x600;
const FLS_SLOTS: u32 = 128;
const TLS: u32 = 0xE10;

/// A module's variables as they start, and how many zeros after them.
struct Template {
    data: Vec<u8>,
    zeros: u32,
}

struct State {
    /// The TEBs of the threads there are.
    threads: Vec<u32>,
    modules: Vec<Template>,
    /// Fiber-local slots taken: their callback (0: none).
    fls: [Option<u32>; FLS_SLOTS as usize],
}

static STATE: Mutex<State> = Mutex::new(State { threads: Vec::new(), modules: Vec::new(), fls: [None; FLS_SLOTS as usize] });

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

fn give(teb: u32, index: usize, t: &Template) {
    let at = heap::alloc(t.data.len() as u32 + t.zeros);
    unsafe {
        mem::write(at, &t.data);
        mem::write_u32(teb + BLOCKS + 4 * index as u32, at);
    }
}

/// A thread made (its TEB, before it runs): the loaded modules' blocks.
pub fn thread_made(teb: u32) {
    let mut s = state();
    unsafe { mem::write_u32(teb + 0x2C, teb + BLOCKS) };
    for (i, t) in s.modules.iter().enumerate() {
        give(teb, i, t);
    }
    s.threads.push(teb);
}

/// The thread running ends: the fiber-local values given to their
/// callbacks (which may set others: again, a few times), its blocks freed.
pub fn thread_ends(cpu: &mut dyn Cpu) {
    let teb = thread::teb();
    for _ in 0..4 {
        let mut any = false;
        for i in 0..FLS_SLOTS {
            let callback = state().fls[i as usize];
            let at = teb + FLS + 4 * i;
            let v = unsafe { mem::read_u32(at) };
            unsafe { mem::write_u32(at, 0) };
            if let Some(f) = callback
                && v != 0
                && f != 0
            {
                cpu.call(f, &[v]);
                any = true;
            }
        }
        if !any {
            break;
        }
    }
    let mut s = state();
    s.threads.retain(|&t| t != teb);
    for i in 0..s.modules.len() as u32 {
        heap::free(unsafe { mem::read_u32(teb + BLOCKS + 4 * i) });
    }
}

/// A module loaded at `base` whose TLS directory is at `rva`: its index
/// written where it looks for it, a block given to every thread there is.
/// Its callbacks aren't called (the game's and mods' have none).
pub fn module(base: u32, rva: u32) -> Result<(), String> {
    let r = |i: u32| unsafe { mem::read_u32(base + rva + 4 * i) };
    let (start, end, index, callbacks, zeros) = (r(0), r(1), r(2), r(3), r(4));
    if callbacks != 0 && unsafe { mem::read_u32(callbacks) } != 0 {
        log::warn!("the module at {base:#x} has TLS callbacks (not called)");
    }
    let mut s = state();
    let i = s.modules.len();
    if i == MAX_MODULES {
        return Err("no room for its TLS data".into());
    }
    let t = Template { data: unsafe { mem::slice(start, end - start) }.to_vec(), zeros };
    for &teb in &s.threads {
        give(teb, i, &t);
    }
    unsafe { mem::write_u32(index, i as u32) };
    s.modules.push(t);
    Ok(())
}

/// A TlsAlloc slot freed: 0 in every thread, as who takes it next has it.
pub fn slot_freed(i: u32) {
    for &teb in &state().threads {
        unsafe { mem::write_u32(teb + TLS + 4 * i, 0) };
    }
}

pub fn get(name: &str) -> Imp {
    match name {
        // From 1: a C runtime takes no slot 0 from Windows.
        "FlsAlloc" => stdcall(1, |c| {
            let mut s = state();
            match (1..FLS_SLOTS as usize).find(|&i| s.fls[i].is_none()) {
                Some(i) => {
                    s.fls[i] = Some(c.arg(0));
                    i as u64
                }
                None => {
                    set_last_error(259); // ERROR_NO_MORE_ITEMS
                    INVALID
                }
            }
        }),
        // Every thread's value given to the callback.
        "FlsFree" => stdcall(1, |c| {
            let i = c.arg(0);
            let (f, values) = {
                let mut s = state();
                let Some(f) = s.fls.get_mut(i as usize).and_then(Option::take) else {
                    set_last_error(87);
                    return 0;
                };
                let values: Vec<u32> = s
                    .threads
                    .iter()
                    .map(|teb| teb + FLS + 4 * i)
                    .map(|at| unsafe {
                        let v = mem::read_u32(at);
                        mem::write_u32(at, 0);
                        v
                    })
                    .filter(|&v| v != 0)
                    .collect();
                (f, values)
            };
            if f != 0 {
                for v in values {
                    c.cpu.call(f, &[v]);
                }
            }
            1
        }),
        "FlsGetValue" => stdcall(1, |c| {
            if c.arg(0) >= FLS_SLOTS {
                set_last_error(87);
                return 0;
            }
            set_last_error(0);
            unsafe { mem::read_u32(thread::teb() + FLS + 4 * c.arg(0)) as u64 }
        }),
        "FlsSetValue" => stdcall(2, |c| {
            if c.arg(0) >= FLS_SLOTS {
                set_last_error(87);
                return 0;
            }
            unsafe { mem::write_u32(thread::teb() + FLS + 4 * c.arg(0), c.arg(1)) };
            1
        }),
        _ => None,
    }
}
