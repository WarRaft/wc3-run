//! The JASS natives that are a line or two: the game setup's getters and
//! setters (the map's players, teams, game types, flags, speed,
//! placement, difficulty, densities, start locations, fog: through the
//! setup at `[0x6FAB65F4]`), `GetHandleId`, `IsHeroUnitId`, `VersionGet`,
//! and the `Convert*` ones (an integer as a handle type: `mov eax, [esp+4];
//! ret`, the whole function in its `starts`, so all one check). Each a
//! cdecl call of the JASS machine; EAX as the original's (a setter's what
//! it leaves there).

use super::Replacement;
use crate::cpu::{Call, Cpu};
use crate::hook;
use crate::mem;

/// The game setup (the map's): +0x30 its info, +0x34 its fog, +0x44
/// players, +0x9c teams, start locations from +0xac (0x2c each).
const G_SETUP: u32 = 0x6FAB_65F4;
const VERSION: u32 = 0x6FA4_F6E8;

/// VersionGet's address (a function that only reads: a check's callee).
pub const VERSION_GET: u32 = 0x6F3B_32F0;

fn rd(p: u32) -> u32 {
    unsafe { mem::read_u32(p) }
}

fn wr(p: u32, v: u32) {
    unsafe { mem::write_u32(p, v) };
}

fn info() -> u32 {
    rd(rd(G_SETUP) + 0x30)
}

fn byte(off: u32) -> u32 {
    unsafe { mem::slice(info() + off, 1)[0] as u32 }
}

/// A byte of the info set; EAX left the setup.
fn set_byte(off: u32, v: u32) -> u32 {
    unsafe { mem::write(info() + off, &[v as u8]) };
    rd(G_SETUP)
}

/// (bits, on): the info's word at `off` with them set or cleared; EAX left
/// the info.
fn set_bits(off: u32, a: [u32; 4]) -> u32 {
    let i = info();
    if a[1] != 0 { wr(i + off, rd(i + off) | a[0]) } else { wr(i + off, rd(i + off) & !a[0]) }
    i
}

fn identity_h(c: &mut Call) -> u64 {
    c.arg(0) as u64
}

fn check_identity(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check(cpu, 0x6F3B_2600, |a| a[0])
}

macro_rules! simple {
    ($h:ident, $c:ident, $at:expr, $f:expr) => {
        fn $h(c: &mut Call) -> u64 {
            let f: fn([u32; 4]) -> u32 = $f;
            f([c.arg(0), c.arg(1), c.arg(2), c.arg(3)]) as u64
        }
        fn $c(cpu: &mut dyn Cpu) -> Result<usize, String> {
            check(cpu, $at, $f)
        }
    };
}

simple!(get_handle_id_h, get_handle_id_c, 0x6F3B_2D00, |a| a[0]);
simple!(is_hero_unit_id_h, is_hero_unit_id_c, 0x6F3B_2E90, |a| ((a[0] >> 24).wrapping_sub(0x41) <= 0x19) as u32);
simple!(version_get_h, version_get_c, 0x6F3B_32F0, |_| rd(VERSION));
simple!(get_teams_h, get_teams_c, 0x6F3B_ADE0, |_| rd(rd(G_SETUP) + 0x9C));
simple!(set_players_h, set_players_c, 0x6F3B_ADF0, |a| {
        wr(rd(G_SETUP) + 0x44, a[0]);
        a[0]
    });
simple!(get_players_h, get_players_c, 0x6F3B_AE00, |_| rd(rd(G_SETUP) + 0x44));
simple!(set_game_type_supported_h, set_game_type_supported_c, 0x6F3B_AE10, |a| set_bits(0x30, a));
simple!(is_game_type_supported_h, is_game_type_supported_c, 0x6F3B_AE40, |a| (rd(info() + 0x30) & a[0] != 0) as u32);
simple!(get_game_type_selected_h, get_game_type_selected_c, 0x6F3B_AE60, |_| rd(info() + 0x34) & !8);
simple!(set_map_flag_h, set_map_flag_c, 0x6F3B_AE70, |a| set_bits(0x38, a));
simple!(is_map_flag_set_h, is_map_flag_set_c, 0x6F3B_AEA0, |a| (rd(info() + 0x38) & a[0] != 0) as u32);
simple!(get_game_speed_h, get_game_speed_c, 0x6F3B_AEC0, |_| byte(0x47));
simple!(set_game_placement_h, set_game_placement_c, 0x6F3B_AEF0, |a| set_byte(0x48, a[0]));
simple!(get_game_placement_h, get_game_placement_c, 0x6F3B_AF00, |_| byte(0x48));
simple!(set_game_difficulty_h, set_game_difficulty_c, 0x6F3B_AF10, |a| set_byte(0x46, a[0]));
simple!(get_game_difficulty_h, get_game_difficulty_c, 0x6F3B_AF20, |_| byte(0x46));
simple!(set_resource_density_h, set_resource_density_c, 0x6F3B_AF30, |a| set_byte(0x4A, a[0]));
simple!(get_resource_density_h, get_resource_density_c, 0x6F3B_AF40, |_| byte(0x4A));
simple!(set_creature_density_h, set_creature_density_c, 0x6F3B_AF50, |a| set_byte(0x49, a[0]));
simple!(get_creature_density_h, get_creature_density_c, 0x6F3B_AF60, |_| byte(0x49));
simple!(get_start_locationx_h, get_start_locationx_c, 0x6F3B_B060, |a| if a[0] < 12 { rd(rd(G_SETUP) + 0xAC + 0x2C * a[0]) } else { 0 });
simple!(get_start_locationy_h, get_start_locationy_c, 0x6F3B_B080, |a| if a[0] < 12 { rd(rd(G_SETUP) + 0xB0 + 0x2C * a[0]) } else { 0 });
/// A start location's priorities: `[setup + 0xbc + 0x2c * loc]`, (slot,
/// priority) pairs.
fn prio(loc: u32, idx: u32) -> u32 {
    rd(rd(G_SETUP) + 0xBC + 0x2C * loc) + 8 * idx
}
simple!(get_start_loc_prio_slot_h, get_start_loc_prio_slot_c, 0x6F3B_B000, |a| if rd(G_SETUP) != 0 && a[0] < 12 && a[1] < 12 { rd(prio(a[0], a[1])) } else { 0 });
simple!(get_start_loc_prio_h, get_start_loc_prio_c, 0x6F3B_B030, |a| if rd(G_SETUP) != 0 && a[0] < 12 && a[1] < 12 { rd(prio(a[0], a[1]) + 4) } else { 0 });
// (loc, idx, slot, priority): set when each is in range; EAX the pair's
// address, or what the original leaves (the slot when it's the one out:
// it was read; else the caller's, 0 here).
simple!(set_start_loc_prio_h, set_start_loc_prio_c, 0x6F3B_AFC0, |a| {
    if rd(G_SETUP) == 0 || a[0] >= 12 || a[1] >= 12 {
        return 0;
    }
    if a[2] >= 12 || a[3] >= 3 {
        return a[2];
    }
    let p = prio(a[0], a[1]);
    wr(p, a[2]);
    wr(p + 4, a[3]);
    p
});
simple!(is_fog_enabled_h, is_fog_enabled_c, 0x6F3B_B200, |_| rd(rd(rd(G_SETUP) + 0x34) + 0x14));
simple!(is_fog_mask_enabled_h, is_fog_mask_enabled_c, 0x6F3B_B230, |_| rd(rd(rd(G_SETUP) + 0x34) + 0x10));

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as u32
    }
}

/// The original and ours on two copies of a made-up setup (`[G_SETUP]`
/// pointed at each in turn, put back after): its words random, its info
/// and fog pointers into it; the arguments small, bits or any. Memory and
/// EAX compared (a copy's pointers as the other's).
fn check(cpu: &mut dyn Cpu, at: u32, f: fn([u32; 4]) -> u32) -> Result<usize, String> {
    const WORDS: u32 = 0x100;
    let page = mem::map(0, 0x2000, false).map_err(|e| e.to_string())?;
    let (a, b) = (page, page + 0x1000);
    let old = rd(G_SETUP);
    let mut rng = Rng(0x5EED_1000_0000_0000 ^ at as u64);
    let n = 20_000;
    let mut r = Ok(n);
    let back = |v: u32| if (b..b + 0x1000).contains(&v) { v - b + a } else { v };
    for i in 0..n {
        for w in 0..WORDS {
            let v = super::stpl::away(rng.next(), page);
            wr(a + 4 * w, v);
            wr(b + 4 * w, v);
        }
        for (base, _) in [(a, 0), (b, 0)] {
            wr(base + 0x30, base + 0x100);
            wr(base + 0x34, base + 0x200);
            // Every start location's priorities: one array (12 pairs).
            for k in 0..12 {
                wr(base + 0xBC + 0x2C * k, base + 0x300);
            }
        }
        let pick = |rng: &mut Rng| match rng.next() % 4 {
            0 => rng.next() % 16,
            1 => 1 << (rng.next() % 32),
            2 => rng.next() % 2,
            _ => rng.next(),
        };
        let args = [pick(&mut rng), pick(&mut rng), pick(&mut rng), pick(&mut rng)];
        wr(G_SETUP, a);
        // EAX 0 when called (a setter's left as it came where it gives up:
        // the caller's, 0 for ours).
        let t = hook::call_regs(cpu, at, hook::Regs32::default(), &args);
        wr(G_SETUP, b);
        let o = back(f(args));
        wr(G_SETUP, old);
        let tw: Vec<u32> = (0..WORDS).map(|w| rd(a + 4 * w)).collect();
        // Pointers only at +0x30 and +0x34 (set above): the rest compared
        // as they are (an and with an argument can make a word like one).
        let ow: Vec<u32> = (0..WORDS).map(|w| if w == 0xC || w == 0xD || (w >= 0x2F && (w - 0x2F) % 11 == 0 && w < 0x2F + 11 * 12) { back(rd(b + 4 * w)) } else { rd(b + 4 * w) }).collect();
        if tw != ow || t != o {
            r = Err(match (0..WORDS as usize).find(|&w| tw[w] != ow[w]) {
                Some(w) => format!("input {i} {args:x?}: word {w:#x} the original {:#010x}, ours {:#010x}", tw[w], ow[w]),
                None => format!("input {i} {args:x?}: EAX the original {t:#010x}, ours {o:#010x}"),
            });
            break;
        }
    }
    wr(G_SETUP, old);
    mem::unmap(page);
    r
}

pub fn all() -> Vec<Replacement> {
    vec![
    Replacement { name: "ConvertRace", at: 0x6F3B_2600, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertAllianceType", at: 0x6F3B_2610, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertRacePref", at: 0x6F3B_2620, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertIGameState", at: 0x6F3B_2630, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertFGameState", at: 0x6F3B_2640, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertPlayerState", at: 0x6F3B_2650, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertPlayerScore", at: 0x6F3B_2660, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertPlayerGameResult", at: 0x6F3B_2670, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertUnitState", at: 0x6F3B_2680, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertAIDifficulty", at: 0x6F3B_2690, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertGameEvent", at: 0x6F3B_26A0, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertPlayerEvent", at: 0x6F3B_26B0, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertPlayerUnitEvent", at: 0x6F3B_26C0, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertUnitEvent", at: 0x6F3B_26D0, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertWidgetEvent", at: 0x6F3B_26E0, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertDialogEvent", at: 0x6F3B_26F0, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertLimitOp", at: 0x6F3B_2700, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertUnitType", at: 0x6F3B_2710, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertGameSpeed", at: 0x6F3B_2720, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertPlacement", at: 0x6F3B_2730, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertStartLocPrio", at: 0x6F3B_2740, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertGameDifficulty", at: 0x6F3B_2750, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertGameType", at: 0x6F3B_2760, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertMapFlag", at: 0x6F3B_2770, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertMapVisibility", at: 0x6F3B_2780, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertMapSetting", at: 0x6F3B_2790, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertMapDensity", at: 0x6F3B_27A0, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertMapControl", at: 0x6F3B_27B0, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertPlayerColor", at: 0x6F3B_27C0, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertPlayerSlotState", at: 0x6F3B_27D0, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertVolumeGroup", at: 0x6F3B_27E0, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertCameraField", at: 0x6F3B_27F0, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertRarityControl", at: 0x6F3B_2800, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertBlendMode", at: 0x6F3B_2810, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertTexMapFlags", at: 0x6F3B_2820, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertFogState", at: 0x6F3B_2830, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertEffectType", at: 0x6F3B_2840, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertVersion", at: 0x6F3B_2850, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertItemType", at: 0x6F3B_2860, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertAttackType", at: 0x6F3B_2870, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertDamageType", at: 0x6F3B_2880, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertWeaponType", at: 0x6F3B_2890, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertSoundType", at: 0x6F3B_28A0, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "ConvertPathingType", at: 0x6F3B_28B0, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC3, 0xCC, 0xCC, 0xCC], pop: 0, handler: identity_h, check: Some(check_identity), eax: false },
    Replacement { name: "GetHandleId", at: 0x6F3B_2D00, starts: &[0x8B, 0x44, 0x24, 0x04, 0xE9, 0xE7, 0xFF, 0xFF], pop: 0, handler: get_handle_id_h, check: Some(get_handle_id_c), eax: false },
    Replacement { name: "IsHeroUnitId", at: 0x6F3B_2E90, starts: &[0x8B, 0x44, 0x24, 0x04, 0xC1, 0xE8, 0x18, 0x83], pop: 0, handler: is_hero_unit_id_h, check: Some(is_hero_unit_id_c), eax: false },
    Replacement { name: "VersionGet", at: 0x6F3B_32F0, starts: &[0xA1, 0xE8, 0xF6, 0xA4, 0x6F, 0xC3, 0xCC, 0xCC], pop: 0, handler: version_get_h, check: Some(version_get_c), eax: false },
    Replacement { name: "GetTeams", at: 0x6F3B_ADE0, starts: &[0xA1, 0xF4, 0x65, 0xAB, 0x6F, 0x8B, 0x80, 0x9C], pop: 0, handler: get_teams_h, check: Some(get_teams_c), eax: false },
    Replacement { name: "SetPlayers", at: 0x6F3B_ADF0, starts: &[0x8B, 0x44, 0x24, 0x04, 0x8B, 0x0D, 0xF4, 0x65], pop: 0, handler: set_players_h, check: Some(set_players_c), eax: false },
    Replacement { name: "GetPlayers", at: 0x6F3B_AE00, starts: &[0xA1, 0xF4, 0x65, 0xAB, 0x6F, 0x8B, 0x40, 0x44], pop: 0, handler: get_players_h, check: Some(get_players_c), eax: false },
    Replacement { name: "SetGameTypeSupported", at: 0x6F3B_AE10, starts: &[0x83, 0x7C, 0x24, 0x08, 0x00, 0xA1, 0xF4, 0x65], pop: 0, handler: set_game_type_supported_h, check: Some(set_game_type_supported_c), eax: false },
    Replacement { name: "IsGameTypeSupported", at: 0x6F3B_AE40, starts: &[0xA1, 0xF4, 0x65, 0xAB, 0x6F, 0x8B, 0x48, 0x30], pop: 0, handler: is_game_type_supported_h, check: Some(is_game_type_supported_c), eax: false },
    Replacement { name: "GetGameTypeSelected", at: 0x6F3B_AE60, starts: &[0xA1, 0xF4, 0x65, 0xAB, 0x6F, 0x8B, 0x48, 0x30], pop: 0, handler: get_game_type_selected_h, check: Some(get_game_type_selected_c), eax: false },
    Replacement { name: "SetMapFlag", at: 0x6F3B_AE70, starts: &[0x83, 0x7C, 0x24, 0x08, 0x00, 0xA1, 0xF4, 0x65], pop: 0, handler: set_map_flag_h, check: Some(set_map_flag_c), eax: false },
    Replacement { name: "IsMapFlagSet", at: 0x6F3B_AEA0, starts: &[0xA1, 0xF4, 0x65, 0xAB, 0x6F, 0x8B, 0x48, 0x30], pop: 0, handler: is_map_flag_set_h, check: Some(is_map_flag_set_c), eax: false },
    Replacement { name: "GetGameSpeed", at: 0x6F3B_AEC0, starts: &[0xA1, 0xF4, 0x65, 0xAB, 0x6F, 0x8B, 0x48, 0x30], pop: 0, handler: get_game_speed_h, check: Some(get_game_speed_c), eax: false },
    Replacement { name: "SetGamePlacement", at: 0x6F3B_AEF0, starts: &[0xA1, 0xF4, 0x65, 0xAB, 0x6F, 0x8B, 0x48, 0x30], pop: 0, handler: set_game_placement_h, check: Some(set_game_placement_c), eax: false },
    Replacement { name: "GetGamePlacement", at: 0x6F3B_AF00, starts: &[0xA1, 0xF4, 0x65, 0xAB, 0x6F, 0x8B, 0x48, 0x30], pop: 0, handler: get_game_placement_h, check: Some(get_game_placement_c), eax: false },
    Replacement { name: "SetGameDifficulty", at: 0x6F3B_AF10, starts: &[0xA1, 0xF4, 0x65, 0xAB, 0x6F, 0x8B, 0x48, 0x30], pop: 0, handler: set_game_difficulty_h, check: Some(set_game_difficulty_c), eax: false },
    Replacement { name: "GetGameDifficulty", at: 0x6F3B_AF20, starts: &[0xA1, 0xF4, 0x65, 0xAB, 0x6F, 0x8B, 0x48, 0x30], pop: 0, handler: get_game_difficulty_h, check: Some(get_game_difficulty_c), eax: false },
    Replacement { name: "SetResourceDensity", at: 0x6F3B_AF30, starts: &[0xA1, 0xF4, 0x65, 0xAB, 0x6F, 0x8B, 0x48, 0x30], pop: 0, handler: set_resource_density_h, check: Some(set_resource_density_c), eax: false },
    Replacement { name: "GetResourceDensity", at: 0x6F3B_AF40, starts: &[0xA1, 0xF4, 0x65, 0xAB, 0x6F, 0x8B, 0x48, 0x30], pop: 0, handler: get_resource_density_h, check: Some(get_resource_density_c), eax: false },
    Replacement { name: "SetCreatureDensity", at: 0x6F3B_AF50, starts: &[0xA1, 0xF4, 0x65, 0xAB, 0x6F, 0x8B, 0x48, 0x30], pop: 0, handler: set_creature_density_h, check: Some(set_creature_density_c), eax: false },
    Replacement { name: "GetCreatureDensity", at: 0x6F3B_AF60, starts: &[0xA1, 0xF4, 0x65, 0xAB, 0x6F, 0x8B, 0x48, 0x30], pop: 0, handler: get_creature_density_h, check: Some(get_creature_density_c), eax: false },
    Replacement { name: "GetStartLocationX", at: 0x6F3B_B060, starts: &[0x8B, 0x44, 0x24, 0x04, 0x83, 0xF8, 0x0C, 0x72], pop: 0, handler: get_start_locationx_h, check: Some(get_start_locationx_c), eax: false },
    Replacement { name: "GetStartLocPrioSlot", at: 0x6F3B_B000, starts: &[0x8B, 0x0D, 0xF4, 0x65, 0xAB, 0x6F, 0x85, 0xC9], pop: 0, handler: get_start_loc_prio_slot_h, check: Some(get_start_loc_prio_slot_c), eax: false },
    Replacement { name: "GetStartLocPrio", at: 0x6F3B_B030, starts: &[0x8B, 0x0D, 0xF4, 0x65, 0xAB, 0x6F, 0x85, 0xC9], pop: 0, handler: get_start_loc_prio_h, check: Some(get_start_loc_prio_c), eax: false },
    Replacement { name: "SetStartLocPrio", at: 0x6F3B_AFC0, starts: &[0x8B, 0x0D, 0xF4, 0x65, 0xAB, 0x6F, 0x85, 0xC9], pop: 0, handler: set_start_loc_prio_h, check: Some(set_start_loc_prio_c), eax: false },
    Replacement { name: "GetStartLocationY", at: 0x6F3B_B080, starts: &[0x8B, 0x44, 0x24, 0x04, 0x83, 0xF8, 0x0C, 0x72], pop: 0, handler: get_start_locationy_h, check: Some(get_start_locationy_c), eax: false },
    Replacement { name: "IsFogEnabled", at: 0x6F3B_B200, starts: &[0xA1, 0xF4, 0x65, 0xAB, 0x6F, 0x8B, 0x48, 0x34], pop: 0, handler: is_fog_enabled_h, check: Some(is_fog_enabled_c), eax: false },
    Replacement { name: "IsFogMaskEnabled", at: 0x6F3B_B230, starts: &[0xA1, 0xF4, 0x65, 0xAB, 0x6F, 0x8B, 0x48, 0x34], pop: 0, handler: is_fog_mask_enabled_h, check: Some(is_fog_mask_enabled_c), eax: false },
    ]
}
