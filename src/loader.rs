//! Loads PE modules into the guest: the game's own (`Game.dll`,
//! `mss32.dll` ... found in the game's folders; Storm.dll is normally
//! `game::sstart`'s image, its file not read) mapped at their bases,
//! relocated, their imports bound; the system's DLLs are ours (`win`).

use crate::cpu::Cpu;
use crate::{mem, pe, win};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

pub struct Module {
    /// The file's name, lowercase (`game.dll`).
    pub name: String,
    pub path: PathBuf,
    pub base: u32,
    pub size: u32,
    exports: HashMap<String, u32>,
    ordinals: HashMap<u32, u32>,
}

struct Loader {
    dirs: Vec<PathBuf>,
    modules: Vec<Module>,
}

static LOADER: Mutex<Loader> = Mutex::new(Loader { dirs: Vec::new(), modules: Vec::new() });

/// A folder the game's modules are looked for in.
pub fn add_dir(dir: impl Into<PathBuf>) {
    LOADER.lock().unwrap().dirs.push(dir.into());
}

/// A module's file name from a path as the guest gives it, lowercase.
fn file_name(name: &str) -> String {
    let n = name.rsplit(['\\', '/']).next().unwrap_or(name).to_ascii_lowercase();
    if n.contains('.') { n } else { n + ".dll" }
}

/// The file `name` (lowercase) in the first of `dirs` that has it.
pub fn file_in(dirs: &[PathBuf], name: &str) -> Option<PathBuf> {
    dirs.iter().find_map(|d| std::fs::read_dir(d).ok()?.flatten().find(|e| e.file_name().to_string_lossy().to_ascii_lowercase() == name).map(|e| e.path()))
}

/// The module of the game's named `name` (a path or a name), loaded with
/// what it imports and initialized (`DllMain`) if it wasn't; its base.
/// `Ok(None)`: no such file of the game's.
///
/// `at_start`: loaded as the process starts, as what the program imports
/// (`Storm.dll`). `DllMain` is told so as Windows tells it (`lpReserved` not
/// NULL); Storm checks: loaded later (`LoadLibrary`) it builds its MPQ
/// crypt table from another seed, and finds no file in any archive.
pub fn load(cpu: &mut dyn Cpu, name: &str, at_start: bool) -> Result<Option<u32>, String> {
    let mut inits = Vec::new();
    let base = {
        let mut l = LOADER.lock().unwrap();
        // A path (`C:\Warcraft III\redist\miles\Mp3dec.asi`): that file.
        if name.contains(['\\', '/']) {
            let p = crate::win::fs::host(name);
            if p.is_file()
                && let Some(d) = p.parent()
                    && !l.dirs.iter().any(|x| x == d) {
                        l.dirs.push(d.to_path_buf());
                    }
        }
        l.load(cpu, &file_name(name), &mut inits)?
    };
    crate::hook::stops_from_env_once(cpu);
    crate::hook::probes_from_env_once(cpu);
    crate::hook::desync_check_once(cpu);
    crate::game::join::install_once(cpu);
    crate::game::load_save::install_once(cpu);
    for (entry, base, name) in inits {
        log::debug!("DllMain {name}");
        let storm = name.eq_ignore_ascii_case("storm.dll");
        if storm && crate::game::sstart::start(cpu, base, at_start)? {
            continue;
        }
        if cpu.call(entry, &[base, 1, at_start as u32]) == 0 {
            return Err(format!("{name}: DllMain failed"));
        }
        if storm {
            crate::game::sstart::check_after();
        }
    }
    // After DllMain: the constants Game.dll computes as it starts (the
    // natives' and the trigonometry's) are there for the checks.
    crate::game::install_once(cpu);
    Ok(base)
}

/// A loaded module's base by its name (`GetModuleHandle`).
pub fn find(name: &str) -> Option<u32> {
    let n = file_name(name);
    LOADER.lock().unwrap().modules.iter().find(|m| m.name == n).map(|m| m.base)
}

/// Whether `addr` is in a module of the game's.
pub fn loaded(addr: u32) -> bool {
    LOADER.lock().unwrap().modules.iter().any(|m| addr >= m.base && addr - m.base < m.size)
}

/// The base of the module `addr` is in, if one is.
pub fn base_of(addr: u32) -> Option<u32> {
    LOADER.lock().unwrap().modules.iter().find(|m| addr >= m.base && addr - m.base < m.size).map(|m| m.base)
}

/// The program's module, with no file of its own: War3.exe at its base,
/// headers and nothing more (no code: [`crate::play`] does what it did).
pub fn program(dir: &std::path::Path) -> Result<u32, String> {
    const BASE: u32 = 0x40_0000;
    const SIZE: u32 = 0x1000;
    mem::map_at(BASE, SIZE, true).map_err(|e| format!("the program's headers: {e}"))?;
    unsafe {
        mem::write(BASE, b"MZ");
        mem::write_u32(BASE + 0x3C, 0x80);
        // PE, i386, no sections, its optional header's size; an executable.
        mem::write(BASE + 0x80, b"PE\0\0\x4C\x01");
        mem::write_u32(BASE + 0x94, 0x0102_00E0);
        // PE32 and its base, its size, its headers', a window's program.
        for (at, v) in [(0x98, 0x10B), (0xB4, BASE), (0xB8, 0x1000), (0xBC, 0x200), (0xD0, SIZE), (0xD4, 0x200), (0xDC, 2), (0xF4, 16)] {
            mem::write_u32(BASE + at, v);
        }
    }
    LOADER.lock().unwrap().modules.push(Module {
        name: "war3.exe".into(),
        path: dir.join("War3.exe"),
        base: BASE,
        size: SIZE,
        exports: HashMap::new(),
        ordinals: HashMap::new(),
    });
    Ok(BASE)
}

/// A loaded module's path.
pub fn path(base: u32) -> Option<PathBuf> {
    LOADER.lock().unwrap().modules.iter().find(|m| m.base == base).map(|m| m.path.clone())
}

/// A loaded module's export, by name or `#ordinal` (`GetProcAddress`).
pub fn export(base: u32, name: &str) -> Option<u32> {
    let l = LOADER.lock().unwrap();
    let m = l.modules.iter().find(|m| m.base == base)?;
    match name.strip_prefix('#') {
        Some(o) => m.ordinals.get(&o.parse().ok()?).copied(),
        None => m.exports.get(name).copied(),
    }
}

/// `Game.dll+0x1234` for a guest address in a module of the game's.
/// [`describe`], unless the loader is busy (a fault's handler: `crate::crash`).
pub fn try_describe(addr: u32) -> Option<String> {
    let l = LOADER.try_lock().ok()?;
    Some(match l.modules.iter().find(|m| addr >= m.base && addr - m.base < m.size) {
        Some(m) => format!("{}+{:#x}", m.name, addr - m.base),
        None => format!("{addr:#x}"),
    })
}

pub fn describe(addr: u32) -> String {
    let l = LOADER.lock().unwrap();
    match l.modules.iter().find(|m| addr >= m.base && addr - m.base < m.size) {
        Some(m) => format!("{}+{:#x}", m.name, addr - m.base),
        None => format!("{addr:#x}"),
    }
}

impl Loader {
    fn find_file(&self, name: &str) -> Option<PathBuf> {
        file_in(&self.dirs, name)
    }

    fn load(&mut self, cpu: &mut dyn Cpu, name: &str, inits: &mut Vec<(u32, u32, String)>) -> Result<Option<u32>, String> {
        if let Some(m) = self.modules.iter().find(|m| m.name == name) {
            return Ok(Some(m.base));
        }
        // Miles is ours (win/mss32.rs) unless WC3RUN_MILES=1.
        if name.eq_ignore_ascii_case("mss32.dll") && !std::env::var("WC3RUN_MILES").is_ok_and(|v| v == "1") {
            return Ok(None);
        }
        // Intel's JPEG library too (game/jpeg.rs) unless WC3RUN_IJL=1.
        if name.eq_ignore_ascii_case("ijl15.dll") && !std::env::var("WC3RUN_IJL").is_ok_and(|v| v == "1") {
            return Ok(None);
        }
        // Storm.dll too (game/sstart.rs) unless its file is needed.
        if name.eq_ignore_ascii_case("storm.dll")
            && let Some(m) = crate::game::sstart::image(cpu, &self.dirs)?
        {
            let path = self.find_file(name).or_else(|| Some(self.dirs.first()?.join("Storm.dll"))).unwrap_or_default();
            self.modules.push(Module { name: name.to_string(), path, base: m.base, size: m.size, exports: HashMap::new(), ordinals: m.ordinals });
            inits.push((0, m.base, name.to_string()));
            return Ok(Some(m.base));
        }
        let Some(path) = self.find_file(name) else { return Ok(None) };
        // The system's are ours even when the game's folder has one (a
        // repack's msvcr80.dll, a mod's d3d8.dll): made for a real Windows
        // (it asks kernel32 for what the game never does).
        if win::is_system(name) {
            static SAID: Mutex<Vec<String>> = Mutex::new(Vec::new());
            let mut said = SAID.lock().unwrap();
            if !said.iter().any(|n| n == name) {
                log::info!("{}: ours in its place", path.display());
                said.push(name.to_string());
            }
            return Ok(None);
        }
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let pe = pe::parse(&bytes).map_err(|e| format!("{name}: {e}"))?;

        let base = match mem::map_at(pe.image_base, pe.image_size, true) {
            Ok(()) => pe.image_base,
            Err(_) => mem::map(0, pe.image_size, true).map_err(|e| format!("{name}: {e}"))?,
        };
        unsafe {
            mem::write(base, &bytes[..pe.headers_size as usize]);
            for s in &pe.sections {
                let raw = &bytes[s.raw as usize..][..s.raw_size.min(s.virtual_size.max(s.raw_size)) as usize];
                mem::write(base + s.va, raw);
            }
        }
        log::info!("{name} at {base:#x}{}", if base != pe.image_base { " (relocated)" } else { "" });
        if base != pe.image_base {
            relocate(&pe, base, base.wrapping_sub(pe.image_base)).map_err(|e| format!("{name}: {e}"))?;
        }
        if pe.dirs.get(pe::DIR_TLS).is_some_and(|d| d.0 != 0) {
            win::tls::module(base, pe.dirs[pe::DIR_TLS].0).map_err(|e| format!("{name}: {e}"))?;
        }
        // Another's than the game's: it may have handlers for its faults,
        // and its C runtime asks for SSE2 (the game's code isn't told).
        if win::seh::foreign_module(name) {
            crate::cpu::emu::sse::sees_sse2(base, pe.image_size);
            crate::cpu::emu::check_faults();
        }
        let (exports, ordinals) = exports(&pe, base);
        self.modules.push(Module {
            name: name.to_string(),
            path,
            base,
            size: pe.image_size,
            exports,
            ordinals,
        });
        self.bind(cpu, &pe, base, name, inits)?;
        if pe.dll && pe.entry != 0 {
            inits.push((base + pe.entry, base, name.to_string()));
        }
        Ok(Some(base))
    }

    /// Fills the import address tables: the game's modules loaded (their
    /// exports), the system's functions ours.
    fn bind(&mut self, cpu: &mut dyn Cpu, pe: &pe::Pe, base: u32, name: &str, inits: &mut Vec<(u32, u32, String)>) -> Result<(), String> {
        let Some(&(rva, _)) = pe.dirs.get(pe::DIR_IMPORT) else { return Ok(()) };
        if rva == 0 {
            return Ok(());
        }
        let mut d = base + rva;
        loop {
            let (oft, dll_rva, ft) = unsafe { (mem::read_u32(d), mem::read_u32(d + 12), mem::read_u32(d + 16)) };
            if dll_rva == 0 && ft == 0 {
                break;
            }
            let dll = file_name(&unsafe { mem::read_cstr(base + dll_rva) });
            let game = self.load(cpu, &dll, inits)?;
            let (mut lookup, mut iat) = (base + if oft != 0 { oft } else { ft }, base + ft);
            loop {
                let e = unsafe { mem::read_u32(lookup) };
                if e == 0 {
                    break;
                }
                let sym = if e & 0x8000_0000 != 0 { format!("#{}", e & 0xFFFF) } else { unsafe { mem::read_cstr(base + e + 2) } };
                let addr = match game {
                    Some(m) => {
                        let m = self.modules.iter().find(|x| x.base == m).unwrap();
                        let found = match sym.strip_prefix('#') {
                            Some(o) => m.ordinals.get(&o.parse().unwrap()).copied(),
                            None => m.exports.get(&sym).copied(),
                        };
                        found.ok_or_else(|| format!("{name}: {dll} has no {sym}"))?
                    }
                    None => win::import(cpu, &dll, &sym).map_err(|e| format!("{name}: {dll}!{sym}: {e}"))?,
                };
                unsafe { mem::write_u32(iat, addr) };
                lookup += 4;
                iat += 4;
            }
            d += 20;
        }
        Ok(())
    }
}

fn relocate(pe: &pe::Pe, base: u32, delta: u32) -> Result<(), String> {
    let Some(&(rva, size)) = pe.dirs.get(pe::DIR_RELOC) else { return Err("not at its base and no relocations".into()) };
    if rva == 0 {
        return Err("not at its base and no relocations".into());
    }
    let (mut b, end) = (base + rva, base + rva + size);
    while b < end {
        let (page, len) = unsafe { (mem::read_u32(b), mem::read_u32(b + 4)) };
        if len < 8 {
            break;
        }
        for i in 0..(len - 8) / 2 {
            let e = unsafe { mem::read_u16(b + 8 + 2 * i) };
            match e >> 12 {
                0 => {}
                3 => unsafe {
                    let at = base + page + (e & 0xFFF) as u32;
                    mem::write_u32(at, mem::read_u32(at).wrapping_add(delta));
                },
                t => return Err(format!("relocation type {t}")),
            }
        }
        b += len;
    }
    Ok(())
}

fn exports(pe: &pe::Pe, base: u32) -> (HashMap<String, u32>, HashMap<u32, u32>) {
    let (mut names, mut ordinals) = (HashMap::new(), HashMap::new());
    let Some(&(rva, _)) = pe.dirs.get(pe::DIR_EXPORT) else { return (names, ordinals) };
    if rva == 0 {
        return (names, ordinals);
    }
    let d = base + rva;
    unsafe {
        let (ord_base, nfuncs, nnames) = (mem::read_u32(d + 16), mem::read_u32(d + 20), mem::read_u32(d + 24));
        let (funcs, name_ptrs, name_ords) = (base + mem::read_u32(d + 28), base + mem::read_u32(d + 32), base + mem::read_u32(d + 36));
        for i in 0..nfuncs {
            let f = mem::read_u32(funcs + 4 * i);
            if f != 0 {
                ordinals.insert(ord_base + i, base + f);
            }
        }
        for i in 0..nnames {
            let n = mem::read_cstr(base + mem::read_u32(name_ptrs + 4 * i));
            let o = mem::read_u16(name_ords + 2 * i) as u32;
            names.insert(n, base + mem::read_u32(funcs + 4 * o));
        }
    }
    (names, ordinals)
}
