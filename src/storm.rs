//! The game's own `Storm.dll`, run alone as an MPQ reader: archives opened
//! and files read exactly as the game reads them (protected maps
//! included). The reference other readers (storm-rs) are checked against.
//!
//! Storm is loaded as if at the process's start (`DllMain`'s `lpReserved`
//! not NULL): loaded later it builds its crypt table from another seed and
//! finds nothing (docs/storm-dll.md).

use crate::cpu::Cpu;
use crate::win::{self, heap};
use crate::{loader, mem};
use std::path::Path;

/// Storm's exports by ordinal (the bytes each pops tell their arguments).
const OPEN_ARCHIVE: u32 = 266; // (name, priority, flags, HANDLE*)
const CLOSE_ARCHIVE: u32 = 252; // (HANDLE)
const OPEN_FILE_EX: u32 = 268; // (HANDLE mpq, name, scope, HANDLE*)
const CLOSE_FILE: u32 = 253; // (HANDLE)
const FILE_SIZE: u32 = 265; // (HANDLE, DWORD* high)
const READ_FILE: u32 = 269; // (HANDLE, buffer, size, DWORD* read, OVERLAPPED*)
const SET_LOCALE: u32 = 272; // (LCID)

/// The locale the game sets (`SFileSetLocale`, the system's language: 0x409
/// for ours). It decides which of a name's entries Storm takes: one of this
/// locale at once, else the *last* neutral one; with 0, the first neutral.
/// `WC3RUN_LOCALE=<hex>` for another.
fn locale() -> u32 {
    std::env::var("WC3RUN_LOCALE").ok().and_then(|v| u32::from_str_radix(v.trim_start_matches("0x"), 16).ok()).unwrap_or(0x409)
}

pub struct Storm {
    base: u32,
}

pub struct Archive(u32);

impl Storm {
    /// `Storm.dll` (a file, or the game's folder it's in) loaded and
    /// initialized; this thread a guest thread.
    pub fn load(cpu: &mut dyn Cpu, dll: &Path) -> Result<Self, String> {
        let (dir, name) = if dll.is_dir() { (dll.to_path_buf(), "storm.dll".to_string()) } else {
            (dll.parent().unwrap_or(Path::new(".")).to_path_buf(), dll.file_name().ok_or("no file name")?.to_string_lossy().to_string())
        };
        win::thread::main_thread(cpu).map_err(|e| e.to_string())?;
        win::fs::set_game(&dir);
        loader::add_dir(&dir);
        crate::game::sstart::keep();
        let base = loader::load(cpu, &name, true)?.ok_or_else(|| format!("no {name} in {}", dir.display()))?;
        let s = Self { base };
        cpu.call(s.f(SET_LOCALE), &[locale()]);
        Ok(s)
    }

    fn f(&self, ordinal: u32) -> u32 {
        loader::export(self.base, &format!("#{ordinal}")).unwrap_or_else(|| panic!("Storm has no #{ordinal}"))
    }

    pub fn open(&self, cpu: &mut dyn Cpu, path: &Path) -> Result<Archive, String> {
        self.open_at(cpu, path, 0)
    }

    /// [`Storm::open`] at a priority (a higher one's files first, as the
    /// game opens its patch over its archives).
    pub fn open_at(&self, cpu: &mut dyn Cpu, path: &Path, priority: u32) -> Result<Archive, String> {
        let name = win::new_cstr(&win::fs::guest(path));
        let out = heap::alloc(4);
        let ok = cpu.call(self.f(OPEN_ARCHIVE), &[name, priority, 0, out]);
        let h = unsafe { mem::read_u32(out) };
        heap::free(name);
        heap::free(out);
        if ok == 0 || h == 0 {
            return Err(format!("Storm can't open {} (error {})", path.display(), win::last_error()));
        }
        Ok(Archive(h))
    }

    pub fn close(&self, cpu: &mut dyn Cpu, a: Archive) {
        cpu.call(self.f(CLOSE_ARCHIVE), &[a.0]);
    }

    /// A file's bytes as the game reads them; None if Storm finds none.
    pub fn read(&self, cpu: &mut dyn Cpu, a: &Archive, name: &str) -> Option<Vec<u8>> {
        let n = win::new_cstr(name);
        let out = heap::alloc(4);
        let ok = cpu.call(self.f(OPEN_FILE_EX), &[a.0, n, 0, out]);
        let h = unsafe { mem::read_u32(out) };
        heap::free(n);
        heap::free(out);
        if ok == 0 || h == 0 {
            return None;
        }
        let size = cpu.call(self.f(FILE_SIZE), &[h, 0]);
        let buf = heap::alloc(size.max(1));
        let read = heap::alloc(4);
        let ok = cpu.call(self.f(READ_FILE), &[h, buf, size, read, 0]);
        let got = unsafe { mem::read_u32(read) };
        let data = unsafe { mem::slice(buf, got) }.to_vec();
        heap::free(buf);
        heap::free(read);
        cpu.call(self.f(CLOSE_FILE), &[h]);
        if ok == 0 && got != size {
            log::warn!("{name}: Storm read {got} of {size} bytes");
        }
        Some(data)
    }
}

/// The names a map's files have whatever its listfile says.
pub const MAP_NAMES: &[&str] = &[
    "(listfile)", "(attributes)", "(signature)", "war3map.j", "scripts\\war3map.j", "war3map.lua", "scripts\\war3map.lua",
    "war3map.w3e", "war3map.w3i", "war3map.wtg", "war3map.wct", "war3map.wts", "war3map.shd", "war3map.mmp", "war3map.wpm",
    "war3map.doo", "war3mapUnits.doo", "war3map.w3r", "war3map.w3c", "war3map.w3s", "war3map.w3u", "war3map.w3t",
    "war3map.w3a", "war3map.w3b", "war3map.w3d", "war3map.w3q", "war3map.w3h", "war3map.imp", "war3map.w3o",
    "war3mapMap.blp", "war3mapMap.tga", "war3mapPreview.tga", "war3mapPath.tga", "war3mapMisc.txt", "war3mapSkin.txt",
    "war3mapExtra.txt",
];
