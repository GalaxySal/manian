//! Small scripting language for missions and mods: source to bytecode to a resumable machine.
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq, Default)]
pub enum Val {
    #[default]
    Nil,
    Num(f32),
    Str(Rc<str>),
}
impl Val {
    pub fn num(&self) -> f32 {
        if let Self::Num(n) = self { *n } else { 0.0 }
    }
    pub fn text(&self) -> String {
        match self {
            Self::Nil => String::new(),
            Self::Num(n) => n.to_string(),
            Self::Str(s) => s.to_string(),
        }
    }
    fn truth(&self) -> bool {
        !matches!(self, Self::Nil) && *self != Self::Num(0.0)
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Op {
    Const(usize),
    Load(usize),
    Store(usize),
    Global(usize),
    SetGlobal(usize),
    Pop,
    Math(u8),
    Not,
    Neg,
    Jump(usize),
    Unless(usize),
    Call(usize, usize),
    Host(usize, usize),
    Return,
}
#[derive(Debug, Default)]
struct Func {
    args: usize,
    slots: usize,
    code: Vec<Op>,
}
#[derive(Debug, Default)]
pub struct Program {
    consts: Vec<Val>,
    funcs: Vec<Func>,
    names: HashMap<String, usize>,
    /// Host names with the line of their first call.
    hosts: Vec<(String, u32)>,
    globals: HashMap<String, usize>,
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Word(String),
    Num(f32),
    Str(String),
    Sign(char, bool),
    End,
}
fn lex(src: &str) -> Result<Vec<(Tok, u32)>, String> {
    let mut out = Vec::new();
    let mut it = src.chars().peekable();
    let mut line = 1;
    while let Some(c) = it.next() {
        let tok = match c {
            '\n' => {
                line += 1;
                continue;
            }
            c if c.is_whitespace() => continue,
            '#' => {
                while it.peek().is_some_and(|c| *c != '\n') {
                    it.next();
                }
                continue;
            }
            '"' => {
                let mut s = String::new();
                loop {
                    match it.next() {
                        Some('"') => break,
                        Some(c) => s.push(c),
                        None => return Err(format!("line {line}: open string")),
                    }
                }
                Tok::Str(s)
            }
            c if c.is_ascii_digit() => {
                let mut s = c.to_string();
                while let Some(d) = it.next_if(|c| c.is_ascii_digit() || *c == '.') {
                    s.push(d);
                }
                Tok::Num(s.parse().map_err(|_| format!("line {line}: bad number {s}"))?)
            }
            c if c.is_alphabetic() || c == '_' => {
                let mut s = c.to_string();
                while let Some(d) = it.next_if(|c| c.is_alphanumeric() || *c == '_') {
                    s.push(d);
                }
                Tok::Word(s)
            }
            c => {
                let twin = matches!(c, '=' | '!' | '<' | '>') && it.next_if_eq(&'=').is_some();
                Tok::Sign(c, twin)
            }
        };
        out.push((tok, line));
    }
    out.push((Tok::End, line));
    Ok(out)
}

struct Compiler {
    toks: Vec<(Tok, u32)>,
    at: usize,
    p: Program,
    locals: Vec<String>,
    code: Vec<Op>,
    slots: usize,
    main: bool,
    calls: Vec<(usize, String, u32)>,
}
type Res<T> = Result<T, String>;
impl Compiler {
    fn peek(&self) -> &Tok {
        self.toks.get(self.at).map_or(&Tok::End, |t| &t.0)
    }
    fn next(&mut self) -> Tok {
        let t = self.peek().clone();
        self.at += 1;
        t
    }
    fn err<T>(&self, what: &str) -> Res<T> {
        let (t, l) = self.toks.get(self.at).cloned().unwrap_or((Tok::End, 0));
        Err(format!("line {l}: expected {what}, found {t:?}"))
    }
    fn eat(&mut self, c: char) -> bool {
        let yes = *self.peek() == Tok::Sign(c, false);
        self.at += usize::from(yes);
        yes
    }
    fn need(&mut self, c: char) -> Res<()> {
        if self.eat(c) { Ok(()) } else { self.err(&format!("'{c}'")) }
    }
    fn word(&mut self) -> Res<String> {
        match self.next() {
            Tok::Word(w) => Ok(w),
            _ => {
                self.at -= 1;
                self.err("a name")
            }
        }
    }
    fn is(&mut self, w: &str) -> bool {
        let yes = matches!(self.peek(), Tok::Word(x) if x == w);
        self.at += usize::from(yes);
        yes
    }
    fn block(&mut self) -> Res<()> {
        self.need('{')?;
        let depth = self.locals.len();
        while !self.eat('}') {
            if *self.peek() == Tok::End {
                return self.err("'}'");
            }
            self.statement()?;
        }
        self.locals.truncate(depth);
        Ok(())
    }
    fn patch(&mut self, at: usize) {
        let end = self.code.len();
        if let Some(o) = self.code.get_mut(at) {
            *o = match o {
                Op::Unless(_) => Op::Unless(end),
                _ => Op::Jump(end),
            };
        }
    }
    fn global(&mut self, name: &str) -> usize {
        let n = self.p.globals.len();
        *self.p.globals.entry(name.to_string()).or_insert(n)
    }
    fn store(&mut self, name: &str) {
        match self.locals.iter().rposition(|l| l == name) {
            Some(i) => self.code.push(Op::Store(i)),
            None => {
                let g = self.global(name);
                self.code.push(Op::SetGlobal(g));
            }
        }
    }
    fn statement(&mut self) -> Res<()> {
        if self.is("fn") {
            let name = self.word()?;
            self.need('(')?;
            let mut args = Vec::new();
            while !self.eat(')') {
                args.push(self.word()?);
                self.eat(',');
            }
            let code = std::mem::take(&mut self.code);
            let locals = std::mem::replace(&mut self.locals, args.clone());
            let slots = std::mem::replace(&mut self.slots, args.len());
            let main = std::mem::replace(&mut self.main, false);
            let index = self.p.funcs.len();
            self.p.funcs.push(Func::default());
            self.p.names.insert(name, index);
            let calls = std::mem::take(&mut self.calls);
            self.block()?;
            self.link(index, args.len());
            self.calls = calls;
            self.code = code;
            self.locals = locals;
            self.slots = slots;
            self.main = main;
        } else if self.is("let") {
            let name = self.word()?;
            self.need('=')?;
            self.expr(0)?;
            if self.main && self.locals.is_empty() {
                let g = self.global(&name);
                self.code.push(Op::SetGlobal(g));
            } else {
                self.locals.push(name);
                self.slots = self.slots.max(self.locals.len());
                self.code.push(Op::Store(self.locals.len() - 1));
            }
        } else if self.is("if") {
            self.expr(0)?;
            let skip = self.code.len();
            self.code.push(Op::Unless(0));
            self.block()?;
            if self.is("else") {
                let end = self.code.len();
                self.code.push(Op::Jump(0));
                self.patch(skip);
                if matches!(self.peek(), Tok::Word(w) if w == "if") {
                    self.statement()?
                } else {
                    self.block()?
                }
                self.patch(end);
            } else {
                self.patch(skip);
            }
        } else if self.is("while") {
            let top = self.code.len();
            self.expr(0)?;
            let skip = self.code.len();
            self.code.push(Op::Unless(0));
            self.block()?;
            self.code.push(Op::Jump(top));
            self.patch(skip);
        } else if self.is("return") {
            if *self.peek() == Tok::Sign('}', false) {
                self.constant(Val::Nil);
            } else {
                self.expr(0)?;
            }
            self.code.push(Op::Return);
        } else {
            let assign = matches!((self.peek(), self.toks.get(self.at + 1)), (Tok::Word(_), Some((Tok::Sign('=', false), _))));
            if assign {
                let name = self.word()?;
                self.at += 1;
                self.expr(0)?;
                self.store(&name);
            } else {
                self.expr(0)?;
                self.code.push(Op::Pop);
            }
        }
        Ok(())
    }
    fn constant(&mut self, v: Val) {
        let i = self.p.consts.iter().position(|c| *c == v).unwrap_or_else(|| {
            self.p.consts.push(v);
            self.p.consts.len() - 1
        });
        self.code.push(Op::Const(i));
    }
    fn expr(&mut self, min: u8) -> Res<()> {
        match self.next() {
            Tok::Num(n) => self.constant(Val::Num(n)),
            Tok::Str(s) => self.constant(Val::Str(s.into())),
            Tok::Sign('(', _) => {
                self.expr(0)?;
                self.need(')')?;
            }
            Tok::Sign('-', _) => {
                self.expr(9)?;
                self.code.push(Op::Neg);
            }
            Tok::Sign('!', false) => {
                self.expr(9)?;
                self.code.push(Op::Not);
            }
            Tok::Word(w) => {
                let line = self.toks.get(self.at - 1).map_or(0, |t| t.1);
                if self.eat('(') {
                    let mut n = 0;
                    while !self.eat(')') {
                        self.expr(0)?;
                        n += 1;
                        if !self.eat(',') && *self.peek() != Tok::Sign(')', false) {
                            return self.err("',' or ')'");
                        }
                    }
                    self.calls.push((self.code.len(), w, line));
                    self.code.push(Op::Call(0, n));
                } else if let Some(i) = self.locals.iter().rposition(|l| *l == w) {
                    self.code.push(Op::Load(i));
                } else {
                    let g = self.global(&w);
                    self.code.push(Op::Global(g));
                }
            }
            _ => {
                self.at -= 1;
                return self.err("a value");
            }
        }
        loop {
            let (op, power) = match self.peek() {
                Tok::Sign('=', true) => (0, 3),
                Tok::Sign('!', true) => (1, 3),
                Tok::Sign('<', false) => (2, 4),
                Tok::Sign('>', false) => (3, 4),
                Tok::Sign('<', true) => (4, 4),
                Tok::Sign('>', true) => (5, 4),
                Tok::Sign('+', _) => (6, 5),
                Tok::Sign('-', _) => (7, 5),
                Tok::Sign('*', _) => (8, 6),
                Tok::Sign('/', _) => (9, 6),
                Tok::Sign('%', _) => (10, 6),
                Tok::Word(w) if w == "and" => (11, 2),
                Tok::Word(w) if w == "or" => (12, 1),
                _ => return Ok(()),
            };
            if power <= min {
                return Ok(());
            }
            self.at += 1;
            self.expr(power)?;
            self.code.push(Op::Math(op));
        }
    }
    fn link(&mut self, index: usize, args: usize) {
        self.constant(Val::Nil);
        self.code.push(Op::Return);
        let code = std::mem::take(&mut self.code);
        let f = Func { args, slots: self.slots, code };
        if let Some(s) = self.p.funcs.get_mut(index) {
            *s = f;
        }
        for (at, name, line) in std::mem::take(&mut self.calls) {
            self.pending(index, at, name, line);
        }
    }
    fn pending(&mut self, index: usize, at: usize, name: String, line: u32) {
        let host = self.p.hosts.iter().position(|h| h.0 == name).unwrap_or_else(|| {
            self.p.hosts.push((name, line));
            self.p.hosts.len() - 1
        });
        if let Some(o) = self.p.funcs.get_mut(index).and_then(|f| f.code.get_mut(at))
            && let Op::Call(_, n) = *o
        {
            *o = Op::Host(host, n);
        }
    }
}

pub fn compile(src: &str, known: &[&str]) -> Res<Program> {
    let mut c = Compiler { toks: lex(src)?, at: 0, p: Program::default(), locals: Vec::new(), code: Vec::new(), slots: 0, main: true, calls: Vec::new() };
    c.p.funcs.push(Func::default());
    while *c.peek() != Tok::End {
        c.statement()?;
    }
    c.link(0, 0);
    let mut p = c.p;
    for f in &mut p.funcs {
        for o in &mut f.code {
            if let Op::Host(h, n) = *o {
                let (name, line) = p.hosts.get(h).cloned().unwrap_or_default();
                if let Some(i) = p.names.get(&name) {
                    *o = Op::Call(*i, n);
                } else if !known.contains(&name.as_str()) {
                    return Err(format!("line {line}: unknown function {name}"));
                }
            }
        }
    }
    Ok(p)
}

/// What a host function answers: a value, or "ask again next frame".
pub enum Reply {
    Done(Val),
    Wait,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Running,
    Finished,
}
pub struct Machine {
    pub program: Rc<Program>,
    stack: Vec<Val>,
    frames: Vec<(usize, usize, usize)>,
    globals: Vec<Val>,
}
impl Machine {
    pub fn new(program: Rc<Program>, entry: Option<&str>) -> Option<Self> {
        let f = match entry {
            Some(n) => *program.names.get(n)?,
            None => 0,
        };
        let slots = program.funcs.get(f)?.slots;
        let globals = vec![Val::Nil; program.globals.len()];
        Some(Self { program, stack: vec![Val::Nil; slots], frames: vec![(f, 0, 0)], globals })
    }
    pub fn share(&mut self, from: &Machine) {
        self.globals.clone_from(&from.globals);
    }
    pub fn run(&mut self, host: &mut dyn FnMut(&str, &[Val]) -> Reply) -> State {
        let program = self.program.clone();
        for _ in 0..20000 {
            let Some((f, pc, base)) = self.frames.last_mut() else { return State::Finished };
            let base = *base;
            let Some(op) = program.funcs.get(*f).and_then(|x| x.code.get(*pc)).copied() else {
                self.frames.pop();
                continue;
            };
            *pc += 1;
            match op {
                Op::Const(i) => self.stack.push(program.consts.get(i).cloned().unwrap_or_default()),
                Op::Load(i) => self.stack.push(self.stack.get(base + i).cloned().unwrap_or_default()),
                Op::Store(i) => {
                    let v = self.stack.pop().unwrap_or_default();
                    if let Some(s) = self.stack.get_mut(base + i) {
                        *s = v;
                    }
                }
                Op::Global(i) => self.stack.push(self.globals.get(i).cloned().unwrap_or_default()),
                Op::SetGlobal(i) => {
                    let v = self.stack.pop().unwrap_or_default();
                    if let Some(s) = self.globals.get_mut(i) {
                        *s = v;
                    }
                }
                Op::Pop => {
                    self.stack.pop();
                }
                Op::Not => {
                    let v = self.stack.pop().unwrap_or_default();
                    self.stack.push(Val::Num(f32::from(!v.truth())));
                }
                Op::Neg => {
                    let v = self.stack.pop().unwrap_or_default();
                    self.stack.push(Val::Num(-v.num()));
                }
                Op::Math(k) => {
                    let b = self.stack.pop().unwrap_or_default();
                    let a = self.stack.pop().unwrap_or_default();
                    let (x, y) = (a.num(), b.num());
                    let flag = |c: bool| Val::Num(f32::from(c));
                    self.stack.push(match k {
                        0 => flag(a == b),
                        1 => flag(a != b),
                        2 => flag(x < y),
                        3 => flag(x > y),
                        4 => flag(x <= y),
                        5 => flag(x >= y),
                        6 if matches!((&a, &b), (Val::Str(_), _) | (_, Val::Str(_))) => Val::Str((a.text() + &b.text()).into()),
                        6 => Val::Num(x + y),
                        7 => Val::Num(x - y),
                        8 => Val::Num(x * y),
                        9 => Val::Num(if y == 0.0 { 0.0 } else { x / y }),
                        10 => Val::Num(if y == 0.0 { 0.0 } else { x.rem_euclid(y) }),
                        11 => flag(a.truth() && b.truth()),
                        _ => flag(a.truth() || b.truth()),
                    });
                }
                Op::Jump(t) => *pc = t,
                Op::Unless(t) => {
                    if !self.stack.pop().unwrap_or_default().truth() {
                        *pc = t;
                    }
                }
                Op::Call(i, n) => {
                    let Some(x) = program.funcs.get(i) else { continue };
                    if self.frames.len() > 64 {
                        return State::Finished;
                    }
                    let start = self.stack.len().saturating_sub(n);
                    self.stack.truncate(start + x.args.min(n));
                    self.stack.resize(start + x.slots.max(x.args), Val::Nil);
                    self.frames.push((i, 0, start));
                }
                Op::Host(i, n) => {
                    let start = self.stack.len().saturating_sub(n);
                    let name = program.hosts.get(i).map_or("", |h| h.0.as_str());
                    match host(name, self.stack.get(start..).unwrap_or_default()) {
                        Reply::Done(v) => {
                            self.stack.truncate(start);
                            self.stack.push(v);
                        }
                        Reply::Wait => {
                            if let Some(f) = self.frames.last_mut() {
                                f.1 -= 1;
                            }
                            return State::Running;
                        }
                    }
                }
                Op::Return => {
                    let v = self.stack.pop().unwrap_or_default();
                    self.stack.truncate(base);
                    self.frames.pop();
                    if self.frames.is_empty() {
                        return State::Finished;
                    }
                    self.stack.push(v);
                }
            }
        }
        State::Running
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn trace(src: &str) -> Result<Vec<String>, String> {
        let p = Rc::new(compile(src, &["out", "pause"])?);
        let mut m = Machine::new(p, None).ok_or("no entry")?;
        let (mut log, mut waits) = (Vec::new(), 0);
        for _ in 0..50 {
            let s = m.run(&mut |n, a| {
                if n == "pause" {
                    waits += 1;
                    return if waits % 3 == 0 { Reply::Done(Val::Num(7.0)) } else { Reply::Wait };
                }
                log.push(a.iter().map(Val::text).collect::<Vec<_>>().join(" "));
                Reply::Done(Val::Nil)
            });
            if s == State::Finished {
                return Ok(log);
            }
        }
        Err("did not finish".into())
    }
    #[test]
    fn arithmetic_and_flow() {
        assert_eq!(
            trace("let i = 0 while i < 3 { out(i * 2 + 1) i = i + 1 } if i == 3 and !(i > 5) { out(\"ok \" + i) } else { out(0) }"),
            Ok(vec!["1".into(), "3".into(), "5".into(), "ok 3".into()])
        );
    }
    #[test]
    fn functions_recurse_and_wait() {
        assert_eq!(trace("fn f(n) { if n < 2 { return 1 } return n * f(n - 1) } out(f(5)) let x = pause() out(x, -x)"), Ok(vec!["120".into(), "7 -7".into()]));
    }
    #[test]
    fn functions_see_top_level_globals() {
        let p = Rc::new(compile("global = 7 fn f() { out(global) }", &["out"]).unwrap_or_default());
        let mut top = Machine::new(p.clone(), None).unwrap_or_else(|| Machine { program: p.clone(), stack: vec![], frames: vec![], globals: vec![] });
        top.run(&mut |_, _| Reply::Done(Val::Nil));
        let mut seen = String::new();
        if let Some(mut m) = Machine::new(p, Some("f")) {
            m.share(&top);
            m.run(&mut |_, a| {
                seen = a.first().map(Val::text).unwrap_or_default();
                Reply::Done(Val::Nil)
            });
        }
        assert_eq!(seen, "7");
    }
    #[test]
    fn errors_are_reported() {
        assert!(trace("out(1").is_err());
        assert_eq!(trace("out(1)\nnothing(1)"), Err("line 2: unknown function nothing".into()));
        assert!(trace("if 1 { out(1)").is_err());
    }
}
