use super::vm::Closure;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::{self, Write};
use std::rc::Rc;

#[derive(Default)]
pub struct ListObj {
    pub items: Vec<Value>,
}

#[derive(Default)]
pub struct MapObj {
    pub entries: BTreeMap<Rc<str>, Value>,
}

pub type ListRef = Rc<RefCell<ListObj>>;
pub type MapRef = Rc<RefCell<MapObj>>;

#[derive(Clone, Default)]
pub enum Value {
    #[default]
    Nil,
    Bool(bool),
    Num(f64),
    Str(Rc<str>),
    List(ListRef),
    Map(MapRef),
    Vec3([f64; 3]),
    Func(Rc<Closure>),
    Handle(u64),
}

fn drain_nested(mut stack: Vec<Value>) {
    while let Some(v) = stack.pop() {
        match v {
            Value::List(rc) => {
                if let Ok(cell) = Rc::try_unwrap(rc) {
                    let mut obj = cell.into_inner();
                    stack.append(&mut obj.items);
                }
            }
            Value::Map(rc) => {
                if let Ok(cell) = Rc::try_unwrap(rc) {
                    let mut obj = cell.into_inner();
                    stack.extend(std::mem::take(&mut obj.entries).into_values());
                }
            }
            _ => {}
        }
    }
}

impl Drop for ListObj {
    fn drop(&mut self) {
        if !self.items.is_empty() {
            drain_nested(std::mem::take(&mut self.items));
        }
    }
}

impl Drop for MapObj {
    fn drop(&mut self) {
        if !self.entries.is_empty() {
            drain_nested(std::mem::take(&mut self.entries).into_values().collect());
        }
    }
}

impl Value {
    pub fn str(s: &str) -> Value {
        Value::Str(Rc::from(s))
    }
    pub fn list(items: Vec<Value>) -> Value {
        Value::List(Rc::new(RefCell::new(ListObj { items })))
    }
    pub fn map<I: IntoIterator<Item = (Rc<str>, Value)>>(entries: I) -> Value {
        Value::Map(Rc::new(RefCell::new(MapObj { entries: entries.into_iter().collect() })))
    }
    pub fn as_num(&self) -> Option<f64> {
        match self {
            Value::Num(n) => Some(*n),
            Value::Bool(b) => Some(f64::from(u8::from(*b))),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_vec3(&self) -> Option<[f64; 3]> {
        match self {
            Value::Vec3(v) => Some(*v),
            _ => None,
        }
    }
    pub fn as_handle(&self) -> Option<u64> {
        match self {
            Value::Handle(h) => Some(*h),
            _ => None,
        }
    }
    pub fn list_items(&self) -> Option<Vec<Value>> {
        match self {
            Value::List(l) => l.try_borrow().ok().map(|l| l.items.clone()),
            _ => None,
        }
    }
    pub fn truthy(&self) -> bool {
        !matches!(self, Value::Nil | Value::Bool(false))
    }
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Nil => "nil",
            Value::Bool(_) => "bool",
            Value::Num(_) => "number",
            Value::Str(_) => "string",
            Value::List(_) => "list",
            Value::Map(_) => "map",
            Value::Vec3(_) => "vec3",
            Value::Func(_) => "function",
            Value::Handle(_) => "handle",
        }
    }
    pub fn to_text(&self) -> String {
        let mut s = String::new();
        self.write_text(&mut s, 0, false);
        s
    }
    fn write_text(&self, out: &mut String, depth: u32, quoted: bool) {
        match self {
            Value::Nil => out.push_str("nil"),
            Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Value::Num(n) => write_num(out, *n),
            Value::Str(s) if quoted => {
                let _ = write!(out, "{:?}", &**s);
            }
            Value::Str(s) => out.push_str(s),
            Value::Vec3([x, y, z]) => {
                out.push('(');
                write_num(out, *x);
                out.push_str(", ");
                write_num(out, *y);
                out.push_str(", ");
                write_num(out, *z);
                out.push(')');
            }
            Value::List(l) => {
                let Ok(l) = l.try_borrow() else {
                    out.push_str("[...]");
                    return;
                };
                if depth >= 6 {
                    out.push_str("[...]");
                    return;
                }
                out.push('[');
                for (i, v) in l.items.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    if i >= 64 {
                        out.push_str("...");
                        break;
                    }
                    v.write_text(out, depth + 1, true);
                }
                out.push(']');
            }
            Value::Map(m) => {
                let Ok(m) = m.try_borrow() else {
                    out.push_str("{...}");
                    return;
                };
                if depth >= 6 {
                    out.push_str("{...}");
                    return;
                }
                out.push('{');
                for (i, (k, v)) in m.entries.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    if i >= 64 {
                        out.push_str("...");
                        break;
                    }
                    out.push_str(k);
                    out.push_str(": ");
                    v.write_text(out, depth + 1, true);
                }
                out.push('}');
            }
            Value::Func(c) => {
                let _ = write!(out, "<fn {}>", c.proto.name);
            }
            Value::Handle(h) => {
                let _ = write!(out, "<handle {h}>");
            }
        }
    }
}

pub fn write_num(out: &mut String, n: f64) {
    if n.is_nan() {
        out.push_str("nan");
    } else if n.is_infinite() {
        out.push_str(if n > 0.0 { "inf" } else { "-inf" });
    } else if n.fract() == 0.0 && n.abs() < 1e15 {
        let _ = write!(out, "{}", n as i64);
    } else {
        let _ = write!(out, "{n}");
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Nil, Value::Nil) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Num(a), Value::Num(b)) => a == b,
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::Vec3(a), Value::Vec3(b)) => a == b,
            (Value::List(a), Value::List(b)) => Rc::ptr_eq(a, b),
            (Value::Map(a), Value::Map(b)) => Rc::ptr_eq(a, b),
            (Value::Func(a), Value::Func(b)) => Rc::ptr_eq(a, b),
            (Value::Handle(a), Value::Handle(b)) => a == b,
            _ => false,
        }
    }
}

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut s = String::new();
        self.write_text(&mut s, 0, true);
        f.write_str(&s)
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_text())
    }
}

impl From<f64> for Value {
    fn from(n: f64) -> Value {
        Value::Num(n)
    }
}

impl From<bool> for Value {
    fn from(b: bool) -> Value {
        Value::Bool(b)
    }
}

impl From<&str> for Value {
    fn from(s: &str) -> Value {
        Value::str(s)
    }
}

impl From<[f64; 3]> for Value {
    fn from(v: [f64; 3]) -> Value {
        Value::Vec3(v)
    }
}
