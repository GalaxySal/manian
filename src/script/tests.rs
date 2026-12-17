use super::mods::{ModManager, parse_ini};
use super::plugin::{self, PV_NUM, PV_STR, PV_VEC3, PluginValue};
use super::vfs::Vfs;
use super::{ScriptEngine, ScriptError, ScriptHost, Value};
use crate::core::rng::Rng;
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[derive(Default)]
struct Mock {
    calls: Vec<(String, Vec<Value>)>,
}

impl ScriptHost for Mock {
    fn call(&mut self, name: &str, args: &[Value]) -> Result<Value, String> {
        self.calls.push((name.to_string(), args.to_vec()));
        match name {
            "game.spawn_vehicle" => Ok(Value::Handle(77)),
            "game.player_pos" => Ok(Value::Vec3([1.0, 2.0, 3.0])),
            "game.fail" => Err("the host refused".into()),
            n if n.starts_with("host.") => Ok(Value::Nil),
            _ => Err(format!("unknown game function '{name}'")),
        }
    }
}

impl Mock {
    fn marks(&self) -> Vec<f64> {
        self.calls.iter().filter(|(n, _)| n == "host.mark").filter_map(|(_, a)| a.first().and_then(Value::as_num)).collect()
    }
}

fn engine(src: &str) -> (ScriptEngine, Mock) {
    let mut e = ScriptEngine::new();
    let mut host = Mock::default();
    let loaded = e.load("test.mns", src);
    assert_eq!(loaded, Ok(()));
    for _ in 0..1000 {
        e.update(0.016, &mut host);
        if e.task_count() == 0 {
            break;
        }
    }
    let errors = e.take_errors();
    assert!(errors.is_empty(), "unexpected errors: {errors:?}");
    (e, host)
}

fn num(e: &ScriptEngine, name: &str) -> f64 {
    e.global("test.mns", name).and_then(|v| v.as_num()).unwrap_or(f64::NAN)
}

fn text(e: &ScriptEngine, name: &str) -> String {
    e.global("test.mns", name).map(|v| v.to_text()).unwrap_or_default()
}

fn compile_err(src: &str) -> ScriptError {
    match ScriptEngine::check("bad.mns", src) {
        Err(e) => e,
        Ok(()) => ScriptError { file: String::new(), line: 0, message: "compiled without error".into() },
    }
}

fn runtime_errors(src: &str, frames: u32) -> Vec<ScriptError> {
    let mut e = ScriptEngine::new();
    let mut host = Mock::default();
    if let Err(err) = e.load("run.mns", src) {
        return vec![err];
    }
    for _ in 0..frames {
        e.update(0.016, &mut host);
    }
    e.take_errors()
}

#[test]
fn arithmetic_and_precedence() {
    let (e, _) = engine(
        "let a = 1 + 2 * 3 - 4 / 2\n\
         let b = (1 + 2) * 3 % 4\n\
         let c = -2 * -3\n\
         let d = 7 % -3\n\
         let f = 1 < 2 and 2 <= 2 and not (3 > 4) or false\n\
         let g = 0x10 + 1_000 + 2.5e1\n\
         let h = \"tutar: \" + 12.5\n\
         let i = 10\n\
         i += 5\n\
         i *= 2\n\
         i -= 1\n\
         i /= 29",
    );
    assert_eq!(num(&e, "a"), 5.0);
    assert_eq!(num(&e, "b"), 1.0);
    assert_eq!(num(&e, "c"), 6.0);
    assert_eq!(num(&e, "d"), -2.0);
    assert_eq!(e.global("test.mns", "f"), Some(Value::Bool(true)));
    assert_eq!(num(&e, "g"), 16.0 + 1000.0 + 25.0);
    assert_eq!(text(&e, "h"), "tutar: 12.5");
    assert_eq!(num(&e, "i"), 1.0);
}

#[test]
fn closures_and_upvalues() {
    let (e, _) = engine(
        "fn counter(start) {\n\
           let n = start\n\
           return fn() { n += 1\n return n }\n\
         }\n\
         let c1 = counter(10)\n\
         let c2 = counter(0)\n\
         c1()\n\
         c1()\n\
         c2()\n\
         let a = c1()\n\
         let b = c2()\n\
         let adders = []\n\
         for i in 0..3 { adders.push(fn(x) { return x + i }) }\n\
         let s = adders[0](100) + adders[1](100) + adders[2](100)\n\
         fn outer() {\n\
           let x = 1\n\
           fn mid() { fn inner() { x = x * 10\n return x }\n return inner() }\n\
           mid()\n\
           return mid()\n\
         }\n\
         let deep = outer()",
    );
    assert_eq!(num(&e, "a"), 13.0);
    assert_eq!(num(&e, "b"), 2.0);
    assert_eq!(num(&e, "s"), 303.0);
    assert_eq!(num(&e, "deep"), 100.0);
}

#[test]
fn recursion_fib() {
    let (e, _) = engine(
        "fn fib(n) { if n < 2 { return n }\n return fib(n - 1) + fib(n - 2) }\n\
         let r = fib(20)\n\
         fn local_rec() {\n\
           fn fact(n) { if n <= 1 { return 1 } return n * fact(n - 1) }\n\
           return fact(10)\n\
         }\n\
         let f = local_rec()",
    );
    assert_eq!(num(&e, "r"), 6765.0);
    assert_eq!(num(&e, "f"), 3_628_800.0);
}

#[test]
fn control_flow_and_loops() {
    let (e, _) = engine(
        "let sum = 0\n\
         for i in 0..10 { if i == 3 { continue } elif i == 8 { break } else { sum += i } }\n\
         let down = []\n\
         for i in 10..0 step -3 { down.push(i) }\n\
         let w = 0\n\
         while true { w += 1\n if w >= 5 { break } }\n\
         let m = {kemer: 3, han: 4, \"eski çarşı\": 5}\n\
         let keys = \"\"\n\
         let total = 0\n\
         for k, v in m { keys = keys + k + \",\"\n total += v }\n\
         let idx = 0\n\
         for i, x in [5, 6, 7] { idx += i * x }\n\
         let chars = 0\n\
         for ch in \"şehir\" { chars += 1 }",
    );
    assert_eq!(num(&e, "sum"), 0.0 + 1.0 + 2.0 + 4.0 + 5.0 + 6.0 + 7.0);
    assert_eq!(text(&e, "down"), "[10, 7, 4, 1]");
    assert_eq!(num(&e, "w"), 5.0);
    assert_eq!(text(&e, "keys"), "eski çarşı,han,kemer,");
    assert_eq!(num(&e, "total"), 12.0);
    assert_eq!(num(&e, "idx"), 6.0 + 14.0);
    assert_eq!(num(&e, "chars"), 5.0);
}

#[test]
fn stdlib_strings_lists_maps_vec3() {
    let (e, _) = engine(
        "let s = \"Liman Mahallesi\"\n\
         let up = s.upper()\n\
         let sub = s.sub(0, 5)\n\
         let neg = s.sub(-9)\n\
         let n = len(s) + s.len()\n\
         let f = fmt(\"{} km, {:.2} TL\", 12, 3.14159)\n\
         let g = \"{}/{}\".format(1, 2)\n\
         let parts = \"a,b,c\".split(\",\").join(\"-\")\n\
         let l = [3, 1, 2]\n\
         l.push(9)\n\
         let popped = l.pop()\n\
         l.insert(0, 7)\n\
         let removed = l.remove(1)\n\
         l.sort()\n\
         let ls = tostr(l)\n\
         let last = l[-1]\n\
         let m = {a: 1}\n\
         m.b = 2\n\
         m[\"c\"] = 3\n\
         m.a += 10\n\
         let mk = m.keys().join(\"\")\n\
         let ma = m.a\n\
         let missing = m.nothing\n\
         let p = vec3(3, 4, 0)\n\
         let q = p + vec3(1, 1, 1) * 2 - vec3(0, 0, 2)\n\
         let plen = p.len()\n\
         let pd = p.dist(vec3(0, 0, 0))\n\
         let nx = p.normalize().x\n\
         let qy = q.y\n\
         let md = math.dist(vec3(0, 0, 0), vec3(0, 3, 4))\n\
         let mm = math.min(4, 2, 8) + math.max(1, 5) + math.clamp(15, 0, 10) + math.floor(2.7) + math.abs(-1) + math.sqrt(16)\n\
         let tr = math.sin(0) + math.cos(0)\n\
         let ty = type(p) + type(nil) + type(m) + type(fn() {})",
    );
    assert_eq!(text(&e, "up"), "LIMAN MAHALLESI");
    assert_eq!(text(&e, "sub"), "Liman");
    assert_eq!(text(&e, "neg"), "Mahallesi");
    assert_eq!(num(&e, "n"), 30.0);
    assert_eq!(text(&e, "f"), "12 km, 3.14 TL");
    assert_eq!(text(&e, "g"), "1/2");
    assert_eq!(text(&e, "parts"), "a-b-c");
    assert_eq!(num(&e, "popped"), 9.0);
    assert_eq!(num(&e, "removed"), 3.0);
    assert_eq!(text(&e, "ls"), "[1, 2, 7]");
    assert_eq!(num(&e, "last"), 7.0);
    assert_eq!(text(&e, "mk"), "abc");
    assert_eq!(num(&e, "ma"), 11.0);
    assert_eq!(e.global("test.mns", "missing"), Some(Value::Nil));
    assert_eq!(e.global("test.mns", "q"), Some(Value::Vec3([5.0, 6.0, 0.0])));
    assert_eq!(num(&e, "plen"), 5.0);
    assert_eq!(num(&e, "pd"), 5.0);
    assert!((num(&e, "nx") - 0.6).abs() < 1e-12);
    assert_eq!(num(&e, "qy"), 6.0);
    assert_eq!(num(&e, "md"), 5.0);
    assert_eq!(num(&e, "mm"), 2.0 + 5.0 + 10.0 + 2.0 + 1.0 + 4.0);
    assert_eq!(num(&e, "tr"), 1.0);
    assert_eq!(text(&e, "ty"), "vec3nilmapfunction");
}

#[test]
fn seeded_random_is_deterministic() {
    let src = "math.seed(1234)\nlet a = []\nfor i in 0..20 { a.push(math.random_int(1, 6)) }\nlet r = math.random(5, 10)";
    let (e1, _) = engine(src);
    let (e2, _) = engine(src);
    assert_eq!(text(&e1, "a"), text(&e2, "a"));
    let r = num(&e1, "r");
    assert!((5.0..10.0).contains(&r));
    let items = e1.global("test.mns", "a").and_then(|v| v.list_items()).unwrap_or_default();
    assert_eq!(items.len(), 20);
    assert!(items.iter().all(|v| v.as_num().is_some_and(|n| (1.0..=6.0).contains(&n) && n.fract() == 0.0)));
}

#[test]
fn host_natives_receive_arguments() {
    let (e, host) = engine(
        "let pos = game.player_pos()\n\
         let car = game.spawn_vehicle(\"dolmus\", pos + vec3(0, 0, 5), 90)\n\
         host.mark(1)",
    );
    assert_eq!(e.global("test.mns", "car"), Some(Value::Handle(77)));
    let spawn = host.calls.iter().find(|(n, _)| n == "game.spawn_vehicle");
    let Some((_, args)) = spawn else {
        return assert!(spawn.is_some());
    };
    assert_eq!(args, &vec![Value::str("dolmus"), Value::Vec3([1.0, 2.0, 8.0]), Value::Num(90.0)]);
    assert_eq!(host.marks(), vec![1.0]);
}

#[test]
fn registered_natives_take_priority_over_host() {
    let mut e = ScriptEngine::new();
    let mut host = Mock::default();
    e.register_native("eklenti.topla", Rc::new(|args: &[Value]| Ok(Value::Num(args.iter().filter_map(Value::as_num).sum()))));
    assert_eq!(e.load("test.mns", "let r = eklenti.topla(1, 2, 3)"), Ok(()));
    e.update(0.016, &mut host);
    assert!(e.take_errors().is_empty());
    assert_eq!(num(&e, "r"), 6.0);
    assert!(host.calls.is_empty());
}

#[test]
fn coroutines_wait_across_updates() {
    let mut e = ScriptEngine::new();
    let mut host = Mock::default();
    let src = "fn mission(step) {\n\
                 host.mark(1)\n\
                 wait 1.0\n\
                 host.mark(2)\n\
                 wait 0.5\n\
                 host.mark(3)\n\
                 wait\n\
                 host.mark(step)\n\
               }";
    assert_eq!(e.load("test.mns", src), Ok(()));
    let id = e.start("test.mns", "mission", &[Value::Num(4.0)]);
    let Some(id) = id else {
        return assert!(id.is_some());
    };
    assert!(e.is_running(id));
    e.update(0.25, &mut host);
    assert_eq!(host.marks(), vec![1.0]);
    e.update(0.25, &mut host);
    e.update(0.25, &mut host);
    e.update(0.30, &mut host);
    assert_eq!(host.marks(), vec![1.0]);
    e.update(0.25, &mut host);
    assert_eq!(host.marks(), vec![1.0, 2.0]);
    e.update(0.25, &mut host);
    assert_eq!(host.marks(), vec![1.0, 2.0]);
    e.update(0.25, &mut host);
    assert_eq!(host.marks(), vec![1.0, 2.0, 3.0]);
    assert!(e.is_running(id));
    e.update(0.016, &mut host);
    assert_eq!(host.marks(), vec![1.0, 2.0, 3.0, 4.0]);
    assert!(!e.is_running(id));
    assert!(e.take_errors().is_empty());
}

#[test]
fn wait_until_start_and_stop() {
    let mut e = ScriptEngine::new();
    let mut host = Mock::default();
    let src = "let gate = false\n\
               let ticks = 0\n\
               fn waiter() { wait_until(gate)\n host.mark(10) }\n\
               fn ticker() { while true { ticks += 1\n wait } }\n\
               fn spawner() { let t = start ticker()\n wait 0.1\n stop(t)\n return t }\n\
               fn self_stop() { host.mark(20)\n stop()\n host.mark(21) }";
    assert_eq!(e.load("test.mns", src), Ok(()));
    let w = e.start("test.mns", "waiter", &[]).unwrap_or(0);
    let s = e.start("test.mns", "spawner", &[]).unwrap_or(0);
    e.start("test.mns", "self_stop", &[]);
    for _ in 0..5 {
        e.update(0.016, &mut host);
    }
    assert!(e.is_running(w));
    assert_eq!(host.marks(), vec![20.0]);
    assert!(e.set_global("test.mns", "gate", Value::Bool(true)));
    e.update(0.016, &mut host);
    assert_eq!(host.marks(), vec![20.0, 10.0]);
    assert!(!e.is_running(w));
    for _ in 0..10 {
        e.update(0.016, &mut host);
    }
    assert!(!e.is_running(s));
    let ticks = num(&e, "ticks");
    for _ in 0..5 {
        e.update(0.016, &mut host);
    }
    assert_eq!(num(&e, "ticks"), ticks);
    assert!(ticks >= 5.0);
    assert_eq!(e.task_count(), 0);
    assert!(e.take_errors().is_empty());
}

#[test]
fn events_and_emit() {
    let mut e = ScriptEngine::new();
    let mut host = Mock::default();
    let src = "let total = 0\n\
               let last = nil\n\
               on mission_start(id, title) { total += id\n last = title\n emit(\"mission_ack\", id * 2) }\n\
               on mission_ack(v) { wait 0.1\n host.mark(v) }\n\
               on no_args() { total += 1000 }";
    assert_eq!(e.load("test.mns", src), Ok(()));
    assert!(e.handles_event("mission_start"));
    assert!(!e.handles_event("nothing"));
    e.update(0.016, &mut host);
    e.fire_event("mission_start", &[Value::Num(3.0), Value::str("Liman Operasyonu")]);
    e.fire_event("no_args", &[Value::Num(1.0), Value::Num(2.0)]);
    e.update(0.016, &mut host);
    assert_eq!(num(&e, "total"), 1003.0);
    assert_eq!(text(&e, "last"), "Liman Operasyonu");
    assert!(host.marks().is_empty());
    for _ in 0..10 {
        e.update(0.016, &mut host);
    }
    assert_eq!(host.marks(), vec![6.0]);
    assert!(e.take_errors().is_empty());
}

#[test]
fn script_call_returns_values() {
    let mut e = ScriptEngine::new();
    let mut host = Mock::default();
    assert_eq!(e.load("test.mns", "fn price(base, km) { return base + km * 2.5 }\nfn bad() { wait 1 }"), Ok(()));
    let r = e.call("test.mns", "price", &[Value::Num(10.0), Value::Num(4.0)], &mut host);
    assert_eq!(r, Ok(Value::Num(20.0)));
    assert!(e.call("test.mns", "bad", &[], &mut host).is_err());
    assert!(e.call("test.mns", "missing", &[], &mut host).is_err());
    assert!(e.call("nope.mns", "price", &[], &mut host).is_err());
    assert!(e.call("test.mns", "price", &[Value::Nil, Value::Nil, Value::Nil], &mut host).is_err());
}

#[test]
fn compile_errors_have_lines() {
    let e = compile_err("let a = 1\nlet b = 2\nlet c = a +\n");
    assert_eq!(e.file, "bad.mns");
    assert!(e.line >= 3, "{e:?}");
    let e = compile_err("let x = 1\n\nfn f() {\n  y = 3\n}");
    assert_eq!(e.line, 4);
    assert!(e.message.contains("unknown variable 'y'"), "{}", e.message);
    let e = compile_err("let s = \"unterminated\nlet t = 1");
    assert_eq!(e.line, 1);
    assert!(e.message.contains("unterminated string"));
    let e = compile_err("fn f() {\n  break\n}");
    assert_eq!(e.line, 2);
    let e = compile_err("fn f() {\n on tick() {}\n}");
    assert!(e.message.contains("top level"));
    let e = compile_err("let a = 1\na + 1");
    assert_eq!(e.line, 2);
    let e = compile_err("let a = 5 $ 3");
    assert!(e.message.contains("unexpected character"));
    let e = compile_err("let v = foo(1)");
    assert!(e.message.contains("unknown function 'foo'"));
    let e = compile_err("fn a() {}\nfn a() {}");
    assert_eq!(e.line, 2);
    let e = compile_err("if true { } else if false { }");
    assert!(e.message.contains("elif"));
}

#[test]
fn runtime_errors_have_lines_and_callers() {
    let errs = runtime_errors("let a = 1\nlet b = [1, 2]\n\nlet c = b[5]\n", 1);
    assert_eq!(errs.len(), 1);
    let Some(e) = errs.first() else { return };
    assert_eq!(e.file, "run.mns");
    assert_eq!(e.line, 4);
    assert!(e.message.contains("out of range"), "{}", e.message);

    let errs = runtime_errors("fn inner(x) {\n  return x / 0\n}\nfn outer() {\n  return inner(1)\n}\nouter()", 1);
    let Some(e) = errs.first() else {
        return assert!(!errs.is_empty());
    };
    assert_eq!(e.line, 2);
    assert!(e.message.contains("division by zero"));
    assert!(e.message.contains("outer:5"), "{}", e.message);

    let errs = runtime_errors("let x = 1\ngame.fail(1)", 1);
    let Some(e) = errs.first() else {
        return assert!(!errs.is_empty());
    };
    assert_eq!(e.line, 2);
    assert!(e.message.contains("game.fail: the host refused"));

    let errs = runtime_errors("let t = \"a\" < 3", 1);
    assert!(errs.first().is_some_and(|e| e.message.contains("cannot compare")));
    let errs = runtime_errors("fn f(n) { return f(n + 1) }\nf(0)", 1);
    assert!(errs.first().is_some_and(|e| e.message.contains("stack overflow")));
    let errs = runtime_errors("let v = vec3(1, 2, 3)\nv.x = 5", 1);
    assert!(errs.first().is_some_and(|e| e.message.contains("immutable")));
}

#[test]
fn budget_yields_and_reports_runaway_loops() {
    let mut e = ScriptEngine::new();
    e.set_budget(1000, 50_000);
    let mut host = Mock::default();
    let src = "let n = 0\n\
               fn busy() { for i in 0..3000 { n += 1 }\n host.mark(1) }\n\
               fn spin() {\n  while true {\n    n = n\n  }\n}";
    assert_eq!(e.load("test.mns", src), Ok(()));
    let busy = e.start("test.mns", "busy", &[]).unwrap_or(0);
    e.update(0.016, &mut host);
    assert!(e.is_running(busy));
    assert!(host.marks().is_empty());
    for _ in 0..40 {
        e.update(0.016, &mut host);
    }
    assert!(!e.is_running(busy));
    assert_eq!(host.marks(), vec![1.0]);
    assert!(e.take_errors().is_empty());

    let spin = e.start("test.mns", "spin", &[]).unwrap_or(0);
    let mut frames = 0;
    while e.is_running(spin) && frames < 1000 {
        let t = std::time::Instant::now();
        e.update(0.016, &mut host);
        assert!(t.elapsed().as_millis() < 500);
        frames += 1;
    }
    assert!(!e.is_running(spin));
    assert!(frames <= 60, "runaway loop ran for {frames} frames");
    let errs = e.take_errors();
    let Some(err) = errs.first() else {
        return assert!(!errs.is_empty());
    };
    assert!(err.message.contains("without 'wait'"), "{}", err.message);
    assert!((4..=5).contains(&err.line), "{err:?}");
}

#[test]
fn hot_reload_replaces_functions_and_stops_old_tasks() {
    let mut e = ScriptEngine::new();
    let mut host = Mock::default();
    assert_eq!(e.load("test.mns", "let v = 1\nfn get() { return 1 }\nfn loop_() { while true { host.mark(1)\n wait 0.01 } }"), Ok(()));
    let t = e.start("test.mns", "loop_", &[]).unwrap_or(0);
    e.update(0.016, &mut host);
    assert!(e.is_running(t));
    let bad = e.reload("test.mns", "fn get( {");
    assert!(bad.is_err());
    assert!(e.is_running(t));
    assert_eq!(e.reload("test.mns", "let v = 2\nfn get() { return 2 }\non ping() { host.mark(9) }"), Ok(()));
    assert!(!e.is_running(t));
    let before = host.marks().len();
    e.update(0.016, &mut host);
    e.update(0.016, &mut host);
    assert_eq!(host.marks().len(), before);
    assert_eq!(e.call("test.mns", "get", &[], &mut host), Ok(Value::Num(2.0)));
    assert_eq!(num(&e, "v"), 2.0);
    e.fire_event("ping", &[]);
    e.update(0.016, &mut host);
    assert_eq!(host.marks().last(), Some(&9.0));
    assert!(e.unload("test.mns"));
    assert!(!e.is_loaded("test.mns"));
    assert!(e.take_errors().is_empty());
}

#[test]
fn globals_are_per_file() {
    let mut e = ScriptEngine::new();
    let mut host = Mock::default();
    assert_eq!(e.load("a.mns", "let x = 1\non bump() { x += 1 }"), Ok(()));
    assert_eq!(e.load("b.mns", "let x = 100\non bump() { x += 10 }"), Ok(()));
    e.update(0.016, &mut host);
    e.fire_event("bump", &[]);
    e.update(0.016, &mut host);
    assert_eq!(e.global("a.mns", "x"), Some(Value::Num(2.0)));
    assert_eq!(e.global("b.mns", "x"), Some(Value::Num(110.0)));
    assert_eq!(e.files().count(), 2);
}

const SAMPLE: &str = "// örnek görev\n\
let araclar = []\n\
fn baslat(n) {\n\
  for i in 0..n { araclar.push(game.spawn_vehicle(\"taksi\", vec3(i * 4, 0, 0), 0)) }\n\
  let m = {ad: \"Rıhtım\", odul: 1500}\n\
  if len(araclar) > 2 and m.odul >= 1000 { host.mark(m.odul) } elif n == 0 { return nil } else { wait 0.5 }\n\
  let f = fn(x) { return x * 2 }\n\
  while n > 0 { n -= 1\n wait }\n\
  return f(n)\n\
}\n\
on mission_start(id) { start baslat(id) }\n";

#[test]
fn garbage_input_never_panics() {
    let mut rng = Rng::new(0x5eed);
    let alphabet: Vec<char> = "abcdefxyz_0123456789 \n\t(){}[],.:;+-*/%=!<>\"\\'#@$&|^~?çşığüö".chars().collect();
    let words = [
        "let",
        "fn",
        "on",
        "if",
        "elif",
        "else",
        "while",
        "for",
        "in",
        "step",
        "break",
        "continue",
        "return",
        "wait",
        "wait_until",
        "start",
        "and",
        "or",
        "not",
        "true",
        "false",
        "nil",
        "x",
        "y",
        "game.spawn",
        "math.sin",
        "print",
        "(",
        ")",
        "{",
        "}",
        "[",
        "]",
        ",",
        ".",
        "..",
        ":",
        "=",
        "+=",
        "==",
        "<",
        "-",
        "*",
        "/",
        "%",
        "\"s\"",
        "1",
        "0",
        "1e309",
        "\n",
        "stop",
        "emit",
        "vec3",
        "fmt",
    ];
    let mut host = Mock::default();
    let pick = |rng: &mut Rng, n: usize| (rng.next_u64() % n.max(1) as u64) as usize;
    for round in 0..1500 {
        let src: String = match round % 3 {
            0 => {
                let len = pick(&mut rng, 200);
                (0..len).filter_map(|_| alphabet.get(pick(&mut rng, alphabet.len())).copied()).collect()
            }
            1 => {
                let len = pick(&mut rng, 80);
                (0..len).filter_map(|_| words.get(pick(&mut rng, words.len())).copied()).collect::<Vec<_>>().join(" ")
            }
            _ => {
                let mut chars: Vec<char> = SAMPLE.chars().collect();
                for _ in 0..1 + pick(&mut rng, 6) {
                    let at = pick(&mut rng, chars.len());
                    match pick(&mut rng, 3) {
                        0 if at < chars.len() => {
                            chars.remove(at);
                        }
                        1 => chars.insert(at.min(chars.len()), alphabet.get(pick(&mut rng, alphabet.len())).copied().unwrap_or(' ')),
                        _ => {
                            if let Some(c) = chars.get_mut(at) {
                                *c = alphabet.get(pick(&mut rng, alphabet.len())).copied().unwrap_or('x');
                            }
                        }
                    }
                }
                chars.into_iter().collect()
            }
        };
        let mut e = ScriptEngine::new();
        e.set_budget(500, 5_000);
        if e.load("fuzz.mns", &src).is_ok() {
            e.fire_event("mission_start", &[Value::Num(3.0)]);
            for f in e.files().map(str::to_string).collect::<Vec<_>>() {
                let _ = e.call(&f, "baslat", &[Value::Num(2.0)], &mut host);
            }
            for _ in 0..4 {
                e.update(0.3, &mut host);
            }
        }
        let _ = e.take_errors();
    }
}

#[test]
fn deep_nesting_is_rejected_without_overflow() {
    let worker = std::thread::Builder::new().stack_size(1 << 20).spawn(|| {
        let mut results = Vec::new();
        for n in [50usize, 90, 200, 5000] {
            let parens = format!("let a = {}1{}", "(".repeat(n), ")".repeat(n));
            let blocks = format!("fn f() {{ {} }}", "if true { ".repeat(n) + &"}".repeat(n));
            let unary = format!("let b = {}1", "-".repeat(n));
            let nots = format!("let c = {}true", "not ".repeat(n));
            let lists = format!("let d = {}{}", "[".repeat(n), "]".repeat(n));
            let sums = format!("let e = 1{}", " + 1".repeat(n));
            let calls = format!("fn g() {{ return g }}\nlet h = g{}", "()".repeat(n));
            for src in [parens, blocks, unary, nots, lists, sums, calls] {
                results.push(ScriptEngine::check("deep.mns", &src).is_ok());
            }
        }
        let mut e = ScriptEngine::new();
        let nested = "let l = []\nfor i in 0..100000 { l = [l] }\nl = nil";
        e.set_budget(10_000_000, 10_000_000);
        let ok = e.load("drop.mns", nested).is_ok();
        e.update(0.016, &mut super::NullHost);
        results.push(ok && e.take_errors().is_empty());
        drop(e);
        results
    });
    let results = worker.ok().and_then(|h| h.join().ok());
    let Some(results) = results else {
        return assert!(results.is_some(), "compiler overflowed its stack");
    };
    assert!(results.first().copied().unwrap_or(false));
    assert!(results.last().copied().unwrap_or(false));
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> TempDir {
        let mut rng =
            Rng::new(u64::from(std::process::id()) ^ std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64));
        let dir = std::env::temp_dir().join(format!("manian_test_{tag}_{:x}", rng.next_u64()));
        let _ = std::fs::create_dir_all(&dir);
        TempDir(dir)
    }
    fn write(&self, rel: &str, text: &str) {
        let p = self.0.join(rel);
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(p, text);
    }
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn vfs_override_order_and_safety() {
    let t = TempDir::new("vfs");
    t.write("base/data/a.txt", "base-a");
    t.write("base/data/b.txt", "base-b");
    t.write("base/scripts/main.mns", "base");
    t.write("modx/data/a.txt", "mod-a");
    t.write("modx/scripts/extra.MNS", "extra");
    let mut vfs = Vfs::new(vec![t.path().join("base")]);
    assert_eq!(vfs.read_string("data/a.txt").as_deref(), Some("base-a"));
    vfs.add_root_front(t.path().join("modx"));
    assert_eq!(vfs.read_string("data/a.txt").as_deref(), Some("mod-a"));
    assert_eq!(vfs.read_string("data\\b.txt").as_deref(), Some("base-b"));
    assert_eq!(vfs.read_string("./data/./a.txt").as_deref(), Some("mod-a"));
    assert_eq!(vfs.list("scripts", ".mns"), vec!["scripts/extra.MNS".to_string(), "scripts/main.mns".to_string()]);
    assert_eq!(vfs.list("data", ".txt").len(), 2);
    for bad in ["../base/data/a.txt", "data/../../x", "/etc/passwd", "\\windows", "C:/x", "C:x", "", "data/\0", "."] {
        assert!(vfs.read(bad).is_none(), "{bad}");
        assert!(Vfs::sanitize(bad).is_none(), "{bad}");
    }
    assert!(vfs.list("..", ".txt").is_empty());
    assert!(!vfs.exists("data"));
}

#[test]
fn mod_ini_parsing() {
    let mut warnings = Vec::new();
    let ini = "\u{feff}[mod]\n; yorum\nname = \"Liman Işıkları\"\nversion=1.2\nauthor = Deniz\npriority = 5\nenabled = hayır\ndescription = Gece liman aydınlatması\nbogus = 1\npriority = x\nno equals sign\n";
    let m = parse_ini("liman_isik", PathBuf::from("mods/liman_isik"), ini, &mut warnings);
    assert_eq!(m.name, "Liman Işıkları");
    assert_eq!(m.version, "1.2");
    assert_eq!(m.author, "Deniz");
    assert_eq!(m.priority, 5);
    assert!(!m.enabled);
    assert_eq!(m.description, "Gece liman aydınlatması");
    assert_eq!(warnings.len(), 3, "{warnings:?}");
    let mut w2 = Vec::new();
    let d = parse_ini("bos", PathBuf::new(), "", &mut w2);
    assert!(d.enabled);
    assert_eq!(d.name, "bos");
    assert_eq!(d.priority, 0);
}

#[test]
fn mod_manager_scan_apply_and_conflicts() {
    let t = TempDir::new("mods");
    let mods = t.path().join("mods");
    t.write("assets/data/city.txt", "base");
    t.write("assets/data/only_base.txt", "base");
    t.write("mods/alpha/mod.ini", "name = Alfa\npriority = 1\n");
    t.write("mods/alpha/data/city.txt", "alpha");
    t.write("mods/alpha/scripts/a.mns", "let who = \"alpha\"");
    t.write("mods/alpha/scripts/sub/b.mns", "on hello(x) { host.mark(x) }");
    t.write("mods/alpha/scripts/readme.txt", "not a script");
    t.write("mods/beta/mod.ini", "name = Beta\npriority = 10\n");
    t.write("mods/beta/data/city.txt", "beta");
    t.write("mods/gamma/mod.ini", "priority = 20\nenabled = false\n");
    t.write("mods/gamma/data/city.txt", "gamma");
    t.write("mods/bad name/mod.ini", "name = x");
    t.write("mods/noini/data/x.txt", "x");

    let mut mm = ModManager::scan(&mods);
    let ids: Vec<&str> = mm.mods.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, vec!["noini", "alpha", "beta", "gamma"]);
    let order: Vec<&str> = mm.load_order().map(|m| m.id.as_str()).collect();
    assert_eq!(order, vec!["gamma", "beta", "alpha", "noini"]);
    assert!(mm.warnings.iter().any(|w| w.contains("bad name")));
    assert!(mm.warnings.iter().any(|w| w.contains("noini")));
    let alpha = mm.get("alpha").map(|m| m.scripts.clone()).unwrap_or_default();
    assert_eq!(alpha, vec!["scripts/a.mns".to_string(), "scripts/sub/b.mns".to_string()]);
    assert_eq!(mm.conflicts.len(), 1);
    let c = mm.conflicts.first();
    assert_eq!(c.map(|c| c.path.as_str()), Some("data/city.txt"));
    assert_eq!(c.map(|c| c.winner.as_str()), Some("beta"));

    let mut vfs = Vfs::new(vec![t.path().join("assets")]);
    mm.apply(&mut vfs);
    assert_eq!(vfs.read_string("data/city.txt").as_deref(), Some("beta"));
    assert_eq!(vfs.read_string("data/only_base.txt").as_deref(), Some("base"));

    assert!(mm.set_priority("alpha", 50));
    assert_eq!(mm.conflicts.first().map(|c| c.winner.as_str()), Some("alpha"));
    let mut vfs2 = Vfs::new(vec![t.path().join("assets")]);
    mm.apply(&mut vfs2);
    assert_eq!(vfs2.read_string("data/city.txt").as_deref(), Some("alpha"));

    assert!(mm.set_enabled("gamma", true));
    assert_eq!(mm.conflicts.first().map(|c| c.mods.len()), Some(3));
    assert!(mm.save_ini("gamma").is_ok());
    let rescanned = ModManager::scan(&mods);
    assert_eq!(rescanned.get("gamma").map(|m| m.enabled), Some(true));

    let mut e = ScriptEngine::new();
    let mut host = Mock::default();
    assert_eq!(e.load_mods(&mm), 2);
    e.update(0.016, &mut host);
    e.fire_event("hello", &[Value::Num(5.0)]);
    e.update(0.016, &mut host);
    assert_eq!(e.global("alpha/scripts/a.mns", "who").map(|v| v.to_text()).as_deref(), Some("alpha"));
    assert_eq!(host.marks(), vec![5.0]);
    assert!(e.take_errors().is_empty());

    assert!(ModManager::scan(&t.path().join("missing")).mods.is_empty());
}

extern "C" fn test_native(args: *const PluginValue, argc: u32, out: *mut PluginValue) -> i32 {
    if out.is_null() {
        return -1;
    }
    // SAFETY: the engine passes `argc` valid values and a writable `out`, as the plugin ABI promises.
    let (args, out) = unsafe { (std::slice::from_raw_parts(args, argc as usize), &mut *out) };
    let mut sum = 0.0;
    for a in args {
        match a.kind {
            PV_NUM => sum += a.x,
            PV_VEC3 => sum += a.x + a.y + a.z,
            PV_STR => {
                *out = PluginValue { kind: PV_STR, str: a.str, ..PluginValue::NIL };
                return 0;
            }
            _ => {
                *out = PluginValue { kind: PV_STR, str: c"unsupported argument".as_ptr(), ..PluginValue::NIL };
                return 1;
            }
        }
    }
    *out = PluginValue { kind: PV_NUM, x: sum, ..PluginValue::NIL };
    0
}

#[test]
fn plugin_value_marshalling() {
    assert_eq!(plugin::call_native(test_native, &[Value::Num(1.0), Value::Vec3([1.0, 2.0, 3.0])]), Ok(Value::Num(7.0)));
    assert_eq!(plugin::call_native(test_native, &[Value::str("yankı")]), Ok(Value::str("yankı")));
    assert_eq!(plugin::call_native(test_native, &[Value::Bool(true)]), Err("unsupported argument".to_string()));
    assert!(plugin::call_native(test_native, &[Value::list(Vec::new())]).is_err());
    assert!(plugin::call_native(test_native, &[Value::str("a\0b")]).is_err());

    let mut e = ScriptEngine::new();
    let mut host = Mock::default();
    e.register_native("ornek.topla", Rc::new(|args: &[Value]| plugin::call_native(test_native, args)));
    assert_eq!(e.load("test.mns", "let r = ornek.topla(2, vec3(1, 1, 1))"), Ok(()));
    e.update(0.016, &mut host);
    assert_eq!(num(&e, "r"), 5.0);
}

#[test]
fn plugin_host_without_plugins() {
    let t = TempDir::new("plugins");
    t.write("not_a_plugin.dll", "garbage");
    let mut ph = plugin::PluginHost::new();
    assert_eq!(ph.load_dir(&t.path().join("missing")), 0);
    assert_eq!(ph.load_dir(t.path()), 0);
    assert!(ph.is_empty());
    ph.update(0.016);
    let mut e = ScriptEngine::new();
    ph.sync(&mut e);
    assert!(ph.take_events().is_empty());
    assert_eq!(ph.names().count(), 0);
}

#[test]
fn vfs_loading_output_and_value_accessors() {
    let t = TempDir::new("load");
    t.write(
        "assets/scripts/a.mns",
        "print(\"merhaba\", 1, vec3(1, 2, 3))\nlet car = game.spawn_vehicle(\"kamyon\", vec3(), 0)\nlet name = \"Kordon\"\nlet p = vec3(1, 2, 3)",
    );
    t.write("assets/scripts/broken.mns", "let = 1");
    t.write("assets/scripts/notes.txt", "ignored");
    let vfs = Vfs::new(vec![t.path().join("assets")]);
    let mut e = ScriptEngine::new();
    let mut host = Mock::default();
    assert_eq!(e.load_vfs_dir(&vfs, "scripts"), 1);
    assert_eq!(e.take_errors().len(), 1);
    e.update(0.016, &mut host);
    assert_eq!(e.take_output(), vec!["merhaba 1 (1, 2, 3)".to_string()]);
    assert_eq!(e.global("scripts/a.mns", "car").and_then(|v| v.as_handle()), Some(77));
    assert_eq!(e.global("scripts/a.mns", "name").as_ref().and_then(Value::as_str), Some("Kordon"));
    assert_eq!(e.global("scripts/a.mns", "p").and_then(|v| v.as_vec3()), Some([1.0, 2.0, 3.0]));

    assert_eq!(e.load("t.mns", "let n = 0\nfn tick() { while true { n += 1\n wait } }"), Ok(()));
    let id = e.start("t.mns", "tick", &[]).unwrap_or(0);
    e.update(0.016, &mut host);
    assert!(e.is_running(id));
    e.stop(id);
    assert!(!e.is_running(id));
    let n = e.global("t.mns", "n");
    e.update(0.016, &mut host);
    assert_eq!(e.global("t.mns", "n"), n);

    e.register_native("x.y", Rc::new(|_: &[Value]| Ok(Value::Nil)));
    assert!(e.unregister_native("x.y"));
    assert!(!e.unregister_native("x.y"));
}

#[derive(Default)]
struct WorldHost {
    pos: [f64; 3],
    money: Vec<f64>,
    notes: Vec<String>,
    unknown: Vec<String>,
}

impl ScriptHost for WorldHost {
    fn call(&mut self, name: &str, args: &[Value]) -> Result<Value, String> {
        match name {
            "game.hour" => Ok(Value::Num(23.0)),
            "game.player_pos" => Ok(Value::Vec3(self.pos)),
            "world.add_marker" => {
                self.pos = args.first().and_then(Value::as_vec3).unwrap_or(self.pos);
                Ok(Value::Handle(1))
            }
            "player.add_money" => {
                self.money.extend(args.first().and_then(Value::as_num));
                Ok(Value::Nil)
            }
            "ui.notify" | "ui.hint" => {
                self.notes.extend(args.first().map(Value::to_text));
                Ok(Value::Nil)
            }
            "world.remove_marker" | "game.despawn" => Ok(Value::Nil),
            "game.spawn_vehicle" => Ok(Value::Handle(5)),
            other => {
                self.unknown.push(other.to_string());
                Err(format!("unknown game function '{other}'"))
            }
        }
    }
}

#[test]
fn example_mods_run() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/examples/mods");
    let mm = ModManager::scan(&dir);
    assert_eq!(mm.mods.len(), 2);
    assert!(mm.warnings.is_empty(), "{:?}", mm.warnings);
    let mut e = ScriptEngine::new();
    let mut host = WorldHost { pos: [-8200.0, 2.0, 6400.0], ..WorldHost::default() };
    e.register_native("ornek.selam", Rc::new(|a: &[Value]| Ok(Value::str(&format!("Merhaba {}", a.first().map(Value::to_text).unwrap_or_default())))));
    e.register_native("ornek.mesafe_km", Rc::new(|_: &[Value]| Ok(Value::Num(12.345))));
    assert_eq!(e.load_mods(&mm), 2);
    assert!(e.take_errors().is_empty());
    e.fire_event("eklenti_hazir", &[Value::Num(1.0)]);
    for _ in 0..600 {
        e.update(1.0 / 60.0, &mut host);
    }
    let errors = e.take_errors();
    assert!(errors.is_empty(), "{errors:?}");
    assert!(host.unknown.is_empty(), "{:?}", host.unknown);
    assert_eq!(host.money, vec![375.0]);
    assert!(host.notes.iter().any(|n| n == "Merhaba yolcu"));
    assert!(host.notes.iter().any(|n| n.contains("12.3 km")));
    assert!(host.notes.iter().any(|n| n == "Kontrol 3/3 tamam."));
}

#[test]
fn real_plugin_dll() {
    let Ok(path) = std::env::var("MANIAN_TEST_PLUGIN") else {
        return;
    };
    let mut ph = plugin::PluginHost::new();
    assert_eq!(ph.load(Path::new(&path)), Ok(()));
    assert_eq!(ph.len(), 1);
    let mut e = ScriptEngine::new();
    let mut host = Mock::default();
    ph.sync(&mut e);
    assert_eq!(
        e.load("p.mns", "let s = ornek.selam(\"Ada\")\nlet km = ornek.mesafe_km(vec3(0, 0, 0), vec3(3000, 0, 4000))\nlet got = 0\non eklenti_hazir(v) { got = v }\nfn bad() { return ornek.mesafe_km(1) }"),
        Ok(())
    );
    e.update(0.016, &mut host);
    assert!(e.take_errors().is_empty());
    assert_eq!(e.global("p.mns", "s").map(|v| v.to_text()).as_deref(), Some("Merhaba Ada, liman seni bekliyor."));
    assert_eq!(e.global("p.mns", "km"), Some(Value::Num(5.0)));
    let failed = e.call("p.mns", "bad", &[], &mut host);
    assert!(failed.is_err_and(|err| err.message.starts_with("ornek.mesafe_km: iki vec3 bekleniyor")));
    for _ in 0..3 {
        ph.update(1.0);
        ph.sync(&mut e);
        e.update(0.016, &mut host);
    }
    assert_eq!(e.global("p.mns", "got"), Some(Value::Num(1.0)));
    drop(ph);
    let unloaded = e.call("p.mns", "bad", &[], &mut host);
    assert!(unloaded.is_err_and(|err| err.message.starts_with("ornek.mesafe_km: plugin is unloaded")));
}
