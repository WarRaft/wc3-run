//! The C runtime's math as the game calls it: guest code with its
//! arguments on the x87 stack (or the stack), the result in ST(0), in the
//! guest's precision.

use wc3_run::cpu::{self, Cpu};
use wc3_run::{mem, win};

fn code(bytes: &[u8]) -> u32 {
    let at = mem::map(0, 0x1000, true).unwrap();
    unsafe { mem::write(at, bytes) };
    at
}

fn f(cpu: &mut impl Cpu, name: &str) -> u32 {
    win::import(cpu, "msvcr80.dll", name).unwrap()
}

/// Runs guest code loading `xs` on the x87 stack (first deepest), calling
/// `func`, storing ST(0) as a double: what it stored.
fn ci(cpu: &mut impl Cpu, func: u32, xs: &[f64]) -> f64 {
    let data = mem::map(0, 0x1000, false).unwrap();
    let mut c = Vec::new();
    for (i, x) in xs.iter().enumerate() {
        unsafe { mem::write(data + 8 * i as u32, &x.to_le_bytes()) };
        c.extend([0xDD, 0x05]); // fld qword [data + 8i]
        c.extend((data + 8 * i as u32).to_le_bytes());
    }
    c.push(0xB8);
    c.extend(func.to_le_bytes());
    c.extend([0xFF, 0xD0]); // call eax
    c.extend([0xDD, 0x1D]); // fstp qword [data + 0x100]
    c.extend((data + 0x100).to_le_bytes());
    c.push(0xC3);
    cpu.call(code(&c), &[]);
    f64::from_le_bytes(unsafe { mem::slice(data + 0x100, 8) }.try_into().unwrap())
}

#[test]
fn math_as_msvcr80() {
    let mut cpu = cpu::new().unwrap();
    win::thread::main_thread(&mut cpu).unwrap();
    let (sqrt, sin, cos, pow, fmod, atan2, ftol, controlfp) =
        (f(&mut cpu, "_CIsqrt"), f(&mut cpu, "_CIsin"), f(&mut cpu, "_CIcos"), f(&mut cpu, "_CIpow"), f(&mut cpu, "_CIfmod"), f(&mut cpu, "_CIatan2"), f(&mut cpu, "_ftol"), f(&mut cpu, "_controlfp"));

    // Windows' start: 53-bit precision (MSVC's abstract word 0x9001F).
    assert_eq!(cpu.call(controlfp, &[0, 0]), 0x9001F);
    assert_eq!(ci(&mut cpu, sqrt, &[2.0]), 2f64.sqrt());
    assert!((ci(&mut cpu, sin, &[1.0]) - 1f64.sin()).abs() < 1e-15);
    // Past 2^63 fsin can't: reduced by 2π first.
    assert!(ci(&mut cpu, cos, &[1e19]).abs() <= 1.0);
    assert_eq!(ci(&mut cpu, pow, &[-2.0, 3.0]), -8.0);
    assert!((ci(&mut cpu, pow, &[2.0, 0.5]) - 2f64.sqrt()).abs() < 1e-15);
    assert!(ci(&mut cpu, pow, &[-2.0, 0.5]).is_nan());
    assert_eq!(ci(&mut cpu, pow, &[0.0, -1.0]), f64::INFINITY);
    assert_eq!(ci(&mut cpu, fmod, &[7.5, 2.0]), 1.5);
    assert_eq!(ci(&mut cpu, fmod, &[-7.5, 2.0]), -1.5);
    assert!((ci(&mut cpu, atan2, &[1.0, -1.0]) - 1f64.atan2(-1.0)).abs() < 1e-15);

    // _ftol truncates: fld; call _ftol (result in eax); ret.
    let data = mem::map(0, 0x1000, false).unwrap();
    unsafe { mem::write(data, &(-3.7f64).to_le_bytes()) };
    let mut c = vec![0xDD, 0x05];
    c.extend(data.to_le_bytes());
    c.push(0xB8);
    c.extend(ftol.to_le_bytes());
    c.extend([0xFF, 0xD0, 0xC3]);
    assert_eq!(cpu.call(code(&c), &[]) as i32, -3);

    // Single precision (_PC_24): the x87 rounds sqrt's result to a float.
    assert_eq!(cpu.call(controlfp, &[0x20000, 0x30000]), 0xA001F);
    assert_eq!(ci(&mut cpu, sqrt, &[2.0]), 2f32.sqrt() as f64);
    cpu.call(controlfp, &[0x10000, 0x30000]);
}
