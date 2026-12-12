//! The game's FDF reader for a map's files (Game.dll 1.26a, `IFDFile.cpp`,
//! `FDFile.cpp`): a TOC read into the game's tables of frame definitions,
//! the game's kept (`BlzLoadTOCFile`); a file of ours read the same from
//! memory (Storm's SFileLoadFile, #279, given its text for our names):
//! the definitions `BlzCreateFrameByType` makes frames of. What the game
//! says of them goes to wc3-run's log (FramedefErrors.log's lines).

use crate::cpu::{Call, Cpu};
use crate::{hook, mem};

/// A TOC's FDF files read into the tables of frame definitions
/// (fastcall: the file, the table of strings; the table of frames, the
/// status), the tables kept: what the
/// engine's start calls (+0x5c8510) after clearing them.
pub(crate) const LOAD_TOC: u32 = 0x6F5D_8DE0;
pub(crate) const STRINGS: u32 = 0x6FAC_D214;
pub(crate) const FRAMES: u32 = 0x6FAC_D264;

/// A status for the FDF reader (CFrameDefStatus's place): its vtable's
/// +0xC the log (this, level, format, ...: printf's %s and numbers),
/// each said to `say`; any other slot said in the log when called.
pub fn status(cpu: &mut dyn Cpu, say: std::sync::Arc<dyn Fn(u32, String) + Send + Sync>) -> Result<u32, String> {
    let vtable = crate::win::heap::alloc(16 * 4);
    for slot in 0..16u32 {
        let h: crate::cpu::Handler = if slot == 3 {
            let say = say.clone();
            std::sync::Arc::new(move |c: &mut Call| {
                let format = unsafe { mem::read_text(c.arg(2)) };
                let mut out = String::new();
                let (mut next, mut chars) = (3u32, format.chars().peekable());
                while let Some(ch) = chars.next() {
                    if ch != '%' {
                        out.push(ch);
                        continue;
                    }
                    let mut spec = String::new();
                    while let Some(&n) = chars.peek() {
                        chars.next();
                        if n.is_ascii_alphabetic() || n == '%' {
                            spec.push(n);
                            break;
                        }
                    }
                    match spec.as_str() {
                        "%" => out.push('%'),
                        "s" => {
                            let p = c.arg(next);
                            next += 1;
                            out += &if p == 0 { "(null)".to_string() } else { unsafe { mem::read_text(p) } };
                        }
                        _ => {
                            out += &(c.arg(next) as i32).to_string();
                            next += 1;
                        }
                    }
                }
                say(c.arg(1), out);
                0
            })
        } else {
            std::sync::Arc::new(move |_c: &mut Call| {
                log::info!("fdf: the status's slot {slot} called");
                0
            })
        };
        let t = cpu.thunk(0, h).map_err(|e| e.to_string())?;
        unsafe { mem::write_u32(vtable + slot * 4, t) };
    }
    let status = crate::win::heap::alloc(64);
    unsafe { mem::write_u32(status, vtable) };
    Ok(status)
}

/// The status a map's files are read with: what the game says in
/// wc3-run's log (the game writes its own nowhere a map's maker sees).
fn log_status(cpu: &mut dyn Cpu) -> u32 {
    static STATUS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    match STATUS.load(std::sync::atomic::Ordering::Relaxed) {
        0 => {
            let s = status(cpu, std::sync::Arc::new(|_, out: String| log::warn!("FDF: {}", out.trim_end()))).unwrap_or_else(|e| {
                log::error!("fdf: the status: {e}");
                0
            });
            STATUS.store(s, std::sync::atomic::Ordering::Relaxed);
            s
        }
        s => s,
    }
}


/// One FDF file read into the tables (fastcall: the file, the strings'
/// table; the frames' table, the status): a TOC's line, an `IncludeFile`.
/// Its +0x6facd2f0 says a TOC is being read: not set, it clears the
/// tables first (the engine's start's own reading).
const LOAD_FILE: u32 = 0x6F5D_8CA0;
const READING_TOC: u32 = 0x6FAC_D2F0;

/// Our files, by their names (lower-cased): what SFileLoadFile gives for
/// them.
static OURS: std::sync::Mutex<std::collections::BTreeMap<String, Vec<u8>>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

/// Storm's SFileLoadFile (#279: the name, where the buffer goes, where
/// its size goes, the bytes more allocated (zeros), an OVERLAPPED;
/// stdcall) hooked once, the first time a file of ours is read: one of
/// ours given from memory in a buffer of SMemAlloc's (#401: the size,
/// a file and line, flags; 8 zeroed), as Storm's is (SFileUnloadFile
/// frees it); any other Storm's.
fn hook_load_file(cpu: &mut dyn Cpu) -> bool {
    static ORIGINAL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    if ORIGINAL.load(std::sync::atomic::Ordering::Relaxed) != 0 {
        return true;
    }
    let Some(storm) = crate::loader::find("storm.dll") else { return false };
    let (Some(load), Some(alloc)) = (crate::loader::export(storm, "#279"), crate::loader::export(storm, "#401")) else { return false };
    let handler: crate::cpu::Handler = std::sync::Arc::new(move |c: &mut Call| {
        let args = [c.arg(0), c.arg(1), c.arg(2), c.arg(3), c.arg(4)];
        let name = if args[0] == 0 { String::new() } else { unsafe { mem::read_text(args[0]) }.to_ascii_lowercase() };
        let ours = OURS.lock().unwrap().get(&name).cloned();
        let Some(bytes) = ours else {
            return c.cpu.call(ORIGINAL.load(std::sync::atomic::Ordering::Relaxed), &args) as u64;
        };
        let here = guest_cstr("wc3-run fdf");
        let b = c.cpu.call(alloc, &[bytes.len() as u32 + args[3], here, 0, 8]);
        crate::win::heap::free(here);
        if b == 0 {
            return 0;
        }
        unsafe {
            mem::write(b, &bytes);
            if args[1] != 0 {
                mem::write_u32(args[1], b);
            }
            if args[2] != 0 {
                mem::write_u32(args[2], bytes.len() as u32);
            }
        }
        1
    });
    match hook::switchable(cpu, load, 20, handler, true) {
        Ok(sw) => {
            ORIGINAL.store(sw.original, std::sync::atomic::Ordering::Relaxed);
            true
        }
        Err(e) => {
            log::error!("fdf: Storm's SFileLoadFile: {e}");
            false
        }
    }
}

fn guest_cstr(s: &str) -> u32 {
    let a = crate::win::heap::alloc(s.len() as u32 + 1);
    unsafe {
        mem::write(a, s.as_bytes());
        mem::write(a + s.len() as u32, &[0]);
    }
    a
}

/// A TOC (the map's, the game's archives') read into the tables: whether
/// it was.
pub fn read_toc(cpu: &mut dyn Cpu, file: &str) -> bool {
    let status = log_status(cpu);
    let s = guest_cstr(file);
    let r = hook::call_fast(cpu, LOAD_TOC, s, STRINGS, &[FRAMES, status]);
    crate::win::heap::free(s);
    r != 0
}

/// A file of ours (its name, its text) read into the tables as a TOC's
/// line is: whether it was.
pub fn read_ours(cpu: &mut dyn Cpu, name: &str, text: &str) -> bool {
    if !hook_load_file(cpu) {
        return false;
    }
    OURS.lock().unwrap().insert(name.to_ascii_lowercase(), text.as_bytes().to_vec());
    let status = log_status(cpu);
    let s = guest_cstr(name);
    let toc = unsafe { mem::read_u32(READING_TOC) };
    unsafe { mem::write_u32(READING_TOC, 1) };
    let r = hook::call_fast(cpu, LOAD_FILE, s, STRINGS, &[FRAMES, status]);
    unsafe { mem::write_u32(READING_TOC, toc) };
    crate::win::heap::free(s);
    OURS.lock().unwrap().remove(&name.to_ascii_lowercase());
    r != 0
}

/// A frame definition by name (thiscall on the frames' table: the name).
const DEFINITION: u32 = 0x6F5C_7920;

/// A definition's flags (+0x48): 2 a CFrame's, 0x8000000 a CSimpleFrame's.
pub fn definition(cpu: &mut dyn Cpu, name: &str) -> Option<u32> {
    let s = guest_cstr(name);
    let d = hook::call_fast(cpu, DEFINITION, FRAMES, 0, &[s]);
    crate::win::heap::free(s);
    (d != 0).then(|| unsafe { mem::read_u32(d + 0x48) })
}

/// The definition `BlzCreateFrameByType` makes a frame of: a type's,
/// inheriting another's (none: ""), read once a run as a file of ours;
/// its name ours (the frame's renamed after). None: the game refused it
/// (said in the log: a type it hasn't, one to inherit it hasn't or of
/// another type).
pub fn by_type(cpu: &mut dyn Cpu, kind: &str, inherits: &str) -> Option<String> {
    let name = format!("wc3run:{kind}:{inherits}");
    if definition(cpu, &name).is_some() {
        return Some(name);
    }
    // FDF's strings have no escapes (a backslash is itself): a quote or
    // a line's end can't be in one.
    if [kind, inherits].iter().any(|s| s.contains(['"', '\n', '\r'])) {
        log::warn!("fdf: {kind:?}, {inherits:?}: a quote or a line's end can't be in an FDF string");
        return None;
    }
    // The game says so too, but leaves one inheriting nothing.
    if !inherits.is_empty() && definition(cpu, inherits).is_none() {
        log::warn!("fdf: {kind:?}: no definition {inherits:?} to inherit (its FDF not in a TOC read?)");
        return None;
    }
    let text = if inherits.is_empty() { format!("Frame \"{kind}\" \"{name}\" {{\n}}\n") } else { format!("Frame \"{kind}\" \"{name}\" INHERITS WITHCHILDREN \"{inherits}\" {{\n}}\n") };
    let file = format!("wc3run\\{}.fdf", name.replace(':', "_"));
    read_ours(cpu, &file, &text);
    definition(cpu, &name).map(|_| name)
}
