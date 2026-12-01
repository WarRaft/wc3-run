//! advapi32: the registry (kept in memory for now: what the game writes it
//! reads back in the same run), and the security calls it makes.

use super::*;

/// Keys by their full path (lowercase) → their values (name lowercase →
/// type, data).
type Values = HashMap<String, (u32, Vec<u8>)>;
static KEYS: Mutex<Option<HashMap<String, Values>>> = Mutex::new(None);
/// Open key handles → paths.
static OPEN: Mutex<Option<HashMap<u32, String>>> = Mutex::new(None);
static NEXT: Mutex<u32> = Mutex::new(0x1000);

fn path_of(h: u32) -> Option<String> {
    match h {
        0x8000_0000 => Some("hkcr".into()),
        0x8000_0001 => Some("hkcu".into()),
        0x8000_0002 => Some("hklm".into()),
        0x8000_0003 => Some("hku".into()),
        _ => OPEN.lock().unwrap().as_ref()?.get(&h).cloned(),
    }
}

fn open(c: &Call, parent: u32, sub: u32, out: u32, create: bool) -> u64 {
    let Some(p) = path_of(parent) else { return 6 };
    let sub = cstr(sub).to_ascii_lowercase();
    let path = if sub.is_empty() { p } else { format!("{p}\\{}", sub.trim_matches('\\')) };
    let mut keys = KEYS.lock().unwrap();
    let keys = keys.get_or_insert_default();
    if !keys.contains_key(&path) {
        if !create {
            log::debug!("RegOpenKey({path}): none");
            return 2;
        }
        keys.insert(path.clone(), HashMap::new());
    }
    let mut n = NEXT.lock().unwrap();
    let h = *n;
    *n += 4;
    OPEN.lock().unwrap().get_or_insert_default().insert(h, path);
    unsafe { mem::write_u32(out, h) };
    let _ = c;
    0
}

/// A DWORD put in a key (made if missing) before the game runs: what it
/// finds there as if a user had set it (`path` lowercase, as kept).
pub fn set_dword(path: &str, name: &str, v: u32) {
    KEYS.lock().unwrap().get_or_insert_default().entry(path.to_string()).or_default().insert(name.to_ascii_lowercase(), (4, v.to_le_bytes().to_vec()));
}

pub fn get(name: &str) -> Imp {
    match name {
        "RegOpenKeyExA" => stdcall(5, |c| open(c, c.arg(0), c.arg(1), c.arg(4), false)),
        "RegOpenKeyA" => stdcall(3, |c| open(c, c.arg(0), c.arg(1), c.arg(2), false)),
        "RegCreateKeyExA" => stdcall(9, |c| {
            let r = open(c, c.arg(0), c.arg(1), c.arg(7), true);
            if c.arg(8) != 0 {
                unsafe { mem::write_u32(c.arg(8), 2) };
            }
            r
        }),
        "RegCreateKeyA" => stdcall(3, |c| open(c, c.arg(0), c.arg(1), c.arg(2), true)),
        "RegCloseKey" => stdcall(1, |c| {
            OPEN.lock().unwrap().get_or_insert_default().remove(&c.arg(0));
            0
        }),
        "RegQueryValueExA" => stdcall(6, |c| {
            let Some(p) = path_of(c.arg(0)) else { return 6 };
            let v = cstr(c.arg(1)).to_ascii_lowercase();
            let keys = KEYS.lock().unwrap();
            let Some((kind, data)) = keys.as_ref().and_then(|k| k.get(&p)).and_then(|k| k.get(&v)).cloned() else {
                log::debug!("RegQueryValue({p}\\{v}): none");
                return 2;
            };
            if c.arg(3) != 0 {
                unsafe { mem::write_u32(c.arg(3), kind) };
            }
            let size_at = c.arg(5);
            if size_at != 0 {
                let cap = unsafe { mem::read_u32(size_at) };
                unsafe { mem::write_u32(size_at, data.len() as u32) };
                if c.arg(4) != 0 {
                    if cap < data.len() as u32 {
                        return 234;
                    }
                    unsafe { mem::write(c.arg(4), &data) };
                }
            }
            0
        }),
        "RegSetValueExA" => stdcall(6, |c| {
            let Some(p) = path_of(c.arg(0)) else { return 6 };
            let v = cstr(c.arg(1)).to_ascii_lowercase();
            let data = unsafe { mem::slice(c.arg(4), c.arg(5)) }.to_vec();
            log::debug!("RegSetValue({p}\\{v}) = {data:02x?}");
            KEYS.lock().unwrap().get_or_insert_default().entry(p).or_default().insert(v, (c.arg(3), data));
            0
        }),
        "RegDeleteValueA" => stdcall(2, |_| 0),
        "AllocateAndInitializeSid" => stdcall(11, |c| {
            unsafe { mem::write_u32(c.arg(10), heap::alloc(16)) };
            1
        }),
        "FreeSid" => stdcall(1, |c| {
            heap::free(c.arg(0));
            0
        }),
        "InitializeAcl" | "AddAccessDeniedAce" | "AddAccessAllowedAce" => stdcall(if name == "InitializeAcl" { 3 } else { 4 }, |_| 1),
        "SetSecurityInfo" => stdcall(7, |_| 0),
        _ => None,
    }
}
