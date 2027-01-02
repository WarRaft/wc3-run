//! Game.dll's functions in Rust, one at a time (step 7).
//!
//! Each replaces the original at its address (a jump to a thunk), only if
//! the bytes there are the ones known (game.dll 1.26a; another build is left
//! alone). `WC3RUN_REPLACE=1` puts them in (0: not; unsaid: with the
//! feature `native` alone, slower than the original's code without it); `WC3RUN_ORIGINAL=1` keeps them out all the same. `WC3RUN_SELFTEST=1` runs
//! each one's differential check first: the original and ours on the same
//! inputs, compared (`WC3RUN_SELFTEST=<names>`: those only). A replay with `WC3RUN_DESYNC=1` checks them in a
//! whole game.

pub mod bones;
pub mod features;
pub mod fdf;
pub mod frame_cage;
pub mod frame_scroll;
pub mod frame_events;
pub mod frame_looks;
pub mod frame_more;
pub mod frame_values;
pub mod frames;
pub mod ground;
pub mod ground_images;
pub mod game_rules;
pub mod ground_places;
pub mod holds;
pub mod frame_hud;
pub mod frame_light;
pub mod drawers;
pub mod inspector;
pub mod jvm;
pub mod loading;
mod fields;
mod fog;
mod movies;
mod mpq;
mod names;
mod meta;
mod objects;
mod sfile;
mod sbig;
mod serr;
mod sdump;
mod slog;
mod smem;
mod sreg;
mod scmd;
mod deflate;
mod huff;
mod implode;
mod scomp;
mod unpack;
mod srgn;
pub mod sstart;
mod storm;
mod storm_image;
pub mod glyphs;
pub mod join;
pub mod load_save;
pub mod jpeg;
pub mod normals;
pub mod pictures;
pub mod preload;
pub mod silence;
pub mod natives;
mod leaves;
mod chains;
mod tiny;
mod tiny_sites;
mod frees;
mod frees_sites;
pub mod unit_stats;
pub mod type_fields;
pub mod unit_looks;
pub mod unit_ways;
pub mod unit_work;
mod model_parts;
pub mod sprites;
pub mod order_handles;
pub mod ability_orders;
pub mod ability_ways;
pub mod destructable_ways;
pub mod player_ways;
pub mod fog_modifiers;
pub mod screen_places;
pub mod frame_cameras;
pub mod conversions;
pub mod war3images;
pub mod handlelists;
pub mod widget_events;
pub mod handles;
mod water;
mod wrappers;
mod ctors;
mod pooldel;
mod unwind;
mod live;
pub mod native;
mod native_calls;
#[cfg(feature = "tables")]
mod native_calls_sites;
pub mod assets;
#[cfg(feature = "tables")]
mod call_chains_sites;
mod unwind_sites;
mod pooldel_sites;
mod ctors_sites;
mod wrappers_sites;
mod chains_sites;
mod object_fields;
mod object_fields_sites;
mod natives_simple;
pub mod random;
pub mod softfloat;
pub mod softmath;
pub mod stpl;
mod stpl_sites;
pub mod sounds;
pub mod stages;
pub mod strings;
pub mod table_values;
pub mod tables;
pub mod vectors;
pub mod typing;
pub mod enumerate;
pub mod near;
pub mod particles;
pub mod triangles;
mod trigger_strings;
pub mod platforms;
pub mod maths;
pub mod reforged;
pub mod buff_events;
pub mod buffs;
pub mod lightnings;
pub mod text_tags;
pub mod texts;
pub mod item_stacks;
pub mod item_ways;
pub mod triggers;
pub mod unit_events;
pub mod doodads;
pub mod illusions;
pub mod reforged_abilities;
pub mod reforged_camera;
pub mod reforged_damage;
pub mod equipment_panel;
pub mod equipment_data;
pub mod reforged_equipment;
pub mod projectiles;
pub mod reforged_effects;
pub mod reforged_fields;
pub mod reforged_input;
pub mod reforged_interface;
pub mod reforged_items;
pub mod reforged_objects;
pub mod reforged_water;
pub mod reforged_world;
pub mod reforged_marks;
pub mod reforged_orders;
pub mod reforged_sounds;
pub mod reforged_texts;
pub mod reforged_unit_fields;
pub mod reforged_units;
mod registers;
mod scene;
pub mod smooth;
pub mod screen;
mod device;
pub mod view;

use crate::cpu::Cpu;
use crate::{hook, loader, mem};

/// A function replaced: where, the bytes it starts with, how many bytes of
/// arguments it pops, and (optionally) a check against the original.
pub struct Replacement {
    pub name: &'static str,
    pub at: u32,
    pub starts: &'static [u8],
    pub pop: u16,
    pub handler: fn(&mut crate::cpu::Call) -> u64,
    pub check: Option<fn(&mut dyn Cpu) -> Result<usize, String>>,
    /// The original takes a value in EAX: the handler has it as `arg(0)`
    /// (`hook::switchable_eax`), `pop` the original's.
    pub eax: bool,
}

/// On unless `WC3RUN_ORIGINAL=1`, whatever `WC3RUN_REPLACE` says: the
/// game's reading of BNI is ours (`tables`), its JPEG textures' decoding
/// (`jpeg`: the library's code emulated was most of a map's loading), its
/// object fields' lookup (`fields`: a third of a big map's loading, Last
/// Guards 40 → 30 s), Storm's hash of names (`strings`, SStrHashHT),
/// Storm's string functions (`storm`), Game.dll's name lookup and SLK
/// cell reading (`names`), Storm's reading of a file in an MPQ by
/// storm-rs (`mpq`: our own loading's first, Last Guards 15 → 13 s). Each
/// checked call by call against the original over a whole loading
/// (WC3RUN_SHADOW=1: none differed). `GxMovie_Play` (`movies`): the
/// original's needs DirectShow, so no movie's played.
/// `SFileOpenArchive`, `SFileCloseArchive`: Storm's steps in Rust
/// (`sfile`), with a map's `assets.bni` beside it (`assets`).
const ON_BY_DEFAULT: &[&str] = &["Table_Parse", "ijlRead", "Fields_Find", "SStrHashHT", "SStrCmp", "SStrCmpI", "SStrCopy", "SStrLen", "SStrPrintf", "SStrToInt", "SStrToFloat", "SStrPack", "SStrTokenize", "Names_Find", "Slk_Value", "SFileReadFileEx", "SFileOpenArchive", "SFileCloseArchive", "SFileLoadFile", "SFileOpenFileAsArchive", "SLogVWrite", "SStrChrR", "SStrChr", "SFileUnloadFile", "SFileGetArchiveName", "SStrToInt64", "SFileLoadFileEx", "SFileFileExists", "SFileCloseFile", "SErrGetErrorStr", "SErrGetLastError", "SBigDel", "SBigNew", "SFileOpenFile", "SFileReadFile", "SFileFileExistsEx", "Storm406", "SFileGetFileSize", "SRegLoadValue", "SStrLower", "SLogCreate", "SLogClose", "SLogFlush", "SLog543", "SRegLoadString", "SErrIsDisplayingError", "SFileOpenFileEx", "SStrHash64", "SLogWrite", "SBigFromUnsigned", "SBigToBinaryBuffer", "SBigFromBinary", "SBigPowMod", "SStrUpper", "SRegSaveString", "SLog587", "SFileSetFilePointer", "SStrStr", "SBigMul", "SBigCompare", "SBigAdd", "SFileGetFileArchive", "SRegSaveValue", "SRegSaveData", "SBigSub", "SErrDisplayError", "SFileOpenPathAsArchive", "SFileEnableDirectAccess", "SStrHash", "SFileRegisterLoadNotifyProc", "SStrVPrintf", "SRgnDeleteRegion", "SLogGetDirectory", "SFileAuthenticateArchive", "SErrUnregisterHandler", "SCmdGetString", "SBigMod", "SRgnCreateRegion", "SRegLoadData", "SRegDeleteKey", "SMemFindNextHeap", "SMem496", "SErrRegisterHandler", "SCrc32", "SCmdGetBool", "SStrStrI", "SRgn537f", "SRgn534", "SRegDeleteValue", "SLogSetDirectory", "SFileSetLocale", "SFileSetBasePath", "SFileGetLocale", "SErrSetLogTitleString", "SErrCatchUnhandledExceptions", "SCompDecompress", "SStrToUnsigned", "SCmdRegisterArgList", "SCmdProcessCommandLine", "SCmdRegisterArgument", "SCmdProcess", "SCompCompress", "Storm568", "Storm460", "StormGetInstance", "Storm471", "SErrSetLastError", "SStrDup", "Storm151", "SBigDiv", "SBigShl", "SLogDump", "SBigIsPrime", "SMemAlloc", "SMemFree", "SMemReAlloc", "SMem399", "SMsgSetDefaultWindow", "SFileAuthenticateArchiveEx", "LevelValue", "Slk_Cell", "Object_Text", "Object_Int", "Profile_Index", "Object_IndexId", "Object_TextAt", "Object_IntAt", "Meta_Data", "Meta_Profile", "Object_ListHas", "GxMovie_Play"];

/// Not pure: they change the game's state (a table filled, its memory
/// allocated: the string natives make a string in the JASS machine's
/// table; SStrToFloat's result is on the x87's stack), so not shadowed
/// (ours run and undone, then the original: the undoing knows writes,
/// not a heap's state or the x87's). Their checks and the
/// replays check them.
const NOT_PURE: &[&str] = &["SStrToFloat", "I2S", "R2S", "R2SW", "SubString", "StringCase", "SFileOpenArchive", "SFileCloseArchive", "SFileLoadFile", "SFileOpenFileAsArchive", "SLogVWrite", "SFileUnloadFile", "SFileLoadFileEx", "SFileCloseFile", "SErrGetErrorStr", "SBigDel", "SBigNew", "SFileOpenFile", "SFileReadFile", "Storm406", "SStrLower", "SLogCreate", "SLogClose", "SLogFlush", "SFileOpenFileEx", "SLogWrite", "SBigFromUnsigned", "SBigToBinaryBuffer", "SBigFromBinary", "SBigPowMod", "SStrUpper", "SRegSaveString", "SFileSetFilePointer", "SBigMul", "SBigAdd", "SRegSaveValue", "SRegSaveData", "SBigSub", "SErrDisplayError", "SFileOpenPathAsArchive", "SFileEnableDirectAccess", "SFileRegisterLoadNotifyProc", "SRgnDeleteRegion", "SLogGetDirectory", "SFileAuthenticateArchive", "SErrUnregisterHandler", "SCmdGetString", "SBigMod", "SRgnCreateRegion", "SRegLoadData", "SRegDeleteKey", "SMemFindNextHeap", "SMem496", "SErrRegisterHandler", "SCrc32", "SRgn537f", "SRgn534", "SRegDeleteValue", "SLogSetDirectory", "SFileSetLocale", "SFileSetBasePath", "SErrSetLogTitleString", "SErrCatchUnhandledExceptions", "SCompDecompress", "SCmdRegisterArgList", "SCmdProcessCommandLine", "SCmdRegisterArgument", "SCmdProcess", "SCompCompress", "Storm568", "Storm460", "Storm471", "SErrSetLastError", "SStrDup", "Storm151", "SBigDiv", "SBigShl", "SLogDump", "SBigIsPrime", "SMemAlloc", "SMemFree", "SMemReAlloc", "SMem399", "SMsgSetDefaultWindow", "SFileAuthenticateArchiveEx", "Table_Parse", "GxMovie_Play", "TRefCnt_Release", "Frees_Deleting", "Frees_Fields", "Frees_Calling", "Wrap_StaticMethod", "TSList_Delete", "TSList_ArrayFree", "TSHashTable_MonitorFullness", "TSHashTable_InitBuckets", "TSGrowableArray_Reallocate4", "TSGrowableArray_Reallocate8", "TSGrowableArray_Reallocate12", "TSGrowableArray_Reallocate16", "TSGrowableArray_Reallocate20", "TSGrowableArray_Reallocate24", "TSGrowableArray_New4", "TSGrowableArray_New8", "TSGrowableArray_SetCountPod", "TSGrowableArray_ListsReallocate", "TSGrowableArray_ListsSetCount", "TSHashTable_InternalResize", "TSLink_DeletingDtor", "TSFixedArray_SetMax4", "TSFixedArray_Set4", "TSFixedArray_CopyCtor", "TSGrowableArray_CopyCtor", "Frees_Field0", "Ctor_BaseThenStores", "Pool_Delete", "Unwind_Funclet", "TRefCntPtr_AssignTyped", "TRefCntPtr_CtorTyped", "Pool_New", "TSHashTable_InternalClear", "TSHashTable_Destroy", "TSHashTable_Dtor", "Pool_NewVt", "TSHashTable_Insert", "Native_Calls", "Call_Chain", crate::contract::EXACT, "Tiny_Al", "Tiny_OrEax", "Tiny_Ax"];

/// The replacements, one an address; `families`: the families' own sites too
/// where a Rust function (`native`) stands for them in the game.
fn all(families: bool) -> Vec<Replacement> {
    let mut v = vec![
        jpeg::READ,
        fields::FIND,
        strings::STORM_HASH,
        storm::CMP,
        storm::CMP_I,
        storm::COPY,
        storm::LEN,
        storm::PRINTF,
        storm::TO_INT,
        storm::TO_UNSIGNED,
        scmd::REGISTER_LIST,
        scmd::PROCESS_COMMAND_LINE,
        scmd::REGISTER_ARGUMENT,
        scmd::PROCESS,
        storm::TO_FLOAT,
        storm::PACK,
        storm::TOKENIZE,
        mpq::READ,
        assets::OPEN_ARCHIVE,
        assets::CLOSE_ARCHIVE,
        sfile::LOAD_FILE,
        sfile::OPEN_FILE_AS_ARCHIVE,
        slog::VWRITE,
        storm::CHR_R,
        storm::CHR,
        sfile::UNLOAD_FILE,
        sfile::ARCHIVE_NAME,
        sfile::LOAD_FILE_EX,
        sfile::FILE_EXISTS,
        sfile::CLOSE_FILE_R,
        serr::GET_ERROR_STR,
        serr::GET_LAST_ERROR,
        sbig::DEL,
        sbig::NEW,
        smem::USED_R,
        sfile::FILE_SIZE,
        sreg::LOAD_VALUE,
        storm::LOWER,
        slog::CREATE,
        slog::CLOSE,
        slog::FLUSH,
        slog::TIME,
        sreg::LOAD_STRING,
        serr::IS_DISPLAYING,
        sfile::OPEN_FILE_EX_R,
        storm::HASH64,
        slog::WRITE,
        sbig::FROM_UNSIGNED,
        sbig::TO_BINARY_BUFFER,
        sbig::FROM_BINARY,
        sbig::POW_MOD,
        storm::UPPER,
        sreg::SAVE_STRING,
        slog::READY_R,
        sfile::SET_POINTER,
        storm::STR,
        sbig::MUL,
        sbig::COMPARE,
        sbig::ADD,
        sfile::FILE_ARCHIVE,
        sreg::SAVE_VALUE,
        sreg::SAVE_DATA,
        sbig::SUB,
        serr::DISPLAY,
        sfile::OPEN_PATH,
        sfile::ENABLE_DIRECT,
        storm::HASH,
        sfile::REGISTER_NOTIFY,
        storm::VPRINTF,
        srgn::DELETE_REGION,
        slog::GET_DIRECTORY,
        sfile::AUTHENTICATE,
        sfile::AUTHENTICATE_EX,
        serr::UNREGISTER,
        scmd::GET_STRING,
        sbig::MOD,
        srgn::CREATE_REGION,
        sreg::LOAD_DATA,
        sreg::DELETE_KEY,
        smem::FIND_NEXT,
        smem::SET_FLAGS,
        smem::STORM_399,
        serr::SET_DEFAULT_WINDOW,
        serr::REGISTER,
        storm::CRC32,
        scmd::GET_BOOL,
        storm::STR_I,
        srgn::BOUNDING,
        srgn::COMBINE_RECT,
        sreg::DELETE_VALUE,
        slog::SET_DIRECTORY,
        sfile::SET_LOCALE,
        sfile::SET_BASE_PATH,
        sfile::GET_LOCALE,
        serr::SET_LOG_TITLE,
        serr::CATCH_UNHANDLED,
        scomp::DECOMPRESS,
        scomp::COMPRESS_R,
        serr::STORM_568,
        serr::STORM_460,
        serr::GET_INSTANCE,
        serr::STORM_471,
        serr::SET_LAST,
        storm::DUP,
        sfile::STORM_151,
        sbig::DIV,
        sbig::SHL,
        slog::DUMP,
        sbig::IS_PRIME,
        smem::ALLOC_R,
        smem::FREE_R,
        smem::REALLOC_R,
        sfile::OPEN_FILE,
        sfile::READ_FILE_R,
        sfile::FILE_EXISTS_EX,
        storm::TO_INT64,
        movies::PLAY,
        names::FIND,
        names::VALUE,
        names::LEVEL_VALUE,
        objects::SLK_CELL,
        objects::OBJECT_TEXT,
        objects::OBJECT_INT,
        objects::PROFILE_INDEX,
        objects::INDEX_ID,
        objects::TEXT_AT,
        objects::INT_AT,
        objects::LIST_HAS,
        normals::COMPUTE,
        meta::DATA,
        meta::PROFILE,
        random::NEXT,
        natives::GET_RANDOM_INT,
        softfloat::ADD,
        softfloat::SUB,
        softfloat::MUL,
        softfloat::DIV,
        softfloat::RECIPROCAL,
        softfloat::FROM_INT,
        softfloat::TO_INT,
        softfloat::TO_INT_SATURATED,
        softfloat::ISQRT,
        softfloat::SQRT,
        softfloat::SIN,
        softfloat::COS,
        softfloat::SIN_COS,
        softfloat::TAN,
        natives::DEG2RAD_N,
        natives::RAD2DEG_N,
        natives::SIN_N,
        natives::COS_N,
        natives::TAN_N,
        natives::SQUARE_ROOT_N,
        natives::I2R_N,
        natives::R2I_N,
        natives::GET_RANDOM_REAL_N,
        softmath::TRUNC,
        softmath::POWI,
        softmath::LN,
        softmath::EXP,
        softmath::POW,
        softmath::ATAN,
        softmath::ATAN2,
        softmath::ACOS,
        softmath::ASIN,
        softmath::ATAN_N,
        softmath::ATAN2_N,
        softmath::ASIN_N,
        softmath::ACOS_N,
        softmath::POW_N,
        strings::IPOW,
        strings::FLOOR,
        strings::FRAC,
        strings::ROUND,
        strings::FORMAT,
        strings::PARSE,
        strings::S2I_N,
        strings::STRING_HASH_N,
        strings::S2R_N,
        strings::I2S_N,
        strings::R2S_N,
        strings::R2SW_N,
        strings::SUB_STRING_N,
        strings::STRING_LENGTH_N,
        strings::STRING_CASE_N,
        fog::ADD_CLAMPED,
        vectors::RAY_POINT,
        vectors::GRID_CELL,
        vectors::VEC4_MUL,
        vectors::LENGTH_CLAMPED,
        tables::PARSE,
    ];
    // The families made from the DLL's code from here.
    let made = v.len();
    v.extend(stpl::all());
    v.extend(natives_simple::all());
    v.extend(leaves::all());
    v.extend(object_fields::all());
    v.extend(chains::all());
    v.extend(tiny::all());
    v.extend(frees::all());
    v.extend(wrappers::all());
    v.extend(ctors::all());
    v.extend(pooldel::all());
    v.extend(unwind::all());
    v.extend(native_calls::all());
    // Not a family's where a caller reads ECX or EDX after: its handler
    // doesn't leave them as the original, the exact site does.
    let mut k = 0;
    v.retain(|r| {
        k += 1;
        k <= made || native_calls::ops_of(r.handler) || !native_calls::exact(r.at)
    });
    // One check a name (a name's checked once: two families of one name
    // would leave one unchecked).
    let mut checks = std::collections::HashMap::new();
    for r in &v {
        let c = r.check.map(|f| f as usize);
        let first = *checks.entry(r.name).or_insert(c);
        assert!(first == c, "two families named {}", r.name);
    }
    // One per address: the first (a family's generated sites may hold one
    // an earlier replaces).
    // A family's site that's a Rust function too (`native`) is that one:
    // the others call it with no way through the emulator, no site looked
    // up. Not in the self-test nor the inventory: the families' own checks.
    if !families {
        let mut k = 0;
        v.retain(|r| {
            k += 1;
            k <= made || native_calls::ops_of(r.handler) || !native::takes(r.at)
        });
    }
    if !families {
        v.retain(|r| !KNOWN_CALLERS.iter().any(|c| c.0 == r.at));
    }
    let mut seen = std::collections::HashSet::new();
    v.retain(|r| {
        let first = seen.insert(r.at);
        if !first {
            log::debug!("{:#x}: {} too, left to the first", r.at, r.name);
        }
        first
    });
    v
}

/// The game's functions a hook of ours knows as its caller, by the return
/// address on the stack: (the function, the address). They stay the
/// original's: ours leave that word unwritten.
const KNOWN_CALLERS: &[(u32, u32)] = &[
    (0x6F30_8B60, reforged_camera::DONE_WITH),
    (0x6F38_2150, reforged_camera::BY_KEYS[0]),
    (0x6F37_6910, reforged_camera::BY_KEYS[1]),
    (0x6F35_75F0, reforged_camera::BY_KEYS[2]),
    (0x6F35_B970, reforged_objects::HINT),
    (0x6F36_58B0, reforged_orders::TARGET_CHOSEN),
    (0x6F39_CB20, reforged_orders::PLACE_CHOSEN),
    (0x6F33_4180, smooth::ASKED_FROM),
    (0x6F60_9B50, holds::SIMPLE_SHOW_CHILD),
    (0x6F60_9AD0, holds::SIMPLE_HIDE_CHILD),
];

/// Those of [`KNOWN_CALLERS`] that aren't so in the game loaded: the address isn't
/// after a call in the function.
fn callers_wrong() -> Vec<u32> {
    use iced_x86::{Decoder, DecoderOptions, FlowControl};
    let calls = |f: u32, back: u32| {
        let code = unsafe { mem::slice(f, 0x1000) };
        let mut d = Decoder::with_ip(32, code, f as u64, DecoderOptions::NONE);
        let mut last = FlowControl::Next;
        while d.can_decode() && (d.ip() as u32) < back {
            let i = d.decode();
            // (The next function: padding between.)
            if i.mnemonic() == iced_x86::Mnemonic::Int3 {
                return false;
            }
            last = i.flow_control();
        }
        d.ip() as u32 == back && matches!(last, FlowControl::Call | FlowControl::IndirectCall)
    };
    KNOWN_CALLERS.iter().filter(|c| !calls(c.0, c.1)).map(|c| c.1).collect()
}

thread_local! {
    static SITE: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// The replaced function being run: its address (a family's handler reads
/// its site's own constants there, `stpl`).
pub fn site() -> u32 {
    SITE.get()
}

/// Sets [`site`] (a check calling a family's handler as a site would).
pub fn set_site(at: u32) {
    SITE.set(at);
}

/// Replacements around the original (it does the work, ours adds to it):
/// not counted as ours where the inventory asks what a tree needs. None
/// now (SErrDisplayError was, its dumps Storm's till 2026-12-23).
pub const AROUND_ORIGINAL: &[&str] = &[];

/// What's replaced (where, the name): the coverage in `symbols`.
pub fn replaced() -> Vec<(u32, &'static str)> {
    all(true).iter().map(|r| (r.at, r.name)).collect()
}

/// How a replacement is checked, as this build knows it (the inventory's
/// `check`): its self-test (`WC3RUN_SELFTEST`), shadowed call by call
/// (`WC3RUN_SHADOW`: the pure ones), on by default (shadowed over whole
/// loadings: [`ON_BY_DEFAULT`]), and how many sites share its name (a
/// family's check is run once for them all).
pub struct Checked {
    pub at: u32,
    pub name: &'static str,
    pub check: bool,
    pub shadow: bool,
    pub loading: bool,
    pub sites: u32,
}

/// Each replacement's [`Checked`].
pub fn checks() -> Vec<Checked> {
    let all = all(true);
    let mut sites: std::collections::HashMap<&str, u32> = std::collections::HashMap::new();
    for r in &all {
        *sites.entry(r.name).or_default() += 1;
    }
    all.iter()
        .map(|r| Checked {
            at: r.at,
            name: r.name,
            check: r.check.is_some(),
            shadow: r.check.is_some() && !NOT_PURE.contains(&r.name) && !r.eax,
            loading: ON_BY_DEFAULT.contains(&r.name),
            sites: sites[r.name],
        })
        .collect()
}

/// How many times each replacement has been called (`WC3RUN_COUNTS=<s>`:
/// logged every that many seconds).
static COUNTS: std::sync::Mutex<Vec<(&'static str, &'static std::sync::atomic::AtomicU64)>> = std::sync::Mutex::new(Vec::new());

fn counter(name: &'static str) -> &'static std::sync::atomic::AtomicU64 {
    let c: &'static std::sync::atomic::AtomicU64 = Box::leak(Box::new(std::sync::atomic::AtomicU64::new(0)));
    COUNTS.lock().unwrap().push((name, c));
    c
}

/// The calls so far: (name, count), the replacements in their order.
pub fn counts() -> Vec<(&'static str, u64)> {
    COUNTS.lock().unwrap().iter().map(|(n, c)| (*n, c.load(std::sync::atomic::Ordering::Relaxed))).collect()
}

fn log_counts_every(secs: u64) {
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(secs));
        let line: Vec<String> = counts().iter().map(|(n, c)| format!("{n} {c}")).collect();
        log::info!("calls: {}", line.join(", "));
        log_callers();
    });
}

/// `WC3RUN_CALLERS=SoftFloat_Sqrt,...`: where those are called from, the
/// most first, logged with the counts (finding what to replace next).
fn callers_traced(name: &str) -> bool {
    std::env::var("WC3RUN_CALLERS").is_ok_and(|v| v.split(',').any(|n| n == name))
}

static CALLERS: std::sync::Mutex<Option<std::collections::HashMap<(&'static str, u32), u64>>> = std::sync::Mutex::new(None);

fn note_caller(name: &'static str, ret: u32) {
    *CALLERS.lock().unwrap().get_or_insert_with(Default::default).entry((name, ret)).or_default() += 1;
}

fn log_callers() {
    let map = CALLERS.lock().unwrap().clone().unwrap_or_default();
    let mut v: Vec<_> = map.into_iter().collect();
    v.sort_by_key(|e| std::cmp::Reverse(e.1));
    for ((name, ret), n) in v.into_iter().take(40) {
        log::info!("caller of {name}: {} {n}", loader::describe(ret));
    }
}

/// The replaced functions whose contract (`contract`) has problems.
fn contracts_broken() -> Vec<u32> {
    // Each module's replacements checked against its own code (Game.dll's,
    // Storm.dll's, ijl15.dll's).
    let mut broken = Vec::new();
    let (mut checked, mut problems) = (0, 0);
    let all = replaced();
    let mut modules: Vec<String> = all.iter().filter_map(|(at, _)| loader::try_describe(*at)).filter_map(|d| d.split('+').next().map(str::to_string)).collect();
    modules.sort();
    modules.dedup();
    for module in modules {
        let mine: Vec<(u32, &'static str)> = all.iter().filter(|(at, _)| loader::try_describe(*at).is_some_and(|d| d.split('+').next() == Some(module.as_str()))).copied().collect();
        let Some(path) = loader::find(&module).and_then(loader::path) else { continue };
        let Ok(bytes) = std::fs::read(&path) else { continue };
        let Ok(pe) = crate::pe::parse(&bytes) else { continue };
        let Ok(code) = crate::contract::decode(&bytes, &pe) else { continue };
        let reports = crate::contract::check(&code, &mine);
        for r in &reports {
            for l in r.lines.iter().filter(|_| r.problems > 0) {
                log::warn!("{} contract: {l}", r.name);
            }
        }
        checked += reports.len();
        problems += reports.iter().filter(|r| r.problems > 0).count();
        broken.extend(reports.iter().filter(|r| r.problems > 0).map(|r| r.at));
    }
    log::info!("contracts: {checked} functions, {problems} with problems");
    broken
}

/// A replacement's handler with what's asked to be noted of its calls
/// (WC3RUN_COUNTS, WC3RUN_CALLERS).
fn noted(r: &Replacement) -> crate::cpu::Handler {
    let (h, at, name) = (r.handler, r.at, r.name);
    let count = std::env::var_os("WC3RUN_COUNTS").is_some().then(|| counter(name));
    let traced = callers_traced(name);
    std::sync::Arc::new(move |c: &mut crate::cpu::Call| {
        SITE.set(at);
        if let Some(count) = count {
            count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        if traced {
            note_caller(name, unsafe { mem::read_u32(c.esp) });
        }
        h(c)
    })
}

/// A function of the game's with ours in its place (`f`: the call, where
/// the original is), switched on: its start as expected, or a switch's jump
/// by now (a call chain's), which ours goes over.
fn put_in(cpu: &mut dyn Cpu, at: u32, starts: &[u8], pop: u16, f: fn(&mut crate::cpu::Call, u32) -> u64) {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};
    let here = unsafe { mem::slice(at, starts.len() as u32) };
    if here != starts && !(here[0] == 0xE9 && here[5..] == starts[5..]) {
        log::error!("Game.dll's {at:#x} isn't what's expected: left as it is");
        return;
    }
    let original = Arc::new(AtomicU32::new(0));
    let o = original.clone();
    match hook::switchable(cpu, at, pop, Arc::new(move |c: &mut crate::cpu::Call| f(c, o.load(Ordering::Relaxed))), true) {
        Ok(s) => original.store(s.original, Ordering::Relaxed),
        Err(e) => log::error!("{at:#x}: {e}"),
    }
}

/// The replacements put in once Game.dll is loaded (called after loads).
pub fn install_once(cpu: &mut dyn Cpu) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static DONE: AtomicBool = AtomicBool::new(false);
    if DONE.load(Ordering::Relaxed) || loader::find("game.dll").is_none() {
        return;
    }
    DONE.store(true, Ordering::Relaxed);
    if let Some(secs) = std::env::var("WC3RUN_COUNTS").ok().and_then(|v| v.parse().ok()) {
        log_counts_every(secs);
    }
    let selftest = std::env::var_os("WC3RUN_SELFTEST").is_some();
    if selftest {
        log::info!("values: {}", softmath::samples());
    }
    // The contracts (WC3RUN_SELFTEST): a replacement whose function is
    // entered in its middle, leaves by a jump, or whose callers read a
    // register its original leaves alone or writes, isn't put in.
    let broken: Vec<u32> = if selftest { contracts_broken() } else { Vec::new() };
    // Every replacement's function made switchable, the original's way on
    // (its code through a trampoline: a compare and two jumps more).
    // Not one hooked already (`join`, `load_save`, put in as game.dll is
    // loaded): the hook's jump would be the original's way, and ours on
    // would never get to it (a family's sites have no `starts` to tell).
    let hooked: std::collections::HashSet<u32> = hook::jumps().into_iter().collect();
    // The functions done by their ops, or as Rust ones made of them.
    let mut straight: Vec<u32> = Vec::new();
    for r in all(selftest) {
        if broken.contains(&r.at) {
            log::error!("{}: its contract with the rest of the code isn't kept (wc3-run contract): left as it is", r.name);
            continue;
        }
        // A library that isn't loaded (ijl15.dll: ours in its place).
        if !loader::loaded(r.at) {
            continue;
        }
        // Storm's: put in already, there's no Storm.dll (`sstart`).
        if sstart::gone() && loader::base_of(r.at) == loader::find("storm.dll") {
            continue;
        }
        if hooked.contains(&r.at) {
            log::info!("{}: {} has a hook of ours: left as it is", r.name, loader::describe(r.at));
            continue;
        }
        let here = unsafe { mem::slice(r.at, r.starts.len() as u32) };
        if here != r.starts {
            log::warn!("{}: not the bytes known at {} (another build?): left as it is", r.name, loader::describe(r.at));
            continue;
        }
        let h = r.handler;
        // Counted only when they're logged (WC3RUN_COUNTS): an atomic add
        // a call was a cost of its own (millions a second as a map loads).
        let count = std::env::var_os("WC3RUN_COUNTS").is_some().then(|| counter(r.name));
        let traced = callers_traced(r.name);
        let original = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let orig = original.clone();
        // Shadowed (WC3RUN_SHADOW=1, the pure ones: those with a check):
        // ours run and undone, the original run (what the game gets), the
        // two compared.
        // Not one taking EAX (the shadow's original call gives it none).
        // Nor Storm's: files, the registry, its own heap; its check does.
        let shadow = std::env::var_os("WC3RUN_SHADOW").is_some()
            && r.check.is_some()
            && !NOT_PURE.contains(&r.name)
            && !r.eax
            && loader::base_of(r.at) != loader::find("storm.dll");
        let name = r.name;
        let at = r.at;
        let handler = std::sync::Arc::new(move |c: &mut crate::cpu::Call| {
            SITE.set(at);
            if let Some(count) = count {
                count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
            if traced {
                note_caller(name, unsafe { mem::read_u32(c.esp) });
            }
            if shadow {
                return shadowed(name, h, orig.load(std::sync::atomic::Ordering::Relaxed), c);
            }
            h(c)
        });
        let made = if r.eax { hook::switchable_eax(cpu, r.at, r.pop, handler, false) } else { hook::switchable(cpu, r.at, r.pop, handler, false) };
        match made {
            Ok(mut sw) => {
                original.store(sw.original, std::sync::atomic::Ordering::Relaxed);
                if native_calls::ops_of(r.handler) {
                    sw.native = native::of(r.at);
                    straight.push(r.at);
                }
                SWITCHES.lock().unwrap().push((r.name, r.at, sw, r.check))
            }
            Err(e) => log::error!("{}: {e}", r.name),
        }
    }
    // The checks (WC3RUN_SELFTEST): each replacement against its original,
    // the original reached through its switch's trampoline (all off): the
    // trampolines checked too. One that differs stays off.
    let mut failed = Vec::new();
    if selftest {
        let list: Vec<_> = SWITCHES.lock().unwrap().iter().map(|(n, _, _, c)| (*n, *c)).collect();
        let mut done: Vec<&str> = Vec::new();
        // WC3RUN_SELFTEST=<names> (a comma between): only those checked.
        let only = std::env::var("WC3RUN_SELFTEST").unwrap_or_default();
        let only: Vec<&str> = if only == "1" { Vec::new() } else { only.split(',').map(str::trim).filter(|n| !n.is_empty()).collect() };
        for (name, check) in list {
            let Some(check) = check else { continue };
            if !only.is_empty() && !only.contains(&name) {
                continue;
            }
            // A family's sites (`stpl`): one name, checked once.
            if done.contains(&name) {
                continue;
            }
            done.push(name);
            log::debug!("{name}: checking");
            let before = mem::handed_out();
            let checked = check(cpu);
            let left = mem::handed_out().saturating_sub(before) >> 20;
            if left >= 16 {
                log::warn!("{name}: its check leaves {left} MB behind");
            }
            match checked {
                Ok(n) => log::info!("{name}: the same as the original on {n} inputs"),
                Err(e) => {
                    log::error!("{name}: differs from the original: {e}; left off");
                    failed.push(name);
                }
            }
        }
    }
    for at in callers_wrong() {
        log::error!("{at:#x}: not where its function of KNOWN_CALLERS calls from");
    }
    // On: WC3RUN_REPLACE=1 (or all) every one, or names (a comma between);
    // 0 only ON_BY_DEFAULT's; WC3RUN_ORIGINAL=1 none. Unsaid: every one
    // where the sites are Rust functions (`native`: faster than the
    // original's code), else 0 (interpreted: slower).
    let want = std::env::var("WC3RUN_REPLACE").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| if native::on() { "1" } else { "0" }.into());
    let original = crate::mods::on() || std::env::var("WC3RUN_ORIGINAL").is_ok_and(|v| !v.is_empty());
    let mut on = 0;
    // (name, its first place, how many)
    let mut replaced: Vec<(&str, u32, usize)> = Vec::new();
    for (name, at, sw, _) in SWITCHES.lock().unwrap().iter() {
        // WC3RUN_SKIP=<names>: those left off (the defaults too).
        let skipped = std::env::var("WC3RUN_SKIP").is_ok_and(|v| v.split(',').any(|n| n.trim() == *name));
        let asked = !skipped && (want == "1" || want == "all" || want.split(',').any(|n| n.trim() == *name) || ON_BY_DEFAULT.contains(name));
        if asked && !original && !failed.contains(name) {
            hook::set_switch(sw, true);
            on += 1;
            match replaced.iter_mut().find(|r| r.0 == *name) {
                Some(r) => r.2 += 1,
                None => replaced.push((name, *at, 1)),
            }
        }
    }
    for &(name, at, n) in &replaced {
        BASE_ON.lock().unwrap().push(name);
        match n {
            1 => log::info!("{name} replaced ({})", loader::describe(at)),
            n => log::info!("{name} replaced ({n} functions)"),
        }
    }
    *FAILED.lock().unwrap() = failed;
    let code = game_code();
    features::install(cpu);
    loading::install(cpu);
    trigger_strings::install(cpu);
    pictures::install(cpu);
    preload::install(cpu);
    silence::install(cpu);
    crate::jass::game::install(cpu);
    stages::install(cpu);
    if crate::win::d3d8::layers::on() {
        drawers::install(cpu);
    }
    view::install(cpu);
    platforms::install(cpu);
    bones::install(cpu);
    particles::install(cpu);
    near::install(cpu);
    enumerate::install(cpu);
    triangles::install(cpu);
    registers::install(cpu);
    device::install(cpu);
    scene::install(cpu);
    ground::install(cpu);
    water::install(cpu);
    smooth::install(cpu);
    typing::install(cpu);
    glyphs::install(cpu);
    sounds::install(cpu);
    if let Some((base, before)) = code {
        leave_patched(base, &before, &straight);
    }
    log::info!("{} functions switchable, {on} replaced (WC3RUN_REPLACE; {} by default)", SWITCHES.lock().unwrap().len(), ON_BY_DEFAULT.join(", "));
    // WC3RUN_STORM_REACHED=<file>: Storm's code that still runs from here
    // (its .text watched), for leaving Storm.dll behind.
    if let Some(file) = std::env::var_os("WC3RUN_STORM_REACHED")
        && let Some(base) = loader::find("storm.dll")
    {
        let pe = base + unsafe { mem::read_u32(base + 0x3c) };
        let first = pe + 0x18 + unsafe { mem::read_u16(pe + 0x14) } as u32;
        let (va, len) = unsafe { (mem::read_u32(first + 12), mem::read_u32(first + 8)) };
        log::info!("Storm's code watched: {:#x}+{len:#x}", base + va);
        crate::cpu::emu::watch(base + va, len, file.into());
    }
    // The checks call through the replacements too: the game's calls from here.
    for (_, c) in COUNTS.lock().unwrap().iter() {
        c.store(0, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Game.dll's code (its first section) as it is now, and where.
fn game_code() -> Option<(u32, Vec<u8>)> {
    let base = loader::find("game.dll")?;
    unsafe {
        let pe = base + mem::read_u32(base + 0x3C);
        let first = pe + 0x18 + mem::read_u16(pe + 0x14) as u32;
        let (at, len) = (base + mem::read_u32(first + 12), mem::read_u32(first + 8));
        Some((at, mem::slice(at, len).to_vec()))
    }
}

/// The functions whose code one of ours has changed since `before` (a limit
/// raised, a call to another), not only hooked at their start: `straight`'s
/// are of the game's own code, the change isn't in them. The original, with
/// the change, is run instead.
fn leave_patched(base: u32, before: &[u8], straight: &[u32]) {
    let mut sites = straight.to_vec();
    sites.sort_unstable();
    let starts: std::collections::HashSet<u32> = hook::jumps().into_iter().filter(|j| j % 16 == 0).collect();
    let now = unsafe { mem::slice(base, before.len() as u32) };
    let mut left = std::collections::BTreeSet::new();
    for (i, (a, b)) in before.chunks(4096).zip(now.chunks(4096)).enumerate() {
        if a == b {
            continue;
        }
        for (k, _) in a.iter().zip(b).enumerate().filter(|(_, (a, b))| a != b) {
            left.extend(patched(&sites, &starts, base + (i * 4096 + k) as u32));
        }
    }
    for (_, at, sw, _) in SWITCHES.lock().unwrap().iter().filter(|s| left.contains(&s.1)) {
        log::debug!("{at:#x}: its code is changed: the original's");
        hook::set_switch(sw, false);
    }
}

/// The one of `sites` (sorted) a changed byte is inside; none for the jump
/// of a hook at a function's start (`starts`: functions are at sixteens).
fn patched(sites: &[u32], starts: &std::collections::HashSet<u32>, at: u32) -> Option<u32> {
    if (at - 4..=at).any(|s| starts.contains(&s)) {
        return None;
    }
    let site = *sites[..sites.partition_point(|s| *s <= at)].last()?;
    (at - site >= 5).then_some(site)
}

thread_local! {
    /// In a shadowed call (ours run first, its writes undone).
    static SHADOWING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Ours left the call to the original (`decline`).
    static DECLINED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether a replacement runs shadowed: one that leaves a call to the
/// original says so (`decline`) rather than calling it, as the original's
/// own writes aren't undone (a read's place in its file moved twice).
pub fn shadowing() -> bool {
    SHADOWING.get()
}

/// A read through a bad pointer where Storm's code reads through it (a
/// null handle's field): made by the guest (a stub of ours, `mov eax,
/// [ecx]; ret`), so it faults as Storm's would, with the guest's stack.
pub fn fault_read(cpu: &mut dyn Cpu, at: u32) -> u32 {
    static STUB: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    let stub = *STUB.get_or_init(|| {
        let page = mem::map(0, 0x1000, true).expect("a page for the fault's stub");
        unsafe { mem::write(page, &[0x8B, 0x01, 0xC3]) };
        page
    });
    hook::call_regs(cpu, stub, hook::Regs32 { ecx: at, ..Default::default() }, &[])
}

/// Storm's stack cookie found overwritten (MSVC's __report_gsfailure,
/// 0x15038c3f, where Storm's own code would run over its buffer): the
/// unhandled-exception filter cleared, the process ended with 0xc0000409
/// (TerminateProcess). (Not UnhandledExceptionFilter's report: no filter
/// is left to call.)
pub fn stack_overrun(cpu: &mut dyn Cpu, what: &str) -> u32 {
    log::error!("{what}: Storm's stack buffer runs over (onto its cookie): the process ends, as Storm's would (0xc0000409)");
    let slot = |at: u32| unsafe { mem::read_u32(at) };
    cpu.call(slot(0x1504_11BC), &[0]);
    let process = cpu.call(slot(0x1504_1110), &[]);
    cpu.call(slot(0x1504_11A8), &[process, 0xC000_0409])
}

/// The call left to the original: run once, nothing compared.
pub fn decline() {
    DECLINED.set(true);
}

/// A call shadowed: ours run with its writes noted, undone; the original
/// run through its trampoline on the same registers and stack (its writes
/// stay: the game is the original's); its result and the memory ours wrote
/// compared. A difference logged (the first 20 of each), counted.
fn shadowed(name: &'static str, ours: fn(&mut crate::cpu::Call) -> u64, original: u32, c: &mut crate::cpu::Call) -> u64 {
    mem::journal_begin();
    SHADOWING.set(true);
    let r = ours(c) as u32;
    SHADOWING.set(false);
    let wrote = mem::journal_end();
    let ours_bytes: Vec<(u32, Vec<u8>)> = wrote.iter().map(|(a, old)| (*a, unsafe { mem::slice(*a, old.len() as u32) }.to_vec())).collect();
    for (a, old) in wrote.iter().rev() {
        unsafe { mem::write(*a, old) };
    }
    let args = c.args();
    if DECLINED.replace(false) {
        let regs = hook::Regs32 { ecx: c.ecx, edx: c.edx, ebx: c.ebx, esi: c.esi, edi: c.edi };
        let (eax, edx) = hook::call_regs_edx(c.cpu, original, regs, &args);
        return eax as u64 | (edx as u64) << 32;
    }
    // The original's EAX and EDX are what the game gets (EDX: a caller may
    // read it, kept or set).
    let regs = hook::Regs32 { ecx: c.ecx, edx: c.edx, ebx: c.ebx, esi: c.esi, edi: c.edi };
    let (theirs, theirs_edx) = hook::call_regs_edx(c.cpu, original, regs, &args);
    let mut diffs = Vec::new();
    let (mut ret, mut memory) = (false, false);
    if theirs != r {
        ret = true;
        diffs.push(format!("returned {theirs:#x}, ours {r:#x}"));
    }
    // (Below the caller's stack pointer: a stack no one's using, the
    // arguments of ours' calls back into the guest left there.)
    let dead = |a: u32| a < c.esp && c.esp - a <= 0x10_0000;
    for (a, b) in ours_bytes.iter().filter(|(a, _)| !dead(*a)) {
        let now = unsafe { mem::slice(*a, b.len() as u32) };
        if now != b.as_slice() {
            memory = true;
            diffs.push(format!("[{a:#x}] the original {}, ours {}", hex(now), hex(b)));
        }
    }
    if ret || memory {
        let mut g = SHADOW_BY.lock().unwrap();
        let e = g.get_or_insert_default().entry(name).or_insert((0, 0, 0));
        e.0 += ret as u64;
        e.1 += memory as u64;
    }
    SHADOW_BY.lock().unwrap().get_or_insert_default().entry(name).or_insert((0, 0, 0)).2 += 1;
    let n = SHADOW_CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    if !diffs.is_empty() {
        let k = SHADOW_DIFFS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if k < 20 || memory && k < 200 {
            log::error!(
                "shadow {name}: {} (ecx {:#x} edx {:#x} esi {:#x} ebx {:#x}, args {:x?}, from {})",
                diffs.join("; "),
                c.ecx,
                c.edx,
                c.esi,
                c.ebx,
                &args[..4],
                loader::describe(unsafe { mem::read_u32(c.esp) })
            );
        }
    }
    if n.is_multiple_of(5_000_000) {
        let g = SHADOW_BY.lock().unwrap();
        let by: Vec<String> = g.iter().flatten().filter(|(_, v)| v.0 + v.1 > 0).map(|(k, v)| format!("{k} {}/{} returned, {} memory", v.0, v.2, v.1)).collect();
        log::info!("shadow: {n} calls; differing: {}", if by.is_empty() { "none".into() } else { by.join(", ") });
    }
    theirs as u64 | (theirs_edx as u64) << 32
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

static SHADOW_CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// By function: calls whose result differed, whose memory did, all calls.
static SHADOW_BY: std::sync::Mutex<Option<std::collections::BTreeMap<&'static str, (u64, u64, u64)>>> = std::sync::Mutex::new(None);
static SHADOW_DIFFS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

type CheckFn = Option<fn(&mut dyn Cpu) -> Result<usize, String>>;

/// The switchable functions: name, address, switch, check.
static SWITCHES: std::sync::Mutex<Vec<(&'static str, u32, hook::Switch, CheckFn)>> = std::sync::Mutex::new(Vec::new());

/// The way on to the original of the replacement at `at`.
pub fn original_at(at: u32) -> Option<u32> {
    static BY: std::sync::OnceLock<std::collections::HashMap<u32, u32>> = std::sync::OnceLock::new();
    BY.get_or_init(|| SWITCHES.lock().unwrap().iter().map(|(_, at, sw, _)| (*at, sw.original)).collect()).get(&at).copied()
}

/// What's on outside a game's features (WC3RUN_REPLACE), and what failed
/// its check (never on).
static BASE_ON: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
static FAILED: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());

/// Every switch as WC3RUN_REPLACE has it (a game starting, before its
/// features).
pub fn reset_switches() {
    let base = BASE_ON.lock().unwrap().clone();
    for (name, _, sw, _) in SWITCHES.lock().unwrap().iter() {
        hook::set_switch(sw, base.contains(name));
    }
}

/// A replacement on for the game (a feature's; `*` every one), unless its
/// check failed.
pub fn enable_for_game(name: &str) {
    let failed = FAILED.lock().unwrap().clone();
    for (n, _, sw, _) in SWITCHES.lock().unwrap().iter() {
        if (name == "*" || name == *n) && !failed.contains(n) {
            hook::set_switch(sw, true);
        }
    }
}

/// A replacement called as the guest calls it (through its address, its
/// switch on for the call): its frames where the original's are.
pub fn call_ours(cpu: &mut dyn Cpu, name: &str, args: &[u32]) -> Option<u32> {
    let (at, flag) = {
        let g = SWITCHES.lock().unwrap();
        let (_, at, sw, _) = g.iter().find(|(n, ..)| *n == name)?;
        (*at, sw.flag)
    };
    let was = unsafe { crate::mem::slice(flag, 1) }[0];
    unsafe { crate::mem::write(flag, &[1]) };
    let r = cpu.call(at, args);
    unsafe { crate::mem::write(flag, &[was]) };
    Some(r)
}

/// `f` run with a replacement on (its switch as it was after).
pub fn with_on<R>(name: &str, f: impl FnOnce() -> R) -> R {
    let flag = SWITCHES.lock().unwrap().iter().find(|(n, ..)| *n == name).map(|(_, _, sw, _)| sw.flag);
    let was = flag.map(|fl| unsafe { crate::mem::slice(fl, 1) }[0]);
    if let Some(fl) = flag {
        unsafe { crate::mem::write(fl, &[1]) };
    }
    let r = f();
    if let (Some(fl), Some(w)) = (flag, was) {
        unsafe { crate::mem::write(fl, &[w]) };
    }
    r
}

/// A replacement on or off while the game runs (a map's features, a test):
/// false when there's none of that name.
pub fn set_enabled(name: &str, on: bool) -> bool {
    let g = SWITCHES.lock().unwrap();
    let Some((_, _, sw, _)) = g.iter().find(|(n, ..)| *n == name) else { return false };
    hook::set_switch(sw, on);
    true
}

/// The original code of a switchable function (its trampoline): callable
/// whatever the switch says.
pub fn original_of(name: &str) -> Option<u32> {
    SWITCHES.lock().unwrap().iter().find(|(n, ..)| *n == name).map(|(_, _, sw, _)| sw.original)
}

/// Storm's last error (SErrSetLastError's, 0x15057708's) for the checks.
fn sfile_error() -> u32 {
    unsafe { crate::mem::read_u32(sfile::ERROR) }
}

fn sfile_error_set(v: u32) {
    unsafe { crate::mem::write_u32(sfile::ERROR, v) }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_change_inside_a_function_leaves_it() {
        let sites = [0x100, 0x140];
        let starts = [0x120].into();
        let of = |at| super::patched(&sites, &starts, at);
        assert_eq!(of(0x90), None);
        // Its own hook, another function's, the change inside.
        assert_eq!((of(0x100), of(0x104), of(0x105)), (None, None, Some(0x100)));
        assert_eq!((of(0x120), of(0x124), of(0x125)), (None, None, Some(0x100)));
        assert_eq!(of(0x19F), Some(0x140));
    }
}
