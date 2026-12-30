//! What the game is drawing: the world's draw of a stage (Game.dll 1.26a
//! +0x395620, `thiscall`: the world's frame; the stage, the light's and
//! the fog's preset, in a menu; pops 16), as RenderEdge found it. The sky,
//! the ground and the fog of war are drawn there; every other stage's
//! models only put in the scene's two lists (opaque: +0xacbbe0 the count,
//! +0xacbbe4 the entries, 0x14 bytes each; translucent: +0xacbbf0,
//! +0xacbbf4, 0x18 bytes), drawn when the scene is flushed (+0x50b570,
//! twice a frame: the opaque sorted and drawn, +0x50b1a0, then the
//! translucent, +0x50b3a0; both emptied). So each stage's entries are
//! known by their place in the lists (what it added), and the flush's
//! loops say which entry they're drawing (probes): each draw the device
//! gets knows its stage (`current`), the water's reflections go over the
//! water's.

use crate::cpu::{Call, Cpu};
use crate::{hook, loader, mem};
use std::sync::atomic::{AtomicU32, Ordering};

/// A stage's number, as the game has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Stage {
    Sky = 0,
    Ground = 1,
    FogOfWar = 2,
    GroundShadows = 3,
    WaterShadows = 4,
    Weather = 6,
    SelectionCircles = 7,
    Indicators = 8,
    Footprints = 9,
    Doodads = 10,
    Units = 11,
    Destructibles = 13,
    Water = 14,
    SelectionBoxes = 15,
    OcclusionMask = 17,
    Buildings = 18,
    Ubersplats = 19,
    Lightning = 20,
    FloatingText = 21,
}

/// Not in a stage: the interface, the cinematic filter, the menus.
pub const NONE: u32 = 255;

static CURRENT: AtomicU32 = AtomicU32::new(NONE);

/// Each stage's time on the game's thread since the last asked, and since
/// when the current one (`WC3RUN_FPS`).
static SPENT: std::sync::Mutex<([f64; 256], Option<std::time::Instant>)> = std::sync::Mutex::new(([0.0; 256], None));

/// Another stage from here on; the one before.
fn turn(to: u32) -> u32 {
    static ON: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var_os("WC3RUN_FPS").is_some());
    let was = CURRENT.swap(to, Ordering::Relaxed);
    if *ON && was != to {
        let mut s = SPENT.lock().unwrap();
        let now = std::time::Instant::now();
        if let Some(t) = s.1.replace(now) {
            s.0[was.min(NONE) as usize] += (now - t).as_secs_f64() * 1000.0;
        }
    }
    was
}

/// The world's stages' milliseconds since the last call, the longest
/// first.
pub fn spent() -> Vec<(u32, f64)> {
    let all = std::mem::replace(&mut SPENT.lock().unwrap().0, [0.0; 256]);
    let mut v: Vec<_> = (0..NONE).zip(all).filter(|x| x.1 > 0.0).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v
}

/// The stage being drawn (its number; `NONE`: not the world's).
pub fn current() -> u32 {
    CURRENT.load(Ordering::Relaxed)
}

/// Whether `stage` is being drawn.
pub fn is(stage: Stage) -> bool {
    current() == stage as u32
}

/// The stages a map has turned off, a bit each (`reforged_camera`).
pub static HIDDEN: AtomicU32 = AtomicU32::new(0);

const DRAW_STAGE: u32 = 0x6F39_5620;
/// Its first bytes in 1.26a: `cmp dword [esp+0x10], 0; push ebx; push esi;
/// mov esi, ecx`.
const STARTS: [u8; 9] = [0x83, 0x7C, 0x24, 0x10, 0x00, 0x53, 0x56, 0x8B, 0xF1];
const FLUSH: u32 = 0x6F50_B570;
const FLUSH_STARTS: [u8; 3] = [0x6A, 0x01, 0xE8];
const OPAQUE_COUNT: u32 = 0x6FAC_BBE0;
const OPAQUE: u32 = 0x6FAC_BBE4;
const TRANSLUCENT_COUNT: u32 = 0x6FAC_BBF0;
const TRANSLUCENT: u32 = 0x6FAC_BBF4;
/// The opaque loop, an entry (EBP) taken: `mov eax, [ebp]; mov ecx,
/// [eax+0xc]`.
const OPAQUE_ENTRY: (u32, [u8; 6]) = (0x6F50_B242, [0x8B, 0x45, 0x00, 0x8B, 0x48, 0x0C]);
/// The translucent loop's start (EBX its index into the sorted entries at
/// +0xab8348): `mov eax, [4*ebx+0x6fab8348]`.
const TRANSLUCENT_ENTRY: (u32, [u8; 7]) = (0x6F50_B404, [0x8B, 0x04, 0x9D, 0x48, 0x83, 0xAB, 0x6F]);
const TRANSLUCENT_SORTED: u32 = 0x6FAB_8348;

/// Each stage's entries since the last flush: the stage, its opaque and
/// translucent indices (from, to).
static ADDED: std::sync::Mutex<Vec<(u32, [u32; 4])>> = std::sync::Mutex::new(Vec::new());

fn counts() -> [u32; 2] {
    unsafe { [mem::read_u32(OPAQUE_COUNT), mem::read_u32(TRANSLUCENT_COUNT)] }
}

/// Whether a paused game (a menu open, the window without the focus) is
/// lit as the game does it (`WC3RUN_MENU_LIGHT=1`): the world's frame
/// +0x31c, passed as the stage's "in a menu", puts light preset 3 in
/// place of the sun's, a grey ambient 0.37 and nothing else. A night map
/// changes colour then and our shadows go with the sun; so not, unless
/// asked. The stages the frame itself leaves out in a menu (selection
/// boxes, floating text) stay out.
static MENU_LIGHT: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var("WC3RUN_MENU_LIGHT").is_ok_and(|v| v == "1"));

fn draw_stage(c: &mut Call, original: u32) -> u64 {
    let mut args = [c.arg(0), c.arg(1), c.arg(2), c.arg(3)];
    if !*MENU_LIGHT {
        args[3] = 0;
    }
    if args[0] < 32 && HIDDEN.load(Ordering::Relaxed) >> args[0] & 1 != 0 {
        return 0;
    }
    let [o0, t0] = counts();
    let before = turn(args[0]);
    let r = hook::call_fast(c.cpu, original, c.ecx, c.edx, &args);
    turn(before);
    let [o1, t1] = counts();
    if o1 > o0 || t1 > t0 {
        ADDED.lock().unwrap().push((args[0], [o0, o1, t0, t1]));
    }
    r as u64
}

fn flush(c: &mut Call, original: u32) -> u64 {
    // The world's (not a portrait's, not the interface's models).
    let world = !ADDED.lock().unwrap().is_empty();
    if world {
        super::smooth::before(crate::win::d3d8::skin::frame());
    }
    let r = hook::call_fast(c.cpu, original, c.ecx, c.edx, &[]);
    if world {
        super::smooth::after();
    }
    ADDED.lock().unwrap().clear();
    turn(NONE);
    r as u64
}

/// The stage that added the entry at `entry` of a list (`list`: the
/// entries' address, `size` an entry's, `k` 0 opaque, 1 translucent).
fn stage_of(entry: u32, list: u32, size: u32, k: usize) -> u32 {
    let base = unsafe { mem::read_u32(list) };
    let i = entry.wrapping_sub(base) / size;
    ADDED.lock().unwrap().iter().find(|(_, r)| (r[2 * k]..r[2 * k + 1]).contains(&i)).map_or(NONE, |a| a.0)
}

/// The stage of an opaque entry, now the one being drawn (`scene`).
pub fn opaque(entry: u32) -> u32 {
    let s = stage_of(entry, OPAQUE, 0x14, 0);
    turn(s);
    s
}

/// The same of a translucent one.
pub fn translucent(entry: u32) -> u32 {
    let s = stage_of(entry, TRANSLUCENT, 0x18, 1);
    turn(s);
    s
}

fn starts_at(at: u32, bytes: &[u8]) -> bool {
    (unsafe { mem::slice(at, bytes.len() as u32) }) == bytes
}

/// Hooks the stages' draw and the scene's flush (once Game.dll is loaded;
/// 1.26a's only).
pub fn install(cpu: &mut dyn Cpu) {
    if !starts_at(DRAW_STAGE, &STARTS) || !starts_at(FLUSH, &FLUSH_STARTS) || !starts_at(OPAQUE_ENTRY.0, &OPAQUE_ENTRY.1) || !starts_at(TRANSLUCENT_ENTRY.0, &TRANSLUCENT_ENTRY.1) {
        log::warn!("stages: not the bytes known at {} (another build?): the draws' stages unknown", loader::describe(DRAW_STAGE));
        return;
    }
    let wrap = |cpu: &mut dyn Cpu, at: u32, pop: u16, f: fn(&mut Call, u32) -> u64| {
        let original = std::sync::Arc::new(AtomicU32::new(0));
        let o = original.clone();
        let handler = std::sync::Arc::new(move |c: &mut Call| f(c, o.load(Ordering::Relaxed)));
        match hook::switchable(cpu, at, pop, handler, true) {
            Ok(sw) => original.store(sw.original, Ordering::Relaxed),
            Err(e) => log::error!("stages: {}: {e}", loader::describe(at)),
        }
    };
    wrap(cpu, DRAW_STAGE, 16, draw_stage);
    wrap(cpu, FLUSH, 0, flush);
    let probes = [
        hook::probe(cpu, OPAQUE_ENTRY.0, 6, |r| CURRENT.store(stage_of(r.ebp, OPAQUE, 0x14, 0), Ordering::Relaxed)),
        hook::probe(cpu, TRANSLUCENT_ENTRY.0, 7, |r| {
            let entry = unsafe { mem::read_u32(TRANSLUCENT_SORTED + 4 * r.ebx) };
            CURRENT.store(stage_of(entry, TRANSLUCENT, 0x18, 1), Ordering::Relaxed)
        }),
    ];
    for p in probes {
        if let Err(e) = p {
            log::error!("stages: the scene's loops: {e}");
        }
    }
}
