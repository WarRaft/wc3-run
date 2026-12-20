//! advapi32: the registry, kept in memory (what the game writes it reads
//! back in the same run); with `WC3RUN_REGISTRY=<file>` the game's own key
//! (`HKCU\Software\Blizzard Entertainment\Warcraft III`: its options,
//! sound, video ...) read from that file at the start and written to it as
//! the game sets a value: a launcher's players keep their options (Windows
//! keeps them in its registry). Without it each run starts as a new
//! install (the tests'). And the security calls the game makes.

use super::*;

/// Keys by their full path (lowercase) → their values (name lowercase →
/// type, data).
type Values = HashMap<String, (u32, Vec<u8>)>;
static KEYS: Mutex<Option<HashMap<String, Values>>> = Mutex::new(None);

/// The game's own key: what's kept in `WC3RUN_REGISTRY`'s file.
const GAME_KEY: &str = "hkcu\\software\\blizzard entertainment\\warcraft iii";

fn kept_file() -> Option<std::path::PathBuf> {
    std::env::var_os("WC3RUN_REGISTRY").filter(|v| !v.is_empty()).map(Into::into)
}

/// The keys, the kept ones read the first time.
fn keys() -> std::sync::MutexGuard<'static, Option<HashMap<String, Values>>> {
    let mut k = KEYS.lock().unwrap();
    if k.is_none() {
        let text = kept_file().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
        *k = Some(read_kept(&text));
    }
    k
}

/// A kept file's keys: `[key]` sections of `name=type,value` (a DWORD's
/// number, else its bytes in hex, quoted); only the game's key's.
fn read_kept(text: &str) -> HashMap<String, Values> {
    let doc = bni_rs::parse_text(text);
    let mut out: HashMap<String, Values> = HashMap::new();
    for s in doc.sections.iter().filter(|s| s.name.text == GAME_KEY || s.name.text.starts_with(&format!("{GAME_KEY}\\"))) {
        let values = out.entry(s.name.text.clone()).or_default();
        for i in &s.items {
            let (Some(k), [kind, v]) = (&i.key, i.fields.as_slice()) else { continue };
            let Ok(kind) = kind.text().trim().parse::<u32>() else { continue };
            let data = if kind == 4 {
                let Ok(n) = v.text().trim().parse::<u32>() else { continue };
                n.to_le_bytes().to_vec()
            } else {
                let Ok(hex) = bni_rs::string::unquote(v) else { continue };
                let Some(b) = (0..hex.len() / 2).map(|j| u8::from_str_radix(hex.get(j * 2..j * 2 + 2)?, 16).ok()).collect::<Option<Vec<u8>>>() else { continue };
                b
            };
            values.insert(k.text.to_ascii_lowercase(), (kind, data));
        }
    }
    out
}

/// The game's key as a kept file's text, sorted.
fn write_kept(keys: &HashMap<String, Values>) -> String {
    let mut paths: Vec<&String> = keys.keys().filter(|p| *p == GAME_KEY || p.starts_with(&format!("{GAME_KEY}\\"))).collect();
    paths.sort();
    let mut out = String::from("// The game's options, as wc3-run keeps its registry (WC3RUN_REGISTRY).\n");
    for p in paths {
        let mut values: Vec<_> = keys[p].iter().collect();
        values.sort();
        out += &format!("\n[{p}]\n");
        for (name, (kind, data)) in values {
            let v = match (kind, <[u8; 4]>::try_from(data.as_slice())) {
                (4, Ok(b)) => u32::from_le_bytes(b).to_string(),
                _ => bni_rs::string::quote(&data.iter().map(|b| format!("{b:02x}")).collect::<String>()),
            };
            out += &format!("{name}={kind},{v}\n");
        }
    }
    out
}

/// The game's key written to the kept file (when there's one).
fn keep(keys: &HashMap<String, Values>) {
    let Some(f) = kept_file() else { return };
    if let Some(dir) = f.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = std::fs::write(&f, write_kept(keys)) {
        log::warn!("the registry not kept in {}: {e}", f.display());
    }
}
/// Open key handles → paths, and the rights each was opened with (the
/// roots: all).
static OPEN: Mutex<Option<HashMap<u32, String>>> = Mutex::new(None);
static RIGHTS: Mutex<Option<HashMap<u32, u32>>> = Mutex::new(None);
/// KEY_SET_VALUE; the rights RegOpenKeyA and RegCreateKeyA open with.
const SET_VALUE: u32 = 2;
const ALL_RIGHTS: u32 = 0xF_003F;

fn rights_of(h: u32) -> u32 {
    if h & 0x8000_0000 != 0 && path_of(h).is_some() {
        return ALL_RIGHTS;
    }
    RIGHTS.lock().unwrap().as_ref().and_then(|r| r.get(&h).copied()).unwrap_or(0)
}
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

fn open(c: &Call, parent: u32, sub: u32, out: u32, create: bool, rights: u32) -> u64 {
    let Some(p) = path_of(parent) else { return 6 };
    let sub = cstr(sub).to_ascii_lowercase();
    let path = if sub.is_empty() { p } else { format!("{p}\\{}", sub.trim_matches('\\')) };
    let mut keys = keys();
    let keys = keys.get_or_insert_default();
    // A root, or a key with keys under it (Windows keeps every key on the
    // way; ours only those with values set or made): there.
    let under = format!("{path}\\");
    let there = keys.contains_key(&path) || !path.contains('\\') || keys.keys().any(|k| k.starts_with(&under));
    if !there {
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
    RIGHTS.lock().unwrap().get_or_insert_default().insert(h, rights);
    unsafe { mem::write_u32(out, h) };
    let _ = c;
    0
}

/// A DWORD put in a key (made if missing) before the game runs: what it
/// finds there as if a user had set it (`path` lowercase, as kept).
pub fn set_dword(path: &str, name: &str, v: u32) {
    keys().get_or_insert_default().entry(path.to_string()).or_default().insert(name.to_ascii_lowercase(), (4, v.to_le_bytes().to_vec()));
}

/// A value put in a key (made if missing; `path` lowercase, as kept),
/// not kept in `WC3RUN_REGISTRY`'s file: a self-test's.
pub fn set_value(path: &str, name: &str, kind: u32, data: &[u8]) {
    keys().get_or_insert_default().entry(path.to_string()).or_default().insert(name.to_ascii_lowercase(), (kind, data.to_vec()));
}

/// A key's and those under it's values (`path` lowercase), sorted: a
/// self-test's.
pub fn values_under(path: &str) -> Vec<(String, String, u32, Vec<u8>)> {
    let under = format!("{path}\\");
    let keys = keys();
    let mut v: Vec<_> = keys
        .as_ref()
        .into_iter()
        .flat_map(|k| k.iter())
        .filter(|(k, _)| *k == path || k.starts_with(&under))
        .flat_map(|(k, vals)| vals.iter().map(move |(n, (t, d))| (k.clone(), n.clone(), *t, d.clone())))
        .collect();
    v.sort();
    v
}

/// A key and those under it taken away (`path` lowercase): a self-test's.
pub fn remove_key(path: &str) {
    let under = format!("{path}\\");
    keys().get_or_insert_default().retain(|k, _| k != path && !k.starts_with(&under));
}

/// Whether a key is there (`path` lowercase; it, or one under it): a
/// self-test's.
pub fn has_key(path: &str) -> bool {
    let under = format!("{path}\\");
    keys().as_ref().is_some_and(|k| k.keys().any(|k| k == path || k.starts_with(&under)))
}

/// RegDeleteKeyA as Windows answers (checked on the VM): the subkey's
/// parts (empty ones, as a doubled or last backslash, dropped; a leading
/// backslash ERROR_BAD_PATHNAME), none (the key itself) or one with keys
/// under it ERROR_ACCESS_DENIED, one not there ERROR_FILE_NOT_FOUND; else
/// it and its values gone.
fn delete_key(parent: u32, sub: u32) -> u64 {
    let Some(p) = path_of(parent) else { return 6 };
    let mut keys = keys();
    let keys = keys.get_or_insert_default();
    let (r, path) = delete_in(keys, &p, &cstr(sub));
    if r == 0 && (path == GAME_KEY || path.starts_with(&format!("{GAME_KEY}\\"))) {
        keep(keys);
    }
    r as u64
}

/// RegDeleteValueA as Windows answers (checked on the VM): a handle not
/// opened with KEY_SET_VALUE ERROR_ACCESS_DENIED (before all else); a
/// value not there (its name's case aside; "" the default one)
/// ERROR_FILE_NOT_FOUND; else it gone.
fn delete_value(h: u32, name: u32) -> u64 {
    let Some(p) = path_of(h) else { return 6 };
    if rights_of(h) & SET_VALUE == 0 {
        return 5;
    }
    let name = if name == 0 { String::new() } else { cstr(name).to_ascii_lowercase() };
    let mut keys = keys();
    let keys = keys.get_or_insert_default();
    if keys.get_mut(&p).and_then(|v| v.remove(&name)).is_none() {
        return 2;
    }
    if p == GAME_KEY || p.starts_with(&format!("{GAME_KEY}\\")) {
        keep(keys);
    }
    0
}

/// RegDeleteKeyA's answer on the keys, and the path it took.
fn delete_in(keys: &mut HashMap<String, Values>, p: &str, sub: &str) -> (u32, String) {
    let sub = sub.to_ascii_lowercase();
    if sub.starts_with('\\') {
        return (161, String::new());
    }
    let parts: Vec<&str> = sub.split('\\').filter(|s| !s.is_empty()).collect();
    if parts.is_empty() {
        return (5, String::new());
    }
    let path = format!("{p}\\{}", parts.join("\\"));
    let under = format!("{path}\\");
    if keys.keys().any(|k| k.starts_with(&under)) {
        return (5, path);
    }
    if keys.remove(&path).is_none() {
        return (2, path);
    }
    // Its parent stays (ours kept only through the keys under it).
    if let Some((parent, _)) = path.rsplit_once('\\')
        && parent.contains('\\')
    {
        keys.entry(parent.to_string()).or_default();
    }
    (0, path)
}

pub fn get(name: &str) -> Imp {
    match name {
        "RegOpenKeyExA" => stdcall(5, |c| open(c, c.arg(0), c.arg(1), c.arg(4), false, c.arg(3))),
        "RegOpenKeyA" => stdcall(3, |c| open(c, c.arg(0), c.arg(1), c.arg(2), false, ALL_RIGHTS)),
        "RegCreateKeyExA" => stdcall(9, |c| {
            let r = open(c, c.arg(0), c.arg(1), c.arg(7), true, c.arg(5));
            if c.arg(8) != 0 {
                unsafe { mem::write_u32(c.arg(8), 2) };
            }
            r
        }),
        "RegCreateKeyA" => stdcall(3, |c| open(c, c.arg(0), c.arg(1), c.arg(2), true, ALL_RIGHTS)),
        "RegCloseKey" => stdcall(1, |c| {
            OPEN.lock().unwrap().get_or_insert_default().remove(&c.arg(0));
            RIGHTS.lock().unwrap().get_or_insert_default().remove(&c.arg(0));
            0
        }),
        "RegQueryValueExA" => stdcall(6, |c| {
            let Some(p) = path_of(c.arg(0)) else { return 6 };
            let v = cstr(c.arg(1)).to_ascii_lowercase();
            let keys = keys();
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
            let mut keys = keys();
            let keys = keys.get_or_insert_default();
            let ours = p == GAME_KEY || p.starts_with(&format!("{GAME_KEY}\\"));
            let was = keys.entry(p).or_default().insert(v, (c.arg(3), data.clone()));
            if ours && was.as_ref().is_none_or(|w| w.1 != data || w.0 != c.arg(3)) {
                keep(keys);
            }
            0
        }),
        "RegFlushKey" => stdcall(1, |c| if path_of(c.arg(0)).is_some() { 0 } else { 6 }),
        "RegDeleteValueA" => stdcall(2, |c| delete_value(c.arg(0), c.arg(1))),
        "RegDeleteKeyA" => stdcall(2, |c| delete_key(c.arg(0), c.arg(1))),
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

#[cfg(test)]
mod tests {
    use super::*;

    /// RegDeleteKeyA's answers as Windows gave them on the VM (HKCU opened
    /// with no subkey, KEY_READ).
    #[test]
    fn delete_key_as_windows() {
        let mut k: HashMap<String, Values> = HashMap::new();
        for p in ["a\\b", "c", "d", "e"] {
            k.entry(format!("hkcu\\software\\wc3t\\{p}")).or_default();
        }
        k.get_mut("hkcu\\software\\wc3t\\e").unwrap().insert("v".into(), (4, vec![1, 0, 0, 0]));
        let mut del = |s: &str| delete_in(&mut k, "hkcu", s).0;
        assert_eq!(del("Software\\wc3t\\none"), 2);
        assert_eq!(del("Software\\wc3t\\a"), 5);
        assert_eq!(del("Software\\wc3t\\c"), 0);
        assert_eq!(del("SOFTWARE\\WC3T\\A\\B"), 0);
        assert_eq!(del("Software\\wc3t\\e"), 0);
        assert_eq!(del("Software\\wc3t\\d\\"), 0);
        assert_eq!(del("Software\\\\wc3t\\\\a"), 0);
        assert_eq!(del("\\Software\\wc3t\\a"), 161);
        assert_eq!(del(""), 5);
        assert_eq!(del("Software\\wc3t-none\\x"), 2);
    }

    #[test]
    fn the_game_key_kept_and_read_back() {
        let mut k: HashMap<String, Values> = HashMap::new();
        let sound = format!("{GAME_KEY}\\sound");
        k.entry(sound.clone()).or_default().insert("sfxvolume".into(), (4, 37u32.to_le_bytes().to_vec()));
        k.entry(format!("{GAME_KEY}\\string")).or_default().insert("userbnet".into(), (1, b"\"\xff,a\0".to_vec()));
        k.entry("hklm\\software\\other".into()).or_default().insert("x".into(), (4, vec![1, 0, 0, 0]));
        let text = write_kept(&k);
        assert!(text.contains("sfxvolume=4,37"), "{text}");
        let back = read_kept(&text);
        assert_eq!(back.len(), 2, "the game's key alone");
        assert_eq!(back[&sound]["sfxvolume"], (4, 37u32.to_le_bytes().to_vec()));
        assert_eq!(back[&format!("{GAME_KEY}\\string")]["userbnet"], (1, b"\"\xff,a\0".to_vec()));
    }
}
