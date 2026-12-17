use std::rc::Rc;

pub type DeclId = u32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UnOp {
    Neg,
    Not,
}

#[derive(Debug)]
pub struct Expr {
    pub kind: ExprKind,
    pub line: u32,
}

#[derive(Debug)]
pub enum ExprKind {
    Nil,
    Bool(bool),
    Num(f64),
    Str(Rc<str>),
    Name(Rc<str>),
    List(Vec<Expr>),
    Map(Vec<(Rc<str>, Expr)>),
    Func(Rc<FuncDef>),
    Unary(UnOp, Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Call(Box<Expr>, Vec<Expr>),
    Field(Box<Expr>, Rc<str>),
    Index(Box<Expr>, Box<Expr>),
    Start(Box<Expr>, Vec<Expr>),
}

#[derive(Debug)]
pub struct Param {
    pub name: Rc<str>,
    pub id: DeclId,
}

#[derive(Debug)]
pub struct FuncDef {
    pub name: Rc<str>,
    pub params: Vec<Param>,
    pub body: Vec<Stmt>,
    pub line: u32,
}

#[derive(Debug)]
pub struct Stmt {
    pub kind: StmtKind,
    pub line: u32,
}

#[derive(Debug)]
pub enum StmtKind {
    Let(Param, Option<Expr>),
    Fn(Param, Rc<FuncDef>),
    On(Rc<str>, Rc<FuncDef>),
    If(Vec<(Expr, Vec<Stmt>)>, Option<Vec<Stmt>>),
    While(Expr, Vec<Stmt>),
    ForRange { var: Param, start: Expr, end: Expr, step: Option<Expr>, body: Vec<Stmt> },
    ForIn { first: Param, second: Option<Param>, iter: Expr, body: Vec<Stmt> },
    Break,
    Continue,
    Return(Option<Expr>),
    Wait(Option<Expr>),
    WaitUntil(Expr),
    Assign(Expr, Option<BinOp>, Expr),
    Expr(Expr),
    Block(Vec<Stmt>),
}
