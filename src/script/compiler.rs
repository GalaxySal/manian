use super::ast::{BinOp, Expr, ExprKind, FuncDef, Param, Stmt, StmtKind, UnOp};
use super::lexer::lex;
use super::parser::parse;
use super::stdlib::{Builtin, constant};
use super::value::Value;
use super::vm::{Capture, Op, Proto};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub type CompileError = (u32, String);
type CResult<T> = Result<T, CompileError>;

const MAX_SLOTS: u16 = 240;
const MAX_CELLS: u16 = 4096;
const MAX_UPS: usize = 255;

pub struct Unit {
    pub chunk: Rc<Proto>,
    pub globals: Vec<Rc<str>>,
    pub hoisted: Vec<(u32, Rc<Proto>)>,
    pub handlers: Vec<(Rc<str>, Rc<Proto>)>,
}

pub fn compile(source: &str) -> CResult<Unit> {
    let toks = lex(source)?;
    let program = parse(&toks)?;
    let mut captured = vec![false; program.decl_count as usize];
    let mut an = Analyzer { scopes: Vec::new(), decl_fn: vec![0; program.decl_count as usize], fn_depth: 0, captured: &mut captured };
    an.block(&program.body, true);

    let mut globals: Vec<Rc<str>> = Vec::new();
    let mut global_ix: HashMap<Rc<str>, u32> = HashMap::new();
    let mut fn_names: HashSet<&str> = HashSet::new();
    for s in &program.body {
        let name = match &s.kind {
            StmtKind::Let(p, _) => &p.name,
            StmtKind::Fn(p, _) => {
                if !fn_names.insert(&p.name) {
                    return Err((s.line, format!("function '{}' is defined more than once", p.name)));
                }
                &p.name
            }
            _ => continue,
        };
        if !global_ix.contains_key(name) {
            global_ix.insert(name.clone(), globals.len() as u32);
            globals.push(name.clone());
        }
    }

    let mut c = Compiler { fns: Vec::new(), globals: global_ix, captured: &captured, hoisted: Vec::new(), handlers: Vec::new() };
    c.fns.push(FnState::new(Rc::from("<top level>"), 0));
    for s in &program.body {
        c.stmt(s, true)?;
    }
    c.emit(Op::Nil, 0);
    c.emit(Op::Return, 0);
    let chunk = c.finish_fn()?;
    Ok(Unit { chunk, globals, hoisted: c.hoisted, handlers: c.handlers })
}

struct Analyzer<'a> {
    scopes: Vec<Vec<(Rc<str>, u32)>>,
    decl_fn: Vec<u32>,
    fn_depth: u32,
    captured: &'a mut Vec<bool>,
}

impl Analyzer<'_> {
    fn declare(&mut self, p: &Param) {
        if let Some(d) = self.decl_fn.get_mut(p.id as usize) {
            *d = self.fn_depth;
        }
        if let Some(scope) = self.scopes.last_mut() {
            scope.push((p.name.clone(), p.id));
        }
    }
    fn use_name(&mut self, name: &str) {
        for scope in self.scopes.iter().rev() {
            if let Some((_, id)) = scope.iter().rev().find(|(n, _)| &**n == name) {
                let depth = self.decl_fn.get(*id as usize).copied().unwrap_or(0);
                if depth < self.fn_depth
                    && let Some(c) = self.captured.get_mut(*id as usize)
                {
                    *c = true;
                }
                return;
            }
        }
    }
    fn block(&mut self, stmts: &[Stmt], top: bool) {
        if !top {
            self.scopes.push(Vec::new());
        }
        for s in stmts {
            self.stmt(s, top);
        }
        if !top {
            self.scopes.pop();
        }
    }
    fn func(&mut self, f: &FuncDef) {
        self.fn_depth += 1;
        self.scopes.push(Vec::new());
        for p in &f.params {
            self.declare(p);
        }
        for s in &f.body {
            self.stmt(s, false);
        }
        self.scopes.pop();
        self.fn_depth -= 1;
    }
    fn stmt(&mut self, s: &Stmt, top: bool) {
        match &s.kind {
            StmtKind::Let(p, init) => {
                if let Some(e) = init {
                    self.expr(e);
                }
                if !top {
                    self.declare(p);
                }
            }
            StmtKind::Fn(p, f) => {
                if !top {
                    self.declare(p);
                }
                self.func(f);
            }
            StmtKind::On(_, f) => self.func(f),
            StmtKind::If(arms, other) => {
                for (c, b) in arms {
                    self.expr(c);
                    self.block(b, false);
                }
                if let Some(b) = other {
                    self.block(b, false);
                }
            }
            StmtKind::While(c, b) => {
                self.expr(c);
                self.block(b, false);
            }
            StmtKind::ForRange { var, start, end, step, body } => {
                self.expr(start);
                self.expr(end);
                if let Some(e) = step {
                    self.expr(e);
                }
                self.scopes.push(Vec::new());
                self.declare(var);
                self.block(body, false);
                self.scopes.pop();
            }
            StmtKind::ForIn { first, second, iter, body } => {
                self.expr(iter);
                self.scopes.push(Vec::new());
                self.declare(first);
                if let Some(p) = second {
                    self.declare(p);
                }
                self.block(body, false);
                self.scopes.pop();
            }
            StmtKind::Break | StmtKind::Continue => {}
            StmtKind::Return(e) | StmtKind::Wait(e) => {
                if let Some(e) = e {
                    self.expr(e);
                }
            }
            StmtKind::WaitUntil(e) | StmtKind::Expr(e) => self.expr(e),
            StmtKind::Assign(t, _, v) => {
                self.expr(t);
                self.expr(v);
            }
            StmtKind::Block(b) => self.block(b, false),
        }
    }
    fn expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Nil | ExprKind::Bool(_) | ExprKind::Num(_) | ExprKind::Str(_) => {}
            ExprKind::Name(n) => self.use_name(n),
            ExprKind::List(items) => items.iter().for_each(|i| self.expr(i)),
            ExprKind::Map(entries) => entries.iter().for_each(|(_, v)| self.expr(v)),
            ExprKind::Func(f) => self.func(f),
            ExprKind::Unary(_, a) | ExprKind::Field(a, _) => self.expr(a),
            ExprKind::Binary(_, a, b) | ExprKind::And(a, b) | ExprKind::Or(a, b) | ExprKind::Index(a, b) => {
                self.expr(a);
                self.expr(b);
            }
            ExprKind::Call(f, args) | ExprKind::Start(f, args) => {
                self.expr(f);
                args.iter().for_each(|a| self.expr(a));
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Store {
    Slot(u16),
    Cell(u16),
}

enum Var {
    Local(Store),
    Up(u16),
    Global(u32),
}

struct Local {
    name: Rc<str>,
    depth: u32,
    store: Store,
}

struct LoopCtx {
    slot_level: u16,
    breaks: Vec<usize>,
    continues: Vec<usize>,
    continue_to: Option<usize>,
}

struct FnState {
    name: Rc<str>,
    nparams: u8,
    code: Vec<Op>,
    lines: Vec<u32>,
    consts: Vec<Value>,
    str_consts: HashMap<Rc<str>, u32>,
    num_consts: HashMap<u64, u32>,
    protos: Vec<Rc<Proto>>,
    captures: Vec<Capture>,
    locals: Vec<Local>,
    depth: u32,
    nslots: u16,
    ncells: u16,
    loops: Vec<LoopCtx>,
}

impl FnState {
    fn new(name: Rc<str>, nparams: u8) -> FnState {
        FnState {
            name,
            nparams,
            code: Vec::new(),
            lines: Vec::new(),
            consts: Vec::new(),
            str_consts: HashMap::new(),
            num_consts: HashMap::new(),
            protos: Vec::new(),
            captures: Vec::new(),
            locals: Vec::new(),
            depth: 0,
            nslots: 0,
            ncells: 0,
            loops: Vec::new(),
        }
    }
    fn find_local(&self, name: &str) -> Option<Store> {
        self.locals.iter().rev().find(|l| &*l.name == name).map(|l| l.store)
    }
}

struct Compiler<'a> {
    fns: Vec<FnState>,
    globals: HashMap<Rc<str>, u32>,
    captured: &'a [bool],
    hoisted: Vec<(u32, Rc<Proto>)>,
    handlers: Vec<(Rc<str>, Rc<Proto>)>,
}

fn path_of(e: &Expr) -> Option<(Rc<str>, String)> {
    match &e.kind {
        ExprKind::Name(n) => Some((n.clone(), n.to_string())),
        ExprKind::Field(obj, f) => {
            let (root, mut p) = path_of(obj)?;
            p.push('.');
            p.push_str(f);
            Some((root, p))
        }
        _ => None,
    }
}

impl Compiler<'_> {
    fn f(&mut self) -> CResult<&mut FnState> {
        self.fns.last_mut().ok_or((0, "internal compiler error: no function".into()))
    }
    fn here(&self) -> usize {
        self.fns.last().map_or(0, |f| f.code.len())
    }
    fn emit(&mut self, op: Op, line: u32) -> usize {
        match self.fns.last_mut() {
            Some(f) => {
                f.code.push(op);
                f.lines.push(line);
                f.code.len() - 1
            }
            None => 0,
        }
    }
    fn patch(&mut self, at: usize, target: usize) -> CResult<()> {
        let t = u32::try_from(target).map_err(|_| (0, "function too large".to_string()))?;
        let f = self.f()?;
        if let Some(op) = f.code.get_mut(at) {
            *op = match *op {
                Op::Jump(_) => Op::Jump(t),
                Op::JumpIfFalse(_) => Op::JumpIfFalse(t),
                Op::AndJump(_) => Op::AndJump(t),
                Op::OrJump(_) => Op::OrJump(t),
                Op::RangeNext(b, _) => Op::RangeNext(b, t),
                Op::IterNext(b, n, _) => Op::IterNext(b, n, t),
                other => other,
            };
        }
        Ok(())
    }
    fn patch_here(&mut self, at: usize) -> CResult<()> {
        let h = self.here();
        self.patch(at, h)
    }
    fn jump_to(&mut self, target: usize, line: u32) -> CResult<()> {
        let t = u32::try_from(target).map_err(|_| (line, "function too large".to_string()))?;
        self.emit(Op::Jump(t), line);
        Ok(())
    }

    fn konst(&mut self, v: Value, line: u32) -> CResult<u32> {
        let f = self.f()?;
        let existing = match &v {
            Value::Str(s) => f.str_consts.get(s).copied(),
            Value::Num(n) => f.num_consts.get(&n.to_bits()).copied(),
            _ => None,
        };
        if let Some(i) = existing {
            return Ok(i);
        }
        let i = u32::try_from(f.consts.len()).map_err(|_| (line, "too many constants".to_string()))?;
        match &v {
            Value::Str(s) => {
                f.str_consts.insert(s.clone(), i);
            }
            Value::Num(n) => {
                f.num_consts.insert(n.to_bits(), i);
            }
            _ => {}
        }
        f.consts.push(v);
        Ok(i)
    }
    fn str_const(&mut self, s: &str, line: u32) -> CResult<u32> {
        self.konst(Value::str(s), line)
    }

    fn begin_scope(&mut self) -> CResult<()> {
        self.f()?.depth += 1;
        Ok(())
    }
    fn end_scope(&mut self, line: u32) -> CResult<()> {
        let f = self.f()?;
        let depth = f.depth;
        let mut pops: u16 = 0;
        while f.locals.last().is_some_and(|l| l.depth >= depth) {
            if let Some(Local { store: Store::Slot(_), .. }) = f.locals.pop() {
                pops += 1;
            }
        }
        f.nslots = f.nslots.saturating_sub(pops);
        f.depth = depth.saturating_sub(1);
        if pops > 0 {
            self.emit(Op::PopN(pops), line);
        }
        Ok(())
    }
    fn add_slot(&mut self, name: Rc<str>, line: u32) -> CResult<u16> {
        let f = self.f()?;
        let slot = f.nslots;
        if slot >= MAX_SLOTS {
            return Err((line, "too many local variables in one function".into()));
        }
        f.nslots += 1;
        let depth = f.depth;
        f.locals.push(Local { name, depth, store: Store::Slot(slot) });
        Ok(slot)
    }
    fn add_cell(&mut self, name: Rc<str>, line: u32) -> CResult<u16> {
        let f = self.f()?;
        let cell = f.ncells;
        if cell >= MAX_CELLS {
            return Err((line, "too many captured variables in one function".into()));
        }
        f.ncells += 1;
        let depth = f.depth;
        f.locals.push(Local { name, depth, store: Store::Cell(cell) });
        Ok(cell)
    }
    fn is_captured(&self, p: &Param) -> bool {
        self.captured.get(p.id as usize).copied().unwrap_or(false)
    }
    fn declare_from_stack(&mut self, p: &Param, line: u32) -> CResult<()> {
        if self.is_captured(p) {
            let c = self.add_cell(p.name.clone(), line)?;
            self.emit(Op::NewCell(c), line);
            self.emit(Op::SetCell(c), line);
        } else {
            self.add_slot(p.name.clone(), line)?;
        }
        Ok(())
    }

    fn resolve_up(&mut self, fi: usize, name: &str, line: u32) -> CResult<Option<u16>> {
        let Some(parent) = fi.checked_sub(1) else {
            return Ok(None);
        };
        let cap = match self.fns.get(parent).and_then(|p| p.find_local(name)) {
            Some(Store::Cell(c)) => Capture::Cell(c),
            Some(Store::Slot(_)) => return Err((line, format!("internal compiler error: '{name}' was not captured"))),
            None => match self.resolve_up(parent, name, line)? {
                Some(u) => Capture::Up(u),
                None => return Ok(None),
            },
        };
        let Some(f) = self.fns.get_mut(fi) else {
            return Ok(None);
        };
        if let Some(i) = f.captures.iter().position(|c| *c == cap) {
            return Ok(Some(i as u16));
        }
        if f.captures.len() >= MAX_UPS {
            return Err((line, "too many captured variables".into()));
        }
        f.captures.push(cap);
        Ok(Some((f.captures.len() - 1) as u16))
    }
    fn resolve(&mut self, name: &str, line: u32) -> CResult<Option<Var>> {
        if let Some(s) = self.fns.last().and_then(|f| f.find_local(name)) {
            return Ok(Some(Var::Local(s)));
        }
        let fi = self.fns.len().saturating_sub(1);
        if let Some(u) = self.resolve_up(fi, name, line)? {
            return Ok(Some(Var::Up(u)));
        }
        Ok(self.globals.get(name).map(|g| Var::Global(*g)))
    }
    fn get_var(&mut self, v: &Var, line: u32) {
        let op = match *v {
            Var::Local(Store::Slot(s)) => Op::GetLocal(s),
            Var::Local(Store::Cell(c)) => Op::GetCell(c),
            Var::Up(u) => Op::GetUp(u),
            Var::Global(g) => Op::GetGlobal(g),
        };
        self.emit(op, line);
    }
    fn set_var(&mut self, v: &Var, line: u32) {
        let op = match *v {
            Var::Local(Store::Slot(s)) => Op::SetLocal(s),
            Var::Local(Store::Cell(c)) => Op::SetCell(c),
            Var::Up(u) => Op::SetUp(u),
            Var::Global(g) => Op::SetGlobal(g),
        };
        self.emit(op, line);
    }

    fn block(&mut self, stmts: &[Stmt], line: u32) -> CResult<()> {
        self.begin_scope()?;
        for s in stmts {
            self.stmt(s, false)?;
        }
        self.end_scope(line)
    }

    fn function(&mut self, def: &FuncDef) -> CResult<Rc<Proto>> {
        let nparams = u8::try_from(def.params.len()).map_err(|_| (def.line, "too many parameters".to_string()))?;
        self.fns.push(FnState::new(def.name.clone(), nparams));
        for p in &def.params {
            self.add_slot(p.name.clone(), def.line)?;
        }
        for (i, p) in def.params.iter().enumerate() {
            if self.is_captured(p) {
                let c = self.add_cell(p.name.clone(), def.line)?;
                self.emit(Op::GetLocal(i as u16), def.line);
                self.emit(Op::NewCell(c), def.line);
                self.emit(Op::SetCell(c), def.line);
            }
        }
        for s in &def.body {
            self.stmt(s, false)?;
        }
        let end = def.body.last().map_or(def.line, |s| s.line);
        self.emit(Op::Nil, end);
        self.emit(Op::Return, end);
        self.finish_fn()
    }

    fn finish_fn(&mut self) -> CResult<Rc<Proto>> {
        let f = self.fns.pop().ok_or((0, "internal compiler error: function stack empty".to_string()))?;
        Ok(Rc::new(Proto {
            name: f.name,
            nparams: f.nparams,
            ncells: f.ncells,
            code: f.code,
            lines: f.lines,
            consts: f.consts,
            protos: f.protos,
            captures: f.captures,
        }))
    }

    fn closure(&mut self, def: &FuncDef) -> CResult<()> {
        let proto = self.function(def)?;
        let f = self.f()?;
        let idx = u32::try_from(f.protos.len()).map_err(|_| (def.line, "too many functions".to_string()))?;
        f.protos.push(proto);
        self.emit(Op::Closure(idx), def.line);
        Ok(())
    }

    fn top_level_proto(&mut self, def: &FuncDef) -> CResult<Rc<Proto>> {
        let proto = self.function(def)?;
        if !proto.captures.is_empty() {
            return Err((def.line, "internal compiler error: top-level function captures locals".into()));
        }
        Ok(proto)
    }

    fn stmt(&mut self, s: &Stmt, top: bool) -> CResult<()> {
        let line = s.line;
        match &s.kind {
            StmtKind::Let(p, init) => {
                match init {
                    Some(e) => self.expr(e)?,
                    None => {
                        self.emit(Op::Nil, line);
                    }
                }
                if top {
                    let g = self.globals.get(&p.name).copied().ok_or((line, "internal compiler error: global missing".to_string()))?;
                    self.emit(Op::SetGlobal(g), line);
                } else {
                    self.declare_from_stack(p, line)?;
                }
            }
            StmtKind::Fn(p, def) => {
                if top {
                    let g = self.globals.get(&p.name).copied().ok_or((line, "internal compiler error: global missing".to_string()))?;
                    let proto = self.top_level_proto(def)?;
                    self.hoisted.push((g, proto));
                } else if self.is_captured(p) {
                    let c = self.add_cell(p.name.clone(), line)?;
                    self.emit(Op::NewCell(c), line);
                    self.closure(def)?;
                    self.emit(Op::SetCell(c), line);
                } else {
                    self.closure(def)?;
                    self.add_slot(p.name.clone(), line)?;
                }
            }
            StmtKind::On(event, def) => {
                let proto = self.top_level_proto(def)?;
                self.handlers.push((event.clone(), proto));
            }
            StmtKind::If(arms, other) => {
                let mut ends = Vec::new();
                for (cond, body) in arms {
                    self.expr(cond)?;
                    let skip = self.emit(Op::JumpIfFalse(0), cond.line);
                    self.block(body, line)?;
                    ends.push(self.emit(Op::Jump(0), line));
                    self.patch_here(skip)?;
                }
                if let Some(body) = other {
                    self.block(body, line)?;
                }
                for e in ends {
                    self.patch_here(e)?;
                }
            }
            StmtKind::While(cond, body) => {
                let head = self.here();
                self.expr(cond)?;
                let exit = self.emit(Op::JumpIfFalse(0), line);
                self.push_loop(Some(head))?;
                self.block(body, line)?;
                self.jump_to(head, line)?;
                self.patch_here(exit)?;
                self.pop_loop(None)?;
            }
            StmtKind::ForRange { var, start, end, step, body } => {
                self.begin_scope()?;
                let hidden: Rc<str> = Rc::from(" range");
                self.expr(start)?;
                let base = self.add_slot(hidden.clone(), line)?;
                self.expr(end)?;
                self.add_slot(hidden.clone(), line)?;
                match step {
                    Some(e) => self.expr(e)?,
                    None => {
                        let k = self.konst(Value::Num(1.0), line)?;
                        self.emit(Op::Const(k), line);
                    }
                }
                self.add_slot(hidden, line)?;
                self.emit(Op::RangePrep(base), line);
                let head = self.here();
                let exit = self.emit(Op::RangeNext(base, 0), line);
                self.push_loop(None)?;
                self.begin_scope()?;
                self.declare_from_stack(var, line)?;
                for st in body {
                    self.stmt(st, false)?;
                }
                self.end_scope(line)?;
                let cont = self.here();
                self.emit(Op::RangeInc(base), line);
                self.jump_to(head, line)?;
                self.patch_here(exit)?;
                self.pop_loop(Some(cont))?;
                self.end_scope(line)?;
            }
            StmtKind::ForIn { first, second, iter, body } => {
                self.begin_scope()?;
                let hidden: Rc<str> = Rc::from(" iter");
                self.expr(iter)?;
                let base = self.add_slot(hidden.clone(), line)?;
                self.emit(Op::IterPrep(base), line);
                for _ in 0..4 {
                    self.add_slot(hidden.clone(), line)?;
                }
                let head = self.here();
                let nvars = if second.is_some() { 2 } else { 1 };
                let exit = self.emit(Op::IterNext(base, nvars, 0), line);
                self.push_loop(Some(head))?;
                self.begin_scope()?;
                self.emit(Op::GetLocal(base + 3), line);
                self.declare_from_stack(first, line)?;
                if let Some(p) = second {
                    self.emit(Op::GetLocal(base + 4), line);
                    self.declare_from_stack(p, line)?;
                }
                for st in body {
                    self.stmt(st, false)?;
                }
                self.end_scope(line)?;
                self.jump_to(head, line)?;
                self.patch_here(exit)?;
                self.pop_loop(None)?;
                self.end_scope(line)?;
            }
            StmtKind::Break | StmtKind::Continue => {
                let is_break = matches!(s.kind, StmtKind::Break);
                let f = self.f()?;
                let nslots = f.nslots;
                let Some(lp) = f.loops.last() else {
                    let what = if is_break { "break" } else { "continue" };
                    return Err((line, format!("'{what}' outside of a loop")));
                };
                let pops = nslots.saturating_sub(lp.slot_level);
                let continue_to = lp.continue_to;
                if pops > 0 {
                    self.emit(Op::PopN(pops), line);
                }
                if !is_break && let Some(t) = continue_to {
                    self.jump_to(t, line)?;
                } else {
                    let j = self.emit(Op::Jump(0), line);
                    let f = self.f()?;
                    if let Some(lp) = f.loops.last_mut() {
                        if is_break { lp.breaks.push(j) } else { lp.continues.push(j) }
                    }
                }
            }
            StmtKind::Return(e) => {
                match e {
                    Some(e) => self.expr(e)?,
                    None => {
                        self.emit(Op::Nil, line);
                    }
                }
                self.emit(Op::Return, line);
            }
            StmtKind::Wait(e) => match e {
                Some(e) => {
                    self.expr(e)?;
                    self.emit(Op::Wait, line);
                }
                None => {
                    self.emit(Op::WaitFrame, line);
                }
            },
            StmtKind::WaitUntil(cond) => {
                let head = self.here();
                self.expr(cond)?;
                self.emit(Op::Not, line);
                let exit = self.emit(Op::JumpIfFalse(0), line);
                self.emit(Op::WaitFrame, line);
                self.jump_to(head, line)?;
                self.patch_here(exit)?;
            }
            StmtKind::Assign(target, op, value) => self.assign(target, *op, value, line)?,
            StmtKind::Expr(e) => {
                self.expr(e)?;
                self.emit(Op::Pop, line);
            }
            StmtKind::Block(b) => self.block(b, line)?,
        }
        Ok(())
    }

    fn push_loop(&mut self, continue_to: Option<usize>) -> CResult<()> {
        let f = self.f()?;
        let slot_level = f.nslots;
        f.loops.push(LoopCtx { slot_level, breaks: Vec::new(), continues: Vec::new(), continue_to });
        Ok(())
    }
    fn pop_loop(&mut self, cont: Option<usize>) -> CResult<()> {
        let Some(lp) = self.f()?.loops.pop() else {
            return Ok(());
        };
        let end = self.here();
        for b in lp.breaks {
            self.patch(b, end)?;
        }
        let ct = cont.or(lp.continue_to).unwrap_or(end);
        for c in lp.continues {
            self.patch(c, ct)?;
        }
        Ok(())
    }

    fn assign(&mut self, target: &Expr, op: Option<BinOp>, value: &Expr, line: u32) -> CResult<()> {
        match &target.kind {
            ExprKind::Name(n) => {
                let Some(var) = self.resolve(n, line)? else {
                    return Err((line, format!("unknown variable '{n}' (declare it first with 'let {n} = ...')")));
                };
                if let Some(op) = op {
                    self.get_var(&var, line);
                    self.expr(value)?;
                    self.emit(bin_op(op), line);
                } else {
                    self.expr(value)?;
                }
                self.set_var(&var, line);
            }
            ExprKind::Field(obj, name) => {
                self.check_assignable_root(obj, line)?;
                self.expr(obj)?;
                let k = self.str_const(name, line)?;
                if let Some(op) = op {
                    self.emit(Op::Dup, line);
                    self.emit(Op::GetField(k), line);
                    self.expr(value)?;
                    self.emit(bin_op(op), line);
                } else {
                    self.expr(value)?;
                }
                self.emit(Op::SetField(k), line);
            }
            ExprKind::Index(obj, key) => {
                self.expr(obj)?;
                self.expr(key)?;
                if let Some(op) = op {
                    self.emit(Op::Dup2, line);
                    self.emit(Op::GetIndex, line);
                    self.expr(value)?;
                    self.emit(bin_op(op), line);
                } else {
                    self.expr(value)?;
                }
                self.emit(Op::SetIndex, line);
            }
            _ => return Err((line, "cannot assign to this expression".into())),
        }
        Ok(())
    }

    fn check_assignable_root(&mut self, obj: &Expr, line: u32) -> CResult<()> {
        if let Some((root, path)) = path_of(obj)
            && self.resolve(&root, line)?.is_none()
        {
            return Err((line, format!("cannot assign to a field of '{path}': '{root}' is not a variable")));
        }
        Ok(())
    }

    fn args(&mut self, args: &[Expr], line: u32) -> CResult<u8> {
        for a in args {
            self.expr(a)?;
        }
        u8::try_from(args.len()).map_err(|_| (line, "too many arguments".to_string()))
    }

    fn call(&mut self, callee: &Expr, args: &[Expr], line: u32) -> CResult<()> {
        match &callee.kind {
            ExprKind::Name(n) => {
                if let Some(var) = self.resolve(n, line)? {
                    self.get_var(&var, line);
                    let argc = self.args(args, line)?;
                    self.emit(Op::Call(argc), line);
                } else if let Some(b) = Builtin::lookup(n) {
                    let argc = self.args(args, line)?;
                    self.emit(Op::Builtin(b, argc), line);
                } else {
                    return Err((line, format!("unknown function '{n}'")));
                }
            }
            ExprKind::Field(obj, method) => {
                if let Some((root, path)) = path_of(callee)
                    && self.resolve(&root, line)?.is_none()
                {
                    let argc = self.args(args, line)?;
                    if let Some(b) = Builtin::lookup(&path) {
                        self.emit(Op::Builtin(b, argc), line);
                    } else {
                        let k = self.str_const(&path, line)?;
                        self.emit(Op::Native(k, argc), line);
                    }
                    return Ok(());
                }
                self.expr(obj)?;
                let argc = self.args(args, line)?;
                let k = self.str_const(method, line)?;
                self.emit(Op::Method(k, argc), line);
            }
            _ => {
                self.expr(callee)?;
                let argc = self.args(args, line)?;
                self.emit(Op::Call(argc), line);
            }
        }
        Ok(())
    }

    fn expr(&mut self, e: &Expr) -> CResult<()> {
        let line = e.line;
        match &e.kind {
            ExprKind::Nil => {
                self.emit(Op::Nil, line);
            }
            ExprKind::Bool(b) => {
                self.emit(if *b { Op::True } else { Op::False }, line);
            }
            ExprKind::Num(n) => {
                let k = self.konst(Value::Num(*n), line)?;
                self.emit(Op::Const(k), line);
            }
            ExprKind::Str(s) => {
                let k = self.konst(Value::Str(s.clone()), line)?;
                self.emit(Op::Const(k), line);
            }
            ExprKind::Name(n) => match self.resolve(n, line)? {
                Some(v) => self.get_var(&v, line),
                None if Builtin::lookup(n).is_some() => return Err((line, format!("built-in '{n}' must be called, e.g. {n}(...)"))),
                None => return Err((line, format!("unknown name '{n}'"))),
            },
            ExprKind::List(items) => {
                let n = u16::try_from(items.len()).map_err(|_| (line, "list literal too large".to_string()))?;
                for i in items {
                    self.expr(i)?;
                }
                self.emit(Op::MakeList(n), line);
            }
            ExprKind::Map(entries) => {
                let n = u16::try_from(entries.len()).map_err(|_| (line, "map literal too large".to_string()))?;
                for (k, v) in entries {
                    let kc = self.konst(Value::Str(k.clone()), line)?;
                    self.emit(Op::Const(kc), line);
                    self.expr(v)?;
                }
                self.emit(Op::MakeMap(n), line);
            }
            ExprKind::Func(def) => self.closure(def)?,
            ExprKind::Unary(op, a) => {
                self.expr(a)?;
                self.emit(if *op == UnOp::Neg { Op::Neg } else { Op::Not }, line);
            }
            ExprKind::Binary(op, a, b) => {
                self.expr(a)?;
                self.expr(b)?;
                self.emit(bin_op(*op), line);
            }
            ExprKind::And(a, b) => {
                self.expr(a)?;
                let j = self.emit(Op::AndJump(0), line);
                self.expr(b)?;
                self.patch_here(j)?;
            }
            ExprKind::Or(a, b) => {
                self.expr(a)?;
                let j = self.emit(Op::OrJump(0), line);
                self.expr(b)?;
                self.patch_here(j)?;
            }
            ExprKind::Call(callee, args) => self.call(callee, args, line)?,
            ExprKind::Start(callee, args) => {
                if let Some((root, path)) = path_of(callee)
                    && self.resolve(&root, line)?.is_none()
                    && !matches!(callee.kind, ExprKind::Name(_))
                {
                    return Err((line, format!("'start' needs a script function, but '{path}' is a game function")));
                }
                self.expr(callee)?;
                let argc = self.args(args, line)?;
                self.emit(Op::Spawn(argc), line);
            }
            ExprKind::Field(obj, name) => {
                if let Some((root, path)) = path_of(e)
                    && self.resolve(&root, line)?.is_none()
                {
                    return match constant(&path) {
                        Some(v) => {
                            let k = self.konst(Value::Num(v), line)?;
                            self.emit(Op::Const(k), line);
                            Ok(())
                        }
                        None => Err((line, format!("unknown name '{root}' (game functions must be called: {path}(...))"))),
                    };
                }
                self.expr(obj)?;
                let k = self.str_const(name, line)?;
                self.emit(Op::GetField(k), line);
            }
            ExprKind::Index(obj, key) => {
                self.expr(obj)?;
                self.expr(key)?;
                self.emit(Op::GetIndex, line);
            }
        }
        Ok(())
    }
}

fn bin_op(op: BinOp) -> Op {
    match op {
        BinOp::Add => Op::Add,
        BinOp::Sub => Op::Sub,
        BinOp::Mul => Op::Mul,
        BinOp::Div => Op::Div,
        BinOp::Mod => Op::Mod,
        BinOp::Eq => Op::Eq,
        BinOp::Ne => Op::Ne,
        BinOp::Lt => Op::Lt,
        BinOp::Le => Op::Le,
        BinOp::Gt => Op::Gt,
        BinOp::Ge => Op::Ge,
    }
}
