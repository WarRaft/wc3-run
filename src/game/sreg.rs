//! Storm's SReg.cpp in Rust: SRegLoadValue (#423), a number from the
//! registry, and SRegLoadString (#422), a string.
//!
//! Storm's keys are under `Software\Blizzard Entertainment\` (or with
//! flag 2 `Software\Battle.net\`; flag 0x10: the key as it is), looked
//! for in HKCU first (flag 4: not), then HKLM (flag 1: not); the system's
//! calls through Storm's imports (ADVAPI32's, the C library's strtoul).

use crate::cpu::{Call, Cpu};
use crate::mem;

/// Storm's last error (SErrGetLastError's) and its imports.
const ERROR: u32 = 0x1504_C008;
const SET_LAST_ERROR: u32 = 0x1504_119C;
const GET_LAST_ERROR: u32 = 0x1504_110C;
const REG_OPEN: u32 = 0x1504_101C;
const REG_QUERY: u32 = 0x1504_1014;
const REG_CLOSE: u32 = 0x1504_1000;
const STRTOUL: u32 = 0x1504_12B4;
const HKCU: u32 = 0x8000_0001;
const HKLM: u32 = 0x8000_0002;
/// KEY_READ.
const READ: u32 = 0x2_0019;

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

fn import(cpu: &mut dyn Cpu, slot: u32, args: &[u32]) -> u32 {
    let f = rd(slot);
    cpu.call(f, args)
}

/// SErrSetLastError's (0x15015720): Storm's and the system's.
fn set_error(cpu: &mut dyn Cpu, code: u32) {
    wr(ERROR, code);
    import(cpu, SET_LAST_ERROR, &[code]);
}

/// The key's path as Storm makes it (0x1502f690: SStrCopy of the prefix,
/// SStrPack of the key, 0x104 bytes: 0x103 at most).
fn path(key: &[u8], flags: u32) -> Vec<u8> {
    let mut p: Vec<u8> = if flags & 0x10 != 0 {
        Vec::new()
    } else if flags & 2 != 0 {
        b"Software\\Battle.net\\".to_vec()
    } else {
        b"Software\\Blizzard Entertainment\\".to_vec()
    };
    p.extend_from_slice(key);
    p.truncate(0x103);
    p
}

/// A value read as Storm reads it (0x1502f690): its type 4 and size 0
/// first; HKCU's key, then HKLM's (0x1502f360),
/// each opened, the size `cap`, the value queried, closed; neither: the
/// last error the system's. Its type and size in `at`'s words (+0 type,
/// +4 size, +8 the key's handle, +0xC the path), the value in `data`.
fn load(cpu: &mut dyn Cpu, key: &[u8], name: u32, flags: u32, at: u32, data: u32, cap: u32) -> bool {
    let (kind, size, handle, path_at) = (at, at + 4, at + 8, at + 0xC);
    let p = path(key, flags);
    unsafe {
        mem::write(path_at, &p);
        mem::write(path_at + p.len() as u32, &[0]);
    }
    wr(kind, 4);
    wr(size, 0);
    let mut err = 0x3F3;
    let query = |cpu: &mut dyn Cpu, root: u32| -> u32 {
        let e = import(cpu, REG_OPEN, &[root, path_at, 0, READ, handle]);
        if e != 0 {
            return e;
        }
        wr(size, cap);
        let e = import(cpu, REG_QUERY, &[rd(handle), name, 0, kind, data, size]);
        import(cpu, REG_CLOSE, &[rd(handle)]);
        e
    };
    if flags & 4 == 0 {
        err = query(cpu, HKCU);
        if err == 0 {
            return true;
        }
    }
    if flags & 1 == 0 {
        err = query(cpu, HKLM);
    }
    if err == 0 {
        return true;
    }
    import(cpu, SET_LAST_ERROR, &[err]);
    false
}

/// `SRegLoadValue(key, name, flags, value*)` (0x1502fa80): no key, name
/// or value* (an empty one), error 0x57 and 0; read (0x100 bytes at
/// most): a string (1) by strtoul (base 0), a DWORD (4) as it is, into
/// value*; another type: value* untouched; 1. A null key or name (Storm
/// reads it): None.
fn load_value(cpu: &mut dyn Cpu, key: u32, name: u32, flags: u32, value: u32) -> Option<u32> {
    if key == 0 || name == 0 {
        return None;
    }
    let key = crate::win::msvcr80::bytes(key).to_vec();
    if key.is_empty() || unsafe { mem::slice(name, 1) }[0] == 0 || value == 0 {
        set_error(cpu, 0x57);
        return Some(0);
    }
    // The data's 0x100 bytes and zeros after them (Storm's: its stack's
    // other words, a string of 0x100 not ended past them).
    let at = crate::win::heap::alloc(0x220);
    unsafe { mem::write(at, &[0; 0x220]) };
    let ok = load(cpu, &key, name, flags, at, at + 0x110, 0x100);
    if ok {
        match rd(at) {
            1 => {
                let v = import(cpu, STRTOUL, &[at + 0x110, 0, 0]);
                wr(value, v);
            }
            4 => wr(value, rd(at + 0x110)),
            _ => {}
        }
    }
    crate::win::heap::free(at);
    Some(ok as u32)
}

fn load_value_r(c: &mut Call) -> u64 {
    let a = [c.arg(0), c.arg(1), c.arg(2), c.arg(3)];
    match load_value(c.cpu, a[0], a[1], a[2], a[3]) {
        Some(r) => r as u64,
        None => {
            let original = super::original_of(LOAD_VALUE.name).expect("the original's way");
            c.cpu.call(original, &a) as u64
        }
    }
}

/// `SRegLoadString(key, name, flags, buffer, size)` (#422, 0x1502f9d0):
/// no key, name, buffer or size (an empty one), error 0x57 and 0; read
/// into the buffer (`size` bytes at most): a string (1) ended at the
/// smaller of size - 1 and its size, a DWORD (4) as SStrPrintf's "%u"
/// of it, another type as it came (not ended); 1. A null key or name
/// (Storm reads it): None.
fn load_string(cpu: &mut dyn Cpu, key: u32, name: u32, flags: u32, buffer: u32, size: u32) -> Option<u32> {
    if key == 0 || name == 0 {
        return None;
    }
    let key = crate::win::msvcr80::bytes(key).to_vec();
    if key.is_empty() || unsafe { mem::slice(name, 1) }[0] == 0 || buffer == 0 || size == 0 {
        set_error(cpu, 0x57);
        return Some(0);
    }
    let at = crate::win::heap::alloc(0x110);
    let ok = load(cpu, &key, name, flags, at, buffer, size);
    if ok {
        match rd(at) {
            1 => unsafe { mem::write(buffer + (size - 1).min(rd(at + 4)), &[0]) },
            4 => {
                cpu.call(STR_PRINTF, &[buffer, size, DECIMAL, rd(buffer)]);
            }
            _ => {}
        }
    }
    crate::win::heap::free(at);
    Some(ok as u32)
}

/// SStrPrintf (ours) and "%u".
const STR_PRINTF: u32 = 0x1503_4150;
const DECIMAL: u32 = 0x1504_3E34;

fn load_string_r(c: &mut Call) -> u64 {
    let a = [c.arg(0), c.arg(1), c.arg(2), c.arg(3), c.arg(4)];
    match load_string(c.cpu, a[0], a[1], a[2], a[3], a[4]) {
        Some(r) => r as u64,
        None => {
            let original = super::original_of(LOAD_STRING.name).expect("the original's way");
            c.cpu.call(original, &a) as u64
        }
    }
}

/// A test's keys (lowercase, as the registry keeps them).
const TEST_KEYS: [&str; 4] = [
    "hkcu\\software\\blizzard entertainment\\wc3run-selftest",
    "hklm\\software\\blizzard entertainment\\wc3run-selftest",
    "hkcu\\software\\battle.net\\wc3run-selftest",
    "hklm\\software\\battle.net\\wc3run-selftest",
];

/// SRegLoadValue's: values put in HKCU and HKLM under both prefixes
/// (DWORDs, strings strtoul reads or not, binary, one too long for the
/// buffer, in one root or both), keys (missing, empty, cased otherwise,
/// a full path, too long, one under), names (missing, empty), flags
/// (each, together, unused), value* given or not: what's returned,
/// value*, Storm's error and the system's.
fn check_load_value(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_load(cpu, false)
}

/// SRegLoadString's: the same values, keys, names and flags, the buffer
/// given or not, sizes from 0 to past the values: what's returned, the
/// buffer's bytes (and past them), the errors.
fn check_load_string(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_load(cpu, true)
}

fn check_load(cpu: &mut dyn Cpu, string: bool) -> Result<usize, String> {
    use crate::win::advapi32::{remove_key, set_value};
    let original = super::original_of(if string { LOAD_STRING.name } else { LOAD_VALUE.name }).ok_or("no original")?;
    let long = vec![b'7'; 300];
    let [cu, lm, bcu, blm] = TEST_KEYS;
    let sub = format!("{cu}\\sub");
    let values: Vec<(&str, &str, u32, Vec<u8>)> = vec![
        (cu, "d", 4, 0x1234_5678u32.to_le_bytes().to_vec()),
        (cu, "s1", 1, b"123\0".to_vec()),
        (cu, "s2", 1, b"0x1F\0".to_vec()),
        (cu, "s3", 1, b"  -5\0".to_vec()),
        (cu, "s4", 1, b"abc\0".to_vec()),
        (cu, "s5", 1, b"077\0".to_vec()),
        (cu, "s6", 1, b"\0".to_vec()),
        (cu, "s7", 1, b"99999999999\0".to_vec()),
        (cu, "x", 2, b"%PATH%\0".to_vec()),
        (cu, "bin", 3, vec![1, 2, 3, 4, 5]),
        (cu, "long", 1, [long.as_slice(), b"\0"].concat()),
        (cu, "both", 4, 1u32.to_le_bytes().to_vec()),
        (lm, "both", 4, 2u32.to_le_bytes().to_vec()),
        (lm, "lm", 1, b"42\0".to_vec()),
        (lm, "long", 4, 7u32.to_le_bytes().to_vec()),
        (bcu, "d", 4, 99u32.to_le_bytes().to_vec()),
        (blm, "lm", 4, 5u32.to_le_bytes().to_vec()),
        (&sub, "d", 4, 3u32.to_le_bytes().to_vec()),
        (cu, "open", 1, b"no end".to_vec()),
        (cu, "zero", 4, 0u32.to_le_bytes().to_vec()),
        (cu, "max", 4, u32::MAX.to_le_bytes().to_vec()),
    ];
    for (k, n, t, d) in &values {
        set_value(k, n, *t, d);
    }
    let long_key = format!("wc3run-selftest\\{}", "k".repeat(300));
    let keys: Vec<String> = vec![
        "wc3run-selftest".into(),
        "WC3RUN-SelfTest".into(),
        "wc3run-selftest\\sub".into(),
        "wc3run-none".into(),
        "".into(),
        "Software\\Blizzard Entertainment\\wc3run-selftest".into(),
        "Software\\Battle.net\\wc3run-selftest".into(),
        long_key,
    ];
    let names = ["d", "D", "zero", "max", "open", "s1", "s2", "s3", "s4", "s5", "s6", "s7", "x", "bin", "long", "both", "lm", "missing", ""];
    let scratch = crate::win::heap::alloc(0x400);
    let buf = crate::win::heap::alloc(0x200);
    let mut fl = super::softfloat::Floats(0x5EED_0423_0000_0001 ^ string as u64);
    let n = 4000;
    let mut r = Ok(n);
    for t in 0..n {
        let key = &keys[fl.bits() as usize % keys.len()];
        let name = names[fl.bits() as usize % names.len()];
        let flags = match fl.bits() % 4 {
            0 => fl.bits() % 0x40,
            1 => [0x10, 0x12, 0x11, 0x14][fl.bits() as usize % 4],
            _ => fl.bits() % 8,
        };
        let given = fl.bits() % 20 != 0;
        let size = [0, 1, 2, 3, 4, 5, 8, 11, 0x100, 0x140][fl.bits() as usize % 10];
        let run = |cpu: &mut dyn Cpu, ours: bool| -> Option<([u32; 4], Vec<u8>)> {
            let (k, nm, v) = (scratch, scratch + 0x200, scratch + 0x3F0);
            unsafe {
                mem::write(k, key.as_bytes());
                mem::write(k + key.len() as u32, &[0]);
                mem::write(nm, name.as_bytes());
                mem::write(nm + name.len() as u32, &[0]);
            }
            wr(v, 0xAAAA);
            wr(ERROR, 0xDEAD);
            import(cpu, SET_LAST_ERROR, &[0xBEEF]);
            let value = if given { v } else { 0 };
            unsafe { mem::write(buf, &[0xAA; 0x200]) };
            let r = if string {
                let b = if given { buf } else { 0 };
                if ours { load_string(cpu, k, nm, flags, b, size)? } else { cpu.call(original, &[k, nm, flags, b, size]) }
            } else if ours {
                load_value(cpu, k, nm, flags, value)?
            } else {
                cpu.call(original, &[k, nm, flags, value])
            };
            let last = import(cpu, GET_LAST_ERROR, &[]);
            Some(([r, rd(v), rd(ERROR), last], unsafe { mem::slice(buf, 0x200) }.to_vec()))
        };
        let theirs = run(cpu, false);
        let ours = run(cpu, true);
        if theirs != ours {
            let (th, ou) = (theirs.as_ref().map(|t| t.0), ours.as_ref().map(|o| o.0));
            let at = theirs.as_ref().zip(ours.as_ref()).and_then(|(a, b)| a.1.iter().zip(&b.1).position(|(x, y)| x != y));
            r = Err(format!("{} case {t} ({key:?}, {name:?}, {flags:#x}, given {given}, size {size}): Storm's {th:x?}, ours {ou:x?}, bytes from {at:?}", if string { "SRegLoadString" } else { "SRegLoadValue" }));
            break;
        }
    }
    crate::win::heap::free(scratch);
    crate::win::heap::free(buf);
    for k in TEST_KEYS {
        remove_key(k);
    }
    r
}

pub const LOAD_VALUE: super::Replacement = super::Replacement {
    eax: false,
    name: "SRegLoadValue",
    at: 0x1502_FA80,
    starts: &[0x81, 0xEC, 0x10, 0x01, 0x00, 0x00, 0xA1, 0xF8, 0x9C, 0x04, 0x15],
    pop: 16,
    handler: load_value_r,
    check: Some(check_load_value),
};

pub const LOAD_STRING: super::Replacement = super::Replacement {
    eax: false,
    name: "SRegLoadString",
    at: 0x1502_F9D0,
    starts: &[0x8B, 0x44, 0x24, 0x04, 0x8A, 0x08, 0xF6, 0xD9, 0x53],
    pop: 20,
    handler: load_string_r,
    check: Some(check_load_string),
};
