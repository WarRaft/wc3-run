use super::compile::{compile, Source};
use super::vm::*;
use std::rc::Rc;

const COMMON: &str = r#"
type agent extends handle
type unit extends agent
type timer extends agent
native Print takes string s returns nothing
native I2S takes integer i returns string
native R2I takes real r returns integer
native CreateUnit takes integer id returns unit
native Sleep takes real s returns nothing
native Wait takes nothing returns boolean
native Each takes code c returns nothing
native Stop takes nothing returns nothing
"#;

#[derive(Default)]
struct Mock {
    printed: Vec<String>,
    held: Vec<(u32, bool)>,
    next: u32,
    /// Each: the function run (a callback within a native).
    each: Option<u32>,
}

impl Host for Mock {
    fn native(&mut self, vm: &Vm, n: u32, args: Vec<Value>) -> Result<Value, Stop> {
        let name = vm.program.natives[n as usize].name.clone();
        Ok(match (name.as_str(), &args[..]) {
            ("Print", [Value::Str(s)]) => {
                self.printed.push(s.as_deref().map_or("(null)".into(), |b| String::from_utf8_lossy(b).into_owned()));
                Value::Unset
            }
            ("I2S", [Value::Int(i)]) => Value::Str(Some(i.to_string().as_bytes().into())),
            ("R2I", [Value::Real(r)]) => Value::Int(f32::from_bits(*r) as i32),
            ("CreateUnit", [Value::Int(_)]) => {
                self.next += 1;
                Value::Handle(0x100000 + self.next)
            }
            ("Sleep", _) => return Err(Stop::Sleep(Value::Unset)),
            ("Wait", _) => return Err(Stop::Sleep(Value::Bool(true))),
            ("Each", [Value::Code(Some(f))]) => {
                self.each = Some(*f);
                for _ in 0..2 {
                    let mut t = vm.thread(*f, Vec::new(), self);
                    assert_eq!(vm.run(&mut t, self, 1000), Outcome::Done(Value::Unset));
                }
                Value::Unset
            }
            ("Stop", _) => return Err(Stop::Abort),
            (n, a) => panic!("{n}{a:?}"),
        })
    }

    fn handle(&mut self, id: u32, hold: bool) {
        self.held.push((id, hold));
    }
}

fn vm(script: &str) -> Vm {
    let p = compile(&[Source { name: "common.j", text: COMMON.as_bytes() }, Source { name: "war3map.j", text: script.as_bytes() }]).unwrap();
    Vm::new(Rc::new(p), IEEE)
}

/// Runs the globals, then `main`: what it printed and how it ended.
fn run(script: &str) -> (Mock, Outcome) {
    let vm = vm(script);
    let mut host = Mock::default();
    let mut t = vm.thread(vm.program.init, Vec::new(), &mut host);
    assert_eq!(vm.run(&mut t, &mut host, 300000), Outcome::Done(Value::Unset));
    let main = vm.program.function("main").unwrap();
    let mut t = vm.thread(main, Vec::new(), &mut host);
    let r = vm.run(&mut t, &mut host, 300000);
    (host, r)
}

fn printed(script: &str) -> Vec<String> {
    let (h, r) = run(script);
    assert_eq!(r, Outcome::Done(Value::Unset));
    h.printed
}

#[test]
fn arithmetic_and_calls() {
    let p = printed(
        r#"
globals
    integer g = 40
    real array ra
endglobals
function Add takes integer a, integer b returns integer
    return a + b
endfunction
function Fact takes integer n returns integer
    if n <= 1 then
        return 1
    endif
    return n * Fact(n - 1)
endfunction
function main takes nothing returns nothing
    local integer i = 0
    local integer s = 0
    call Print(I2S(Add(g, 2)))
    call Print(I2S(Fact(10)))
    loop
        exitwhen i >= 10
        set s = s + i
        set i = i + 1
    endloop
    call Print(I2S(s))
    call Print(I2S(7 / 2) + "," + I2S(-7 / 2) + "," + I2S(2147483647 + 1))
    set ra[3] = 2
    call Print(I2S(R2I(ra[3] * 2.5 + ra[4])))
    call Print(I2S(R2I(5 / 2)) + I2S(R2I(5 / 2.0 * 2)))
endfunction
"#,
    );
    assert_eq!(p, ["42", "3628800", "45", "3,-3,-2147483648", "5", "25"]);
}

#[test]
fn comparisons_and_logic() {
    let p = printed(
        r#"
function T takes boolean b returns nothing
    if b then
        call Print("t")
    else
        call Print("f")
    endif
endfunction
function Side takes nothing returns boolean
    call Print("side")
    return true
endfunction
function main takes nothing returns nothing
    local string s
    call T(0.1 + 0.2 == 0.3)
    call T(1.0 != 1.0005)
    call T(1.0 == 1.0005)
    call T(1 == 1.0)
    call T(false and Side())
    call T(true or Side())
    call T(true and Side())
    call T("a" + "b" == "ab")
    set s = null
    call T(s == null)
    call T(s == "")
    call T(null == s)
    call T(not (1 < 2))
endfunction
"#,
    );
    assert_eq!(p, ["t", "t", "t", "t", "f", "t", "side", "t", "t", "t", "f", "t", "f"]);
}

#[test]
fn unset_and_division() {
    let (h, r) = run("function main takes nothing returns nothing\n local integer i\n call Print(\"a\")\n call Print(I2S(i))\nendfunction\n");
    assert_eq!(h.printed, ["a"]);
    assert!(matches!(r, Outcome::Fault(Fault::Unset { line: 4, .. })), "{r:?}");
    let (_, r) = run("globals\n integer z = 0\nendglobals\nfunction main takes nothing returns nothing\n call Print(I2S(1 / z))\nendfunction\n");
    assert!(matches!(r, Outcome::Fault(Fault::DivisionByZero { .. })), "{r:?}");
    let (_, r) = run("function main takes nothing returns nothing\n loop\n endloop\nendfunction\n");
    assert_eq!(r, Outcome::Limit);
    let (h, r) = run("function main takes nothing returns nothing\n call Stop()\n call Print(\"no\")\nendfunction\n");
    assert_eq!((h.printed.len(), r), (0, Outcome::Aborted));
}

#[test]
fn sleeping_threads_go_on() {
    let vm = vm(r#"
function Inner takes integer n returns integer
    call Print("before " + I2S(n))
    call Sleep(1.0)
    call Print("after " + I2S(n))
    return n * 2
endfunction
function main takes nothing returns nothing
    local boolean w
    call Print(I2S(Inner(21)))
    set w = Wait()
    if w then
        call Print("waited")
    endif
endfunction
"#);
    let mut host = Mock::default();
    let main = vm.program.function("main").unwrap();
    let mut t = vm.thread(main, Vec::new(), &mut host);
    assert_eq!(vm.run(&mut t, &mut host, 300000), Outcome::Slept);
    assert_eq!(host.printed, ["before 21"]);
    assert_eq!(vm.run(&mut t, &mut host, 300000), Outcome::Slept);
    assert_eq!(host.printed, ["before 21", "after 21", "42"]);
    assert_eq!(vm.run(&mut t, &mut host, 300000), Outcome::Done(Value::Unset));
    assert_eq!(host.printed.last().unwrap(), "waited");
}

#[test]
fn saved_and_loaded_threads_go_on() {
    let script = r#"
globals
    integer g = 1
    string array names
endglobals
function Inner takes integer n returns integer
    local string s = "x" + I2S(n)
    call Sleep(1.0)
    set g = g + n
    return n * 2
endfunction
function main takes nothing returns nothing
    set names[5] = "five"
    call Print(I2S(10 + Inner(21)) + " " + I2S(g) + " " + names[5])
endfunction
"#;
    let vm1 = vm(script);
    let mut host = Mock::default();
    let mut t = vm1.thread(vm1.program.init, Vec::new(), &mut host);
    assert_eq!(vm1.run(&mut t, &mut host, 1000), Outcome::Done(Value::Unset));
    vm1.initialized.set(true);
    let mut t = vm1.thread(vm1.program.function("main").unwrap(), Vec::new(), &mut host);
    assert_eq!(vm1.run(&mut t, &mut host, 1000), Outcome::Slept);
    // Saved as it waits (`10` on the stack, `Inner`'s frame on `main`'s),
    // loaded into another VM of the same script.
    let mut w = Vec::new();
    vm1.save(&mut w);
    t.save(&mut w);
    let vm2 = vm(script);
    let mut r = saved::Reader(&w);
    vm2.load(&mut r).unwrap();
    let mut t = Thread::load(&mut r, &vm2.program).unwrap();
    assert!(r.0.is_empty() && vm2.initialized.get());
    let mut host = Mock::default();
    assert_eq!(vm2.run(&mut t, &mut host, 1000), Outcome::Done(Value::Unset));
    assert_eq!(host.printed, ["52 22 five"]);
}

#[test]
fn handles_held_as_the_game_holds_them() {
    let (h, _) = run(r#"
globals
    unit g = null
    unit array ga
endglobals
function Take takes unit p returns nothing
    local unit l = p
endfunction
function main takes nothing returns nothing
    local unit u = CreateUnit(1)
    set g = u
    set g = u
    call Take(u)
    set ga[2] = u
    set ga[2] = null
    set u = null
endfunction
"#);
    let u = 0x100001;
    // Held: u, g, Take's p and l; p let go on return, l not (the game's
    // leak); ga[2] held and let go; u let go.
    assert_eq!(h.held, [(u, true), (u, true), (u, true), (u, true), (u, false), (u, true), (u, false), (u, false)]);
}

#[test]
fn code_called_back() {
    let p = printed(
        r#"
globals
    integer n = 0
endglobals
function Back takes nothing returns nothing
    set n = n + 1
    call Print("back " + I2S(n))
endfunction
function main takes nothing returns nothing
    call Each(function Back)
    call Print(I2S(n))
endfunction
"#,
    );
    assert_eq!(p, ["back 1", "back 2", "2"]);
}

#[test]
fn strings_keep_their_bytes() {
    // cp1251 "Привет" and a byte that isn't UTF-8.
    let mut src = b"function main takes nothing returns nothing\n call Print(\"".to_vec();
    src.extend([0xCF, 0xF0, 0xE8]);
    src.extend(b"\")\nendfunction\n");
    let p = compile(&[Source { name: "common.j", text: COMMON.as_bytes() }, Source { name: "war3map.j", text: &src }]).unwrap();
    let s = &p.strings[0];
    assert_eq!(&s[..], &[0xCF, 0xF0, 0xE8]);
}

#[test]
fn vjass_refused() {
    let e = compile(&[Source { name: "common.j", text: COMMON.as_bytes() }, Source { name: "war3map.j", text: b"struct S\nendstruct\n" }]);
    assert!(e.is_err());
}

/// `JASS_SCRIPTS` (a folder with the game's `common.j` and `Blizzard.j`)
/// and `JASS_MAPS` (`war3map.j` files, `:` between them): each compiled.
/// An `.ai` among them is compiled as the game compiles AI scripts: after
/// `common.j` and the folder's `common.ai`.
#[test]
fn real_scripts_compile() {
    let (Ok(dir), Ok(maps)) = (std::env::var("JASS_SCRIPTS"), std::env::var("JASS_MAPS")) else { return };
    let common = std::fs::read(format!("{dir}/common.j")).unwrap();
    let blizzard = std::fs::read(format!("{dir}/Blizzard.j")).unwrap();
    let (mut ok, mut failed) = (0, Vec::new());
    for map in maps.split(':') {
        let text = if map.ends_with(".j") || map.to_ascii_lowercase().ends_with(".ai") {
            std::fs::read(map).unwrap()
        } else {
            let Ok(a) = storm_rs::MpqArchive::open(map) else { continue };
            match a.read_file("war3map.j").or_else(|_| a.read_file("scripts\\war3map.j")) {
                Ok(t) => t,
                Err(_) => continue,
            }
        };
        let t = std::time::Instant::now();
        let p = if map.to_ascii_lowercase().ends_with(".ai") {
            let ai = std::fs::read(format!("{dir}/common.ai")).unwrap();
            compile(&[Source { name: "common.j", text: &common }, Source { name: "common.ai", text: &ai }, Source { name: map, text: &text }])
        } else {
            compile(&[Source { name: "common.j", text: &common }, Source { name: "Blizzard.j", text: &blizzard }, Source { name: map, text: &text }])
        };
        match p {
            Ok(p) => {
                ok += 1;
                eprintln!("{map}: {} functions, {} globals in {:?}", p.functions.len(), p.globals.len(), t.elapsed())
            }
            Err(e) => failed.push(e),
        }
    }
    // Refused (the map then runs on the game's VM): Edemium's memory hack
    // (an array as a value), NewKa's build passing a function as a value.
    eprintln!("{ok} compiled, refused: {failed:#?}");
}
