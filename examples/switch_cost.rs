//! What a call from the guest to the host costs: a guest loop calling an
//! empty thunk, against the same loop calling an empty guest function.

use std::sync::Arc;
use std::time::Instant;
use wc3_run::cpu::{self, Cpu};
use wc3_run::mem;

fn main() {
    let mut cpu = cpu::new().unwrap();
    wc3_run::win::thread::main_thread(&mut cpu).unwrap();
    let n: u32 = 1_000_000;
    let empty = cpu.thunk(0, Arc::new(|_| 0)).unwrap();
    let code = mem::map(0, 0x1000, true).unwrap();
    unsafe { mem::write(code + 0x100, &[0xC3]) }; // ret
    for (name, f) in [("guest function", code + 0x100), ("host thunk", empty)] {
        // push esi; mov esi, n; l: mov eax, f; call eax; dec esi; jnz l; pop esi; ret
        let mut c = vec![0x56, 0xBE];
        c.extend(n.to_le_bytes());
        c.push(0xB8);
        c.extend(f.to_le_bytes());
        c.extend([0xFF, 0xD0, 0x4E, 0x75, 0xF6, 0x5E, 0xC3]);
        unsafe { mem::write(code, &c) };
        let t = Instant::now();
        cpu.call(code, &[]);
        let ns = t.elapsed().as_nanos() as f64 / n as f64;
        println!("{name}: {ns:.1} ns a call (translated: {})", cpu::translated());
    }
}
