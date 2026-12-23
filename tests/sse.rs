//! SSE2 for the modules told of it: what CPUID says to whom, and a
//! function of SSE instructions the same interpreted and compiled.

use wc3_run::cpu::{self, emu::sse, Cpu};
use wc3_run::{mem, win};

/// CPUID says "no MMX, no SSE" to all code but what's in a module told of
/// SSE2, to which it says nothing later than that.
#[test]
fn cpuid_by_the_caller() {
    let mut cpu = cpu::new().unwrap();
    win::thread::main_thread(&mut cpu).unwrap();
    // mov eax, 1; push ebx; cpuid; pop ebx; mov [data], ecx; mov eax, edx; ret
    let data = mem::map(0, 0x1000, false).unwrap();
    let mut c = vec![0xB8, 1, 0, 0, 0, 0x53, 0x0F, 0xA2, 0x5B, 0x89, 0x0D];
    c.extend(data.to_le_bytes());
    c.extend([0x89, 0xD0, 0xC3]);
    let code = mem::map(0, 0x2000, true).unwrap();
    unsafe {
        mem::write(code, &c);
        mem::write(code + 0x1000, &c);
    }
    let game = 0x8111; // the FPU, TSC, CX8, CMOV
    assert_eq!(cpu.call(code, &[]), game);
    sse::sees_sse2(code + 0x1000, 0x1000);
    assert_eq!(cpu.call(code + 0x1000, &[]), game | 1 << 23 | 1 << 25 | 1 << 26);
    assert_eq!(unsafe { mem::read_u32(data) }, 0, "nothing after SSE2");
    assert_eq!(cpu.call(code, &[]), game);
    sse::forget_sse2(code + 0x1000);
    assert_eq!(cpu.call(code + 0x1000, &[]), game);
}

/// A loop of what compilers make of floats (moves, arithmetic, a compare
/// and its jump, conversions, a register cleared), and of what the
/// compiled code leaves to the interpreter (`shufps`, `mulps`): the same
/// each time, interpreted first, then compiled; its flags in MXCSR too.
#[test]
fn a_function_compiled() {
    let mut cpu = cpu::new().unwrap();
    win::thread::main_thread(&mut cpu).unwrap();
    let data = mem::map(0, 0x1000, false).unwrap();
    let abs = |c: &mut Vec<u8>, op: &[u8], a: u32| {
        c.extend(op);
        c.extend(a.to_le_bytes());
    };
    let mut c = Vec::new();
    abs(&mut c, &[0x0F, 0xAE, 0x15], data + 0x20); // ldmxcsr [data + 0x20]
    c.extend([0x0F, 0x57, 0xC0]); // xorps xmm0, xmm0
    abs(&mut c, &[0x0F, 0x10, 0x15], data + 0x10); // movups xmm2, [data + 0x10]
    c.extend([0xB9, 100, 0, 0, 0]); // mov ecx, 100
    let top = c.len();
    c.extend([0xF3, 0x0F, 0x2A, 0xC9]); // cvtsi2ss xmm1, ecx
    abs(&mut c, &[0xF3, 0x0F, 0x59, 0x0D], data); // mulss xmm1, [data]
    c.extend([0xF3, 0x0F, 0x58, 0xC1]); // addss xmm0, xmm1
    c.extend([0x0F, 0x59, 0xD2]); // mulps xmm2, xmm2
    c.extend([0x0F, 0xC6, 0xD2, 0x39]); // shufps xmm2, xmm2, 0x39
    abs(&mut c, &[0x0F, 0x2F, 0x05], data + 4); // comiss xmm0, [data + 4]
    c.extend([0x76, 0x08]); // jbe +8
    abs(&mut c, &[0xF3, 0x0F, 0x5E, 0x05], data + 8); // divss xmm0, [data + 8]
    c.push(0x49); // dec ecx
    let back = top as i32 - (c.len() as i32 + 2);
    c.extend([0x75, back as i8 as u8]); // jnz top
    abs(&mut c, &[0x0F, 0x11, 0x05], data + 0x30); // movups [data + 0x30], xmm0
    abs(&mut c, &[0x0F, 0x11, 0x15], data + 0x40); // movups [data + 0x40], xmm2
    abs(&mut c, &[0x0F, 0xAE, 0x1D], data + 0x50); // stmxcsr [data + 0x50]
    c.extend([0xF3, 0x0F, 0x2C, 0xC0, 0xC3]); // cvttss2si eax, xmm0; ret
    let code = mem::map(0, 0x1000, true).unwrap();
    let lanes = [1.0000001f32, 0.9999f32, -1.0, 0.5];
    unsafe {
        mem::write(code, &c);
        for (i, v) in [0.1f32, 40.0, 3.0].into_iter().enumerate() {
            mem::write(data + 4 * i as u32, &v.to_le_bytes());
        }
        for (i, v) in lanes.into_iter().enumerate() {
            mem::write(data + 0x10 + 4 * i as u32, &v.to_le_bytes());
        }
        mem::write_u32(data + 0x20, sse::MXCSR);
    }
    // What it computes, by the host.
    let (mut sum, mut v) = (0f32, lanes);
    for n in (1..=100).rev() {
        sum += n as f32 * 0.1;
        v = v.map(|x| x * x);
        v.rotate_left(1);
        if sum > 40.0 {
            sum /= 3.0;
        }
    }
    // The lanes squared go past the most float and the least, by way of
    // denormals; nothing is invalid or divided by zero.
    let flags = sse::MXCSR | sse::PE | sse::UE | sse::OE | sse::DE;
    let start = std::time::Instant::now();
    let mut runs = 0;
    while start.elapsed().as_secs() < 1 {
        assert_eq!(cpu.call(code, &[]), sum as i32 as u32, "run {runs}");
        let out = unsafe { mem::slice(data + 0x30, 0x24) };
        let f = |k: usize| f32::from_le_bytes(out[4 * k..4 * k + 4].try_into().unwrap()).to_bits();
        assert_eq!(f(0), sum.to_bits(), "run {runs}");
        assert_eq!([f(1), f(2), f(3)], [0; 3], "run {runs}");
        assert_eq!([f(4), f(5), f(6), f(7)], v.map(f32::to_bits), "run {runs}");
        assert_eq!(f(8), flags, "run {runs}");
        runs += 1;
    }
    eprintln!("{runs} runs");
}
