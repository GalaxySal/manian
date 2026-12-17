use super::ast::{BinOp, DeclId, Expr, ExprKind, FuncDef, Param, Stmt, StmtKind, UnOp};
use super::lexer::{Tok, Token};
use super::value::Value;
use std::rc::Rc;

pub type ParseError = (u32, String);
type PResult<T> = Result<T, ParseError>;

const MAX_DEPTH: u32 = 96;
const MAX_PARAMS: usize = 32;
const MAX_ARGS: usize = 64;

pub struct Program {
    pub body: Vec<Stmt>,
    pub decl_count: u32,
}

struct Parser<'a> {
    toks: &'a [Token],
    pos: usize,
    depth: u32,
    next_decl: DeclId,
    eof: Token,
}

fn describe(t: &Tok) -> String {
    match t {
        Tok::Num(n) => format!("number {n}"),
        Tok::Str(_) => "string".into(),
        Tok::Ident(s) => format!("'{s}'"),
        Tok::Eof => "end of file".into(),
        other => format!("'{}'", symbol(other)),
    }
}

fn symbol(t: &Tok) -> &'static str {
    match t {
        Tok::Let => "let",
        Tok::Fn => "fn",
        Tok::On => "on",
        Tok::If => "if",
        Tok::Elif => "elif",
        Tok::Else => "else",
        Tok::While => "while",
        Tok::For => "for",
        Tok::In => "in",
        Tok::Break => "break",
        Tok::Continue => "continue",
        Tok::Return => "return",
        Tok::Wait => "wait",
        Tok::WaitUntil => "wait_until",
        Tok::And => "and",
        Tok::Or => "or",
        Tok::Not => "not",
        Tok::True => "true",
        Tok::False => "false",
        Tok::Nil => "nil",
        Tok::LParen => "(",
        Tok::RParen => ")",
        Tok::LBrace => "{",
        Tok::RBrace => "}",
        Tok::LBracket => "[",
        Tok::RBracket => "]",
        Tok::Comma => ",",
        Tok::Dot => ".",
        Tok::DotDot => "..",
        Tok::Colon => ":",
        Tok::Semi => ";",
        Tok::Plus => "+",
        Tok::Minus => "-",
        Tok::Star => "*",
        Tok::Slash => "/",
        Tok::Percent => "%",
        Tok::Assign => "=",
        Tok::PlusEq => "+=",
        Tok::MinusEq => "-=",
        Tok::StarEq => "*=",
        Tok::SlashEq => "/=",
        Tok::Eq => "==",
        Tok::Ne => "!=",
        Tok::Lt => "<",
        Tok::Le => "<=",
        Tok::Gt => ">",
        Tok::Ge => ">=",
        Tok::Num(_) | Tok::Str(_) | Tok::Ident(_) | Tok::Eof => "token",
    }
}

impl Parser<'_> {
    fn tok(&self) -> &Token {
        self.toks.get(self.pos).unwrap_or(&self.eof)
    }
    fn peek(&self) -> &Tok {
        &self.tok().tok
    }
    fn peek2(&self) -> &Tok {
        self.toks.get(self.pos + 1).map_or(&Tok::Eof, |t| &t.tok)
    }
    fn at_word(&self, word: &str) -> bool {
        matches!(self.peek(), Tok::Ident(s) if &**s == word)
    }
    fn starts_task(&self) -> bool {
        let next_same_line = self.toks.get(self.pos + 1).is_some_and(|t| t.line == self.line());
        self.at_word("start") && next_same_line && matches!(self.peek2(), Tok::Ident(_) | Tok::LParen)
    }
    fn line(&self) -> u32 {
        self.tok().line
    }
    fn prev_line(&self) -> u32 {
        self.pos.checked_sub(1).and_then(|p| self.toks.get(p)).map_or(1, |t| t.line)
    }
    fn advance(&mut self) -> Tok {
        let t = self.peek().clone();
        if self.pos < self.toks.len() {
            self.pos += 1;
        }
        t
    }
    fn check(&self, t: &Tok) -> bool {
        self.peek() == t
    }
    fn accept(&mut self, t: &Tok) -> bool {
        if self.check(t) {
            self.advance();
            true
        } else {
            false
        }
    }
    fn err<T>(&self, msg: String) -> PResult<T> {
        Err((self.line(), msg))
    }
    fn expect(&mut self, t: &Tok, ctx: &str) -> PResult<()> {
        if self.accept(t) { Ok(()) } else { self.err(format!("expected '{}' {ctx}, found {}", symbol(t), describe(self.peek()))) }
    }
    fn ident(&mut self, ctx: &str) -> PResult<Rc<str>> {
        match self.peek().clone() {
            Tok::Ident(s) => {
                self.advance();
                Ok(s)
            }
            other => self.err(format!("expected a name {ctx}, found {}", describe(&other))),
        }
    }
    fn decl(&mut self, name: Rc<str>) -> Param {
        let id = self.next_decl;
        self.next_decl = self.next_decl.saturating_add(1);
        Param { name, id }
    }
    fn enter(&mut self) -> PResult<()> {
        self.depth += 1;
        if self.depth > MAX_DEPTH { self.err("code is nested too deeply".into()) } else { Ok(()) }
    }
    fn leave(&mut self, n: u32) {
        self.depth = self.depth.saturating_sub(n);
    }
    fn same_line(&self) -> bool {
        self.line() == self.prev_line()
    }
    fn ends_stmt(&self) -> bool {
        !self.same_line() || matches!(self.peek(), Tok::RBrace | Tok::Semi | Tok::Eof)
    }

    fn block(&mut self) -> PResult<Vec<Stmt>> {
        self.expect(&Tok::LBrace, "to open a block")?;
        self.enter()?;
        let mut out = Vec::new();
        while !self.check(&Tok::RBrace) {
            if self.check(&Tok::Eof) {
                return self.err("missing '}' before end of file".into());
            }
            if self.accept(&Tok::Semi) {
                continue;
            }
            out.push(self.statement(false)?);
        }
        self.advance();
        self.leave(1);
        Ok(out)
    }

    fn params(&mut self) -> PResult<Vec<Param>> {
        self.expect(&Tok::LParen, "before parameters")?;
        let mut ps: Vec<Param> = Vec::new();
        while !self.check(&Tok::RParen) {
            let name = self.ident("for a parameter")?;
            if ps.iter().any(|p| p.name == name) {
                return self.err(format!("duplicate parameter '{name}'"));
            }
            let p = self.decl(name);
            ps.push(p);
            if ps.len() > MAX_PARAMS {
                return self.err("too many parameters".into());
            }
            if !self.accept(&Tok::Comma) {
                break;
            }
        }
        self.expect(&Tok::RParen, "after parameters")?;
        Ok(ps)
    }

    fn func(&mut self, name: Rc<str>, line: u32) -> PResult<Rc<FuncDef>> {
        let params = self.params()?;
        let body = self.block()?;
        Ok(Rc::new(FuncDef { name, params, body, line }))
    }

    fn statement(&mut self, top: bool) -> PResult<Stmt> {
        let line = self.line();
        let kind = match self.peek().clone() {
            Tok::Let => {
                self.advance();
                let name = self.ident("after 'let'")?;
                let init = if self.accept(&Tok::Assign) { Some(self.expr()?) } else { None };
                StmtKind::Let(self.decl(name), init)
            }
            Tok::Fn if matches!(self.peek2(), Tok::Ident(_)) => {
                self.advance();
                let name = self.ident("after 'fn'")?;
                let p = self.decl(name.clone());
                StmtKind::Fn(p, self.func(name, line)?)
            }
            Tok::On => {
                if !top {
                    return self.err("'on' handlers must be declared at the top level of a file".into());
                }
                self.advance();
                let event = self.ident("for the event after 'on'")?;
                let name: Rc<str> = Rc::from(format!("on {event}"));
                StmtKind::On(event, self.func(name, line)?)
            }
            Tok::If => {
                self.advance();
                let mut arms = vec![(self.expr()?, self.block()?)];
                let mut other = None;
                loop {
                    if self.accept(&Tok::Elif) {
                        arms.push((self.expr()?, self.block()?));
                    } else if self.accept(&Tok::Else) {
                        if self.check(&Tok::If) {
                            return self.err("use 'elif' instead of 'else if'".into());
                        }
                        other = Some(self.block()?);
                        break;
                    } else {
                        break;
                    }
                }
                StmtKind::If(arms, other)
            }
            Tok::While => {
                self.advance();
                let cond = self.expr()?;
                StmtKind::While(cond, self.block()?)
            }
            Tok::For => {
                self.advance();
                let a = self.ident("after 'for'")?;
                let b = if self.accept(&Tok::Comma) { Some(self.ident("after ','")?) } else { None };
                self.expect(&Tok::In, "in a for loop")?;
                let first_expr = self.expr()?;
                if self.accept(&Tok::DotDot) {
                    if b.is_some() {
                        return self.err("a range loop takes a single variable".into());
                    }
                    let end = self.expr()?;
                    let step = if self.at_word("step") {
                        self.advance();
                        Some(self.expr()?)
                    } else {
                        None
                    };
                    let var = self.decl(a);
                    StmtKind::ForRange { var, start: first_expr, end, step, body: self.block()? }
                } else {
                    let first = self.decl(a);
                    let second = b.map(|n| self.decl(n));
                    StmtKind::ForIn { first, second, iter: first_expr, body: self.block()? }
                }
            }
            Tok::Break => {
                self.advance();
                StmtKind::Break
            }
            Tok::Continue => {
                self.advance();
                StmtKind::Continue
            }
            Tok::Return => {
                self.advance();
                StmtKind::Return(if self.ends_stmt() { None } else { Some(self.expr()?) })
            }
            Tok::Wait => {
                self.advance();
                StmtKind::Wait(if self.ends_stmt() { None } else { Some(self.expr()?) })
            }
            Tok::WaitUntil => {
                self.advance();
                self.expect(&Tok::LParen, "after 'wait_until'")?;
                let cond = self.expr()?;
                self.expect(&Tok::RParen, "to close 'wait_until'")?;
                StmtKind::WaitUntil(cond)
            }
            Tok::LBrace => StmtKind::Block(self.block()?),
            _ => {
                let target = self.expr()?;
                let op = match self.peek() {
                    Tok::Assign => Some(None),
                    Tok::PlusEq => Some(Some(BinOp::Add)),
                    Tok::MinusEq => Some(Some(BinOp::Sub)),
                    Tok::StarEq => Some(Some(BinOp::Mul)),
                    Tok::SlashEq => Some(Some(BinOp::Div)),
                    _ => None,
                };
                match op {
                    Some(op) => {
                        if !matches!(target.kind, ExprKind::Name(_) | ExprKind::Field(..) | ExprKind::Index(..)) {
                            return self.err("cannot assign to this expression".into());
                        }
                        self.advance();
                        let value = self.expr()?;
                        StmtKind::Assign(target, op, value)
                    }
                    None => {
                        if !matches!(target.kind, ExprKind::Call(..) | ExprKind::Start(..)) {
                            return Err((line, "this expression has no effect (only calls and assignments can be statements)".into()));
                        }
                        StmtKind::Expr(target)
                    }
                }
            }
        };
        self.accept(&Tok::Semi);
        Ok(Stmt { kind, line })
    }

    fn expr(&mut self) -> PResult<Expr> {
        self.enter()?;
        let e = self.or_expr()?;
        self.leave(1);
        Ok(e)
    }

    fn or_expr(&mut self) -> PResult<Expr> {
        let mut lhs = self.and_expr()?;
        let mut n = 0;
        while self.check(&Tok::Or) {
            let line = self.line();
            self.advance();
            self.enter()?;
            n += 1;
            let rhs = self.and_expr()?;
            lhs = Expr { kind: ExprKind::Or(Box::new(lhs), Box::new(rhs)), line };
        }
        self.leave(n);
        Ok(lhs)
    }

    fn and_expr(&mut self) -> PResult<Expr> {
        let mut lhs = self.not_expr()?;
        let mut n = 0;
        while self.check(&Tok::And) {
            let line = self.line();
            self.advance();
            self.enter()?;
            n += 1;
            let rhs = self.not_expr()?;
            lhs = Expr { kind: ExprKind::And(Box::new(lhs), Box::new(rhs)), line };
        }
        self.leave(n);
        Ok(lhs)
    }

    fn not_expr(&mut self) -> PResult<Expr> {
        if self.check(&Tok::Not) {
            let line = self.line();
            self.advance();
            self.enter()?;
            let inner = self.not_expr()?;
            self.leave(1);
            return Ok(Expr { kind: ExprKind::Unary(UnOp::Not, Box::new(inner)), line });
        }
        self.cmp_expr()
    }

    fn cmp_expr(&mut self) -> PResult<Expr> {
        let mut lhs = self.add_expr()?;
        let mut n = 0;
        loop {
            let op = match self.peek() {
                Tok::Eq => BinOp::Eq,
                Tok::Ne => BinOp::Ne,
                Tok::Lt => BinOp::Lt,
                Tok::Le => BinOp::Le,
                Tok::Gt => BinOp::Gt,
                Tok::Ge => BinOp::Ge,
                _ => break,
            };
            let line = self.line();
            self.advance();
            self.enter()?;
            n += 1;
            let rhs = self.add_expr()?;
            lhs = Expr { kind: ExprKind::Binary(op, Box::new(lhs), Box::new(rhs)), line };
        }
        self.leave(n);
        Ok(lhs)
    }

    fn add_expr(&mut self) -> PResult<Expr> {
        let mut lhs = self.mul_expr()?;
        let mut n = 0;
        loop {
            let op = match self.peek() {
                Tok::Plus => BinOp::Add,
                Tok::Minus => BinOp::Sub,
                _ => break,
            };
            let line = self.line();
            self.advance();
            self.enter()?;
            n += 1;
            let rhs = self.mul_expr()?;
            lhs = Expr { kind: ExprKind::Binary(op, Box::new(lhs), Box::new(rhs)), line };
        }
        self.leave(n);
        Ok(lhs)
    }

    fn mul_expr(&mut self) -> PResult<Expr> {
        let mut lhs = self.unary()?;
        let mut n = 0;
        loop {
            let op = match self.peek() {
                Tok::Star => BinOp::Mul,
                Tok::Slash => BinOp::Div,
                Tok::Percent => BinOp::Mod,
                _ => break,
            };
            let line = self.line();
            self.advance();
            self.enter()?;
            n += 1;
            let rhs = self.unary()?;
            lhs = Expr { kind: ExprKind::Binary(op, Box::new(lhs), Box::new(rhs)), line };
        }
        self.leave(n);
        Ok(lhs)
    }

    fn unary(&mut self) -> PResult<Expr> {
        let line = self.line();
        match self.peek() {
            Tok::Minus => {
                self.advance();
                self.enter()?;
                let inner = self.unary()?;
                self.leave(1);
                if let ExprKind::Num(n) = inner.kind {
                    return Ok(Expr { kind: ExprKind::Num(-n), line });
                }
                Ok(Expr { kind: ExprKind::Unary(UnOp::Neg, Box::new(inner)), line })
            }
            Tok::Ident(_) if self.starts_task() => {
                self.advance();
                let call = self.postfix()?;
                match call.kind {
                    ExprKind::Call(callee, args) => Ok(Expr { kind: ExprKind::Start(callee, args), line }),
                    _ => Err((line, "'start' must be followed by a function call, e.g. start patrol(car)".into())),
                }
            }
            _ => self.postfix(),
        }
    }

    fn args(&mut self, close: &Tok) -> PResult<Vec<Expr>> {
        let mut out = Vec::new();
        while !self.check(close) {
            out.push(self.expr()?);
            if out.len() > MAX_ARGS {
                return self.err("too many arguments".into());
            }
            if !self.accept(&Tok::Comma) {
                break;
            }
        }
        self.expect(close, "to close the list")?;
        Ok(out)
    }

    fn postfix(&mut self) -> PResult<Expr> {
        let mut e = self.primary()?;
        let mut n = 0;
        loop {
            let line = self.line();
            let kind = match self.peek() {
                Tok::LParen if self.same_line() => {
                    self.advance();
                    let args = self.args(&Tok::RParen)?;
                    ExprKind::Call(Box::new(e), args)
                }
                Tok::LBracket if self.same_line() => {
                    self.advance();
                    let idx = self.expr()?;
                    self.expect(&Tok::RBracket, "after index")?;
                    ExprKind::Index(Box::new(e), Box::new(idx))
                }
                Tok::Dot => {
                    self.advance();
                    let name = self.ident("after '.'")?;
                    ExprKind::Field(Box::new(e), name)
                }
                _ => break,
            };
            self.enter()?;
            n += 1;
            e = Expr { kind, line };
        }
        self.leave(n);
        Ok(e)
    }

    fn primary(&mut self) -> PResult<Expr> {
        let line = self.line();
        let kind = match self.advance() {
            Tok::Num(n) => ExprKind::Num(n),
            Tok::Str(s) => ExprKind::Str(s),
            Tok::True => ExprKind::Bool(true),
            Tok::False => ExprKind::Bool(false),
            Tok::Nil => ExprKind::Nil,
            Tok::Ident(s) => ExprKind::Name(s),
            Tok::LParen => {
                let e = self.expr()?;
                self.expect(&Tok::RParen, "to close '('")?;
                return Ok(e);
            }
            Tok::LBracket => ExprKind::List(self.args(&Tok::RBracket)?),
            Tok::LBrace => {
                let mut entries: Vec<(Rc<str>, Expr)> = Vec::new();
                while !self.check(&Tok::RBrace) {
                    let key: Rc<str> = match self.advance() {
                        Tok::Ident(s) | Tok::Str(s) => s,
                        Tok::Num(n) => Rc::from(Value::Num(n).to_text()),
                        other => return Err((self.prev_line(), format!("expected a map key, found {}", describe(&other)))),
                    };
                    self.expect(&Tok::Colon, "after map key")?;
                    entries.push((key, self.expr()?));
                    if entries.len() > 4096 {
                        return self.err("map literal too large".into());
                    }
                    if !self.accept(&Tok::Comma) {
                        break;
                    }
                }
                self.expect(&Tok::RBrace, "to close the map")?;
                ExprKind::Map(entries)
            }
            Tok::Fn => {
                self.enter()?;
                let f = self.func(Rc::from("<closure>"), line)?;
                self.leave(1);
                ExprKind::Func(f)
            }
            other => return Err((line, format!("unexpected {}", describe(&other)))),
        };
        Ok(Expr { kind, line })
    }
}

pub fn parse(toks: &[Token]) -> PResult<Program> {
    let last_line = toks.last().map_or(1, |t| t.line);
    let mut p = Parser { toks, pos: 0, depth: 0, next_decl: 0, eof: Token { tok: Tok::Eof, line: last_line } };
    let mut body = Vec::new();
    while !p.check(&Tok::Eof) {
        if p.accept(&Tok::Semi) {
            continue;
        }
        body.push(p.statement(true)?);
    }
    Ok(Program { body, decl_count: p.next_decl })
}
