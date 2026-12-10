//! A debugger of the map's code on our VM (`WC3RUN_DEBUG=<port>`: the
//! editor's, listening on 127.0.0.1 at that port): breakpoints by file and
//! line, continue, steps, pause; where it stopped, each frame's function,
//! file, line and variables. One JSON object a line each way.
//!
//! From the editor: `{"cmd": "breakpoints", "file": <path>, "lines":
//! [..]}` (a file's all, again each time), `{"cmd": "configured"}` (the
//! game goes on: it waits for this, up to 10 s, before running any of the
//! map's code), `{"cmd": "continue" | "next" | "stepIn" | "stepOut" |
//! "pause"}`. To it: `{"event": "stopped", "reason": "breakpoint" |
//! "step" | "pause", "frames": [{"function", "file", "line", "vars":
//! [{"name", "type", "value"}]}]}` (the innermost first), `{"event":
//! "continued"}`.
//!
//! A function's file is the build's name of it (a project's path, as
//! jass-vm's program has it: `[build] script=jvm`); a breakpoint's file
//! matches it by its end. Stopped, the game's thread waits: the game
//! stands still till the editor says go on.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::sync::{Condvar, Mutex, OnceLock};

use jass_vm::vm::{Thread, Ty, Value, Vm};

/// What the next stop waits for.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    Run,
    /// The next statement anywhere.
    StepIn,
    /// The next statement at this depth or above.
    Next(usize),
    /// The next statement above this depth.
    Out(usize),
    Pause,
}

struct State {
    /// The editor's paths, `/` between, and their lines.
    breakpoints: HashMap<String, Vec<u32>>,
    mode: Mode,
    /// A command to go on came (cleared as the thread stops).
    go: bool,
    configured: bool,
}

struct Debugger {
    state: Mutex<State>,
    woken: Condvar,
    out: Mutex<TcpStream>,
}

static DEBUGGER: OnceLock<Option<Debugger>> = OnceLock::new();

fn debugger() -> Option<&'static Debugger> {
    DEBUGGER
        .get_or_init(|| {
            let port: u16 = std::env::var("WC3RUN_DEBUG").ok()?.parse().ok()?;
            let stream = match TcpStream::connect(("127.0.0.1", port)) {
                Ok(s) => s,
                Err(e) => {
                    log::error!("debug: 127.0.0.1:{port}: {e}");
                    return None;
                }
            };
            let read = stream.try_clone().ok()?;
            let d = Debugger {
                state: Mutex::new(State { breakpoints: HashMap::new(), mode: Mode::Run, go: false, configured: false }),
                woken: Condvar::new(),
                out: Mutex::new(stream),
            };
            std::thread::spawn(move || listen(read));
            log::info!("debug: the editor's at 127.0.0.1:{port}");
            Some(d)
        })
        .as_ref()
}

/// Whether a debugger is there (`WC3RUN_DEBUG`): the VM tells it each
/// statement. Waits for its breakpoints first (up to 10 s).
pub fn enabled() -> bool {
    let Some(d) = debugger() else { return false };
    let s = d.state.lock().unwrap();
    let (s, _) = d.woken.wait_timeout_while(s, std::time::Duration::from_secs(10), |s| !s.configured).unwrap();
    drop(s);
    true
}

/// The editor's commands, as they come.
fn listen(read: TcpStream) {
    for line in BufReader::new(read).lines() {
        let Ok(line) = line else { break };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) else { continue };
        let Some(d) = DEBUGGER.get().and_then(|d| d.as_ref()) else { break };
        let mut s = d.state.lock().unwrap();
        match v["cmd"].as_str().unwrap_or_default() {
            "breakpoints" => {
                let file = v["file"].as_str().unwrap_or_default().replace('\\', "/");
                let lines = v["lines"].as_array().map(|a| a.iter().filter_map(|l| l.as_u64()).map(|l| l as u32).collect()).unwrap_or_default();
                s.breakpoints.insert(file, lines);
            }
            "configured" => s.configured = true,
            "continue" => (s.mode, s.go) = (Mode::Run, true),
            // The depth's given when the thread goes on (`Next`/`Out` of
            // where it stopped): marked here by 0, set by `line`.
            "next" => (s.mode, s.go) = (Mode::Next(0), true),
            "stepIn" => (s.mode, s.go) = (Mode::StepIn, true),
            "stepOut" => (s.mode, s.go) = (Mode::Out(0), true),
            "pause" => s.mode = Mode::Pause,
            _ => {}
        }
        d.woken.notify_all();
    }
    // The editor's gone: the game runs on.
    if let Some(d) = DEBUGGER.get().and_then(|d| d.as_ref()) {
        let mut s = d.state.lock().unwrap();
        s.breakpoints.clear();
        (s.mode, s.go, s.configured) = (Mode::Run, true, true);
        d.woken.notify_all();
    }
}

/// Whether a breakpoint's path is the function's file (its end).
fn matches(path: &str, file: &str) -> bool {
    let file = file.replace('\\', "/");
    !file.is_empty() && (path == file || path.ends_with(&format!("/{}", file.trim_start_matches("./"))))
}

/// A type as JASS names it (a class by its name).
fn type_name(ty: Ty, vm: &Vm) -> String {
    match ty {
        Ty::Int => "integer".into(),
        Ty::Real => "real".into(),
        Ty::Bool => "boolean".into(),
        Ty::Str => "string".into(),
        Ty::Code => "code".into(),
        Ty::Handle => "handle".into(),
        Ty::Object(c) => vm.program.classes.get(c as usize).map_or("object".into(), |c| c.name.clone()),
        Ty::Nothing => "nothing".into(),
    }
}

fn value(v: &Value, vm: &Vm) -> String {
    match v {
        Value::Int(i) => i.to_string(),
        Value::Real(b) => format!("{}", f32::from_bits(*b)),
        Value::Bool(b) => b.to_string(),
        Value::Str(None) => "null".into(),
        Value::Str(Some(s)) => format!("{:?}", String::from_utf8_lossy(s)),
        Value::Handle(0) => "null".into(),
        Value::Handle(h) => format!("handle {h:#x}"),
        Value::Code(None) => "null".into(),
        Value::Code(Some(f)) => format!("function {}", vm.program.functions.get(*f as usize).map_or("?", |f| f.name.as_str())),
        Value::Object(None) => "null".into(),
        Value::Object(Some(_)) => "object".into(),
        Value::Unset => "(not set)".into(),
    }
}

/// `t` about to run a statement: stopped there if a breakpoint or a step
/// says so, till the editor says go on.
pub fn line(vm: &Vm, t: &Thread) {
    let Some(d) = debugger() else { return };
    let frames = t.frames(&vm.program);
    let Some(top) = frames.first() else { return };
    let func = &vm.program.functions[top.function as usize];
    let depth = t.depth();
    let mut s = d.state.lock().unwrap();
    let reason = match s.mode {
        Mode::Pause => Some("pause"),
        Mode::StepIn => Some("step"),
        Mode::Next(at) if depth <= at => Some("step"),
        Mode::Out(at) if depth < at => Some("step"),
        _ => None,
    };
    let reason = reason.or_else(|| s.breakpoints.iter().any(|(path, lines)| lines.contains(&top.line) && matches(path, &func.file)).then_some("breakpoint"));
    let Some(reason) = reason else { return };
    let frames: Vec<serde_json::Value> = frames
        .iter()
        .map(|f| {
            let func = &vm.program.functions[f.function as usize];
            let vars: Vec<serde_json::Value> = func
                .names
                .iter()
                .zip(f.regs)
                .zip(&func.regs)
                .map(|((n, v), ty)| serde_json::json!({"name": n, "type": type_name(*ty, vm), "value": value(v, vm)}))
                .collect();
            serde_json::json!({"function": func.name, "file": func.file, "line": f.line, "vars": vars})
        })
        .collect();
    let msg = serde_json::json!({"event": "stopped", "reason": reason, "frames": frames});
    if writeln!(d.out.lock().unwrap(), "{msg}").is_err() {
        s.mode = Mode::Run;
        return;
    }
    s.go = false;
    let mut s = d.woken.wait_while(s, |s| !s.go).unwrap();
    // Steps count from here.
    s.mode = match s.mode {
        Mode::Next(_) => Mode::Next(depth),
        Mode::Out(_) => Mode::Out(depth),
        m => m,
    };
    drop(s);
    let _ = writeln!(d.out.lock().unwrap(), "{}", serde_json::json!({"event": "continued"}));
}

#[cfg(test)]
#[path = "debug.test.rs"]
mod tests;
