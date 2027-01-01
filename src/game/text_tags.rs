//! UjAPI's natives of a text tag (docs/ujapi.md): where it is, how it moves,
//! its colours, its text, its font; and more of them than the game's 100.
//!
//! A tag is a number in the list of the script's state and no agent. The game
//! saves the shown ones with their text, its height and its colour; a font or
//! a shadow of its own is kept here.

use super::{doodads, features::Native, frames, sprites, unit_ways, war3images};
use crate::cpu::{Call, Cpu};
use crate::{hook, mem, win::heap};
use jass_vm::vm::saved;
use std::collections::BTreeMap;
use std::sync::Mutex;

/// The script's state (fastcall: the game), where in it the tags are: how
/// many there's room for, where, the numbers to be had, the font.
const SCRIPT_STATE: u32 = 0x6F3A_8060;
const GAME: u32 = 0x6FAB_65F4;
const TAGS: u32 = 0x2C8;
const COUNT: u32 = 8;
const LIST: u32 = 0xC;
const FREE: u32 = 0x18;
const FONT: u32 = 0x30;

/// A tag: its place, what it moves by, its times, its colour as it's now, its
/// own alpha (what it fades from), its text, what it is.
const SIZE: u32 = 0x34;
const PLACE: u32 = 0;
const VELOCITY: u32 = 0xC;
const AGE: u32 = 0x18;
const LIFESPAN: u32 = 0x1C;
const FADEPOINT: u32 = 0x20;
const COLOUR: u32 = 0x24;
const ALPHA: u32 = 0x28;
const STRING: u32 = 0x2C;
const FLAGS: u32 = 0x30;
const SUSPENDED: u32 = 2;
const HIDDEN: u32 = 4;
const PERMANENT: u32 = 8;
const GONE: u32 = 0x10;
/// A text: its height, its shadow's colour, how far it is, its font.
const S_HEIGHT: u32 = 0x18;
const S_SHADOW: u32 = 0x30;
const S_SHIFT: u32 = 0x34;
const S_FONT: u32 = 0x44;

/// A tag made (thiscall: the state), given a text (the number, the text, its
/// height), what was saved read (the tags).
const MAKE: u32 = 0x6F42_8110;
const SET_TEXT: u32 = 0x6F4E_5910;
const LOAD: u32 = 0x6F4E_66A0;
/// Room made (the tags), up to what `ROOM` says; whether no number's to be
/// had (the list of them), one put in it.
const GROW: u32 = 0x6F4E_6A00;
const ROOM: u32 = 0x6FA8_6C28;
const NO_FREE: u32 = 0x6F4E_4A30;
const PUT_FREE: u32 = 0x6F4E_4D50;
/// A number's tag (thiscall: the tags; the number), the game's of those
/// under 100; what the natives take no number over.
const TAG: u32 = 0x6F4E_4EC0;
const NATIVES_MOST: u32 = 0x6F95_50C4;
/// A font made (fastcall: the file, where to; the height, the flags), its
/// file (fastcall); a text's characters (fastcall); its shadow
/// (fastcall: the text, the colour; the shift).
const MAKE_FONT: u32 = 0x6F7B_A460;
const FONT_FILE: u32 = 0x6F7B_8C30;
const CHARS: u32 = 0x6F7B_9030;
const SHADOW: u32 = 0x6F7B_8FE0;

/// `SetTextTagColor` (cdecl: the number, red, green, blue, alpha).
const N_COLOUR: u32 = 0x6F3B_C6A0;

/// How many tags a map of ours may have.
const LIMIT: u32 = 1024;

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

fn real(at: u32) -> f32 {
    f32::from_bits(rd(at))
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Font {
    file: Vec<u8>,
    size: u32,
    flags: u32,
}

#[derive(Default)]
struct Kept {
    base: Option<Font>,
    fonts: BTreeMap<u32, Font>,
    /// Those whose shadow isn't the game's.
    shadows: Vec<u32>,
    /// The alphas of the colours the script gave: each frame the game puts in
    /// a colour what's seen of it, which no script may be told (another
    /// player's frames are others).
    alphas: BTreeMap<u32, u8>,
}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
/// The fonts made, each once for as long as the game runs (0: there's no such).
static FONTS: Mutex<BTreeMap<Font, u32>> = Mutex::new(BTreeMap::new());

fn kept<R>(f: impl FnOnce(&mut Kept) -> R) -> R {
    f(KEPT.lock().unwrap().get_or_insert_default())
}

fn tags(cpu: &mut dyn Cpu) -> u32 {
    hook::call_fast(cpu, SCRIPT_STATE, rd(GAME), 0, &[]) + TAGS
}

/// The tag of a number of the script's (0 none).
fn of(all: u32, number: u32) -> Option<u32> {
    (number != 0 && number < rd(all + COUNT)).then(|| rd(all + LIST) + number * SIZE).filter(|t| rd(t + FLAGS) & GONE == 0)
}

fn its(c: &mut Call) -> Option<u32> {
    let number = c.arg(0);
    let all = tags(c.cpu);
    of(all, number)
}

fn its_string(c: &mut Call) -> Option<u32> {
    its(c).map(|t| rd(t + STRING)).filter(|s| *s != 0)
}

fn place(t: u32) -> [f32; 3] {
    [0, 4, 8].map(|i| real(t + PLACE + i))
}

// The fonts.

fn font(cpu: &mut dyn Cpu, of: &Font) -> u32 {
    if let Some(f) = FONTS.lock().unwrap().get(of) {
        return *f;
    }
    let (file, to) = (frames::guest_cstr(&of.file), heap::alloc(4));
    wr(to, 0);
    hook::call_fast(cpu, MAKE_FONT, file, to, &[of.size, of.flags]);
    let made = rd(to);
    heap::free(to);
    heap::free(file);
    FONTS.lock().unwrap().insert(of.clone(), made);
    made
}

fn file_of(cpu: &mut dyn Cpu, font: u32) -> Vec<u8> {
    let p = if font == 0 { 0 } else { hook::call_fast(cpu, FONT_FILE, font, 0, &[]) };
    if p == 0 { Vec::new() } else { unsafe { mem::read_bytes(p) } }
}

/// The game makes a text in the font of them all: a tag's own is it meanwhile.
fn on_text(c: &mut Call, original: u32) -> u64 {
    let (all, number, args) = (c.ecx, c.arg(0), [c.arg(0), c.arg(1), c.arg(2)]);
    let own = kept(|k| {
        k.shadows.retain(|n| *n != number);
        k.fonts.get(&number).or(k.base.as_ref()).cloned()
    });
    let own = own.map(|f| font(c.cpu, &f)).filter(|f| *f != 0);
    let was = rd(all + FONT);
    if let Some(f) = own {
        wr(all + FONT, f);
    }
    // (The shadow is as seen as the colour is now: not by the frame.)
    let tag = of(all, number).filter(|_| super::features::vm());
    let seen = tag.map(|t| (t, rd(t + COLOUR), colour_of(t, number)));
    seen.iter().for_each(|(t, _, colour)| wr(t + COLOUR, *colour));
    let r = hook::call_fast(c.cpu, original, all, 0, &args);
    seen.iter().for_each(|(t, was, _)| wr(t + COLOUR, *was));
    wr(all + FONT, was);
    r as u64
}

/// A tag's colour, its alpha the script's: a permanent one's is the tag's.
fn colour_of(t: u32, number: u32) -> u32 {
    let alpha = if rd(t + FLAGS) & PERMANENT != 0 { rd(t + ALPHA) as u8 } else { kept(|k| k.alphas.get(&number).copied()).unwrap_or(255) };
    rd(t + COLOUR) & 0xFF_FFFF | (alpha as u32) << 24
}

fn colour(c: &mut Call) -> u64 {
    let number = c.arg(0);
    its(c).map_or(0, |t| colour_of(t, number)) as u64
}

fn on_colour(c: &mut Call, original: u32) -> u64 {
    let args: [u32; 5] = std::array::from_fn(|i| c.arg(i as u32));
    kept(|k| k.alphas.insert(args[0], args[4] as u8));
    c.cpu.call(original, &args) as u64
}

/// A tag's text made again, its shadow kept.
fn again(cpu: &mut dyn Cpu, all: u32, number: u32) {
    let Some(s) = of(all, number).map(|t| rd(t + STRING)).filter(|s| *s != 0) else { return };
    let (shadow, own) = (rd(s + S_SHADOW), kept(|k| k.shadows.contains(&number)));
    let chars = hook::call_fast(cpu, CHARS, s, 0, &[]);
    let text = frames::guest_cstr(unsafe { mem::read_bytes(chars) });
    let height = rd(s + S_HEIGHT);
    hook::call_fast(cpu, SET_TEXT, all, 0, &[number, text, height]);
    heap::free(text);
    if own {
        shade(cpu, all, number, shadow);
    }
}

fn shade(cpu: &mut dyn Cpu, all: u32, number: u32, colour: u32) {
    let Some(s) = of(all, number).map(|t| rd(t + STRING)).filter(|s| *s != 0) else { return };
    let at = heap::alloc(12);
    [colour, rd(s + S_SHIFT), rd(s + S_SHIFT + 4)].into_iter().zip([0, 4, 8]).for_each(|(v, i)| wr(at + i, v));
    hook::call_fast(cpu, SHADOW, s, at, &[at + 4]);
    heap::free(at);
    kept(|k| {
        k.shadows.retain(|n| *n != number);
        k.shadows.push(number);
    });
}

// The room.

/// Of as many as there's room for.
fn on_tag(c: &mut Call, _: u32) -> u64 {
    let (all, number) = (c.ecx, c.arg(0));
    if number >= rd(all + COUNT) {
        return 0;
    }
    let t = rd(all + LIST) + number * SIZE;
    if rd(t + FLAGS) & GONE == 0 { t as u64 } else { 0 }
}

/// The texts aren't there meanwhile: as the list is moved the game destroys
/// them, and the tags moved have them still (it makes room but once itself).
fn grow(cpu: &mut dyn Cpu, all: u32) {
    let count = rd(all + COUNT);
    if count < LIMIT {
        let string = |n: u32| rd(all + LIST) + n * SIZE + STRING;
        let texts: Vec<u32> = (0..count).map(|n| rd(string(n))).collect();
        (0..count).for_each(|n| wr(string(n), 0));
        let was = rd(ROOM);
        wr(ROOM, LIMIT);
        hook::call_fast(cpu, GROW, all, 0, &[]);
        wr(ROOM, was);
        texts.into_iter().enumerate().for_each(|(n, t)| wr(string(n as u32), t));
    }
}

/// Whether there's a number to be had, room made for more if need be.
fn room(cpu: &mut dyn Cpu, all: u32) -> bool {
    let none = |cpu: &mut dyn Cpu| hook::call_fast(cpu, NO_FREE, all + FREE, 0, &[]) != 0;
    if !none(cpu) {
        return true;
    }
    if rd(all + COUNT) < LIMIT {
        grow(cpu, all);
    } else {
        // (Of a save with less room, or hidden in it.)
        let gone: Vec<u32> = (0..rd(all + COUNT)).filter(|n| rd(rd(all + LIST) + n * SIZE + FLAGS) & GONE != 0).collect();
        gone.into_iter().for_each(|n| drop(hook::call_fast(cpu, PUT_FREE, all + FREE, 0, &[n])));
    }
    !none(cpu)
}

/// The number 0, the game's hundredth, is no tag to a script: another's given.
fn on_make(c: &mut Call, original: u32) -> u64 {
    let state = c.ecx;
    let mut number = 0;
    for _ in 0..2 {
        if super::features::vm() && !room(c.cpu, state + TAGS) {
            return 0;
        }
        number = hook::call_fast(c.cpu, original, state, 0, &[]);
        if number != 0 || !super::features::vm() {
            break;
        }
    }
    kept(|k| {
        k.fonts.remove(&number);
        k.alphas.remove(&number);
        k.shadows.retain(|n| *n != number);
    });
    number as u64
}

fn on_load(c: &mut Call, original: u32) -> u64 {
    let (all, stream) = (c.ecx, c.arg(0));
    if super::features::vm() {
        grow(c.cpu, all);
    }
    hook::call_fast(c.cpu, original, all, 0, &[stream]) as u64
}

// The natives.

fn get<const AT: u32>(c: &mut Call) -> u64 {
    its(c).map_or(0, |t| rd(t + AT)) as u64
}

fn set<const AT: u32>(c: &mut Call) -> u64 {
    if let (Some(t), Some(v)) = (its(c), war3images::number(c, 1)) {
        wr(t + AT, v.to_bits());
    }
    0
}

fn flag<const BIT: u32>(c: &mut Call) -> u64 {
    its(c).is_some_and(|t| rd(t + FLAGS) & BIT != 0) as u64
}

fn visible(c: &mut Call) -> u64 {
    its(c).is_some_and(|t| rd(t + FLAGS) & HIDDEN == 0) as u64
}

/// (A real, as UjAPI declares it.)
fn permanent(c: &mut Call) -> u64 {
    if flag::<PERMANENT>(c) != 0 { 1f32.to_bits() as u64 } else { 0 }
}

fn limit(_: &mut Call) -> u64 {
    LIMIT as u64
}

fn on_screen<const SIDE: u32>(c: &mut Call) -> u64 {
    its(c).map_or(0, |t| unit_ways::point_on_screen(c.cpu, place(t), SIDE))
}

fn location(c: &mut Call) -> u64 {
    its(c).map_or(0, |t| sprites::location(c.cpu, place(t)))
}

/// How high it is over the ground there.
fn height(c: &mut Call) -> u64 {
    its(c).map_or(0, |t| (real(t + PLACE + 8) - ground(c.cpu, t)).to_bits()) as u64
}

fn set_height(c: &mut Call) -> u64 {
    if let (Some(t), Some(v)) = (its(c), war3images::number(c, 1)) {
        let z = ground(c.cpu, t) + v;
        wr(t + PLACE + 8, z.to_bits());
    }
    0
}

fn ground(cpu: &mut dyn Cpu, t: u32) -> f32 {
    doodads::ground(cpu, [real(t + PLACE), real(t + PLACE + 4)])
}

/// Its height over the ground stays.
fn set_location(c: &mut Call) -> u64 {
    if let (Some(t), Some(at)) = (its(c), war3images::location(c, 1)) {
        let high = real(t + PLACE + 8) - ground(c.cpu, t);
        at.iter().zip([0, 4]).for_each(|(v, i)| wr(t + PLACE + i, v.to_bits()));
        let z = ground(c.cpu, t) + high;
        wr(t + PLACE + 8, z.to_bits());
    }
    0
}

fn alpha(c: &mut Call) -> u64 {
    get::<ALPHA>(c) & 0xFF
}

/// (Of one over 255 its last byte, as UjAPI.)
fn set_alpha(c: &mut Call) -> u64 {
    let v = c.arg(1) & 0xFF;
    if let Some(t) = its(c) {
        wr(t + ALPHA, rd(t + ALPHA) & !0xFF | v);
    }
    0
}

fn shadow(c: &mut Call) -> u64 {
    its_string(c).map_or(0, |s| rd(s + S_SHADOW)) as u64
}

fn shadow_alpha(c: &mut Call) -> u64 {
    shadow(c) >> 24
}

fn set_shadow(c: &mut Call) -> u64 {
    let (number, colour, all) = (c.arg(0), c.arg(1), tags(c.cpu));
    shade(c.cpu, all, number, colour);
    0
}

fn set_shadow_alpha(c: &mut Call) -> u64 {
    let (number, alpha) = (c.arg(0), c.arg(1));
    if let Some(s) = its_string(c) {
        let all = tags(c.cpu);
        shade(c.cpu, all, number, rd(s + S_SHADOW) & 0xFF_FFFF | alpha << 24);
    }
    0
}

fn text(c: &mut Call) -> u64 {
    let chars = its_string(c).map_or(0, |s| hook::call_fast(c.cpu, CHARS, s, 0, &[]));
    frames::give_string(c.cpu, if chars == 0 { Vec::new() } else { unsafe { mem::read_bytes(chars) } })
}

fn font_of(c: &mut Call) -> u64 {
    let file = its_string(c).map_or(Vec::new(), |s| file_of(c.cpu, rd(s + S_FONT)));
    frames::give_string(c.cpu, file)
}

/// The font the arguments from `n` tell, if there's such a file.
fn asked(c: &mut Call, n: u32) -> Option<Font> {
    let size = war3images::number(c, n + 1).filter(|s| *s > 0.0)?;
    let (file, flags) = (c.arg(n), c.arg(n + 2));
    let f = Font { file: frames::bytes(c.cpu, file), size: size.to_bits(), flags };
    (!f.file.is_empty() && font(c.cpu, &f) != 0).then_some(f)
}

/// The text it has is made again in it, as high as it was: the size is the
/// font's own, a text's is its own.
fn set_font(c: &mut Call) -> u64 {
    let number = c.arg(0);
    if its(c).is_some()
        && let Some(f) = asked(c, 1)
    {
        kept(|k| k.fonts.insert(number, f));
        let all = tags(c.cpu);
        again(c.cpu, all, number);
    }
    0
}

fn base(c: &mut Call) -> u64 {
    let file = match kept(|k| k.base.clone()) {
        Some(f) => f.file,
        None => {
            let all = tags(c.cpu);
            file_of(c.cpu, rd(all + FONT))
        }
    };
    frames::give_string(c.cpu, file)
}

/// For the texts made after.
fn set_base(c: &mut Call) -> u64 {
    if let Some(f) = asked(c, 0) {
        kept(|k| k.base = Some(f));
    }
    0
}

// The hooks, the save.

pub fn install(cpu: &mut dyn Cpu) {
    if let Err(e) = hooks(cpu) {
        log::error!("text tags: {e}");
    }
}

fn hooks(cpu: &mut dyn Cpu) -> std::io::Result<()> {
    let all = [super::buffs::before(cpu, TAG, 4, on_tag)?, super::buffs::before(cpu, SET_TEXT, 12, on_text)?, super::buffs::before(cpu, MAKE, 0, on_make)?, super::buffs::before(cpu, LOAD, 4, on_load)?, super::buffs::before(cpu, N_COLOUR, 0, on_colour)?];
    all.iter().for_each(|s| hook::set_switch(s, true));
    wr(NATIVES_MOST, LIMIT);
    Ok(())
}

/// Nothing of the last game's carried into the next.
pub fn forget() {
    KEPT.lock().unwrap().take();
}

fn save_font(w: &mut Vec<u8>, f: &Font) {
    saved::bytes(w, &f.file);
    saved::u32(w, f.size);
    saved::u32(w, f.flags);
}

fn load_font(r: &mut saved::Reader) -> Result<Font, String> {
    Ok(Font { file: r.bytes()?.to_vec(), size: r.u32()?, flags: r.u32()? })
}

pub fn save(cpu: &mut dyn Cpu, w: &mut Vec<u8>) {
    let all = tags(cpu);
    kept(|k| {
        saved::u32(w, k.base.is_some() as u32);
        k.base.iter().for_each(|f| save_font(w, f));
        k.fonts.retain(|n, _| of(all, *n).is_some());
        k.shadows.retain(|n| of(all, *n).is_some_and(|t| rd(t + STRING) != 0));
        saved::u32(w, k.fonts.len() as u32);
        for (n, f) in &k.fonts {
            saved::u32(w, *n);
            save_font(w, f);
        }
        saved::u32(w, k.shadows.len() as u32);
        for n in &k.shadows {
            saved::u32(w, *n);
            saved::u32(w, of(all, *n).map_or(0, |t| rd(rd(t + STRING) + S_SHADOW)));
        }
        k.alphas.retain(|n, _| of(all, *n).is_some());
        saved::u32(w, k.alphas.len() as u32);
        k.alphas.iter().for_each(|(n, a)| [*n, *a as u32].into_iter().for_each(|v| saved::u32(w, v)));
    });
}

/// Once the game's own tags are there, all in its font.
pub fn load(cpu: &mut dyn Cpu, r: &mut saved::Reader) -> Result<(), String> {
    forget();
    let base = if r.u32()? != 0 { Some(load_font(r)?) } else { None };
    let fonts = (0..r.u32()?).map(|_| Ok((r.u32()?, load_font(r)?))).collect::<Result<BTreeMap<_, _>, String>>()?;
    let shadows = (0..r.u32()?).map(|_| Ok((r.u32()?, r.u32()?))).collect::<Result<Vec<_>, String>>()?;
    let alphas = (0..r.u32()?).map(|_| Ok((r.u32()?, r.u32()? as u8))).collect::<Result<BTreeMap<_, _>, String>>()?;
    let all = tags(cpu);
    let numbers: Vec<u32> = if base.is_some() { (1..rd(all + COUNT)).collect() } else { fonts.keys().copied().collect() };
    kept(|k| (k.base, k.fonts, k.alphas) = (base, fonts, alphas));
    numbers.into_iter().for_each(|n| again(cpu, all, n));
    shadows.into_iter().for_each(|(n, colour)| shade(cpu, all, n, colour));
    Ok(())
}

macro_rules! natives {
    ($($name:literal $signature:literal $f:expr;)+) => { &[$(Native { name: $name, signature: $signature, handler: $f }),+] };
}

pub const NATIVES: &[Native] = natives! {
    "GetTextTagLimit" "()I" limit;
    "GetBaseTextTagFont" "()S" base;
    "SetBaseTextTagFont" "(SRI)V" set_base;
    "IsTextTagVisible" "(Htexttag;)B" visible;
    "IsTextTagSuspended" "(Htexttag;)B" flag::<SUSPENDED>;
    "IsTextTagPermanent" "(Htexttag;)R" permanent;
    "GetTextTagX" "(Htexttag;)R" get::<PLACE>;
    "SetTextTagX" "(Htexttag;R)V" set::<PLACE>;
    "GetTextTagY" "(Htexttag;)R" get::<{ PLACE + 4 }>;
    "SetTextTagY" "(Htexttag;R)V" set::<{ PLACE + 4 }>;
    "GetTextTagZ" "(Htexttag;)R" get::<{ PLACE + 8 }>;
    "SetTextTagZ" "(Htexttag;R)V" set::<{ PLACE + 8 }>;
    "GetTextTagScreenX" "(Htexttag;)R" on_screen::<0>;
    "GetTextTagScreenY" "(Htexttag;)R" on_screen::<1>;
    "GetTextTagHeight" "(Htexttag;)R" height;
    "SetTextTagHeight" "(Htexttag;R)V" set_height;
    "GetTextTagPositionLoc" "(Htexttag;)Hlocation;" location;
    "SetTextTagPositionLoc" "(Htexttag;Hlocation;)V" set_location;
    "GetTextTagColour" "(Htexttag;)I" colour;
    "GetTextTagAlpha" "(Htexttag;)I" alpha;
    "SetTextTagAlpha" "(Htexttag;I)V" set_alpha;
    "GetTextTagVelocityX" "(Htexttag;)R" get::<VELOCITY>;
    "SetTextTagVelocityX" "(Htexttag;R)V" set::<VELOCITY>;
    "GetTextTagVelocityY" "(Htexttag;)R" get::<{ VELOCITY + 4 }>;
    "SetTextTagVelocityY" "(Htexttag;R)V" set::<{ VELOCITY + 4 }>;
    "GetTextTagVelocityZ" "(Htexttag;)R" get::<{ VELOCITY + 8 }>;
    "SetTextTagVelocityZ" "(Htexttag;R)V" set::<{ VELOCITY + 8 }>;
    "GetTextTagAge" "(Htexttag;)R" get::<AGE>;
    "GetTextTagLifespan" "(Htexttag;)R" get::<LIFESPAN>;
    "GetTextTagFadepoint" "(Htexttag;)R" get::<FADEPOINT>;
    "GetTextTagShadowColour" "(Htexttag;)I" shadow;
    "SetTextTagShadowColour" "(Htexttag;I)V" set_shadow;
    "GetTextTagShadowAlpha" "(Htexttag;)I" shadow_alpha;
    "SetTextTagShadowAlpha" "(Htexttag;I)V" set_shadow_alpha;
    "GetTextTagText" "(Htexttag;)S" text;
    "GetTextTagFont" "(Htexttag;)S" font_of;
    "SetTextTagFont" "(Htexttag;SRI)V" set_font;
};
