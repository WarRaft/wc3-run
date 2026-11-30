//! The guest's code runs, sees its TEB through FS, and calls the host.

use std::sync::{Arc, Mutex, MutexGuard};
use wc3_run::cpu::{self, Cpu};
use wc3_run::mem;

/// The tests take turns (each is a guest thread of its own anyway).
fn turn() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    TURN.lock().unwrap_or_else(|e| e.into_inner())
}

/// A guest thread on this host thread (a TEB of two pages, a stack); the TEB.
fn thread(cpu: &mut impl Cpu) -> u32 {
    let teb = mem::map(0, 0x2000, false).unwrap();
    let stack = mem::map(0, 0x10000, false).unwrap();
    unsafe { mem::write(teb + 0x18, &teb.to_le_bytes()) };
    cpu.thread(teb, stack + 0x10000 - 16).unwrap();
    teb
}

/// Guest code in a page of its own.
fn code(bytes: &[u8]) -> u32 {
    let at = mem::map(0, 0x1000, true).unwrap();
    unsafe { mem::write(at, bytes) };
    at
}

/// `push` each argument (the last first), `mov eax, f; call eax`.
fn calls(f: u32, args: &[u32]) -> Vec<u8> {
    let mut c = Vec::new();
    for a in args.iter().rev() {
        c.push(0x68);
        c.extend(a.to_le_bytes());
    }
    c.push(0xB8);
    c.extend(f.to_le_bytes());
    c.extend([0xFF, 0xD0]);
    c
}

#[test]
fn guest_code_runs() {
    let _t = turn();
    eprintln!("translated (Rosetta): {}", cpu::translated());
    let mut cpu = cpu::new().unwrap();
    thread(&mut cpu);
    // mov eax, 0x1234; ret
    assert_eq!(cpu.call(code(&[0xB8, 0x34, 0x12, 0, 0, 0xC3]), &[]), 0x1234);
    // mov eax, [esp+4]; add eax, [esp+8]; ret 8
    let add = code(&[0x8B, 0x44, 0x24, 0x04, 0x03, 0x44, 0x24, 0x08, 0xC2, 0x08, 0x00]);
    assert_eq!(cpu.call(add, &[40, 2]), 42);
}

#[test]
fn fs_is_the_teb() {
    let _t = turn();
    let mut cpu = cpu::new().unwrap();
    let teb = thread(&mut cpu);
    // mov eax, fs:[0x18]; ret
    assert_eq!(cpu.call(code(&[0x64, 0xA1, 0x18, 0, 0, 0, 0xC3]), &[]), teb);
}

#[test]
fn guest_calls_host() {
    let _t = turn();
    let mut cpu = cpu::new().unwrap();
    thread(&mut cpu);
    let sub = cpu.thunk(8, Arc::new(|c| (c.arg(0) - c.arg(1)) as u64)).unwrap();
    // stdcall: the thunk pops its arguments; the guest's registers kept.
    let mut c = vec![0x53, 0x56, 0x57, 0x55]; // push ebx, esi, edi, ebp
    for (op, v) in [(0xBB, 0x1111_1111u32), (0xBE, 0x2222_2222), (0xBF, 0x3333_3333), (0xBD, 0x4444_4444)] {
        c.push(op); // mov reg, v
        c.extend(v.to_le_bytes());
    }
    c.extend(calls(sub, &[50, 8]));
    for (m, v) in [(0xF3, 0x1111_1111u32), (0xF6, 0x2222_2222), (0xF7, 0x3333_3333), (0xF5, 0x4444_4444)] {
        c.extend([0x81, m]); // xor reg, v
        c.extend(v.to_le_bytes());
    }
    c.extend([0x09, 0xF3, 0x09, 0xFB, 0x09, 0xEB]); // or ebx, esi / edi / ebp
    c.extend([0x01, 0xD8]); // add eax, ebx
    c.extend([0x5D, 0x5F, 0x5E, 0x5B, 0xC3]); // pop ebp, edi, esi, ebx; ret
    assert_eq!(cpu.call(code(&c), &[]), 42);

    // cdecl: the guest pops; EDX:EAX; ECX and EDX given to the host.
    let wide = cpu.thunk(0, Arc::new(|c| (c.edx as u64) << 32 | (c.ecx + c.arg(0)) as u64)).unwrap();
    let mut c = vec![0xB9, 40, 0, 0, 0, 0xBA, 7, 0, 0, 0]; // mov ecx, 40; mov edx, 7
    c.extend(calls(wide, &[2]));
    c.extend([0x83, 0xC4, 0x04]); // add esp, 4
    c.extend([0x6B, 0xD2, 0x64, 0x01, 0xD0, 0xC3]); // imul edx, 100; add eax, edx; ret
    assert_eq!(cpu.call(code(&c), &[]), 742);
}

#[test]
fn host_calls_guest_back() {
    let _t = turn();
    let mut cpu = cpu::new().unwrap();
    let teb = thread(&mut cpu);
    // mov eax, [esp+4]; add eax, eax; ret
    let double = code(&[0x8B, 0x44, 0x24, 0x04, 0x01, 0xC0, 0xC3]);
    // A callback: the host calls the guest while handling the guest's call.
    let twice = cpu.thunk(4, Arc::new(move |c| {
        let x = c.arg(0);
        c.cpu.call(double, &[x]) as u64 + c.cpu.call(double, &[x]) as u64
    })).unwrap();
    let outer = cpu.thunk(4, Arc::new(move |c| {
        let x = c.arg(0);
        c.cpu.call(twice_caller(twice), &[x]) as u64 + 1
    })).unwrap();
    // The guest's result, and FS still the TEB after it all.
    let mut c = calls(outer, &[5]);
    c.extend([0x64, 0x8B, 0x0D, 0x18, 0, 0, 0]); // mov ecx, fs:[0x18]
    c.extend([0x81, 0xF9]); // cmp ecx, teb
    c.extend(teb.to_le_bytes());
    c.extend([0x74, 0x05, 0xB8, 0xFF, 0xFF, 0xFF, 0xFF, 0xC3]); // je +5; mov eax, -1; ret
    assert_eq!(cpu.call(code(&c), &[]), 21);
}

/// Guest code calling `twice` with its own argument (stdcall, one).
fn twice_caller(twice: u32) -> u32 {
    let mut c = vec![0xFF, 0x74, 0x24, 0x04]; // push dword [esp+4]
    c.push(0xB8);
    c.extend(twice.to_le_bytes());
    c.extend([0xFF, 0xD0, 0xC2, 0x04, 0x00]); // call eax; ret 4
    code(&c)
}
