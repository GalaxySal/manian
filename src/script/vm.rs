use super::stdlib::{self, Builtin, MAX_LIST, MAX_STR};
use super::value::Value;
use super::{ScriptError, ScriptHost};
use crate::core::rng::Rng;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

const MAX_FRAMES: usize = 200;
const MAX_STACK: usize = 1 << 16;
pub const MAX_TASKS: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    Const(u32),
    Nil,
    True,
    False,
    Pop,
    PopN(u16),
    Dup,
    Dup2,
    GetLocal(u16),
    SetLocal(u16),
    NewCell(u16),
    GetCell(u16),
    SetCell(u16),
    GetUp(u16),
    SetUp(u16),
    GetGlobal(u32),
    SetGlobal(u32),
    Closure(u32),
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Neg,
    Not,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Jump(u32),
    JumpIfFalse(u32),
    AndJump(u32),
    OrJump(u32),
    Call(u8),
    Method(u32, u8),
    Native(u32, u8),
    Builtin(Builtin, u8),
    Spawn(u8),
    GetField(u32),
    SetField(u32),
    GetIndex,
    SetIndex,
    MakeList(u16),
    MakeMap(u16),
    Return,
    Wait,
    WaitFrame,
    RangePrep(u16),
    RangeNext(u16, u32),
    RangeInc(u16),
    IterPrep(u16),
    IterNext(u16, u8, u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Capture {
    Cell(u16),
    Up(u16),
}

pub struct Proto {
    pub name: Rc<str>,
    pub nparams: u8,
    pub ncells: u16,
    pub code: Vec<Op>,
    pub lines: Vec<u32>,
    pub consts: Vec<Value>,
    pub protos: Vec<Rc<Proto>>,
    pub captures: Vec<Capture>,
}

pub struct Module {
    pub name: Rc<str>,
    pub globals: RefCell<Vec<Value>>,
    pub names: Vec<Rc<str>>,
}

impl Module {
    pub fn global(&self, name: &str) -> Option<Value> {
        let i = self.names.iter().position(|n| &**n == name)?;
        self.globals.try_borrow().ok()?.get(i).cloned()
    }
    pub fn set_global(&self, name: &str, v: Value) -> bool {
        let Some(i) = self.names.iter().position(|n| &**n == name) else {
            return false;
        };
        let Ok(mut g) = self.globals.try_borrow_mut() else {
            return false;
        };
        g.get_mut(i).map(|slot| *slot = v).is_some()
    }
    pub fn clear(&self) {
        let old = self.globals.try_borrow_mut().map(|mut g| std::mem::take(&mut *g));
        drop(old);
    }
}

pub struct Closure {
    pub proto: Rc<Proto>,
    pub ups: Vec<Rc<RefCell<Value>>>,
    pub module: Rc<Module>,
}

pub type NativeFn = Rc<dyn Fn(&[Value]) -> Result<Value, String>>;

type CellSlot = Option<Rc<RefCell<Value>>>;

struct Frame {
    closure: Rc<Closure>,
    ip: usize,
    base: usize,
    cells: Vec<CellSlot>,
}

pub struct Task {
    pub id: u32,
    pub file: Rc<str>,
    pub alive: bool,
    pub sleep: f64,
    stack: Vec<Value>,
    frames: Vec<Frame>,
    since_wait: u64,
}

impl Task {
    pub fn new(id: u32, closure: Rc<Closure>, args: &[Value]) -> Result<Task, String> {
        let mut stack = Vec::with_capacity(16 + args.len());
        stack.push(Value::Func(closure.clone()));
        stack.extend_from_slice(args);
        let mut frames = Vec::with_capacity(4);
        let file = closure.module.name.clone();
        enter(&mut stack, &mut frames, closure, args.len())?;
        Ok(Task { id, file, alive: true, sleep: 0.0, stack, frames, since_wait: 0 })
    }
}

pub struct Ctx {
    pub rng: Rng,
    pub time: f64,
    pub next_id: u32,
    pub spawned: Vec<Task>,
    pub events: Vec<(Rc<str>, Vec<Value>)>,
    pub stops: Vec<u32>,
    pub live: HashSet<u32>,
    pub natives: HashMap<String, NativeFn>,
    pub output: Vec<String>,
    pub current: u32,
}

impl Ctx {
    pub fn new() -> Ctx {
        Ctx {
            rng: Rng::new(0x6d61_6e69_616e),
            time: 0.0,
            next_id: 1,
            spawned: Vec::new(),
            events: Vec::new(),
            stops: Vec::new(),
            live: HashSet::new(),
            natives: HashMap::new(),
            output: Vec::new(),
            current: 0,
        }
    }
    pub fn spawn(&mut self, closure: Rc<Closure>, args: &[Value]) -> Result<u32, String> {
        if self.live.len() >= MAX_TASKS {
            return Err(format!("too many running tasks (limit {MAX_TASKS})"));
        }
        let id = self.next_id;
        self.next_id = self.next_id.checked_add(1).unwrap_or(1).max(1);
        let task = Task::new(id, closure, args)?;
        self.live.insert(id);
        self.spawned.push(task);
        Ok(id)
    }
}

pub enum Outcome {
    Finished(Value),
    Suspended,
    Failed(ScriptError),
}

enum Flow {
    Frame,
    Done(Value),
    Suspend,
    Budget,
}

fn enter(stack: &mut Vec<Value>, frames: &mut Vec<Frame>, closure: Rc<Closure>, argc: usize) -> Result<(), String> {
    if frames.len() >= MAX_FRAMES {
        return Err("stack overflow (recursion too deep)".into());
    }
    let np = usize::from(closure.proto.nparams);
    if argc > np {
        return Err(format!("{} expects {np} argument(s) but got {argc}", closure.proto.name));
    }
    for _ in argc..np {
        stack.push(Value::Nil);
    }
    if stack.len() > MAX_STACK {
        return Err("stack overflow (too many values)".into());
    }
    let base = stack.len().saturating_sub(np);
    let cells = vec![None; usize::from(closure.proto.ncells)];
    frames.push(Frame { closure, ip: 0, base, cells });
    Ok(())
}

pub fn run(task: &mut Task, ctx: &mut Ctx, host: &mut dyn ScriptHost, budget: u32, runaway: u64) -> Outcome {
    ctx.current = task.id;
    let mut left = budget;
    loop {
        let Some(fr) = task.frames.last() else {
            return Outcome::Finished(task.stack.pop().unwrap_or_default());
        };
        let cl = fr.closure.clone();
        let base = fr.base;
        let mut ip = fr.ip;
        match exec(task, ctx, host, &cl, base, &mut ip, &mut left) {
            Ok(Flow::Frame) => {}
            Ok(Flow::Done(v)) => return Outcome::Finished(v),
            Ok(Flow::Suspend) => return Outcome::Suspended,
            Ok(Flow::Budget) => {
                task.since_wait = task.since_wait.saturating_add(u64::from(budget));
                if task.since_wait >= runaway {
                    let msg = format!("script ran {} instructions without 'wait' (endless loop?)", task.since_wait);
                    return Outcome::Failed(error_at(task, &cl, ip, msg));
                }
                return Outcome::Suspended;
            }
            Err(msg) => return Outcome::Failed(error_at(task, &cl, ip, msg)),
        }
    }
}

fn line_of(cl: &Closure, ip: usize) -> u32 {
    cl.proto.lines.get(ip.saturating_sub(1)).copied().unwrap_or(0)
}

fn error_at(task: &Task, cl: &Closure, ip: usize, msg: String) -> ScriptError {
    let mut message = msg;
    let callers: Vec<String> = task.frames.iter().rev().skip(1).take(4).map(|f| format!("{}:{}", f.closure.proto.name, line_of(&f.closure, f.ip))).collect();
    if !callers.is_empty() {
        message.push_str(&format!(" (in {}, called from {})", cl.proto.name, callers.join(" <- ")));
    } else if &*cl.proto.name != "<top level>" {
        message.push_str(&format!(" (in {})", cl.proto.name));
    }
    ScriptError { file: cl.module.name.to_string(), line: line_of(cl, ip), message }
}

fn const_str(proto: &Proto, k: u32) -> Result<Rc<str>, String> {
    match proto.consts.get(k as usize) {
        Some(Value::Str(s)) => Ok(s.clone()),
        _ => Err("internal error: bad constant".into()),
    }
}

fn num_at(stack: &[Value], i: usize) -> f64 {
    stack.get(i).and_then(Value::as_num).unwrap_or(0.0)
}

fn set_at(stack: &mut [Value], i: usize, v: Value) {
    if let Some(s) = stack.get_mut(i) {
        *s = v;
    }
}

fn exec(task: &mut Task, ctx: &mut Ctx, host: &mut dyn ScriptHost, cl: &Rc<Closure>, base: usize, ip: &mut usize, left: &mut u32) -> Result<Flow, String> {
    let Task { stack, frames, sleep, since_wait, id, .. } = task;
    let proto = &*cl.proto;
    let code = &proto.code;
    macro_rules! pop {
        () => {
            stack.pop().unwrap_or_default()
        };
    }
    macro_rules! save_ip {
        () => {
            if let Some(f) = frames.last_mut() {
                f.ip = *ip;
            }
        };
    }
    loop {
        if *left == 0 {
            save_ip!();
            return Ok(Flow::Budget);
        }
        *left -= 1;
        let Some(&op) = code.get(*ip) else {
            return Err("internal error: ran past the end of the code".into());
        };
        *ip += 1;
        match op {
            Op::Const(k) => stack.push(proto.consts.get(k as usize).cloned().unwrap_or_default()),
            Op::Nil => stack.push(Value::Nil),
            Op::True => stack.push(Value::Bool(true)),
            Op::False => stack.push(Value::Bool(false)),
            Op::Pop => {
                stack.pop();
            }
            Op::PopN(n) => stack.truncate(stack.len().saturating_sub(usize::from(n))),
            Op::Dup => {
                let v = stack.last().cloned().unwrap_or_default();
                stack.push(v);
            }
            Op::Dup2 => {
                let n = stack.len();
                let a = n.checked_sub(2).and_then(|i| stack.get(i)).cloned().unwrap_or_default();
                let b = stack.last().cloned().unwrap_or_default();
                stack.push(a);
                stack.push(b);
            }
            Op::GetLocal(s) => {
                let v = stack.get(base + usize::from(s)).cloned().unwrap_or_default();
                stack.push(v);
            }
            Op::SetLocal(s) => {
                let v = pop!();
                set_at(stack, base + usize::from(s), v);
            }
            Op::NewCell(c) => {
                if let Some(slot) = frames.last_mut().and_then(|f| f.cells.get_mut(usize::from(c))) {
                    *slot = Some(Rc::new(RefCell::new(Value::Nil)));
                }
            }
            Op::GetCell(c) => {
                let v = frames
                    .last()
                    .and_then(|f| f.cells.get(usize::from(c)))
                    .and_then(|o| o.as_ref())
                    .and_then(|rc| rc.try_borrow().ok().map(|v| v.clone()))
                    .unwrap_or_default();
                stack.push(v);
            }
            Op::SetCell(c) => {
                let v = pop!();
                if let Some(slot) = frames.last_mut().and_then(|f| f.cells.get_mut(usize::from(c))) {
                    match slot {
                        Some(rc) => {
                            if let Ok(mut b) = rc.try_borrow_mut() {
                                *b = v;
                            }
                        }
                        None => *slot = Some(Rc::new(RefCell::new(v))),
                    }
                }
            }
            Op::GetUp(u) => {
                let v = cl.ups.get(usize::from(u)).and_then(|rc| rc.try_borrow().ok().map(|v| v.clone())).unwrap_or_default();
                stack.push(v);
            }
            Op::SetUp(u) => {
                let v = pop!();
                if let Some(mut b) = cl.ups.get(usize::from(u)).and_then(|rc| rc.try_borrow_mut().ok()) {
                    *b = v;
                }
            }
            Op::GetGlobal(g) => {
                let v = cl.module.globals.try_borrow().ok().and_then(|gs| gs.get(g as usize).cloned()).unwrap_or_default();
                stack.push(v);
            }
            Op::SetGlobal(g) => {
                let v = pop!();
                if let Ok(mut gs) = cl.module.globals.try_borrow_mut()
                    && let Some(slot) = gs.get_mut(g as usize)
                {
                    *slot = v;
                }
            }
            Op::Closure(p) => {
                let Some(child) = proto.protos.get(p as usize) else {
                    return Err("internal error: bad function index".into());
                };
                let mut ups = Vec::with_capacity(child.captures.len());
                for cap in &child.captures {
                    let rc = match *cap {
                        Capture::Cell(c) => {
                            let slot = frames.last_mut().and_then(|f| f.cells.get_mut(usize::from(c)));
                            match slot {
                                Some(Some(rc)) => rc.clone(),
                                Some(s) => {
                                    let rc = Rc::new(RefCell::new(Value::Nil));
                                    *s = Some(rc.clone());
                                    rc
                                }
                                None => return Err("internal error: bad capture".into()),
                            }
                        }
                        Capture::Up(u) => cl.ups.get(usize::from(u)).cloned().ok_or("internal error: bad upvalue")?,
                    };
                    ups.push(rc);
                }
                stack.push(Value::Func(Rc::new(Closure { proto: child.clone(), ups, module: cl.module.clone() })));
            }
            Op::Add | Op::Sub | Op::Mul | Op::Div | Op::Mod => {
                let b = pop!();
                let a = pop!();
                stack.push(arith(op, a, b)?);
            }
            Op::Neg => {
                let v = match pop!() {
                    Value::Num(n) => Value::Num(-n),
                    Value::Vec3([x, y, z]) => Value::Vec3([-x, -y, -z]),
                    other => return Err(format!("cannot negate a {}", other.type_name())),
                };
                stack.push(v);
            }
            Op::Not => {
                let v = pop!();
                stack.push(Value::Bool(!v.truthy()));
            }
            Op::Eq | Op::Ne => {
                let b = pop!();
                let a = pop!();
                stack.push(Value::Bool((a == b) == (op == Op::Eq)));
            }
            Op::Lt | Op::Le | Op::Gt | Op::Ge => {
                let b = pop!();
                let a = pop!();
                stack.push(Value::Bool(compare(op, &a, &b)?));
            }
            Op::Jump(t) => *ip = t as usize,
            Op::JumpIfFalse(t) => {
                if !pop!().truthy() {
                    *ip = t as usize;
                }
            }
            Op::AndJump(t) => {
                if stack.last().is_some_and(|v| !v.truthy()) {
                    *ip = t as usize;
                } else {
                    stack.pop();
                }
            }
            Op::OrJump(t) => {
                if stack.last().is_some_and(Value::truthy) {
                    *ip = t as usize;
                } else {
                    stack.pop();
                }
            }
            Op::Call(argc) => {
                let argc = usize::from(argc);
                let at = stack.len().checked_sub(argc + 1).ok_or("internal error: stack underflow")?;
                match stack.get(at) {
                    Some(Value::Func(c)) => {
                        let c = c.clone();
                        save_ip!();
                        enter(stack, frames, c, argc)?;
                        return Ok(Flow::Frame);
                    }
                    Some(other) => return Err(format!("cannot call a {}", other.type_name())),
                    None => return Err("internal error: stack underflow".into()),
                }
            }
            Op::Method(k, argc) => {
                let name = const_str(proto, k)?;
                let argc = usize::from(argc);
                let at = stack.len().checked_sub(argc + 1).ok_or("internal error: stack underflow")?;
                let recv = stack.get(at).cloned().unwrap_or_default();
                if let Value::Map(m) = &recv {
                    let entry = m.try_borrow().ok().and_then(|m| m.entries.get(&name).cloned());
                    match entry {
                        Some(Value::Func(c)) => {
                            set_at(stack, at, Value::Func(c.clone()));
                            save_ip!();
                            enter(stack, frames, c, argc)?;
                            return Ok(Flow::Frame);
                        }
                        Some(other) => return Err(format!("field '{name}' is a {}, not a function", other.type_name())),
                        None => {}
                    }
                }
                let args = stack.get(at + 1..).unwrap_or(&[]);
                let res = stdlib::method(&recv, &name, args)?;
                stack.truncate(at);
                stack.push(res);
            }
            Op::Native(k, argc) => {
                let name = const_str(proto, k)?;
                let at = stack.len().checked_sub(usize::from(argc)).ok_or("internal error: stack underflow")?;
                let args = stack.get(at..).unwrap_or(&[]);
                let res = match ctx.natives.get(&*name).cloned() {
                    Some(f) => f(args),
                    None => host.call(&name, args),
                };
                let res = res.map_err(|e| format!("{name}: {e}"))?;
                stack.truncate(at);
                stack.push(res);
            }
            Op::Builtin(b, argc) => {
                let at = stack.len().checked_sub(usize::from(argc)).ok_or("internal error: stack underflow")?;
                let args = stack.get(at..).unwrap_or(&[]);
                let res = stdlib::builtin(b, args, ctx)?;
                stack.truncate(at);
                stack.push(res);
                if b == Builtin::Stop && ctx.stops.contains(id) {
                    return Ok(Flow::Done(Value::Nil));
                }
            }
            Op::Spawn(argc) => {
                let argc = usize::from(argc);
                let at = stack.len().checked_sub(argc + 1).ok_or("internal error: stack underflow")?;
                let Some(Value::Func(c)) = stack.get(at).cloned() else {
                    return Err("'start' needs a script function".into());
                };
                let tid = ctx.spawn(c, stack.get(at + 1..).unwrap_or(&[]))?;
                stack.truncate(at);
                stack.push(Value::Num(f64::from(tid)));
            }
            Op::GetField(k) => {
                let name = const_str(proto, k)?;
                let obj = pop!();
                stack.push(stdlib::get_field(&obj, &name)?);
            }
            Op::SetField(k) => {
                let name = const_str(proto, k)?;
                let v = pop!();
                let obj = pop!();
                stdlib::set_field(&obj, &name, v)?;
            }
            Op::GetIndex => {
                let key = pop!();
                let obj = pop!();
                stack.push(stdlib::get_index(&obj, &key)?);
            }
            Op::SetIndex => {
                let v = pop!();
                let key = pop!();
                let obj = pop!();
                stdlib::set_index(&obj, &key, v)?;
            }
            Op::MakeList(n) => {
                let at = stack.len().saturating_sub(usize::from(n));
                let items = stack.split_off(at);
                stack.push(Value::list(items));
            }
            Op::MakeMap(n) => {
                let at = stack.len().saturating_sub(usize::from(n) * 2);
                let mut it = stack.split_off(at).into_iter();
                let mut entries = Vec::with_capacity(usize::from(n));
                while let (Some(k), Some(v)) = (it.next(), it.next()) {
                    if let Value::Str(k) = k {
                        entries.push((k, v));
                    }
                }
                stack.push(Value::map(entries));
            }
            Op::Return => {
                let v = pop!();
                let Some(fr) = frames.pop() else {
                    return Ok(Flow::Done(v));
                };
                stack.truncate(fr.base.saturating_sub(1));
                if frames.is_empty() {
                    return Ok(Flow::Done(v));
                }
                stack.push(v);
                return Ok(Flow::Frame);
            }
            Op::Wait => {
                let secs = match pop!() {
                    Value::Num(n) if !n.is_nan() => n.max(0.0),
                    other => return Err(format!("wait needs a number of seconds, got {}", other.type_name())),
                };
                *sleep = sleep.clamp(-0.25, 0.0) + secs;
                *since_wait = 0;
                save_ip!();
                return Ok(Flow::Suspend);
            }
            Op::WaitFrame => {
                *sleep = 0.0;
                *since_wait = 0;
                save_ip!();
                return Ok(Flow::Suspend);
            }
            Op::RangePrep(b) => {
                let i = base + usize::from(b);
                let nums = [stack.get(i), stack.get(i + 1), stack.get(i + 2)];
                for v in nums {
                    match v {
                        Some(Value::Num(n)) if !n.is_nan() => {}
                        Some(other) => return Err(format!("range bounds and step must be numbers, got {}", other.type_name())),
                        None => return Err("internal error: range slots".into()),
                    }
                }
                if num_at(stack, i + 2) == 0.0 {
                    return Err("range step cannot be 0".into());
                }
            }
            Op::RangeNext(b, exit) => {
                let i = base + usize::from(b);
                let (c, end, step) = (num_at(stack, i), num_at(stack, i + 1), num_at(stack, i + 2));
                if (step > 0.0 && c < end) || (step < 0.0 && c > end) {
                    stack.push(Value::Num(c));
                } else {
                    *ip = exit as usize;
                }
            }
            Op::RangeInc(b) => {
                let i = base + usize::from(b);
                let next = num_at(stack, i) + num_at(stack, i + 2);
                set_at(stack, i, Value::Num(next));
            }
            Op::IterPrep(b) => {
                let i = base + usize::from(b);
                let keys = match stack.get(i) {
                    Some(Value::List(_)) => Value::Nil,
                    Some(Value::Map(m)) => {
                        let ks = m.try_borrow().map(|m| m.entries.keys().map(|k| Value::Str(k.clone())).collect()).unwrap_or_default();
                        Value::list(ks)
                    }
                    Some(Value::Str(s)) => {
                        let chars = s.chars().map(|c| Value::Str(Rc::from(c.to_string()))).collect();
                        set_at(stack, i, Value::list(chars));
                        Value::Nil
                    }
                    Some(other) => return Err(format!("cannot loop over a {}", other.type_name())),
                    None => return Err("internal error: iterator slot".into()),
                };
                stack.push(keys);
                stack.push(Value::Num(0.0));
                stack.push(Value::Nil);
                stack.push(Value::Nil);
            }
            Op::IterNext(b, nvars, exit) => {
                let i = base + usize::from(b);
                let idx = num_at(stack, i + 2) as usize;
                let pair = match (stack.get(i), stack.get(i + 1)) {
                    (Some(Value::Map(m)), Some(Value::List(keys))) => {
                        let key = keys.try_borrow().ok().and_then(|k| k.items.get(idx).cloned());
                        key.map(|k| {
                            let v = match (&k, nvars) {
                                (Value::Str(s), 2) => m.try_borrow().ok().and_then(|m| m.entries.get(s).cloned()).unwrap_or_default(),
                                _ => Value::Nil,
                            };
                            (k, v)
                        })
                    }
                    (Some(Value::List(l)), _) => {
                        let item = l.try_borrow().ok().and_then(|l| l.items.get(idx).cloned());
                        item.map(|it| if nvars == 2 { (Value::Num(idx as f64), it) } else { (it, Value::Nil) })
                    }
                    _ => None,
                };
                match pair {
                    Some((a, v)) => {
                        set_at(stack, i + 3, a);
                        set_at(stack, i + 4, v);
                        set_at(stack, i + 2, Value::Num((idx + 1) as f64));
                    }
                    None => *ip = exit as usize,
                }
            }
        }
    }
}

pub fn arith(op: Op, a: Value, b: Value) -> Result<Value, String> {
    if let (Value::Num(x), Value::Num(y)) = (&a, &b) {
        let (x, y) = (*x, *y);
        return Ok(Value::Num(match op {
            Op::Add => x + y,
            Op::Sub => x - y,
            Op::Mul => x * y,
            Op::Div if y == 0.0 => return Err("division by zero".into()),
            Op::Div => x / y,
            Op::Mod if y == 0.0 => return Err("modulo by zero".into()),
            Op::Mod => x - y * (x / y).floor(),
            _ => return Err("internal error: bad arithmetic op".into()),
        }));
    }
    match (op, &a, &b) {
        (Op::Add, Value::Str(_), _) | (Op::Add, _, Value::Str(_)) => {
            let (l, r) = (a.to_text(), b.to_text());
            if l.len() + r.len() > MAX_STR {
                return Err("string too long".into());
            }
            Ok(Value::Str(Rc::from(l + &r)))
        }
        (_, Value::Vec3(p), Value::Vec3(q)) => {
            let f = |x: f64, y: f64| match op {
                Op::Add => Some(x + y),
                Op::Sub => Some(x - y),
                Op::Mul => Some(x * y),
                Op::Div if y != 0.0 => Some(x / y),
                _ => None,
            };
            match (f(p[0], q[0]), f(p[1], q[1]), f(p[2], q[2])) {
                (Some(x), Some(y), Some(z)) => Ok(Value::Vec3([x, y, z])),
                _ => Err(format!("invalid vec3 arithmetic ({})", op_name(op))),
            }
        }
        (Op::Mul, Value::Vec3(v), Value::Num(s)) | (Op::Mul, Value::Num(s), Value::Vec3(v)) => Ok(Value::Vec3([v[0] * s, v[1] * s, v[2] * s])),
        (Op::Div, Value::Vec3(v), Value::Num(s)) => {
            if *s == 0.0 {
                return Err("division by zero".into());
            }
            Ok(Value::Vec3([v[0] / s, v[1] / s, v[2] / s]))
        }
        (Op::Add, Value::List(x), Value::List(y)) => {
            let mut items = x.try_borrow().map(|l| l.items.clone()).unwrap_or_default();
            let more = y.try_borrow().map(|l| l.items.clone()).unwrap_or_default();
            if items.len() + more.len() > MAX_LIST {
                return Err("list too long".into());
            }
            items.extend(more);
            Ok(Value::list(items))
        }
        _ => Err(format!("cannot apply '{}' to {} and {}", op_name(op), a.type_name(), b.type_name())),
    }
}

fn op_name(op: Op) -> &'static str {
    match op {
        Op::Add => "+",
        Op::Sub => "-",
        Op::Mul => "*",
        Op::Div => "/",
        Op::Mod => "%",
        Op::Lt => "<",
        Op::Le => "<=",
        Op::Gt => ">",
        Op::Ge => ">=",
        _ => "?",
    }
}

fn compare(op: Op, a: &Value, b: &Value) -> Result<bool, String> {
    let ord = match (a, b) {
        (Value::Num(x), Value::Num(y)) => x.partial_cmp(y),
        (Value::Str(x), Value::Str(y)) => Some(x.cmp(y)),
        _ => return Err(format!("cannot compare {} with {} using '{}'", a.type_name(), b.type_name(), op_name(op))),
    };
    let Some(o) = ord else {
        return Ok(false);
    };
    Ok(match op {
        Op::Lt => o.is_lt(),
        Op::Le => o.is_le(),
        Op::Gt => o.is_gt(),
        Op::Ge => o.is_ge(),
        _ => false,
    })
}
