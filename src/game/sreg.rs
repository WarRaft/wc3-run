//! Storm's SReg.cpp in Rust: SRegLoadValue (#423), a number from the
//! registry, SRegLoadString (#422), a string, SRegLoadData (#421), bytes,
//! SRegSaveString (#425), SRegSaveData (#424), SRegSaveValue (#426) and
//! SRegDeleteKey (#584).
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
const REG_CREATE: u32 = 0x1504_1024;
const REG_SET: u32 = 0x1504_100C;
const REG_FLUSH: u32 = 0x1504_1010;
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

/// A value read as Storm reads it (0x1502f690): its size 0 and type 4
/// first; HKCU's key, then HKLM's (0x1502f360),
/// each opened, the size `cap`, the value queried, closed; neither: the
/// last error the system's. Its type and size in `at`'s words (+0 type,
/// +4 size, +8 the key's handle, +0xC the path), the value in `data`.
fn load(cpu: &mut dyn Cpu, key: &[u8], name: u32, flags: u32, at: u32, data: u32, cap: u32) -> bool {
    load_to(cpu, key, name, flags, at, at + 4, at + 8, data, cap)
}

/// `load` with the type and size where they're wanted (`scratch`: the
/// key's handle, the path after it).
#[allow(clippy::too_many_arguments)]
fn load_to(cpu: &mut dyn Cpu, key: &[u8], name: u32, flags: u32, kind: u32, size: u32, scratch: u32, data: u32, cap: u32) -> bool {
    let (handle, path_at) = (scratch, scratch + 4);
    let p = path(key, flags);
    unsafe {
        mem::write(path_at, &p);
        mem::write(path_at + p.len() as u32, &[0]);
    }
    wr(size, 0);
    wr(kind, 4);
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

/// `SRegLoadData(key, name, flags, buffer, size, bytes*)` (#421,
/// 0x1502f970): no key or name (empty ones), error 0x57 and 0; else read
/// into the buffer (`size` bytes at most), its size in bytes* (none: a
/// word of Storm's own), its type in `kind` (Storm's: the name's place
/// on the stack). A null key or name (Storm reads it): None.
#[allow(clippy::too_many_arguments)]
fn load_data(cpu: &mut dyn Cpu, key: u32, name: u32, flags: u32, buffer: u32, size: u32, bytes: u32, kind: u32) -> Option<u32> {
    let Ok(key) = named(cpu, key, name)? else { return Some(0) };
    let at = crate::win::heap::alloc(0x120);
    let bytes = if bytes == 0 { at + 0x110 } else { bytes };
    let ok = load_to(cpu, &key, name, flags, kind, bytes, at, buffer, size);
    crate::win::heap::free(at);
    Some(ok as u32)
}

fn load_data_r(c: &mut Call) -> u64 {
    let a = [c.arg(0), c.arg(1), c.arg(2), c.arg(3), c.arg(4), c.arg(5)];
    let kind = c.esp + 8;
    match load_data(c.cpu, a[0], a[1], a[2], a[3], a[4], a[5], kind) {
        Some(r) => r as u64,
        None => {
            let original = super::original_of(LOAD_DATA.name).expect("the original's way");
            c.cpu.call(original, &a) as u64
        }
    }
}

pub const LOAD_DATA: super::Replacement = super::Replacement {
    eax: false,
    name: "SRegLoadData",
    at: 0x1502_F970,
    starts: &[0x8B, 0x44, 0x24, 0x04, 0x8A, 0x08, 0xF6, 0xD9, 0x55],
    pop: 24,
    handler: load_data_r,
    check: Some(check_load_data),
};

/// RegDeleteKeyA.
const REG_DELETE_KEY: u32 = 0x1504_1018;

/// `SRegDeleteKey(key, flags)` (#584, 0x1502f940): no key (an empty
/// one), error 0x57 and 0; else its path (as for reading) deleted
/// (0x1502f560) under HKCU (unless flag 4) and HKLM (unless flag 1), each
/// root opened (KEY_READ, no subkey), RegDeleteKeyA, closed: 1 when
/// either is deleted; else the system's last error HKCU's failure (when
/// it failed), else HKLM's, and 0. A null key (Storm reads it): None.
fn delete_key(cpu: &mut dyn Cpu, key: u32, flags: u32) -> Option<u32> {
    if key == 0 {
        return None;
    }
    let key = crate::win::msvcr80::bytes(key).to_vec();
    if key.is_empty() {
        set_error(cpu, 0x57);
        return Some(0);
    }
    let at = crate::win::heap::alloc(0x110);
    let (handle, path_at) = (at, at + 4);
    let p = path(&key, flags);
    unsafe {
        mem::write(path_at, &p);
        mem::write(path_at + p.len() as u32, &[0]);
    }
    let delete = |cpu: &mut dyn Cpu, root: u32| -> u32 {
        let e = import(cpu, REG_OPEN, &[root, 0, 0, READ, handle]);
        if e != 0 {
            return e;
        }
        let e = import(cpu, REG_DELETE_KEY, &[rd(handle), path_at]);
        import(cpu, REG_CLOSE, &[rd(handle)]);
        e
    };
    let (mut cu, mut lm) = (0, 0);
    let mut done = false;
    if flags & 4 == 0 {
        cu = delete(cpu, HKCU);
        done = cu == 0;
    }
    if flags & 1 == 0 {
        lm = delete(cpu, HKLM);
        if lm == 0 {
            crate::win::heap::free(at);
            return Some(1);
        }
    }
    crate::win::heap::free(at);
    if done {
        return Some(1);
    }
    import(cpu, SET_LAST_ERROR, &[if cu != 0 { cu } else { lm }]);
    Some(0)
}

fn delete_key_r(c: &mut Call) -> u64 {
    let (key, flags) = (c.arg(0), c.arg(1));
    match delete_key(c.cpu, key, flags) {
        Some(r) => r as u64,
        None => {
            let original = super::original_of(DELETE_KEY.name).expect("the original's way");
            c.cpu.call(original, &[key, flags]) as u64
        }
    }
}

const REG_DELETE_VALUE: u32 = 0x1504_1020;

/// `SRegDeleteValue(key, name, flags)` (#428, 0x1502f900): no key or no
/// name (empty ones), error 0x57 and 0; else (0x1502f420) the key's path
/// (as for reading) opened under HKCU (unless flag 4) and HKLM (unless
/// flag 1) with KEY_READ, RegDeleteValueA, closed: 1 when either deleted;
/// else the system's last error HKCU's failure (when it failed), else
/// HKLM's, and 0. KEY_READ has no KEY_SET_VALUE: on Windows always
/// ERROR_ACCESS_DENIED, nothing deleted (checked on the VM). A null key or
/// name (Storm reads them): None.
fn delete_value(cpu: &mut dyn Cpu, key: u32, name: u32, flags: u32) -> Option<u32> {
    if key == 0 || name == 0 {
        return None;
    }
    let k = crate::win::msvcr80::bytes(key).to_vec();
    if k.is_empty() || rd(name) & 0xFF == 0 {
        set_error(cpu, 0x57);
        return Some(0);
    }
    let at = crate::win::heap::alloc(0x110);
    let (handle, path_at) = (at, at + 4);
    let p = path(&k, flags);
    unsafe {
        mem::write(path_at, &p);
        mem::write(path_at + p.len() as u32, &[0]);
    }
    let delete = |cpu: &mut dyn Cpu, root: u32| -> u32 {
        let e = import(cpu, REG_OPEN, &[root, path_at, 0, READ, handle]);
        if e != 0 {
            return e;
        }
        let e = import(cpu, REG_DELETE_VALUE, &[rd(handle), name]);
        import(cpu, REG_CLOSE, &[rd(handle)]);
        e
    };
    let (mut cu, mut lm) = (0, 0);
    let mut done = false;
    if flags & 4 == 0 {
        cu = delete(cpu, HKCU);
        done = cu == 0;
    }
    if flags & 1 == 0 {
        lm = delete(cpu, HKLM);
        if lm == 0 {
            crate::win::heap::free(at);
            return Some(1);
        }
    }
    crate::win::heap::free(at);
    if done {
        return Some(1);
    }
    import(cpu, SET_LAST_ERROR, &[if cu != 0 { cu } else { lm }]);
    Some(0)
}

fn delete_value_r(c: &mut Call) -> u64 {
    let (key, name, flags) = (c.arg(0), c.arg(1), c.arg(2));
    match delete_value(c.cpu, key, name, flags) {
        Some(r) => r as u64,
        None => {
            let original = super::original_of(DELETE_VALUE.name).expect("the original's way");
            c.cpu.call(original, &[key, name, flags]) as u64
        }
    }
}

/// SRegDeleteValue's: before each case values set in keys of HKCU and HKLM
/// under both prefixes (some in one root only); keys (missing, empty,
/// cased otherwise, doubled backslashes, too long), names (there, cased
/// otherwise, missing, empty); flags: what's returned, Storm's error and
/// the system's, the values left. Storm's opens with KEY_READ, so it
/// deletes none (as on Windows); the check's own handle with
/// KEY_SET_VALUE must delete one (the emulator's RegDeleteValueA not
/// vacuous).
fn check_delete_value(cpu: &mut dyn Cpu) -> Result<usize, String> {
    use crate::win::advapi32::{set_value, values_under};
    let original = super::original_of(DELETE_VALUE.name).ok_or("no original")?;
    let [cu, lm, bcu, blm] = TEST_KEYS;
    let made: Vec<(String, &str)> = vec![
        (format!("{cu}\\a"), "v"),
        (format!("{cu}\\a"), "w"),
        (format!("{lm}\\a"), "v"),
        (format!("{lm}\\b"), "v"),
        (format!("{cu}\\c"), ""),
        (format!("{bcu}\\a"), "v"),
        (format!("{blm}\\d"), "v"),
        (format!("{cu}\\{}", "k".repeat(200)), "v"),
    ];
    let keys: Vec<String> = vec![
        "wc3run-selftest\\a".into(),
        "WC3RUN-SelfTest\\A".into(),
        "wc3run-selftest\\b".into(),
        "wc3run-selftest\\c".into(),
        "wc3run-selftest\\d".into(),
        "wc3run-selftest\\\\a".into(),
        "wc3run-selftest\\a\\".into(),
        "wc3run-none".into(),
        "".into(),
        format!("wc3run-selftest\\{}", "k".repeat(200)),
        format!("wc3run-selftest\\{}", "k".repeat(300)),
    ];
    let names = ["v", "V", "w", "none", ""];
    let scratch = crate::win::heap::alloc(0x200);
    let mut fl = super::softfloat::Floats(0x5EED_0428_0000_0001);
    let n = 3000;
    let mut r = Ok(n);
    for t in 0..n {
        let key = &keys[fl.bits() as usize % keys.len()];
        let name = names[fl.bits() as usize % names.len()];
        let flags = match fl.bits() % 4 {
            0 => fl.bits() % 0x40,
            1 => [0x10, 0x12, 0x11, 0x14][fl.bits() as usize % 4],
            _ => fl.bits() % 8,
        };
        let full = fl.bits() % 2 == 0;
        let run = |cpu: &mut dyn Cpu, ours: bool| -> Option<Vec<u32>> {
            clear_test_keys();
            for (i, (m, v)) in made.iter().enumerate() {
                if full || i % 2 == 0 {
                    set_value(m, v, 4, &[i as u8, 0, 0, 0]);
                }
            }
            unsafe {
                mem::write(scratch, key.as_bytes());
                mem::write(scratch + key.len() as u32, &[0]);
                mem::write(scratch + 0x180, name.as_bytes());
                mem::write(scratch + 0x180 + name.len() as u32, &[0]);
            }
            wr(ERROR, 0xDEAD);
            import(cpu, SET_LAST_ERROR, &[0xBEEF]);
            let r = if ours { delete_value(cpu, scratch, scratch + 0x180, flags)? } else { cpu.call(original, &[scratch, scratch + 0x180, flags]) };
            let last = import(cpu, GET_LAST_ERROR, &[]);
            let mut v = vec![r, rd(ERROR), last];
            for root in ["hkcu", "hklm"] {
                for (k, n, _, d) in values_under(&format!("{root}\\software")) {
                    if k.contains("wc3run-selftest") {
                        v.push(k.len() as u32);
                        v.push(n.len() as u32);
                        v.push(d.len() as u32);
                        v.extend(d.iter().map(|&b| b as u32));
                    }
                }
            }
            Some(v)
        };
        let theirs = run(cpu, false);
        let ours = run(cpu, true);
        if theirs != ours {
            r = Err(format!("SRegDeleteValue case {t} ({key:?}, {name:?}, {flags:#x}, all made {full}): Storm's {theirs:x?}, ours {ours:x?}"));
            break;
        }
    }
    // A handle with KEY_SET_VALUE deletes: the emulator's answer not
    // always a failure.
    if r.is_ok() {
        clear_test_keys();
        set_value(&made[0].0, "v", 4, &[1, 0, 0, 0]);
        let p = b"Software\\Blizzard Entertainment\\wc3run-selftest\\a\0";
        unsafe {
            mem::write(scratch, p);
            mem::write(scratch + 0x180, b"v\0");
        }
        let e = import(cpu, REG_OPEN, &[HKCU, scratch, 0, 0x2_0006, scratch + 0x100]);
        let d = import(cpu, REG_DELETE_VALUE, &[rd(scratch + 0x100), scratch + 0x180]);
        import(cpu, REG_CLOSE, &[rd(scratch + 0x100)]);
        if e != 0 || d != 0 || !values_under(&made[0].0).is_empty() {
            r = Err(format!("SRegDeleteValue: RegDeleteValueA with KEY_SET_VALUE deleted nothing (open {e}, delete {d})"));
        }
    }
    crate::win::heap::free(scratch);
    clear_test_keys();
    r
}

pub const DELETE_VALUE: super::Replacement = super::Replacement {
    eax: false,
    name: "SRegDeleteValue",
    at: 0x1502_F900,
    starts: &[0x8B, 0x4C, 0x24, 0x04, 0x8A, 0x01, 0xF6, 0xD8, 0x56],
    pop: 12,
    handler: delete_value_r,
    check: Some(check_delete_value),
};

/// SRegDeleteKey's: before each case keys made in HKCU and HKLM under both
/// prefixes (one with a key under it, one with values, some in one root
/// only); keys (missing, empty, cased otherwise, with backslashes doubled,
/// last, first, a full path, too long, the parent of one); flags (each,
/// together, unused): what's returned, Storm's error and the system's,
/// which of the keys are still there; Storm's must delete some.
fn check_delete_key(cpu: &mut dyn Cpu) -> Result<usize, String> {
    use crate::win::advapi32::{has_key, set_value};
    let original = super::original_of(DELETE_KEY.name).ok_or("no original")?;
    let [cu, lm, bcu, blm] = TEST_KEYS;
    let made: Vec<String> = vec![
        format!("{cu}\\a"),
        format!("{cu}\\a\\b"),
        format!("{cu}\\c"),
        format!("{lm}\\c"),
        format!("{lm}\\d"),
        format!("{cu}\\e"),
        format!("{bcu}\\a"),
        format!("{blm}\\f"),
        format!("{cu}\\{}", "k".repeat(200)),
    ];
    let keys: Vec<String> = vec![
        "wc3run-selftest\\a".into(),
        "wc3run-selftest\\a\\b".into(),
        "WC3RUN-SelfTest\\A\\B".into(),
        "wc3run-selftest\\c".into(),
        "wc3run-selftest\\d".into(),
        "wc3run-selftest\\e".into(),
        "wc3run-selftest\\f".into(),
        "wc3run-selftest\\\\c".into(),
        "wc3run-selftest\\c\\".into(),
        "\\wc3run-selftest\\c".into(),
        "wc3run-selftest".into(),
        "wc3run-none".into(),
        "wc3run-none\\x".into(),
        "".into(),
        "Software\\Blizzard Entertainment\\wc3run-selftest\\c".into(),
        "Software\\Battle.net\\wc3run-selftest\\a".into(),
        format!("wc3run-selftest\\{}", "k".repeat(200)),
        format!("wc3run-selftest\\{}", "k".repeat(300)),
    ];
    let scratch = crate::win::heap::alloc(0x200);
    let mut fl = super::softfloat::Floats(0x5EED_0584_0000_0001);
    let n = 3000;
    let mut r = Ok(n);
    let mut deleted = 0;
    for t in 0..n {
        let key = &keys[fl.bits() as usize % keys.len()];
        let flags = match fl.bits() % 4 {
            0 => fl.bits() % 0x40,
            1 => [0x10, 0x12, 0x11, 0x14][fl.bits() as usize % 4],
            _ => fl.bits() % 8,
        };
        let full = fl.bits() % 2 == 0;
        let run = |cpu: &mut dyn Cpu, ours: bool| -> Option<Vec<u32>> {
            clear_test_keys();
            for (i, m) in made.iter().enumerate() {
                if full || i % 2 == 0 {
                    set_value(m, "v", 4, &[i as u8, 0, 0, 0]);
                }
            }
            unsafe {
                mem::write(scratch, key.as_bytes());
                mem::write(scratch + key.len() as u32, &[0]);
            }
            wr(ERROR, 0xDEAD);
            import(cpu, SET_LAST_ERROR, &[0xBEEF]);
            let r = if ours { delete_key(cpu, scratch, flags)? } else { cpu.call(original, &[scratch, flags]) };
            let last = import(cpu, GET_LAST_ERROR, &[]);
            let mut v = vec![r, rd(ERROR), last];
            v.extend(made.iter().map(|m| has_key(m) as u32));
            Some(v)
        };
        let theirs = run(cpu, false);
        let ours = run(cpu, true);
        deleted += theirs.as_ref().is_some_and(|v| v[0] == 1) as u32;
        if theirs != ours {
            r = Err(format!("SRegDeleteKey case {t} ({key:?}, {flags:#x}, all made {full}): Storm's {theirs:x?}, ours {ours:x?}"));
            break;
        }
    }
    crate::win::heap::free(scratch);
    clear_test_keys();
    if r.is_ok() && deleted == 0 {
        return Err("SRegDeleteKey: Storm's deleted no key".to_string());
    }
    r
}

pub const DELETE_KEY: super::Replacement = super::Replacement {
    eax: false,
    name: "SRegDeleteKey",
    at: 0x1502_F940,
    starts: &[0x8B, 0x4C, 0x24, 0x04, 0x80, 0x39, 0x00, 0x75, 0x0C],
    pop: 8,
    handler: delete_key_r,
    check: Some(check_delete_key),
};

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

/// The tests' keys taken away, and those flag 0x10 makes (no prefix).
fn clear_test_keys() {
    for k in TEST_KEYS.iter().chain(&["hkcu\\wc3run-selftest", "hklm\\wc3run-selftest"]) {
        crate::win::advapi32::remove_key(k);
    }
}

/// SRegLoadValue's: values put in HKCU and HKLM under both prefixes
/// (DWORDs, strings strtoul reads or not, binary, one too long for the
/// buffer, in one root or both), keys (missing, empty, cased otherwise,
/// a full path, too long, one under), names (missing, empty), flags
/// (each, together, unused), value* given or not: what's returned,
/// value*, Storm's error and the system's.
fn check_load_value(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_load(cpu, Loading::Value)
}

/// SRegLoadString's: the same values, keys, names and flags, the buffer
/// given or not, sizes from 0 to past the values: what's returned, the
/// buffer's bytes (and past them), the errors.
fn check_load_string(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_load(cpu, Loading::String)
}

/// SRegLoadData's: the same values, keys, names and flags, the buffer and
/// the bytes' place each given or not, sizes from 0 to past the values:
/// what's returned, the buffer's bytes, the bytes' word, the errors.
fn check_load_data(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_load(cpu, Loading::Data)
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Loading {
    Value,
    String,
    Data,
}

fn check_load(cpu: &mut dyn Cpu, loading: Loading) -> Result<usize, String> {
    use crate::win::advapi32::set_value;
    let which = match loading {
        Loading::Value => LOAD_VALUE.name,
        Loading::String => LOAD_STRING.name,
        Loading::Data => LOAD_DATA.name,
    };
    let string = loading == Loading::String;
    let original = super::original_of(which).ok_or("no original")?;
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
    let mut fl = super::softfloat::Floats(match loading {
        Loading::Value => 0x5EED_0423_0000_0001,
        Loading::String => 0x5EED_0423_0000_0000,
        Loading::Data => 0x5EED_0421_0000_0001,
    });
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
        let counted = fl.bits() % 5 != 0;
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
            let r = if loading == Loading::Data {
                let b = if given { buf } else { 0 };
                let bytes = if counted { v } else { 0 };
                if ours { load_data(cpu, k, nm, flags, b, size, bytes, scratch + 0x3F8)? } else { cpu.call(original, &[k, nm, flags, b, size, bytes]) }
            } else if string {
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
            r = Err(format!("{which} case {t} ({key:?}, {name:?}, {flags:#x}, given {given}, counted {counted}, size {size}): Storm's {th:x?}, ours {ou:x?}, bytes from {at:?}"));
            break;
        }
    }
    crate::win::heap::free(scratch);
    crate::win::heap::free(buf);
    clear_test_keys();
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

/// A value written as Storm writes it (0x1502f7e0): the key's path as
/// for reading, made (RegCreateKeyExA, HKCU or with flag 4 HKLM,
/// KEY_WRITE), the value set, with flag 8 the key flushed, closed; any
/// of them failing: the key closed (again when closing failed), the
/// system's last error, 0; else 1.
fn save(cpu: &mut dyn Cpu, key: &[u8], name: u32, flags: u32, kind: u32, data: u32, size: u32) -> u32 {
    let at = crate::win::heap::alloc(0x110);
    let (handle, disposition, path_at) = (at, at + 4, at + 8);
    let p = path(key, flags);
    unsafe {
        mem::write(path_at, &p);
        mem::write(path_at + p.len() as u32, &[0]);
    }
    let root = if flags & 4 != 0 { HKLM } else { HKCU };
    let mut err = import(cpu, REG_CREATE, &[root, path_at, 0, 0, 0, 0x2_0006, 0, handle, disposition]);
    let mut ok = false;
    if err == 0 {
        err = import(cpu, REG_SET, &[rd(handle), name, 0, kind, data, size]);
        if err == 0 && flags & 8 != 0 {
            err = import(cpu, REG_FLUSH, &[rd(handle)]);
        }
        if err == 0 {
            err = import(cpu, REG_CLOSE, &[rd(handle)]);
            ok = err == 0;
        }
        if !ok {
            import(cpu, REG_CLOSE, &[rd(handle)]);
        }
    }
    if !ok {
        import(cpu, SET_LAST_ERROR, &[err]);
    }
    crate::win::heap::free(at);
    ok as u32
}

/// `SRegSaveString(key, name, flags, string)` (#425, 0x1502fbb0): no
/// key, name (empty ones) or string, error 0x57 and 0; else the string
/// written as a string (1), its 0 too. A null key or name (Storm reads
/// it): None.
fn save_string(cpu: &mut dyn Cpu, key: u32, name: u32, flags: u32, string: u32) -> Option<u32> {
    if key == 0 || name == 0 {
        return None;
    }
    let key = crate::win::msvcr80::bytes(key).to_vec();
    if key.is_empty() || unsafe { mem::slice(name, 1) }[0] == 0 || string == 0 {
        set_error(cpu, 0x57);
        return Some(0);
    }
    let size = crate::win::msvcr80::bytes(string).len() as u32 + 1;
    Some(save(cpu, &key, name, flags, 1, string, size))
}

/// Storm's empty data (SRegSaveData's when none is given).
const NO_DATA: u32 = 0x1504_15FF;

/// `SRegSaveData(key, name, flags, data, size)` (#424, 0x1502fb50): no
/// key or name (empty ones), error 0x57 and 0; else `size` bytes at
/// `data` (none: Storm's empty data) written as binary (3), with flag
/// 0x80 as strings (7). A null key or name (Storm reads it): None.
fn save_data(cpu: &mut dyn Cpu, key: u32, name: u32, flags: u32, data: u32, size: u32) -> Option<u32> {
    let Ok(key) = named(cpu, key, name)? else { return Some(0) };
    let kind = ((flags & 0x80) | 0x60) >> 5;
    Some(save(cpu, &key, name, flags, kind, if data == 0 { NO_DATA } else { data }, size))
}

/// `SRegSaveValue(key, name, flags, value)` (#426, 0x1502fc10): as
/// SRegSaveData, the 4 bytes at `at` (Storm's: its argument's place on
/// the stack) as a number (4).
fn save_value(cpu: &mut dyn Cpu, key: u32, name: u32, flags: u32, at: u32) -> Option<u32> {
    let Ok(key) = named(cpu, key, name)? else { return Some(0) };
    Some(save(cpu, &key, name, flags, 4, at, 4))
}

/// The key's characters when it and the name aren't empty; else Storm's
/// error 0x57 (Err, 0 to return); a null one None (Storm reads it).
fn named(cpu: &mut dyn Cpu, key: u32, name: u32) -> Option<Result<Vec<u8>, ()>> {
    if key == 0 || name == 0 {
        return None;
    }
    let key = crate::win::msvcr80::bytes(key).to_vec();
    if key.is_empty() || unsafe { mem::slice(name, 1) }[0] == 0 {
        set_error(cpu, 0x57);
        return Some(Err(()));
    }
    Some(Ok(key))
}

fn save_data_r(c: &mut Call) -> u64 {
    let a = [c.arg(0), c.arg(1), c.arg(2), c.arg(3), c.arg(4)];
    if a[0] != 0 && a[1] != 0 {
        return save_data(c.cpu, a[0], a[1], a[2], a[3], a[4]).unwrap_or(0) as u64;
    }
    let original = super::original_of(SAVE_DATA.name).expect("the original's way");
    c.cpu.call(original, &a) as u64
}

fn save_value_r(c: &mut Call) -> u64 {
    let a = [c.arg(0), c.arg(1), c.arg(2), c.arg(3)];
    if a[0] != 0 && a[1] != 0 {
        let at = c.esp + 16;
        return save_value(c.cpu, a[0], a[1], a[2], at).unwrap_or(0) as u64;
    }
    let original = super::original_of(SAVE_VALUE.name).expect("the original's way");
    c.cpu.call(original, &a) as u64
}

fn save_string_r(c: &mut Call) -> u64 {
    let a = [c.arg(0), c.arg(1), c.arg(2), c.arg(3)];
    match save_string(c.cpu, a[0], a[1], a[2], a[3]) {
        Some(r) => r as u64,
        None => {
            let original = super::original_of(SAVE_STRING.name).expect("the original's way");
            c.cpu.call(original, &a) as u64
        }
    }
}

/// Storm's and ours writing into the test's keys from nothing each time
/// (keys: the test's, cased otherwise, under it, empty, a full path for
/// flag 0x10, too long; names: some, cased otherwise, empty; strings:
/// empty, short, long, none; flags: each, together, unused): what's
/// returned, Storm's error and the system's, the keys' values after.
fn check_save_string(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_saves(cpu, Saving::String)
}

/// SRegSaveData's: as SRegSaveString's, the strings' bytes (with their
/// 0 or not, fewer, none) as data, none given at times (Storm's empty
/// data, 0-4 bytes), flag 0x80 too.
fn check_save_data(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_saves(cpu, Saving::Data)
}

/// SRegSaveValue's: as SRegSaveString's, numbers.
fn check_save_value(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_saves(cpu, Saving::Value)
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Saving {
    String,
    Data,
    Value,
}

fn check_saves(cpu: &mut dyn Cpu, saving: Saving) -> Result<usize, String> {
    use crate::win::advapi32::values_under;
    let which = match saving {
        Saving::String => SAVE_STRING.name,
        Saving::Data => SAVE_DATA.name,
        Saving::Value => SAVE_VALUE.name,
    };
    let original = super::original_of(which).ok_or("no original")?;
    let keys: Vec<String> = vec![
        "wc3run-selftest".into(),
        "WC3RUN-SelfTest".into(),
        "wc3run-selftest\\sub".into(),
        "".into(),
        "Software\\Blizzard Entertainment\\wc3run-selftest".into(),
        "Software\\Battle.net\\wc3run-selftest\\x".into(),
        format!("wc3run-selftest\\{}", "k".repeat(300)),
    ];
    let names = ["v", "V", "Other Name", ""];
    let long = "s".repeat(500);
    let strings = ["", "x", "hello, world", long.as_str()];
    let scratch = crate::win::heap::alloc(0x600);
    let mut fl = super::softfloat::Floats(match saving {
        Saving::String => 0x5EED_0425_0000_0001,
        Saving::Data => 0x5EED_0424_0000_0001,
        Saving::Value => 0x5EED_0426_0000_0001,
    });
    let n = 2000;
    let mut r = Ok(n);
    for t in 0..n {
        let key = &keys[fl.bits() as usize % keys.len()];
        let name = names[fl.bits() as usize % names.len()];
        let string = strings[fl.bits() as usize % strings.len()];
        let given = fl.bits() % 10 != 0;
        let flags = match fl.bits() % 3 {
            0 => fl.bits() % 0x40,
            _ => [0, 2, 4, 8, 0x10, 0x12, 0x14, 0xC][fl.bits() as usize % 8],
        };
        // SRegSaveData's size, flag 0x80; SRegSaveValue's number.
        let (size, value) = if saving == Saving::String {
            (0, 0)
        } else {
            let size = if !given { fl.bits() % 5 } else {
                match fl.bits() % 4 {
                    0 => string.len() as u32 + 1,
                    1 => fl.bits() % (string.len() as u32 + 1),
                    2 => 0,
                    _ => string.len() as u32,
                }
            };
            (size, fl.bits())
        };
        let flags = if saving == Saving::Data && fl.bits() % 3 == 0 { flags | 0x80 } else { flags };
        let run = |cpu: &mut dyn Cpu, ours: bool| -> Option<([u32; 3], Vec<(String, String, u32, Vec<u8>)>)> {
            clear_test_keys();
            let (k, nm, s) = (scratch, scratch + 0x180, scratch + 0x1A0);
            unsafe {
                mem::write(k, key.as_bytes());
                mem::write(k + key.len() as u32, &[0]);
                mem::write(nm, name.as_bytes());
                mem::write(nm + name.len() as u32, &[0]);
                mem::write(s, string.as_bytes());
                mem::write(s + string.len() as u32, &[0]);
            }
            wr(ERROR, 0xDEAD);
            import(cpu, SET_LAST_ERROR, &[0xBEEF]);
            let sp = if given { s } else { 0 };
            wr(s + 0x200, value);
            let r = match (saving, ours) {
                (Saving::String, true) => save_string(cpu, k, nm, flags, sp)?,
                (Saving::String, false) => cpu.call(original, &[k, nm, flags, sp]),
                (Saving::Data, true) => save_data(cpu, k, nm, flags, sp, size)?,
                (Saving::Data, false) => cpu.call(original, &[k, nm, flags, sp, size]),
                (Saving::Value, true) => save_value(cpu, k, nm, flags, s + 0x200)?,
                (Saving::Value, false) => cpu.call(original, &[k, nm, flags, value]),
            };
            let last = import(cpu, GET_LAST_ERROR, &[]);
            let vals = TEST_KEYS.iter().flat_map(|k| values_under(k)).collect();
            Some(([r, rd(ERROR), last], vals))
        };
        let theirs = run(cpu, false);
        let ours = run(cpu, true);
        if theirs != ours {
            r = Err(format!("{which} case {t} ({key:?}, {name:?}, {flags:#x}, {} bytes, given {given}, size {size}, value {value:#x}): Storm's {:x?}, ours {:x?}", string.len(), theirs.map(|t| (t.0, t.1.len())), ours.map(|o| (o.0, o.1.len()))));
            break;
        }
    }
    crate::win::heap::free(scratch);
    clear_test_keys();
    r
}

pub const SAVE_STRING: super::Replacement = super::Replacement {
    eax: false,
    name: "SRegSaveString",
    at: 0x1502_FBB0,
    starts: &[0x55, 0x8B, 0x6C, 0x24, 0x0C, 0x8A, 0x4D, 0x00, 0x56],
    pop: 16,
    handler: save_string_r,
    check: Some(check_save_string),
};

pub const SAVE_DATA: super::Replacement = super::Replacement {
    eax: false,
    name: "SRegSaveData",
    at: 0x1502_FB50,
    starts: &[0x8B, 0x4C, 0x24, 0x04, 0x8A, 0x01, 0xF6, 0xD8, 0x56],
    pop: 20,
    handler: save_data_r,
    check: Some(check_save_data),
};

pub const SAVE_VALUE: super::Replacement = super::Replacement {
    eax: false,
    name: "SRegSaveValue",
    at: 0x1502_FC10,
    starts: &[0x8B, 0x4C, 0x24, 0x04, 0x8A, 0x01, 0xF6, 0xD8, 0x56],
    pop: 16,
    handler: save_value_r,
    check: Some(check_save_value),
};
