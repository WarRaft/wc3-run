//! Hooks: the start of a function of the game's made a jump to a thunk.
//! The handler sees the call as the function would (the return address at
//! ESP, the arguments above it, ECX/EDX); what it returns goes back to the
//! function's caller. The function's own code is not run.

use crate::cpu::{Cpu, Handler};
use crate::{loader, mem};
use std::io;
use std::sync::Arc;

/// Replaces the function at `addr` with `handler` (`pop`: the bytes of
/// arguments it pops on return).
pub fn replace(cpu: &mut dyn Cpu, addr: u32, pop: u16, handler: Handler) -> io::Result<()> {
    let t = cpu.thunk(pop, handler)?;
    let mut j = [0xE9, 0, 0, 0, 0];
    j[1..].copy_from_slice(&t.wrapping_sub(addr + 5).to_le_bytes());
    unsafe { mem::write(addr, &j) };
    Ok(())
}

/// `WC3RUN_STOP=0x6f0068c0,...`: the game stops when it gets to one of
/// these, saying from where and with what.
/// Each is set once its module is loaded (called after every load).
pub fn stops_from_env_once(cpu: &mut dyn Cpu) {
    static SET: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());
    let Ok(v) = std::env::var("WC3RUN_STOP") else { return };
    for a in v.split(',').filter_map(|s| u32::from_str_radix(s.trim().trim_start_matches("0x"), 16).ok()) {
        if SET.lock().unwrap().contains(&a) || loader::describe(a).starts_with("0x") {
            continue;
        }
        SET.lock().unwrap().push(a);
        let r = replace(cpu, a, 0, Arc::new(move |c| {
            let args: Vec<String> = (0..6).map(|i| format!("{:#x}", c.arg(i))).collect();
            let stack: Vec<String> = (0..16).map(|i| format!("{:08x}", unsafe { mem::read_u32(c.esp + 4 * i) })).collect();
            eprintln!("stack at {:#x}: {}", c.esp, stack.join(" "));
            eprintln!(
                "stop at {}: ecx={:#x} edx={:#x} ebx={:#x} esi={:#x} edi={:#x} ebp={:#x} args [{}], called from {}",
                loader::describe(a),
                c.ecx,
                c.edx,
                c.ebx,
                c.esi,
                c.edi,
                c.ebp,
                args.join(", "),
                loader::describe(unsafe { mem::read_u32(c.esp) })
            );
            std::process::exit(5)
        }));
        if let Err(e) = r {
            eprintln!("WC3RUN_STOP {a:#x}: {e}");
        }
    }
}

/// The guest's registers at a probe (`pushad`'s order).
#[derive(Debug, Clone, Copy)]
pub struct Regs {
    pub eax: u32,
    pub ecx: u32,
    pub edx: u32,
    pub ebx: u32,
    pub esp: u32,
    pub ebp: u32,
    pub esi: u32,
    pub edi: u32,
}

/// Runs `handler` with the guest's registers whenever the guest gets to
/// `addr`, then goes on as if nothing happened. `len`: the bytes of whole
/// instructions at `addr` (at least 5, none relative: no call, jmp, jcc),
/// moved to the probe's own code.
pub fn probe(cpu: &mut dyn Cpu, addr: u32, len: u32, handler: impl Fn(&Regs) + Send + Sync + 'static) -> io::Result<()> {
    probe_cpu(cpu, addr, len, move |r, _| handler(r))
}

/// A probe whose handler may call guest code itself.
pub fn probe_cpu(cpu: &mut dyn Cpu, addr: u32, len: u32, handler: impl Fn(&Regs, &mut dyn Cpu) + Send + Sync + 'static) -> io::Result<()> {
    assert!(len >= 5);
    let t = cpu.thunk(0, Arc::new(move |c| {
        // [esp]: the return into the probe; [esp+4]: flags; then pushad.
        let r = |i: u32| unsafe { mem::read_u32(c.esp + 8 + 4 * i) };
        let regs = Regs { edi: r(0), esi: r(1), ebp: r(2), esp: r(3), ebx: r(4), edx: r(5), ecx: r(6), eax: r(7) };
        handler(&regs, c.cpu);
        0
    }))?;
    let code = mem::map(0, 0x1000, true)?;
    let mut p = vec![0x60, 0x9C, 0xE8, 0, 0, 0, 0, 0x9D, 0x61]; // pushad; pushfd; call t; popfd; popad
    p[3..7].copy_from_slice(&t.wrapping_sub(code + 7).to_le_bytes());
    p.extend(unsafe { mem::slice(addr, len) });
    let back = code + p.len() as u32 + 5;
    p.push(0xE9);
    p.extend((addr + len).wrapping_sub(back).to_le_bytes());
    unsafe { mem::write(code, &p) };
    let mut j = vec![0x90; len as usize];
    j[0] = 0xE9;
    j[1..5].copy_from_slice(&code.wrapping_sub(addr + 5).to_le_bytes());
    unsafe { mem::write(addr, &j) };
    Ok(())
}

/// Runs a stub of guest code (it ends with `ret`): each thread has a page
/// of them, a slot a nesting level (a handler may call the guest, which may
/// call a handler doing the same).
fn run_stub(cpu: &mut dyn Cpu, code: &[u8]) -> u32 {
    use std::cell::Cell;
    const SLOT: u32 = 0x80;
    thread_local! {
        static PAGE: Cell<u32> = const { Cell::new(0) };
        static DEPTH: Cell<u32> = const { Cell::new(0) };
    }
    assert!(code.len() as u32 <= SLOT, "a stub too long");
    let page = PAGE.with(|p| {
        if p.get() == 0 {
            p.set(mem::map(0, 0x1000, true).expect("a page"));
        }
        p.get()
    });
    let depth = DEPTH.with(|d| d.replace(d.get() + 1));
    assert!(depth < 0x1000 / SLOT, "stubs nested too deep");
    let at = page + depth * SLOT;
    unsafe { mem::write(at, code) };
    let r = cpu.call(at, &[]);
    DEPTH.with(|d| d.set(depth));
    r
}

/// Calls a `thiscall` method of the guest's with no arguments (a stub that
/// loads ECX); what it leaves in EAX.
pub fn call_this(cpu: &mut dyn Cpu, func: u32, this: u32) -> u32 {
    call_fast(cpu, func, this, 0, &[])
}

/// Registers a guest function is called with (besides the stack).
#[derive(Default, Clone, Copy)]
pub struct Regs32 {
    pub ecx: u32,
    pub edx: u32,
    pub ebx: u32,
    pub esi: u32,
    pub edi: u32,
}

/// A guest function of registers of its own choosing (the game's own
/// conventions: ESI a vector, EBX the result ...), then the stack; the
/// caller's EBX, ESI, EDI, EBP kept.
pub fn call_regs(cpu: &mut dyn Cpu, func: u32, r: Regs32, args: &[u32]) -> u32 {
    // push ebx; push esi; push edi; push ebp; mov ebp, esp; push args...;
    // mov ebx/esi/edi/ecx/edx; mov eax, func; call eax; mov esp, ebp;
    // pop ebp; pop edi; pop esi; pop ebx; ret
    let mut c = vec![0x53, 0x56, 0x57, 0x55, 0x8B, 0xEC];
    for a in args.iter().rev() {
        c.push(0x68);
        c.extend(a.to_le_bytes());
    }
    for (op, v) in [(0xBB, r.ebx), (0xBE, r.esi), (0xBF, r.edi), (0xB9, r.ecx), (0xBA, r.edx), (0xB8, func)] {
        c.push(op);
        c.extend(v.to_le_bytes());
    }
    c.extend([0xFF, 0xD0, 0x8B, 0xE5, 0x5D, 0x5F, 0x5E, 0x5B, 0xC3]);
    run_stub(cpu, &c)
}

/// A `fastcall` (or `thiscall`) guest function: ECX, EDX, then the stack;
/// whether it pops its arguments or not (the stack is put back either way).
pub fn call_fast(cpu: &mut dyn Cpu, func: u32, ecx: u32, edx: u32, args: &[u32]) -> u32 {
    // push esi; mov esi, esp; push args...; mov ecx; mov edx; mov eax, func;
    // call eax; mov esp, esi; pop esi; ret
    let mut c = vec![0x56, 0x8B, 0xF4];
    for a in args.iter().rev() {
        c.push(0x68);
        c.extend(a.to_le_bytes());
    }
    c.push(0xB9);
    c.extend(ecx.to_le_bytes());
    c.push(0xBA);
    c.extend(edx.to_le_bytes());
    c.push(0xB8);
    c.extend(func.to_le_bytes());
    c.extend([0xFF, 0xD0, 0x8B, 0xE6, 0x5E, 0xC3]);
    run_stub(cpu, &c)
}

/// A string a register points to, if it looks like one (debugging).
pub fn text_at(p: u32) -> Option<String> {
    if !mem::readable(p, 64) {
        return None;
    }
    let b = unsafe { mem::slice(p, 64) };
    let n = b.iter().position(|&x| x == 0).unwrap_or(64);
    (n >= 2 && b[..n].iter().all(|&x| (0x20..0x7F).contains(&x))).then(|| String::from_utf8_lossy(&b[..n]).into())
}

/// `WC3RUN_PROBE=15018f3b:7,...`: the registers (and the strings they point
/// to) each time the guest gets to these.
pub fn probes_from_env_once(cpu: &mut dyn Cpu) {
    static SET: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());
    let Ok(v) = std::env::var("WC3RUN_PROBE") else { return };
    for item in v.split(',') {
        let Some((a, l)) = item.split_once(':') else { continue };
        let (Ok(a), Ok(l)) = (u32::from_str_radix(a.trim().trim_start_matches("0x"), 16), l.trim().parse::<u32>()) else { continue };
        if SET.lock().unwrap().contains(&a) || loader::describe(a).starts_with("0x") {
            continue;
        }
        SET.lock().unwrap().push(a);
        let at = loader::describe(a);
        let r = probe(cpu, a, l, move |r| {
            let mut s = format!("probe {at}: eax={:x} ecx={:x} edx={:x} ebx={:x} esp={:x} ebp={:x} esi={:x} edi={:x}", r.eax, r.ecx, r.edx, r.ebx, r.esp, r.ebp, r.esi, r.edi);
            let top: Vec<String> = (0..4).map(|i| format!("{:x}", unsafe { mem::read_u32(r.esp + 4 * i) })).collect();
            s += &format!(" [esp]={}", top.join(" "));
            for (n, v) in [("eax", r.eax), ("ecx", r.ecx), ("edx", r.edx), ("ebx", r.ebx), ("esi", r.esi), ("edi", r.edi), ("ebp", r.ebp)] {
                if let Some(t) = text_at(v) {
                    s += &format!(" {n}={t:?}");
                }
            }
            eprintln!("{s}");
            // WC3RUN_DUMP=1504c2e4:8 → the words at *0x1504c2e4.
            if let Some((p, n)) = std::env::var("WC3RUN_DUMP").ok().and_then(|v| {
                let (p, n) = v.split_once(':')?;
                Some((u32::from_str_radix(p, 16).ok()?, n.parse::<u32>().ok()?))
            }) {
                let base = unsafe { mem::read_u32(p) };
                let w: Vec<String> = (0..n).map(|i| format!("{:08x}", unsafe { mem::read_u32(base + 4 * i) })).collect();
                eprintln!("  *{p:#x} = {base:#x}: {}", w.join(" "));
            }
        });
        if let Err(e) = r {
            eprintln!("WC3RUN_PROBE {a:#x}: {e}");
        }
    }
}

/// `WC3RUN_DESYNC=1`: each turn's checksum of the game's state against
/// the one the replay's recorder wrote (block 0x22), as the game compares
/// them (game.dll 1.26a: the handler of message 0x22, once it's read:
/// the replay's checksum at [esp+0x51] (its length at [esp+0x50]), the
/// game's own at [game+0x1c64]; the game compares them only in some
/// modes, and a mismatch does nothing there). The first that differs is the turn where this
/// game went another way than the recorder's: a desync.
pub fn desync_check_once(cpu: &mut dyn Cpu) {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    static SET: AtomicBool = AtomicBool::new(false);
    const AT: u32 = 0x6F55_2C9B; // cmp dword ptr [esi+0x610], ebx
    if std::env::var_os("WC3RUN_DESYNC").is_none() || SET.load(Ordering::Relaxed) || loader::describe(AT) != "game.dll+0x552c9b" {
        return;
    }
    SET.store(true, Ordering::Relaxed);
    static SAME: AtomicU64 = AtomicU64::new(0);
    static DIFF: AtomicU64 = AtomicU64::new(0);
    let r = probe(cpu, AT, 6, |r| {
        if unsafe { *((r.esp + 0x50) as usize as *const u8) } != 4 {
            return;
        }
        let (theirs, ours) = unsafe { (mem::read_u32(r.esp + 0x51), mem::read_u32(r.esi + 0x1c64)) };
        static SEEN: AtomicU64 = AtomicU64::new(0);
        if SEEN.fetch_add(1, Ordering::Relaxed) < 10 {
            log::debug!("desync check: the replay's {theirs:#010x}, ours {ours:#010x}");
        }
        if SAME.load(Ordering::Relaxed) + DIFF.load(Ordering::Relaxed) == 0 {
            let f = |o: u32| unsafe { mem::read_u32(r.esi + o) };
            log::debug!("desync check: the game's flags 0x610={:#x} 0x2270={:#x} 0x226c={:#x}, turn {:#x}", f(0x610), f(0x2270), f(0x226c), f(0x1c68));
        }
        let n = SAME.load(Ordering::Relaxed) + DIFF.load(Ordering::Relaxed) + 1;
        if theirs == ours {
            let s = SAME.fetch_add(1, Ordering::Relaxed) + 1;
            if s == 1 || s % 100 == 0 {
                log::info!("desync check: {s} turns the same");
            }
        } else if DIFF.fetch_add(1, Ordering::Relaxed) < 10 {
            log::warn!("desync check: turn {n} differs: the replay's checksum {theirs:#010x}, ours {ours:#010x}");
        }
    });
    if let Err(e) = r {
        log::error!("WC3RUN_DESYNC: {e}");
    }
    // Viewing a replay the game doesn't compute its checksum: computed here
    // where the turn's code would (just after it doesn't), the game's own
    // function (game+0x545840, a method of the game, writing [+0x1c64]).
    const TURN: u32 = 0x6F55_181D; // cmp ebx, dword ptr [esi+0x610]
    const CHECKSUM: u32 = 0x6F54_5840;
    if let Err(e) = probe_cpu(cpu, TURN, 6, |r, cpu| {
        // As the game: only on a turn some time went by in (EBP) with EBX 0
        // (a turn of actions only keeps the last checksum).
        if r.ebx == 0 && r.ebp != 0 {
            call_this(cpu, CHECKSUM, r.esi);
        }
    }) {
        log::error!("WC3RUN_DESYNC: {e}");
    }
    // The count at the end.
    extern "C" fn at_exit() {
        let (s, d) = (SAME.load(Ordering::Relaxed), DIFF.load(Ordering::Relaxed));
        eprintln!("desync check: {s} turns the same, {d} different");
    }
    unsafe { libc::atexit(at_exit) };
}
