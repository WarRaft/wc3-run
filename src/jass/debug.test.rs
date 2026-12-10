//! The debugger over TCP, as the editor talks to it: a breakpoint, a
//! step, the breakpoint taken away, the rest run.

use super::*;
use jass_vm::vm::{Bin, Function, Host, IEEE, Op, Program, Stop};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::rc::Rc;

struct NoGame;

impl Host for NoGame {
    fn native(&mut self, _: &Vm, _: u32, _: Vec<Value>) -> Result<Value, Stop> {
        Ok(Value::Unset)
    }
    fn execute(&mut self, _: &Vm, _: u32) -> Result<(), Stop> {
        Ok(())
    }
    fn handle(&mut self, _: u32, _: bool) {}
    fn line(&mut self, vm: &Vm, t: &Thread) {
        line(vm, t);
    }
}

#[test]
fn breakpoint_step_continue() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    // The editor: its breakpoint at line 2 of src/count.j, then `next`,
    // then the breakpoint gone and `continue`; what it was told.
    let editor = std::thread::spawn(move || {
        let (s, _) = listener.accept().unwrap();
        let mut w = s.try_clone().unwrap();
        let mut said = |v: serde_json::Value| writeln!(w, "{v}").unwrap();
        said(serde_json::json!({"cmd": "breakpoints", "file": "/project/src/count.j", "lines": [2]}));
        said(serde_json::json!({"cmd": "configured"}));
        let mut told = Vec::new();
        let mut plan = vec!["next", "continue"].into_iter();
        for line in BufReader::new(s).lines() {
            let v: serde_json::Value = serde_json::from_str(&line.unwrap()).unwrap();
            told.push(v.clone());
            if v["event"] == "stopped" {
                match plan.next() {
                    Some("continue") => {
                        said(serde_json::json!({"cmd": "breakpoints", "file": "/project/src/count.j", "lines": []}));
                        said(serde_json::json!({"cmd": "continue"}));
                    }
                    Some(c) => said(serde_json::json!({"cmd": c})),
                    None => break,
                }
            }
            if told.len() == 4 {
                break;
            }
        }
        told
    });
    // SAFETY: the test's own process; no other test reads it.
    unsafe { std::env::set_var("WC3RUN_DEBUG", port.to_string()) };
    assert!(enabled());

    // i = 0; loop: i = i + 1 (line 2); exitwhen not (i < 3) (line 3); line 4.
    let code = vec![
        Op::Int { d: 0, v: 0 },
        Op::Int { d: 1, v: 1 },
        Op::Int { d: 2, v: 3 },
        Op::Binary { op: Bin::AddI, d: 0, a: 0, b: 1 },
        Op::Binary { op: Bin::LtI, d: 3, a: 0, b: 2 },
        Op::JumpIfNot { c: 3, to: 7 },
        Op::Jump { to: 3 },
        Op::Return,
    ];
    let f = Function {
        name: "count".into(),
        params: vec![],
        returns: Ty::Nothing,
        regs: vec![Ty::Int, Ty::Int, Ty::Int, Ty::Bool],
        vars: 3,
        arrays: vec![],
        lines: vec![1, 1, 1, 2, 3, 3, 3, 4],
        code,
        file: "src/count.j".into(),
        names: vec!["i".into(), "one".into(), "three".into()],
    };
    let p = Program { functions: vec![f], ..Default::default() };
    let vm = Vm::new(Rc::new(p), IEEE);
    vm.debug.set(true);
    let mut t = vm.thread(0, Vec::new(), &mut NoGame);
    vm.run(&mut t, &mut NoGame, 1000);
    let told = editor.join().unwrap();
    let stop = |i: usize| (told[i]["reason"].as_str().unwrap_or("").to_string(), told[i]["frames"][0]["line"].as_u64().unwrap_or(0));
    assert_eq!(told[0]["event"], "stopped");
    assert_eq!(stop(0), ("breakpoint".into(), 2));
    assert_eq!(told[0]["frames"][0]["function"], "count");
    assert_eq!(told[0]["frames"][0]["file"], "src/count.j");
    assert_eq!(told[0]["frames"][0]["vars"][0], serde_json::json!({"name": "i", "type": "integer", "value": "0"}));
    assert_eq!(told[1]["event"], "continued");
    assert_eq!(stop(2), ("step".into(), 3));
    assert_eq!(told[2]["frames"][0]["vars"][0]["value"], "1");
    assert_eq!(told[3]["event"], "continued");
}
