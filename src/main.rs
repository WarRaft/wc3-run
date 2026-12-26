//! `wc3-run <the game's folder> [args]`: the game run in the host.
//! `wc3-run storm <Storm.dll> <archive> [names]`: files read by the game's Storm.
//! `wc3-run storm-diff <Storm.dll> <archive>...`: Storm against storm-rs.

use std::path::Path;
use wc3_run::cpu::{self, Cpu};
use wc3_run::storm::{self, Storm};
use wc3_run::{loader, win};

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,cranelift_jit=warn,cranelift_codegen=warn")).format_timestamp_millis().init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = match args.first().map(|s| s.as_str()) {
        Some("storm") if args.len() >= 3 => storm_read(Path::new(&args[1]), Path::new(&args[2]), &args[3..]),
        Some("storm-diff") if args.len() >= 3 => storm_diff(Path::new(&args[1]), &args[2..]),
        Some("licenses") if args.len() == 1 => {
            println!("{}", wc3_run::game::screen::LICENSES);
            Ok(())
        }
        Some("replay") if args.len() == 2 => replay_info(Path::new(&args[1])),
        Some("map-script") if args.len() == 5 || args.len() == 6 && args[5] == "all" => {
            map_script(Path::new(&args[1]), &args[2], &args[3], Path::new(&args[4]), args.len() == 6)
        }
        Some("dis") if args.len() == 2 || args.len() == 3 => match args.get(2).map_or(Some(0), |a| u32::from_str_radix(a.trim_start_matches("0x"), 16).ok()) {
            Some(ip) => dis(Path::new(&args[1]), ip),
            None => Err("dis <file> [ip, hex]".into()),
        },
        Some("ini") if args.len() >= 3 => ini(Path::new(&args[1]), Path::new(&args[2]), &args[3..]),
        Some("fdf") if args.len() >= 3 => fdf(Path::new(&args[1]), &args[2], &args[3..]),
        Some("contract") if args.len() == 2 => contract(Path::new(&args[1]), false),
        Some("contract") if args.len() == 3 && args[2] == "all" => contract(Path::new(&args[1]), true),
        Some("inventory") if args.len() == 3 || args.len() == 4 => inventory(Path::new(&args[1]), Path::new(&args[2]), args.get(3).map(Path::new)),
        Some("symbols") if args.len() >= 2 => symbols(Path::new(&args[1]), args.get(2).map(Path::new)),
        Some("storm-diff-one") if args.len() == 3 => storm_diff_one(Path::new(&args[1]), Path::new(&args[2])),
        Some(exe) if !exe.starts_with("storm") && exe != "licenses" && exe != "replay" && exe != "symbols" && exe != "inventory" && exe != "map-script" && exe != "contract" && exe != "dis" && exe != "ini" && exe != "fdf" => run(Path::new(exe), &args[1..]),
        _ => {
            eprintln!(
                "usage: wc3-run <the game's folder, or its War3.exe> [the game's arguments]
       wc3-run storm <Storm.dll or the game's folder> <archive> [<name>...]
       wc3-run storm-diff <Storm.dll or the game's folder> <archive>...
       wc3-run replay <file.w3g>
       wc3-run map-script <map.w3x> <text> <instead> <out.w3x> [all]   (a copy, its war3map.j's text replaced: once, or everywhere)
       wc3-run contract <game.dll>   (what each replaced function promises beyond its arguments: hidden entries, exits, registers its callers read)
       wc3-run ini <the game's folder> <file.txt> [<section>:<key>...]   (the file read by Game.dll's own parser of .txt tables: each key's values as the game gets them)
       wc3-run fdf <the game's folder> <file.toc> [<frame>...]   (the .toc and its .fdf files read by Game.dll's own loader: what it says, and each frame named whether it has it)
       wc3-run inventory <game.dll or storm.dll> <functions.tsv> [<folder>]   (the DLL's functions marked: Ghidra's listing by tools/ghidra/inventory.sh; default ./inventory/<dll>)
       wc3-run licenses   (of what's in it: the screen's transitions)
       wc3-run symbols <game.dll or storm.dll> [<folder>]   (what's known of it: .json, .idc, .ghidra.txt; default ./symbols)"
            );
            std::process::exit(2);
        }
    };
    if let Err(e) = r {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn run(exe: &Path, args: &[String]) -> Result<(), String> {
    wc3_run::os::process_ready();
    // The guest's memory first: AppKit (winit) maps into the low 4 GB.
    let mut cpu = cpu::new().map_err(|e| e.to_string())?;
    wc3_run::crash::install();
    wc3_run::play(&mut cpu, exe, args)
}

/// `wc3-run ini <game> <file> [section:key ...]`: a `.txt` table (the
/// game's UI\\*.txt, war3mapMisc.txt ...) read by Game.dll's own parser,
/// alone (no game run): each key asked for, its values as the game's
/// getter gives them (index 0, 1 ... till none). The reference for bni-rs's
/// reading of such files. Game.dll 1.26a's functions: a table made
/// (+0x4d18d0), a buffer parsed into it (+0x4d26d0: ECX the table, EDX the
/// text, the stack its length), a value got (+0x4d1eb0: ECX the table,
/// EAX the key, ESI the index, the stack the section).
fn ini(game: &Path, file: &Path, queries: &[String]) -> Result<(), String> {
    use wc3_run::{hook, mem};
    let mut cpu = cpu::new().map_err(|e| e.to_string())?;
    win::thread::main_thread(&mut cpu).map_err(|e| e.to_string())?;
    win::fs::set_game(game);
    loader::add_dir(game);
    let base = loader::load(&mut cpu, "game.dll", true)?.ok_or_else(|| format!("no game.dll in {}", game.display()))?;
    let at = |rva: u32| base + rva;
    let text = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let guest = |b: &[u8]| {
        let a = win::heap::alloc(b.len() as u32 + 1);
        unsafe {
            mem::write(a, b);
            mem::write(a + b.len() as u32, &[0]);
        }
        a
    };
    let table = cpu.call(at(0x4d_18d0), &[]) as u32;
    let buf = guest(&text);
    hook::call_fast(&mut cpu, at(0x4d_26d0), table, buf, &[text.len() as u32]);
    for q in queries {
        let (section, key) = q.split_once(':').ok_or_else(|| format!("{q}: <section>:<key>"))?;
        let (s, k) = (guest(section.as_bytes()), guest(key.as_bytes()));
        let mut values = Vec::new();
        for i in 0..256 {
            let v = hook::call_regs_eax(&mut cpu, at(0x4d_1eb0), k, hook::Regs32 { ecx: table, edx: 0, ebx: 0, esi: i, edi: 0 }, &[s]);
            if v == 0 {
                break;
            }
            let mut n = 0;
            while unsafe { *((v + n) as usize as *const u8) } != 0 {
                n += 1;
            }
            values.push(String::from_utf8_lossy(unsafe { mem::slice(v, n) }).into_owned());
        }
        println!("{q}\t{}", if values.is_empty() { "-".to_string() } else { format!("{values:?}") });
    }
    Ok(())
}

/// A `.toc` (the game's path in its archives, WC3RUN_FDF_MPQ's over them)
/// read by Game.dll's own loader as the engine's start reads FrameDef.toc
/// (the glue's frame types registered first, then +0x5c8510: its tables of strings, +0xacd214 and +0xacd23c, and of
/// frames, +0xacd264, emptied, then +0x5d8de0 reads the toc and each
/// file's strings and frames into them), with a status of ours: what it
/// says printed, as the game writes it to `FramedefErrors.log`. Then each
/// name in `frames` looked up among the frames it has (+0x5c7920 on the
/// table).
fn fdf(game: &Path, toc: &str, frames: &[String]) -> Result<(), String> {
    use wc3_run::{hook, mem};
    wc3_run::crash::install();
    let mut cpu = cpu::new().map_err(|e| e.to_string())?;
    win::thread::main_thread(&mut cpu).map_err(|e| e.to_string())?;
    win::fs::set_game(game);
    loader::add_dir(game);
    let base = loader::load(&mut cpu, "game.dll", true)?.ok_or_else(|| format!("no game.dll in {}", game.display()))?;
    let at = |rva: u32| base + rva;
    let guest = |b: &[u8]| {
        let a = win::heap::alloc(b.len() as u32 + 1);
        unsafe {
            mem::write(a, b);
            mem::write(a + b.len() as u32, &[0]);
        }
        a
    };
    // The game's archives as it opens them (its patch over them), and
    // WC3RUN_FDF_MPQ's over all (test files).
    let storm = Storm::load(&mut cpu, game)?;
    let mut archives = Vec::new();
    for (i, n) in ["War3.mpq", "War3x.mpq", "War3xLocal.mpq", "War3Patch.mpq"].iter().enumerate() {
        if game.join(n).exists() {
            archives.push(storm.open_at(&mut cpu, &game.join(n), 10 + i as u32)?);
        }
    }
    if let Some(m) = std::env::var_os("WC3RUN_FDF_MPQ") {
        archives.push(storm.open_at(&mut cpu, Path::new(&m), 100)?);
    }
    // The status: the game's log written here (in the dump where it's
    // said).
    let status = wc3_run::game::fdf::status(
        &mut cpu,
        std::sync::Arc::new(|level: u32, out: String| {
            let mut d = DUMP.lock().unwrap();
            if d.on {
                d.flush();
                let pad = "    ".repeat(d.indent);
                println!("{pad}// log {level}: {}", out.trim_end());
            } else {
                println!("log {level}\t{out}");
            }
        }),
    )?;
    // WC3RUN_FDF_DUMP=1: what the game reads, written again from its
    // tokenizer's tokens as it gives them (each file's top-level words
    // from their dispatcher) (+0x5f0b1f: ESI the id, [EDI]
    // the lexer: +0x24 the value, a long, a float's bits or the string's
    // text, +0x28 a name's text, +0x34 the line), each frame's block from
    // its parser's entry (+0x5f0490) to its exits; the log said where the
    // game says it.
    if std::env::var_os("WC3RUN_FDF_DUMP").is_some() {
        let words: std::collections::HashMap<u32, String> = (0..235u32)
            .map(|i| unsafe { (mem::read_u32(at(0x96_cba0) + 8 * i), mem::read_cstr(mem::read_u32(at(0x96_cba0) + 8 * i + 4))) })
            .collect();
        let top = words.clone();
        let d = std::sync::Arc::clone(&DUMP);
        hook::probe(&mut cpu, at(0x5f_0b1f), 5, move |r| {
            let lexer = unsafe { mem::read_u32(r.edi) };
            let value = unsafe { mem::read_u32(lexer + 0x24) };
            let text = match r.esi {
                0 => return,
                0x100 => (value as i32).to_string(),
                0x101 => format!("{:?}", f32::from_bits(value)),
                // The file's bytes: UTF-8 (read_cstr's chars are bytes).
                0x102 => format!("\"{}\"", String::from_utf8_lossy(unsafe { std::ffi::CStr::from_ptr(value as usize as *const libc::c_char) }.to_bytes())),
                0x1ea => unsafe { mem::read_cstr(mem::read_u32(lexer + 0x28)) },
                id if id < 0x100 => char::from_u32(id).map(String::from).unwrap_or_default(),
                id => words.get(&id).cloned().unwrap_or_else(|| format!("<{id:#x}>")),
            };
            let line = unsafe { mem::read_u32(lexer + 0x34) };
            d.lock().unwrap().token(r.esi, text, Some(line));
        })
        .map_err(|e| e.to_string())?;
        // A top-level statement's word: its dispatcher (+0x5d44e0, EAX the
        // id; one with no handler ends the file, nothing said). Probed
        // after its first instruction: wc3-run's switch's jump is there,
        // the instruction in its trampoline.
        let d = std::sync::Arc::clone(&DUMP);
        hook::probe_cpu(&mut cpu, at(0x5d_44e5), 6, move |r, cpu| {
            let w = top.get(&r.eax).cloned().unwrap_or_else(|| format!("<{:#x}>", r.eax));
            // Its handler, as the dispatcher finds it (+0x5d3df0 on +0xacd3f8).
            let h = hook::call_regs(cpu, base + 0x5d_3df0, hook::Regs32 { ecx: base + 0xac_d3f8, ..Default::default() }, &[r.eax, base + 0xac_d2f4]);
            let mut d = d.lock().unwrap();
            if h == 0 {
                d.flush();
                d.say(&format!("// {w}: no top-level statement, the rest of the file not read"));
            } else {
                d.token(r.eax, w, None);
            }
        })
        .map_err(|e| e.to_string())?;
        // Each file (+0x5d4520, its top-level loop: EDI its name; after its
        // first two instructions, the switch's).
        let d = std::sync::Arc::clone(&DUMP);
        hook::probe(&mut cpu, at(0x5d_4527), 6, move |r| {
            let mut d = d.lock().unwrap();
            d.flush();
            d.indent = 0;
            println!("// file {}", unsafe { mem::read_cstr(r.edi) });
        })
        .map_err(|e| e.to_string())?;
        // Its end (+0x5d4631, both ways out; an included file's comes
        // before the rest of the file that includes it).
        let d = std::sync::Arc::clone(&DUMP);
        hook::probe(&mut cpu, at(0x5d_4631), 7, move |_| {
            let mut d = d.lock().unwrap();
            d.flush();
            d.indent = 0;
            println!("// end of file");
        })
        .map_err(|e| e.to_string())?;
        let d = std::sync::Arc::clone(&DUMP);
        hook::probe(&mut cpu, at(0x5f_0490), 6, move |_| d.lock().unwrap().enter()).map_err(|e| e.to_string())?;
        for exit in [0x5f_05b7, 0x5f_0642, 0x5f_07dc] {
            let d = std::sync::Arc::clone(&DUMP);
            hook::probe(&mut cpu, at(exit), 6, move |_| d.lock().unwrap().leave()).map_err(|e| e.to_string())?;
        }
    }
    // The frame types the engine's start registers before it reads
    // FrameDef.toc (+0x8594: the glue's 7 at +0x875bf0, +0x5d84b0).
    hook::call_fast(&mut cpu, at(0x5d_84b0), at(0x87_5bf0), 7, &[status]);
    let name = guest(toc.as_bytes());
    let r = hook::call_fast(&mut cpu, at(0x5c_8510), name, status, &[]);
    println!("loaded\t{r}");
    for f in frames {
        let n = guest(f.as_bytes());
        let d = hook::call_regs(&mut cpu, at(0x5c_7920), hook::Regs32 { ecx: at(0xac_d264), ..Default::default() }, &[n]);
        // Its type's number (+0x2c) and the types whose statements it
        // takes, a bit each (+0x48).
        println!("frame\t{f}\t{}", if d == 0 { "-".to_string() } else { unsafe { format!("{d:#x}\ttype {}\ttakes {:#x}", mem::read_u32(d + 0x2c), mem::read_u32(d + 0x48)) } });
    }
    Ok(())
}

/// `wc3-run fdf`'s dump: the game's tokens written again as FDF.
#[derive(Default)]
struct Dump {
    on: bool,
    indent: usize,
    /// The tokens of the statement being read.
    line: Vec<String>,
    /// In a frame's header (`Frame "TYPE" "Name" INHERITS ...` before `{`).
    header: bool,
    /// A `,` read, at its line: the statement's end if what comes next is
    /// on a later line (or `}`), else between its values.
    comma: Option<u32>,
    /// Each frame's indent at its parser's entry.
    frames: Vec<usize>,
}

static DUMP: std::sync::LazyLock<std::sync::Arc<std::sync::Mutex<Dump>>> =
    std::sync::LazyLock::new(|| std::sync::Arc::new(std::sync::Mutex::new(Dump { on: std::env::var_os("WC3RUN_FDF_DUMP").is_some(), ..Default::default() })));

impl Dump {
    fn say(&self, s: &str) {
        println!("{}{s}", "    ".repeat(self.indent));
    }

    /// The statement read so far, as it is (no `,` read).
    fn flush(&mut self) {
        if self.comma.take().is_some()
            && let Some(last) = self.line.last_mut()
        {
            last.push(',');
        }
        if self.header && !self.line.is_empty() && self.line[0] != "Frame" {
            self.line.insert(0, "Frame".to_string());
        }
        if !self.line.is_empty() {
            let l = self.line.join(" ");
            self.line.clear();
            self.say(&l);
        }
    }

    fn token(&mut self, id: u32, text: String, line: Option<u32>) {
        if let Some(at) = self.comma {
            if id == 0x7d || line.is_none_or(|l| l > at) {
                self.flush();
            } else {
                self.comma = None;
                if let Some(last) = self.line.last_mut() {
                    last.push(',');
                }
            }
        }
        match id {
            0x7b => {
                let l = std::mem::take(&mut self.line).join(" ");
                let head = if self.header { format!("Frame {l}") } else { l };
                self.header = false;
                self.say(&format!("{head} {{").trim_start().to_string());
                self.indent += 1;
            }
            0x7d => {
                self.flush();
                self.indent = self.indent.saturating_sub(1);
                self.say("}");
            }
            0x2c if !self.header => self.comma = line,
            _ => self.line.push(text),
        }
    }

    fn enter(&mut self) {
        // A child's `Frame` read as the statement that starts it.
        if self.line.last().is_some_and(|t| t == "Frame") {
            self.line.pop();
        }
        self.flush();
        self.frames.push(self.indent);
        self.header = true;
    }

    fn leave(&mut self) {
        let at = self.frames.pop().unwrap_or(0);
        if self.header || self.indent != at {
            self.flush();
            self.header = false;
            self.indent = at;
            self.say("// (the frame's block left here)");
        }
    }
}

fn storm_read(dll: &Path, archive: &Path, names: &[String]) -> Result<(), String> {
    let mut cpu = cpu::new().map_err(|e| e.to_string())?;
    let s = Storm::load(&mut cpu, dll)?;
    let a = s.open(&mut cpu, archive)?;
    let names: Vec<String> = if names.is_empty() { storm::MAP_NAMES.iter().map(|s| s.to_string()).collect() } else { names.to_vec() };
    for n in &names {
        match s.read(&mut cpu, &a, n) {
            Some(d) => {
                println!("{n}\t{}\t{:08x}", d.len(), crc32fast::hash(&d));
                // WC3RUN_SAVE=<dir>: the bytes there too, by name.
                if let Some(dir) = std::env::var_os("WC3RUN_SAVE") {
                    let to = Path::new(&dir).join(n.replace('\\', "/"));
                    let _ = std::fs::create_dir_all(to.parent().unwrap());
                    let _ = std::fs::write(to, &d);
                }
            }
            None => println!("{n}\t-"),
        }
    }
    s.close(&mut cpu, a);
    Ok(())
}

/// What storm-rs reads of a file: its bytes, None if it finds none, or
/// the error it gives.
fn storm_rs(a: &storm_rs::MpqArchive, name: &str) -> Result<Option<Vec<u8>>, String> {
    if !a.has_file(name) {
        return Ok(None);
    }
    a.read_file(name).map(Some).map_err(|e| e.to_string())
}

/// Each archive in a process of its own: Storm stops the process on what
/// it takes for a fatal error (a protected map's broken file), and that
/// is a finding too.
fn storm_diff(dll: &Path, archives: &[String]) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let (mut files, mut diffs, mut fatal) = (0u32, 0u32, 0u32);
    for path in archives {
        println!("== {path}");
        let out = std::process::Command::new(&exe)
            .args(["storm-diff-one", &dll.to_string_lossy(), path])
            .env("RUST_LOG", "off")
            .output()
            .map_err(|e| e.to_string())?;
        let text = String::from_utf8_lossy(&out.stdout);
        let mut reading = None;
        for line in text.lines() {
            if let Some(n) = line.strip_prefix("reading ") {
                reading = Some(n.to_string());
            } else if let Some(r) = line.strip_prefix("done ") {
                let mut it = r.split(' ').filter_map(|x| x.parse::<u32>().ok());
                files += it.next().unwrap_or(0);
                diffs += it.next().unwrap_or(0);
                reading = None;
            } else {
                println!("{line}");
            }
        }
        if !out.status.success() {
            fatal += 1;
            println!("  the game's Storm stopped ({}) reading {}", out.status, reading.unwrap_or_else(|| "the archive".into()));
        }
    }
    println!("{files} files read by the game's Storm, {diffs} differences, {fatal} archives Storm stopped on");
    Ok(())
}

fn storm_diff_one(dll: &Path, path: &Path) -> Result<(), String> {
    use std::io::Write;
    let mut cpu = cpu::new().map_err(|e| e.to_string())?;
    let s = Storm::load(&mut cpu, dll)?;
    let (mut files, mut diffs) = (0, 0);
    let ours = match storm_rs::MpqArchive::open(path) {
        Ok(mut a) => {
            let _ = a.read_listfile();
            Some(a)
        }
        Err(e) => {
            println!("  storm-rs can't open it: {e}");
            None
        }
    };
    let a = match s.open(&mut cpu, path) {
        Ok(a) => a,
        Err(e) => {
            println!("  {e}");
            println!("done 0 1");
            return Ok(());
        }
    };
    let mut names: Vec<String> = storm::MAP_NAMES.iter().map(|s| s.to_string()).collect();
    if let Some(o) = &ours {
        for n in o.list_files() {
            if !names.iter().any(|x| x.eq_ignore_ascii_case(&n)) {
                names.push(n);
            }
        }
    }
    for n in &names {
        println!("reading {n}");
        let _ = std::io::stdout().flush();
        let game = s.read(&mut cpu, &a, n);
        let rs = ours.as_ref().map(|o| storm_rs(o, n)).unwrap_or(Ok(None));
        let same = matches!((&game, &rs), (Some(g), Ok(Some(r))) if g == r) || matches!((&game, &rs), (None, Ok(None)));
        if game.is_some() {
            files += 1;
        }
        if !same {
            diffs += 1;
            let g = game.as_ref().map(|d| format!("{} bytes {:08x}", d.len(), crc32fast::hash(d))).unwrap_or("none".into());
            let r = match &rs {
                Ok(Some(d)) => format!("{} bytes {:08x}", d.len(), crc32fast::hash(d)),
                Ok(None) => "none".into(),
                Err(e) => format!("error: {e}"),
            };
            println!("  {n}: the game's Storm {g}, storm-rs {r}");
        }
    }
    s.close(&mut cpu, a);
    println!("done {files} {diffs}");
    Ok(())
}

fn replay_info(path: &Path) -> Result<(), String> {
    let b = std::fs::read(path).map_err(|e| e.to_string())?;
    let r = w3g_rs::parse(&b).map_err(|e| e.to_string())?;
    // Each turn: its time from the start, its actions' bytes, the checksum
    // recorded after it.
    let mut turns: Vec<(u64, usize, Option<u32>)> = Vec::new();
    let mut time = 0u64;
    for rec in &r.records {
        match rec {
            w3g_rs::Record::Turn { time: t, commands, .. } => {
                time += *t as u64;
                let actions = commands.iter().map(|c| w3g_rs::actions::write(&c.actions).map_or(0, |a| a.len())).sum();
                turns.push((time, actions, None));
            }
            w3g_rs::Record::Checksum(c) => {
                if let Some(t) = turns.last_mut() {
                    t.2 = Some(*c);
                }
            }
            _ => {}
        }
    }
    let players: Vec<(u8, &str)> = r.players.iter().map(|p| (p.id, p.name.as_str())).collect();
    println!(
        "{} 1.{} build {}, {} ms; game {:?} hosted by {}; players {:?}; seed {:#x}; {} turns, {} checksums",
        if r.product.0 == *b"W3XP" { "TFT" } else { "RoC" },
        r.version,
        r.build,
        r.length,
        r.game,
        players[0].1,
        players,
        r.seed,
        turns.len(),
        turns.iter().filter(|t| t.2.is_some()).count()
    );
    // WC3RUN_TURNS=a..b: those turns (from 1).
    let (a, b) = std::env::var("WC3RUN_TURNS").ok().and_then(|v| v.split_once("..").and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))).unwrap_or((1, 5));
    for (i, t) in turns.iter().enumerate().skip(a - 1).take(b + 1 - a) {
        println!("  turn {}: {} ms, {} bytes of actions, checksum {:#010x}", i + 1, t.0, t.1, t.2.unwrap_or(0));
    }
    Ok(())
}

/// symbols/<dll>-1.26a.toml (game.dll, storm.dll) and Game.dll's natives
/// read from the binary,
/// written as .json, .idc (IDA) and .ghidra.txt; the coverage shown.
fn symbols(dll: &Path, out: Option<&Path>) -> Result<(), String> {
    let out = out.map(Path::to_path_buf).unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("symbols"));
    let bytes = std::fs::read(dll).map_err(|e| format!("{}: {e}", dll.display()))?;
    let file = dll.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let manual = out.join(format!("{file}-1.26a.toml"));
    let text = std::fs::read_to_string(&manual).map_err(|e| format!("{}: {e}", manual.display()))?;
    let s = wc3_run::symbols::gather(&text, &bytes, &wc3_run::game::replaced())?;
    let w = |ext: &str, data: String| std::fs::write(out.join(format!("{file}-1.26a.{ext}")), data).map_err(|e| e.to_string());
    w("json", serde_json::to_string_pretty(&s).map_err(|e| e.to_string())?)?;
    w("idc", wc3_run::symbols::idc(&s))?;
    w("ghidra.txt", wc3_run::symbols::ghidra(&s))?;
    println!("{}", wc3_run::symbols::coverage(&s));
    Ok(())
}

/// Game.dll's functions marked by what writing them again whole takes
/// (`inventory.rs`): `functions.tsv`, `files.tsv`, `natives.tsv` and the
/// summary, from Ghidra's listing, the symbols and the matched functions.
fn inventory(dll: &Path, listing: &Path, out: Option<&Path>) -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let file = dll.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let game = file == "game.dll";
    let out = out.map(Path::to_path_buf).unwrap_or_else(|| root.join("inventory").join(&file));
    // The DLL itself: its code (the twins, the contracts), its range.
    let bytes = std::fs::read(dll).map_err(|e| format!("{}: {e}", dll.display()))?;
    let pe = wc3_run::pe::parse(&bytes)?;
    let image = pe.image_base..pe.image_base + pe.image_size;
    let text = std::fs::read_to_string(listing).map_err(|e| format!("{}: {e}", listing.display()))?;
    let functions = wc3_run::inventory::parse(&text)?;
    let mut known: std::collections::HashMap<u32, wc3_run::inventory::Known> = std::collections::HashMap::new();
    let json = std::fs::read_to_string(root.join(format!("symbols/{file}-1.26a.json"))).map_err(|e| format!("symbols/{file}-1.26a.json (wc3-run symbols writes it): {e}"))?;
    let v: serde_json::Value = serde_json::from_str(&json).map_err(|e| e.to_string())?;
    for f in v["function"].as_array().into_iter().flatten() {
        let Some(at) = f["at"].as_str().and_then(|a| u64::from_str_radix(a.trim_start_matches("0x").trim_start_matches("0X"), 16).ok()).or(f["at"].as_u64()) else { continue };
        let k = known.entry(at as u32).or_default();
        k.name = f["name"].as_str().unwrap_or_default().to_string();
        if f["source"] == "native" {
            k.status.push("native");
        }
        if f["status"] == "replaced" {
            k.status.push("replaced");
        }
    }
    // What's replaced in this build (a family's every site), this DLL's.
    for (at, name) in wc3_run::game::replaced().into_iter().filter(|(at, _)| image.contains(at)) {
        let k = known.entry(at).or_default();
        if k.name.is_empty() {
            k.name = name.to_string();
        }
        if !k.status.contains(&"replaced") {
            k.status.push("replaced");
        }
    }
    // Byte-matched (matching/results.tsv, `matching/match.py`'s): matched
    // at 100%, being matched below; its similarity the `similar` column.
    let mut similar = std::collections::HashMap::new();
    let results = if game { std::fs::read_to_string(root.join("matching/results.tsv")).map_err(|e| format!("matching/results.tsv (matching/match.py writes it): {e}"))? } else { String::new() };
    for l in results.lines().filter(|l| !l.starts_with('#')) {
        let c: Vec<&str> = l.split('\t').collect();
        let (Some(at), Some(pct)) = (c.get(1).and_then(|a| u32::from_str_radix(a, 16).ok()), c.get(4).and_then(|p| p.parse::<f64>().ok())) else { continue };
        known.entry(at).or_default().status.push(if pct >= 100.0 { "matched" } else { "matching" });
        similar.insert(at, pct);
    }
    let code = wc3_run::contract::decode(&bytes, &pe)?;
    let twins = wc3_run::inventory::twins(&functions, &code, (pe.image_base, pe.image_base + pe.image_size));
    // The contract of each (as if replaced): what stands against it.
    let all: Vec<(u32, &'static str)> = functions.iter().map(|f| (f.at, "")).collect();
    let contract: std::collections::HashMap<u32, Vec<&'static str>> = wc3_run::contract::check(&code, &all)
        .into_iter()
        .filter(|r| r.problems > 0)
        .map(|r| {
            let mut k: Vec<&'static str> = ["ENTRY", "EXIT", "REGISTER"].into_iter().filter(|k| r.lines.iter().any(|l| l.starts_with(k))).collect();
            // A register the original writes read by a caller after: a
            // replacement must leave it as the original does.
            if r.lines.iter().any(|l| !l.starts_with("REGISTER") && l.contains(" read after the call")) {
                k.push("READ");
            }
            (r.at, k)
        })
        .collect();
    // How each replacement is checked: the build's, a self-test's log
    // (WC3RUN_SELFTEST_LOG, of `WC3RUN_SELFTEST=1 WC3RUN_REPLACE=1`), the
    // contracts the self-test holds them to (Game.dll's replaced alone).
    let log = match std::env::var_os("WC3RUN_SELFTEST_LOG") {
        Some(p) => Some(wc3_run::inventory::selftest_log(&String::from_utf8_lossy(&std::fs::read(&p).map_err(|e| format!("{}: {e}", std::path::Path::new(&p).display()))?))),
        None => None,
    };
    let checks: Vec<wc3_run::game::Checked> = wc3_run::game::checks().into_iter().filter(|c| image.contains(&c.at)).collect();
    let mine: Vec<(u32, &'static str)> = checks.iter().map(|c| (c.at, c.name)).collect();
    let broken: std::collections::HashSet<u32> = wc3_run::contract::check(&code, &mine).into_iter().filter(|r| r.problems > 0).map(|r| r.at).collect();
    let by_at: std::collections::HashMap<u32, &wc3_run::game::Checked> = checks.iter().map(|c| (c.at, c)).collect();
    let mut check = std::collections::HashMap::new();
    for (&at, k) in &known {
        let matched = k.status.contains(&"matched");
        if by_at.contains_key(&at) || matched {
            check.insert(at, wc3_run::inventory::check(by_at.get(&at).copied(), log.as_ref(), broken.contains(&at), matched));
        }
    }
    // Storm's exports by their names in `blocks` (symbols/storm.dll-1.26a.json);
    // those replaced in this build (each ordinal at a replacement's address,
    // or a jump to one there, as SBigCompare's; not one around the
    // original) not what blocks.
    let mut storm = std::collections::HashMap::new();
    let mut ours = std::collections::HashSet::new();
    let storm_bytes = if file == "storm.dll" { Some(bytes.clone()) } else { std::fs::read(dll.with_file_name("storm.dll")).ok() };
    let storm_pe = storm_bytes.as_deref().and_then(|b| wc3_run::pe::parse(b).ok());
    // Where a jump (E9) at `at` goes, in Storm.dll.
    let jump_to = |at: u32| -> Option<u32> {
        let (b, pe) = (storm_bytes.as_deref()?, storm_pe.as_ref()?);
        let rva = at.checked_sub(pe.image_base)?;
        let s = pe.sections.iter().find(|s| s.va <= rva && rva + 5 <= s.va + s.raw_size)?;
        let o = (s.raw + rva - s.va) as usize;
        (b[o] == 0xE9).then(|| at.wrapping_add(5).wrapping_add(u32::from_le_bytes(b[o + 1..o + 5].try_into().unwrap())))
    };
    if let Ok(t) = std::fs::read_to_string(root.join("symbols/storm.dll-1.26a.json")) {
        let v: serde_json::Value = serde_json::from_str(&t).map_err(|e| e.to_string())?;
        let replaced: std::collections::HashSet<u32> = wc3_run::game::replaced().into_iter().filter(|(_, n)| !wc3_run::game::AROUND_ORIGINAL.contains(n)).map(|(at, _)| at).collect();
        for f in v["function"].as_array().into_iter().flatten() {
            if let (Some(o), Some(n)) = (f["ordinal"].as_u64(), f["name"].as_str()) {
                storm.insert(o as u32, n.to_string());
                let at = f["at"].as_str().and_then(|a| u32::from_str_radix(a.trim_start_matches("0x").trim_start_matches("0X"), 16).ok()).or(f["at"].as_u64().map(|a| a as u32));
                if at.is_some_and(|at| replaced.contains(&at) || jump_to(at).is_some_and(|t| replaced.contains(&t))) {
                    ours.insert(format!("STORM.DLL!Ordinal_{o}"));
                }
            }
        }
    }
    let mut m = wc3_run::inventory::mark(functions, &known, twins, &storm, &ours);
    m.contract = contract;
    m.check = check;
    m.similar = similar;
    m.selftests = log.as_ref().map(|l| {
        let names: std::collections::HashSet<&str> = checks.iter().map(|c| c.name).collect();
        let mine: Vec<&Option<u64>> = l.iter().filter(|(n, _)| names.contains(n.as_str())).map(|(_, v)| v).collect();
        (mine.len() as u32, mine.iter().filter_map(|v| **v).sum(), mine.iter().filter(|v| v.is_none()).count() as u32)
    });
    m.shape = wc3_run::inventory::shapes(&m.functions, &code);
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let w = |name: &str, data: String| std::fs::write(out.join(name), data).map_err(|e| e.to_string());
    w("functions.tsv", m.tsv())?;
    w("files.tsv", m.files())?;
    if game {
        w("natives.tsv", m.natives())?;
    }
    w("twins.tsv", m.twin_groups())?;
    let summary = m.summary();
    w("summary.txt", summary.clone())?;
    print!("{summary}");
    Ok(())
}

/// A copy of a map with `text` in its war3map.j replaced by `instead`
/// (once, or `all` everywhere; it must be there): a test map's line
/// swapped for another, its line breaks for others.
/// `<CR>` and `<LF>` in `text` and `instead` stand for the line breaks.
fn map_script(map: &Path, text: &str, instead: &str, out: &Path, all: bool) -> Result<(), String> {
    let breaks = |s: &str| s.replace("<CR>", "\r").replace("<LF>", "\n");
    let (text, instead) = (&breaks(text), &breaks(instead));
    let archive = storm_rs::MpqArchive::open(map).map_err(|e| format!("{}: {e}", map.display()))?;
    let script = archive.read_file("war3map.j").map_err(|e| format!("war3map.j: {e}"))?;
    drop(archive);
    let find = text.as_bytes();
    let mut new = Vec::new();
    let mut rest = &script[..];
    let mut found = false;
    while let Some(at) = rest.windows(find.len()).position(|w| w == find) {
        new.extend_from_slice(&rest[..at]);
        new.extend_from_slice(instead.as_bytes());
        rest = &rest[at + find.len()..];
        found = true;
        if !all {
            break;
        }
    }
    if !found {
        return Err(format!("{text:?} isn't in war3map.j"));
    }
    new.extend_from_slice(rest);
    std::fs::copy(map, out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut w = storm_rs::MpqArchiveWriter::open(out).map_err(|e| e.to_string())?;
    w.add_file("war3map.j", &new, &storm_rs::AddFileOptions::default()).map_err(|e| e.to_string())?;
    w.finish().map_err(|e| e.to_string())
}

/// Each replaced function's contract with the rest of the code
/// (`contract`): its problems, then the counts.
/// `all`: every function the code calls, not only the replaced ones (how
/// many of the game's have each kind of problem: what the check finds).
fn contract(dll: &Path, all: bool) -> Result<(), String> {
    let bytes = std::fs::read(dll).map_err(|e| format!("{}: {e}", dll.display()))?;
    let pe = wc3_run::pe::parse(&bytes)?;
    let code = wc3_run::contract::decode(&bytes, &pe)?;
    if all {
        // Called at least twice, inside the code, an instruction there: a
        // function (a call decoded from data lands anywhere, once).
        let mut starts: Vec<u32> = code
            .refs
            .iter()
            .filter(|(t, v)| (code.text.0..code.text.1).contains(*t) && v.iter().filter(|(_, k)| *k == "call").count() >= 2 && code.ins.contains_key(*t))
            .map(|(t, _)| *t)
            .collect();
        starts.sort();
        let names: Vec<(u32, &'static str)> = starts.iter().map(|&a| (a, "")).collect();
        let reports = wc3_run::contract::check(&code, &names);
        let count = |p: &str| reports.iter().filter(|r| r.lines.iter().any(|l| l.starts_with(p))).count();
        println!(
            "{} functions called: {} entered in the middle, {} leaving by a jump, {} whose callers read a register they leave alone, {} whose callers read one they write",
            reports.len(),
            count("ENTRY"),
            count("EXIT"),
            count("REGISTER"),
            reports.iter().filter(|r| r.lines.iter().any(|l| l.contains("the original writes it"))).count()
        );
        for kind in ["ENTRY", "EXIT", "REGISTER"] {
            for r in reports.iter().filter(|r| r.lines.iter().any(|l| l.starts_with(kind))).take(3) {
                println!("{kind} {:#x}", r.at);
                for l in r.lines.iter().filter(|l| l.starts_with(kind)).take(2) {
                    println!("    {l}");
                }
            }
        }
        for r in reports.iter().filter(|r| r.problems > 0).take(0) {
            println!("{:#x}", r.at);
            for l in r.lines.iter().filter(|l| l.starts_with("ENTRY") || l.starts_with("EXIT") || l.contains(" read after")).take(3) {
                println!("    {l}");
            }
        }
        return Ok(());
    }
    let reports = wc3_run::contract::check(&code, &wc3_run::game::replaced());
    let mut bad = 0;
    for r in &reports {
        println!("{} {:#x}{}", r.name, r.at, if r.problems > 0 { format!(": {} to look at", r.problems) } else { String::new() });
        for l in &r.lines {
            println!("    {l}");
        }
        bad += (r.problems > 0) as usize;
    }
    println!("{} functions, {bad} with something to look at", reports.len());
    Ok(())
}

/// A file of 32-bit x86 code, an instruction a line (Intel syntax, its
/// addresses from 0): for the matching scripts.
/// `dis <file> [ip]`: the file's bytes as x86 (32-bit), from `ip` (hex: a
/// function cut out of a module, at its address).
fn dis(file: &Path, ip: u32) -> Result<(), String> {
    use iced_x86::{Decoder, DecoderOptions, Formatter, IntelFormatter};
    let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let mut d = Decoder::with_ip(32, &bytes, ip as u64, DecoderOptions::NONE);
    let mut f = IntelFormatter::new();
    let mut s = String::new();
    for i in d.iter() {
        s.clear();
        f.format(&i, &mut s);
        println!("{:08x}  {s}", i.ip32());
    }
    Ok(())
}

