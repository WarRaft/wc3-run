//! The compiler's x87 stretches. An arithmetic in one taking the slow way
//! (single precision, operands past 24 bits: the interpreter's function,
//! the stretch put in the state first) in a stretch that ends where its
//! TOP began: TOP and the empty bits after it as the x87 leaves them. They
//! were left as the slow way put them, a register more each run (Storm's
//! SStrToFloat at the game's precision gave NaN after a few runs).

use wc3_run::cpu::{self, Cpu};
use wc3_run::{mem, win};

#[test]
fn slow_arithmetic_in_a_stretch() {
    let mut cpu = cpu::new().unwrap();
    win::thread::main_thread(&mut cpu).unwrap();
    let controlfp = win::import(&mut cpu, "msvcr80.dll", "_controlfp").unwrap();
    // Single precision (_PC_24), as Direct3D sets it.
    cpu.call(controlfp, &[0x20000, 0x30000]);

    let data = mem::map(0, 0x1000, false).unwrap();
    unsafe {
        mem::write(data, &0.1f64.to_le_bytes());
        mem::write(data + 8, &0.3f64.to_le_bytes());
    }
    // fld qword [a]; fld qword [b]; fmulp st(1), st; fstp qword [out]; ret
    let mut c = vec![0xDD, 0x05];
    c.extend(data.to_le_bytes());
    c.extend([0xDD, 0x05]);
    c.extend((data + 8).to_le_bytes());
    c.extend([0xDE, 0xC9, 0xDD, 0x1D]);
    c.extend((data + 0x10).to_le_bytes());
    c.push(0xC3);
    let code = mem::map(0, 0x1000, true).unwrap();
    unsafe { mem::write(code, &c) };

    let out = || f64::from_le_bytes(unsafe { mem::slice(data + 0x10, 8) }.try_into().unwrap());
    // Interpreted first, then compiled (made hot, its code made on the
    // compilers' threads: runs for a second).
    cpu.call(code, &[]);
    let first = out();
    assert_eq!(first, (0.1f64 * 0.3) as f32 as f64);
    let start = std::time::Instant::now();
    let mut i = 0;
    while start.elapsed().as_secs() < 1 {
        cpu.call(code, &[]);
        assert_eq!(out().to_bits(), first.to_bits(), "run {i}");
        i += 1;
    }
    cpu.call(controlfp, &[0x10000, 0x30000]);
}
