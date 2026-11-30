//! The guest's code runs and sees its TEB through FS.

use wc3_run::cpu::{self, Cpu};
use wc3_run::mem;

#[test]
fn guest_code_runs() {
    eprintln!("translated (Rosetta): {}", cpu::translated());
    let mut cpu = cpu::new().unwrap();
    let code = mem::map(0x2000_0000, 0x1000, true).unwrap();
    // +0: mov eax, 0x1234; ret
    // +16: mov eax, [esp+4]; add eax, [esp+8]; ret 8   (stdcall, two arguments)
    // +32: mov eax, fs:[0x18]; ret
    let mut c = vec![0xCC; 48];
    c[0..6].copy_from_slice(&[0xB8, 0x34, 0x12, 0, 0, 0xC3]);
    c[16..28].copy_from_slice(&[0x8B, 0x44, 0x24, 0x04, 0x03, 0x44, 0x24, 0x08, 0xC2, 0x08, 0x00, 0x90]);
    c[32..39].copy_from_slice(&[0x64, 0xA1, 0x18, 0, 0, 0, 0xC3]);
    unsafe { mem::write(code, &c) };

    assert_eq!(cpu.call(code, &[]), 0x1234);
    assert_eq!(cpu.call(code + 16, &[40, 2]), 42);

    let teb = mem::map(0x2100_0000, 0x1000, false).unwrap();
    unsafe { mem::write(teb + 0x18, &teb.to_le_bytes()) };
    cpu.set_teb(teb).unwrap();
    assert_eq!(cpu.call(code + 32, &[]), teb);
    assert_eq!(unsafe { mem::read_u32(teb + 0x18) }, teb);
}
