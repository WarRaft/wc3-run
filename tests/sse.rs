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
