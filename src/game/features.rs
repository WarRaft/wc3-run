//! Features (what a game has beyond the original's behaviour): ours to
//! test, asked by `WC3RUN_FEATURES` (names, comma-separated: `wc3run,
//! replacements`), never by a map. What a map must be run with by every
//! player alike, technical only (its VM), per game, from its map; its
//! drawing is the player's (a map's say in it: natives, later).
//!
//! A map asks in a file of its own, `war3map.bni` (wc3-rs's build writes it
//! from the project's `wc3.bni`), read as the game reads its `.txt` tables
//! (`bni_rs::game`, the same reading as Game.dll's): `[jass]`, `vm=1|0`
//! (its build's `vm`: its JASS run by our VM,
//! `src/jass`, its program `war3map.jvm`), `[loading]`, `press_key=0`
//! (the game begun once loaded, no key waited for: `loading`).
//! It's read when the game opens the map's file (our CreateFileA: a
//! `.w3x`, `.w3m`): the last opened is the game's (the
//! menus open maps to show them, and run no script; a game opens its map
//! as it starts, and its features are set then). What a feature is:
//! replacements switched on, and
//! natives: registered once, as the game starts (after common.j's: Game.dll
//! +0x3d4020), for every map; in a game whose map didn't ask for their
//! feature they do nothing (0, null).

use crate::cpu::{Call, Cpu};
use crate::{hook, loader, mem};

/// A native a feature adds: its name, its signature (common.j's: `(II)I`),
/// its handler (cdecl: integers and handles words, reals pointers to
/// floats, a real returned as its bits).
pub struct Native {
    pub name: &'static str,
    pub signature: &'static str,
    pub handler: fn(&mut Call) -> u64,
}

pub struct Feature {
    pub name: &'static str,
    pub about: &'static str,
    /// Replacements (by name) on for a game with the feature.
    pub replacements: &'static [&'static str],
    pub natives: &'static [Native],
}

/// wc3-run's version: what `WC3RunVersion` returns.
pub const VERSION: u32 = 1;

fn version(_: &mut Call) -> u64 {
    if has("wc3run") { VERSION as u64 } else { 0 }
}

pub const FEATURES: &[Feature] = &[
    Feature {
        name: "wc3run",
        about: "WC3RunVersion takes nothing returns integer: a map can tell it runs in wc3-run",
        replacements: &[],
        natives: &[Native { name: "WC3RunVersion", signature: "()I", handler: version }],
    },
    Feature {
        name: "replacements",
        about: "every faithful replacement on (the original's behaviour: for speed, and to try them)",
        replacements: &["*"],
        natives: &[],
    },
];

/// Game.dll's: common.j's natives registered (called at a game's start).
const REGISTER_COMMON: u32 = 0x6F3D_4020;
/// Game.dll's: a native registered (fastcall: ECX the function, EDX the
/// name, the stack its signature; pops 4).
const REGISTER_NATIVE: u32 = 0x6F45_5110;

/// What a map's `war3map.bni` says: whether our VM runs its JASS
/// (`[jass] vm=1`); and its program for our VM (`war3map.jvm`,
/// wc3-build's of the map's code).
#[derive(Debug, Default, PartialEq)]
pub struct Asked {
    pub vm: bool,
    /// `[loading] press_key=0`: the game begun once loaded, no key waited
    /// for (`loading`).
    pub press_key: bool,
    pub program: Option<std::sync::Arc<Vec<u8>>>,
}

/// A map's `war3map.bni` read (as the game reads its tables).
pub fn parse(text: &[u8]) -> Asked {
    let t = bni_rs::game::read(text);
    // Our VM unless the map says `vm=0`.
    Asked { vm: flag_of(&t, "jass", "vm") != Some(false), press_key: flag_of(&t, "loading", "press_key") != Some(false), program: None }
}

fn flag_of(t: &bni_rs::game::Table, section: &str, key: &str) -> Option<bool> {
    match t.get(section, key, 0)? {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    }
}

fn map_asks(path: &std::path::Path) -> Asked {
    let none = || Asked { vm: true, press_key: true, ..Asked::default() };
    let Ok(archive) = storm_rs::MpqArchive::open(path) else { return none() };
    let mut asked = match archive.read_file("war3map.bni") {
        Ok(b) => parse(&b),
        Err(_) => none(),
    };
    if asked.vm {
        asked.program = archive.read_file("war3map.jvm").ok().map(std::sync::Arc::new);
    }
    asked
}

/// The program of the map being played (`war3map.jvm`), if it has one
/// and asks for our VM.
static PROGRAM: std::sync::Mutex<Option<std::sync::Arc<Vec<u8>>>> = std::sync::Mutex::new(None);
/// Whether the map being played is run by our VM (unless it says
/// `[jass] vm=0`).
static VM: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn program() -> Option<std::sync::Arc<Vec<u8>>> {
    PROGRAM.lock().unwrap().clone()
}

pub fn vm() -> bool {
    VM.load(std::sync::atomic::Ordering::Relaxed)
}

/// The features of the game being played (what the last start set).
static CURRENT: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

pub fn current() -> Vec<String> {
    CURRENT.lock().unwrap().clone()
}

fn guest_str(s: &str) -> u32 {
    let a = crate::win::heap::alloc(s.len() as u32 + 1);
    unsafe {
        mem::write(a, s.as_bytes());
        mem::write(a + s.len() as u32, &[0]);
    }
    a
}

/// The features asked (`WC3RUN_FEATURES`: names, comma-separated).
fn asked_features() -> Vec<String> {
    std::env::var("WC3RUN_FEATURES").unwrap_or_default().split(',').map(str::trim).filter(|n| !n.is_empty()).map(String::from).collect()
}

/// A map's file opened (kernel32's CreateFileA): its VM the game's, the
/// map's say in the drawing reset, and the features asked (`WC3RUN_FEATURES`).
pub fn map_opened(path: &std::path::Path) {
    crate::win::host::loading(true);
    let t = std::time::Instant::now();
    let Asked { vm, press_key, program } = map_asks(path);
    // Its AngelScript runs beside our VM: whatever `vm=` says.
    let vm = crate::jass::angelscript::map_opened(path) || vm;
    // The state asked for (`WC3RUN_STATE`), or played by a script: no one
    // there to press a key.
    super::loading::set_press_key(press_key, crate::jass::record::path().is_some() || crate::win::host::scripted());
    let asked = asked_features();
    if vm != VM.swap(vm, std::sync::atomic::Ordering::Relaxed) {
        log::info!("{}: {}", path.display(), if !vm { "the game's VM (vm=0)" } else if program.is_some() { "jass-vm (its war3map.jvm)" } else { "jass-vm" });
    }
    *PROGRAM.lock().unwrap() = program;
    log::debug!("features: {} read in {:?}", path.display(), t.elapsed());
    // The drawing is the player's; what a map turned off (natives, later)
    // not carried into the next.
    crate::win::d3d8::set_map_graphics(&crate::win::d3d8::MapGraphics::default());
    // Frames are a game's: none of the last carried in (a load sets its own).
    super::frames::forget();
    super::screen::forget();
    super::reforged_units::forget();
    super::unit_stats::forget();
    super::unit_work::forget();
    super::unit_ways::forget();
    super::unit_looks::forget();
    super::type_fields::forget();
    super::reforged_damage::forget();
    super::reforged_abilities::forget();
    super::reforged_texts::forget();
    super::reforged_items::map_opened(path);
    super::reforged_fields::forget();
    super::buffs::map_opened(path);
    super::buff_events::forget();
    super::unit_events::forget();
    super::text_tags::forget();
    super::item_stacks::forget();
    super::item_ways::forget();
    super::triggers::forget();
    super::reforged_unit_fields::forget();
    super::reforged_effects::forget();
    super::war3images::forget();
    super::sprites::forget();
    super::ability_orders::forget();
    super::ability_ways::forget();
    super::player_ways::forget();
    super::ground_places::forget();
    super::game_rules::forget();
    super::frame_cameras::forget();
    super::handlelists::forget();
    super::handles::forget();
    super::widget_events::forget();
    super::reforged_marks::forget();
    super::reforged_input::forget();
    super::reforged_sounds::forget();
    super::reforged_camera::forget();
    super::reforged_interface::forget();
    super::reforged_objects::forget();
    super::doodads::forget();
    super::reforged_world::forget();
    super::reforged_equipment::map_opened(path);
    super::equipment_panel::forget();
    super::reforged_water::forget();
    super::projectiles::forget();
    let known: Vec<&Feature> = FEATURES.iter().filter(|f| asked.iter().any(|a| a == f.name)).collect();
    for a in &asked {
        if !FEATURES.iter().any(|f| f.name == a) {
            log::warn!("WC3RUN_FEATURES: {a} unknown to this wc3-run (version {VERSION})");
        }
    }
    let names: Vec<String> = known.iter().map(|f| f.name.to_string()).collect();
    let mut cur = CURRENT.lock().unwrap();
    if *cur == names {
        return;
    }
    if !names.is_empty() {
        log::info!("features: {}", names.join(", "));
    }
    super::reset_switches();
    for f in &known {
        for name in f.replacements {
            super::enable_for_game(name);
        }
    }
    *cur = names;
}

/// Whether the game being played has a feature.
pub fn has(name: &str) -> bool {
    CURRENT.lock().unwrap().iter().any(|f| f == name)
}

/// common.j's natives registered (the original's), then every feature's.
fn on_register_common(c: &mut Call, original: u32) -> u64 {
    let r = hook::call_regs(c.cpu, original, hook::Regs32 { ecx: c.ecx, edx: c.edx, ebx: c.ebx, esi: c.esi, edi: c.edi }, &[]);
    for f in FEATURES {
        for n in f.natives {
            register_native(c.cpu, n);
        }
    }
    // jvm's natives, for every map.
    for n in super::jvm::natives() {
        register_native(c.cpu, n);
    }
    r as u64
}

fn register_native(cpu: &mut dyn Cpu, n: &Native) {
    static THUNKS: std::sync::Mutex<Vec<(&'static str, u32, u32, u32)>> = std::sync::Mutex::new(Vec::new());
    let found = THUNKS.lock().unwrap().iter().find(|t| t.0 == n.name).map(|t| (t.1, t.2, t.3));
    let (f, name, sig) = match found {
        Some(x) => x,
        None => {
            let (h, name) = (n.handler, n.name);
            let handler = move |c: &mut Call| {
                let was = crate::cpu::emu::fpu_held();
                let r = h(c);
                if crate::cpu::emu::fpu_back(was) {
                    log::debug!("native {name}: a real left in the FPU");
                }
                r
            };
            let Ok(f) = cpu.thunk(0, std::sync::Arc::new(handler)) else { return };
            let x = (f, guest_str(n.name), guest_str(n.signature));
            THUNKS.lock().unwrap().push((n.name, x.0, x.1, x.2));
            x
        }
    };
    hook::call_fast(cpu, REGISTER_NATIVE, f, name, &[sig]);
    log::debug!("native {} registered ({})", n.name, n.signature);
}

/// Hooks the game's start (once Game.dll is loaded).
pub fn install(cpu: &mut dyn Cpu) {
    // A mod's DLL has natives of its own, some by the same names.
    if crate::mods::on() {
        return;
    }
    let original = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let o = original.clone();
    let handler = std::sync::Arc::new(move |c: &mut Call| on_register_common(c, o.load(std::sync::atomic::Ordering::Relaxed)));
    match hook::switchable(cpu, REGISTER_COMMON, 0, handler, true) {
        Ok(sw) => original.store(sw.original, std::sync::atomic::Ordering::Relaxed),
        Err(e) => log::error!("features: the game's start at {}: {e}", loader::describe(REGISTER_COMMON)),
    }
    super::frames::install(cpu);
    super::screen::install(cpu);
    super::reforged_units::install(cpu);
    // (Its copies are of what the next hooks.)
    super::projectiles::install(cpu);
    super::buff_events::install(cpu);
    super::unit_events::install(cpu);
    super::text_tags::install(cpu);
    super::item_stacks::install(cpu);
    super::item_ways::install(cpu);
    super::triggers::install(cpu);
    super::buffs::install(cpu);
    super::unit_ways::install(cpu);
    super::ability_ways::install(cpu);
    super::player_ways::install(cpu);
    super::ground_places::install(cpu);
    super::game_rules::install(cpu);
    super::unit_looks::install(cpu);
    super::widget_events::install(cpu);
    super::reforged_damage::install(cpu);
    super::reforged_abilities::install(cpu);
    super::reforged_texts::install(cpu);
    super::reforged_items::install(cpu);
    super::reforged_fields::install(cpu);
    super::reforged_unit_fields::install(cpu);
    super::reforged_effects::install(cpu);
    super::war3images::install(cpu);
    super::reforged_marks::install(cpu);
    super::reforged_input::install(cpu);
    super::reforged_sounds::install(cpu);
    super::reforged_camera::install(cpu);
    super::reforged_interface::install(cpu);
    super::reforged_objects::install(cpu);
    super::doodads::install(cpu);
    super::reforged_world::install(cpu);
    super::reforged_equipment::install(cpu);
    super::equipment_panel::install(cpu);
    super::reforged_water::install(cpu);
}
