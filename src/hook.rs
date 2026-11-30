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
    assert!(len >= 5);
    let t = cpu.thunk(0, Arc::new(move |c| {
        // [esp]: the return into the probe; [esp+4]: flags; then pushad.
        let r = |i: u32| unsafe { mem::read_u32(c.esp + 8 + 4 * i) };
        handler(&Regs { edi: r(0), esi: r(1), ebp: r(2), esp: r(3), ebx: r(4), edx: r(5), ecx: r(6), eax: r(7) });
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
