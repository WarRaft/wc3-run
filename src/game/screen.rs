//! The screen's transitions (jvm's natives): `ScreenFreeze` keeps the last
//! picture on the screen, the cursor alive over it, while the game goes on
//! beneath; `ScreenTransitionStart` takes it away by a transition of
//! https://gl-transitions.com (the gl-transitions crate's shaders), set by
//! `ScreenTransitionName`, `Time` and the parameters' natives before.
//!
//! - **While the map loads** (`main`'s calls, its loading screen shown) both
//!   wait for the loading screen's end: the picture frozen is then its last
//!   one, and the transition goes from it to the game (`begun`).
//! - **Only the picture**: nothing of the game's changes, so a transition
//!   may be one player's alone. The mouse and the keys are the game's all
//!   the while: a map that wants none of them says so itself
//!   (`EnableUserControl`).
//! - What a native returns is by the names alone, the same for every
//!   player whatever their display.
//! - **A parameter's `@range` holds**: a value beyond it is brought to it
//!   (each part of a vector's), and said in the log. It's a hint to a
//!   slider in the collection, but it bounds what a shader does a pixel
//!   too: a map's 100000 for its 10 would stop a player's GPU.
//! - Not found: a transition's name (then `Start` is a plain `Fade`, no
//!   player left with a frozen screen), a parameter's, or one of another
//!   kind: false, what there is in the log.
//! - The name, the time, the parameters are kept in a save; a frozen
//!   picture isn't.

use crate::cpu::{Call, Cpu};
use crate::game::features::Native;
use crate::win::d3d8::{FADE, transition};
use crate::{hook, loader, mem};
use gl_transitions::{Param, ParamType, ParamValues, Transition, Value};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

/// The transitions' licences, to go with every binary they're in (the
/// launcher's too: kept there though nothing reads it).
#[used]
pub static LICENSES: &str = include_str!("../../licenses/gl-transitions.md");

/// The longest a transition goes, seconds.
const LONGEST: f32 = 60.0;
/// The most of a whole number the collection gives no range to.
const UNBOUNDED: f32 = 1000.0;

/// What the script asked under the loading screen, done as it goes.
static HELD: Mutex<Vec<transition::Order>> = Mutex::new(Vec::new());

fn order(o: transition::Order) {
    if super::loading::shown() { HELD.lock().unwrap().push(o) } else { transition::order(o) }
}

/// A picture is begun (BeginScene), perhaps the game's first: the loading
/// screen's last one is to be there still at its end.
pub fn scene() {
    if !HELD.lock().unwrap().is_empty() {
        transition::order(transition::Order::Hold);
    }
}

/// The loading screen is gone, the game's first picture not shown yet: the
/// one on the screen is the loading screen's last.
pub fn begun() {
    HELD.lock().unwrap().drain(..).for_each(transition::order);
}

struct Set {
    /// None: named none, or one that isn't there.
    params: Option<ParamValues>,
    seconds: f32,
    /// Its textures' files, by their names.
    files: Vec<(String, String)>,
}

static SET: Mutex<Set> = Mutex::new(Set { params: None, seconds: 1.0, files: Vec::new() });

fn named(name: &str) -> Option<&'static Transition> {
    gl_transitions::get(name).filter(|t| t.wgsl().is_some())
}

/// `v` in a parameter's range, a number of its type.
fn bounded(p: &Param, v: f32) -> f32 {
    let whole = matches!(p.ty, ParamType::Int | ParamType::IVec2 | ParamType::IVec3 | ParamType::IVec4);
    let (lo, hi) = match (p.min, p.max) {
        (None, None) if whole => (-UNBOUNDED, UNBOUNDED),
        (lo, hi) => (lo.unwrap_or(f32::MIN), hi.unwrap_or(f32::MAX)),
    };
    // Not a number: its least.
    let b = if v.is_nan() { lo.max(-UNBOUNDED) } else { v.clamp(lo, hi) };
    if whole { b.round() } else { b }
}

/// The value of a parameter's type made of `v` (its parts), bounded; none:
/// it's of another kind.
fn value(p: &Param, v: &[f32]) -> Option<Value> {
    let b = |i: usize| bounded(p, v[i]);
    Some(match (p.ty, v.len()) {
        (ParamType::Float, 1) => Value::Float(b(0)),
        (ParamType::Int, 1) => Value::Int(b(0) as i32),
        (ParamType::Bool, 1) => Value::Bool(v[0] != 0.0),
        (ParamType::Vec2, 2) => Value::Vec2([b(0), b(1)]),
        (ParamType::IVec2, 2) => Value::IVec2([b(0) as i32, b(1) as i32]),
        (ParamType::Vec3, 4) if p.color => Value::Vec3([b(0), b(1), b(2)]),
        (ParamType::Vec4, 4) if p.color => Value::Vec4([b(0), b(1), b(2), b(3)]),
        _ => return None,
    })
}

/// The native that sets a parameter; none: it stays as it is.
fn native_of(p: &Param) -> Option<&'static str> {
    Some(match p.ty {
        ParamType::Float | ParamType::Int | ParamType::Bool => "ScreenTransitionRealParam",
        ParamType::Vec2 | ParamType::IVec2 => "ScreenTransitionVectorParam",
        ParamType::Vec3 | ParamType::Vec4 if p.color => "ScreenTransitionColorParam",
        _ => return None,
    })
}

fn numbers(v: &[f32]) -> String {
    v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", ")
}

/// A parameter set: whether there is one of that name and kind.
fn set(native: &str, name: &str, v: &[f32]) -> bool {
    let mut s = SET.lock().unwrap();
    let Some(params) = s.params.as_mut() else {
        log::warn!("{native}: no transition named yet (ScreenTransitionName first)");
        return false;
    };
    let t = params.transition();
    let Some(p) = t.param(name) else {
        let all: Vec<&str> = t.params().iter().map(|p| p.name).chain(t.textures().iter().copied()).collect();
        log::warn!("{native}: {} has no {name:?} (it has: {})", t.name(), if all.is_empty() { "none".into() } else { all.join(", ") });
        return false;
    };
    let Some(value) = value(p, v) else {
        match native_of(p) {
            Some(n) => log::warn!("{native}: {}.{name} is a {}: {n}'s", t.name(), p.ty),
            None => log::warn!("{native}: {}.{name} is a {}, not a colour: not to be set", t.name(), p.ty),
        }
        return false;
    };
    let clamped: Vec<f32> = v.iter().map(|&x| bounded(p, x)).collect();
    if p.ty != ParamType::Bool && clamped.iter().zip(v).any(|(a, b)| (a - b).abs() > 0.5 || (a != b && !matches!(p.ty, ParamType::Int | ParamType::IVec2))) {
        let range = match (p.min, p.max) {
            (Some(a), Some(b)) => format!("{a}..{b}"),
            _ => "a number".into(),
        };
        log::warn!("{native}: {}.{name}: {} made {} ({range})", t.name(), numbers(v), numbers(&clamped));
    }
    params.set(name, value).is_ok()
}

fn real(at: u32) -> f32 {
    f32::from_bits(unsafe { mem::read_u32(at) })
}

fn freeze(_: &mut Call) -> u64 {
    transition::track(true);
    order(transition::Order::Freeze);
    0
}

fn name(c: &mut Call) -> u64 {
    let id = c.arg(0);
    let name = super::frames::text(c.cpu, id);
    let t = named(&name);
    match t {
        Some(t) => transition::soon(t),
        None => {
            let near = gl_transitions::all().iter().find(|t| t.name().eq_ignore_ascii_case(name.trim())).map(|t| format!(" ({}?)", t.name())).unwrap_or_default();
            log::warn!("ScreenTransitionName: no transition {name:?}{near}: a {FADE} instead; all of them: https://gl-transitions.com");
        }
    }
    let mut s = SET.lock().unwrap();
    s.params = t.map(|t| t.default_params());
    s.files.clear();
    t.is_some() as u64
}

fn time(c: &mut Call) -> u64 {
    let v = real(c.arg(0));
    SET.lock().unwrap().seconds = if v.is_nan() { 1.0 } else { v.clamp(0.0, LONGEST) };
    0
}

fn real_param(c: &mut Call) -> u64 {
    let (id, v) = (c.arg(0), real(c.arg(1)));
    let name = super::frames::text(c.cpu, id);
    set("ScreenTransitionRealParam", &name, &[v]) as u64
}

fn vector_param(c: &mut Call) -> u64 {
    let (id, v) = (c.arg(0), [real(c.arg(1)), real(c.arg(2))]);
    let name = super::frames::text(c.cpu, id);
    set("ScreenTransitionVectorParam", &name, &v) as u64
}

fn color_param(c: &mut Call) -> u64 {
    let id = c.arg(0);
    let v = [1, 2, 3, 4].map(|i| (c.arg(i) as i32).clamp(0, 255) as f32 / 255.0);
    let name = super::frames::text(c.cpu, id);
    set("ScreenTransitionColorParam", &name, &v) as u64
}

fn texture_param(c: &mut Call) -> u64 {
    let (id, path) = (c.arg(0), c.arg(1));
    let (name, path) = (super::frames::text(c.cpu, id), super::frames::text(c.cpu, path));
    let mut s = SET.lock().unwrap();
    let t = s.params.as_ref().map(|p| p.transition());
    if !t.is_some_and(|t| t.textures().contains(&name.as_str())) {
        log::warn!("ScreenTransitionTextureParam: {} has no texture {name:?}", t.map_or("no transition named yet:", |t| t.name()));
        return 0;
    }
    s.files.retain(|(n, _)| *n != name);
    s.files.push((name, path));
    1
}

/// A texture's file as the game finds it: by its kinds, whatever the one
/// asked; its picture.
fn image(cpu: &mut dyn Cpu, path: &str) -> Option<transition::Image> {
    let slash = path.rfind(['\\', '/']).map_or(0, |i| i + 1);
    let stem = path[slash..].rfind('.').map_or(path, |i| &path[..slash + i]);
    for kind in ["dds", "tga", "blp"] {
        let name = crate::win::new_cstr(&format!("{stem}.{kind}"));
        let bytes = crate::win::mss32::read_file(cpu, name);
        crate::win::heap::free(name);
        let Some(bytes) = bytes.filter(|b| !b.is_empty()) else { continue };
        match picture(&bytes) {
            Ok(i) => return Some(i),
            Err(e) => log::warn!("ScreenTransitionTextureParam: {stem}.{kind}: {e}"),
        }
    }
    None
}

fn picture(b: &[u8]) -> Result<transition::Image, String> {
    if blp::dds::is_dds(b) {
        let d = blp::dds::Dds::parse(b).map_err(|e| e.0)?;
        let m = d.mips.first().ok_or("no picture in it")?;
        return Ok(transition::Image { size: (m.width, m.height), rgba: d.decode(m, b).map_err(|e| e.0)? });
    }
    let i = blp::any_image::AnyImage::from_buffer(b).map_err(|e| e.to_string())?.to_dynamic().map_err(|e| e.to_string())?.to_rgba8();
    Ok(transition::Image { size: i.dimensions(), rgba: i.into_raw() })
}

fn start(c: &mut Call) -> u64 {
    let (params, seconds, files) = {
        let s = SET.lock().unwrap();
        let params = s.params.clone().unwrap_or_else(|| gl_transitions::get(FADE).expect("in the collection").default_params());
        (params, s.seconds, s.files.clone())
    };
    let textures = params
        .transition()
        .textures()
        .iter()
        .map(|n| {
            let file = files.iter().find(|(f, _)| f == n);
            file.and_then(|(_, path)| {
                let i = image(c.cpu, path);
                if i.is_none() {
                    log::warn!("ScreenTransitionStart: {n}: no picture {path:?}");
                }
                i
            })
            .unwrap_or_else(transition::Image::ramp)
        })
        .collect();
    transition::track(true);
    transition::soon(params.transition());
    order(transition::Order::Start(Box::new(transition::Start { params, seconds, textures })));
    0
}

pub const NATIVES: &[Native] = &[
    Native { name: "ScreenFreeze", signature: "()V", handler: freeze },
    Native { name: "ScreenTransitionName", signature: "(S)B", handler: name },
    Native { name: "ScreenTransitionTime", signature: "(R)V", handler: time },
    Native { name: "ScreenTransitionRealParam", signature: "(SR)B", handler: real_param },
    Native { name: "ScreenTransitionVectorParam", signature: "(SRR)B", handler: vector_param },
    Native { name: "ScreenTransitionColorParam", signature: "(SIIII)B", handler: color_param },
    Native { name: "ScreenTransitionTextureParam", signature: "(SS)B", handler: texture_param },
    Native { name: "ScreenTransitionStart", signature: "()V", handler: start },
];

/// The map's script made ready: the cursor drawn apart if it calls these
/// (the first picture frozen is without it already), as it was if not.
/// (Said here alone: the map's file is opened again after.)
pub fn script(p: &jass_vm::vm::Program) {
    use jass_vm::vm::Op;
    let ours = |n: u32| matches!(p.natives[n as usize].name.as_str(), "ScreenFreeze" | "ScreenTransitionStart");
    transition::track(p.functions.iter().any(|f| f.code.iter().any(|o| matches!(o, Op::Native { n, .. } if ours(*n)))));
}

/// Another game, or its end: the picture its own, nothing set.
pub fn forget() {
    HELD.lock().unwrap().clear();
    transition::order(transition::Order::Clear);
    *SET.lock().unwrap() = Set { params: None, seconds: 1.0, files: Vec::new() };
}

/// A value's kind and parts, for a save.
fn parts(v: &Value) -> Vec<f32> {
    match *v {
        Value::Float(a) => vec![a],
        Value::Int(a) => vec![a as f32],
        Value::Bool(a) => vec![a as u32 as f32],
        Value::Vec2(a) => a.to_vec(),
        Value::IVec2(a) => a.map(|x| x as f32).to_vec(),
        Value::Vec3([a, b, c]) => vec![a, b, c, 1.0],
        Value::Vec4(a) => a.to_vec(),
        _ => Vec::new(),
    }
}

pub fn save(w: &mut Vec<u8>) {
    use jass_vm::vm::saved;
    let s = SET.lock().unwrap();
    saved::bytes(w, s.params.as_ref().map_or("", |p| p.transition().name()).as_bytes());
    saved::u32(w, s.seconds.to_bits());
    let values: Vec<(&str, Vec<f32>)> = s.params.iter().flat_map(|p| p.iter()).map(|(p, v)| (p.name, parts(&v))).collect();
    saved::u32(w, values.len() as u32);
    for (name, v) in values {
        saved::bytes(w, name.as_bytes());
        saved::u32(w, v.len() as u32);
        v.iter().for_each(|x| saved::u32(w, x.to_bits()));
    }
    saved::u32(w, s.files.len() as u32);
    for (name, path) in &s.files {
        saved::bytes(w, name.as_bytes());
        saved::bytes(w, path.as_bytes());
    }
}

pub fn load(r: &mut jass_vm::vm::saved::Reader) -> Result<(), String> {
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    let mut params = named(&text(r.bytes()?)).map(|t| t.default_params());
    let seconds = f32::from_bits(r.u32()?);
    for _ in 0..r.u32()? {
        let name = text(r.bytes()?);
        let v = (0..r.u32()?).map(|_| r.u32().map(f32::from_bits)).collect::<Result<Vec<_>, _>>()?;
        if let Some(p) = params.as_mut()
            && let Some(v) = p.transition().param(&name).and_then(|q| value(q, &v))
        {
            let _ = p.set(&name, v);
        }
    }
    let files = (0..r.u32()?).map(|_| Ok((text(r.bytes()?), text(r.bytes()?)))).collect::<Result<_, String>>()?;
    HELD.lock().unwrap().clear();
    transition::order(transition::Order::Clear);
    *SET.lock().unwrap() = Set { params, seconds, files };
    Ok(())
}

/// A sprite frame's draw (thiscall: its models flushed), CCursorFrame's
/// vtable.
const SPRITE_DRAW: u32 = 0x6F60_EA80;
const CURSOR_VTABLE: u32 = 0x6F97_063C;

/// The cursor's draw told, once Game.dll is loaded (1.26a's only).
pub fn install(cpu: &mut dyn Cpu) {
    // `push esi; mov esi, ecx ...`: any build but the one known has another
    // cursor's vtable there.
    if unsafe { mem::read_u32(CURSOR_VTABLE + 0x30) } != SPRITE_DRAW {
        log::warn!("screen: not the cursor known at {} (another build?): frozen with the picture", loader::describe(CURSOR_VTABLE));
        return;
    }
    let original = std::sync::Arc::new(AtomicU32::new(0));
    let o = original.clone();
    let handler = std::sync::Arc::new(move |c: &mut Call| {
        let cursor = unsafe { mem::read_u32(c.ecx) } == CURSOR_VTABLE;
        if cursor {
            transition::cursor(true);
        }
        let r = hook::call_fast(c.cpu, o.load(Ordering::Relaxed), c.ecx, c.edx, &[]);
        if cursor {
            transition::cursor(false);
        }
        r as u64
    });
    match hook::switchable(cpu, SPRITE_DRAW, 0, handler, true) {
        Ok(sw) => original.store(sw.original, Ordering::Relaxed),
        Err(e) => log::error!("screen: the cursor's draw at {}: {e}", loader::describe(SPRITE_DRAW)),
    }
    // Joining, `join` says so.
    if std::env::var("WC3RUN_JOIN").is_ok_and(|n| !n.is_empty()) {
        return;
    }
    if let Err(e) = hook::probe(cpu, super::join::SCORE_MADE, 7, |_| forget()) {
        log::error!("screen: the score screen: {e}");
    }
}

#[cfg(test)]
#[path = "screen.test.rs"]
mod tests;
