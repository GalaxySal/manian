use super::value::Value;
use super::vm::Ctx;
use crate::core::rng::Rng;
use std::cmp::Ordering;
use std::rc::Rc;

pub const MAX_STR: usize = 1 << 20;
pub const MAX_LIST: usize = 1 << 20;
const MAX_OUTPUT: usize = 512;
const MAX_EVENTS: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Builtin {
    Print,
    Len,
    Type,
    ToStr,
    ToNum,
    Vec3,
    Fmt,
    Stop,
    Running,
    Emit,
    Time,
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Atan2,
    Sqrt,
    Pow,
    Exp,
    Log,
    Abs,
    Sign,
    Min,
    Max,
    Clamp,
    Floor,
    Ceil,
    Round,
    Lerp,
    Random,
    RandomInt,
    Seed,
    Dist,
    Rad,
    Deg,
}

impl Builtin {
    pub fn lookup(path: &str) -> Option<Builtin> {
        Some(match path {
            "print" => Builtin::Print,
            "len" => Builtin::Len,
            "type" => Builtin::Type,
            "tostr" => Builtin::ToStr,
            "tonum" => Builtin::ToNum,
            "vec3" => Builtin::Vec3,
            "fmt" => Builtin::Fmt,
            "stop" => Builtin::Stop,
            "running" => Builtin::Running,
            "emit" => Builtin::Emit,
            "time" => Builtin::Time,
            "math.sin" => Builtin::Sin,
            "math.cos" => Builtin::Cos,
            "math.tan" => Builtin::Tan,
            "math.asin" => Builtin::Asin,
            "math.acos" => Builtin::Acos,
            "math.atan" => Builtin::Atan,
            "math.atan2" => Builtin::Atan2,
            "math.sqrt" => Builtin::Sqrt,
            "math.pow" => Builtin::Pow,
            "math.exp" => Builtin::Exp,
            "math.log" => Builtin::Log,
            "math.abs" => Builtin::Abs,
            "math.sign" => Builtin::Sign,
            "math.min" => Builtin::Min,
            "math.max" => Builtin::Max,
            "math.clamp" => Builtin::Clamp,
            "math.floor" => Builtin::Floor,
            "math.ceil" => Builtin::Ceil,
            "math.round" => Builtin::Round,
            "math.lerp" => Builtin::Lerp,
            "math.random" => Builtin::Random,
            "math.random_int" => Builtin::RandomInt,
            "math.seed" => Builtin::Seed,
            "math.dist" => Builtin::Dist,
            "math.rad" => Builtin::Rad,
            "math.deg" => Builtin::Deg,
            _ => return None,
        })
    }
    fn name(self) -> &'static str {
        match self {
            Builtin::Print => "print",
            Builtin::Len => "len",
            Builtin::Type => "type",
            Builtin::ToStr => "tostr",
            Builtin::ToNum => "tonum",
            Builtin::Vec3 => "vec3",
            Builtin::Fmt => "fmt",
            Builtin::Stop => "stop",
            Builtin::Running => "running",
            Builtin::Emit => "emit",
            Builtin::Time => "time",
            Builtin::Sin => "math.sin",
            Builtin::Cos => "math.cos",
            Builtin::Tan => "math.tan",
            Builtin::Asin => "math.asin",
            Builtin::Acos => "math.acos",
            Builtin::Atan => "math.atan",
            Builtin::Atan2 => "math.atan2",
            Builtin::Sqrt => "math.sqrt",
            Builtin::Pow => "math.pow",
            Builtin::Exp => "math.exp",
            Builtin::Log => "math.log",
            Builtin::Abs => "math.abs",
            Builtin::Sign => "math.sign",
            Builtin::Min => "math.min",
            Builtin::Max => "math.max",
            Builtin::Clamp => "math.clamp",
            Builtin::Floor => "math.floor",
            Builtin::Ceil => "math.ceil",
            Builtin::Round => "math.round",
            Builtin::Lerp => "math.lerp",
            Builtin::Random => "math.random",
            Builtin::RandomInt => "math.random_int",
            Builtin::Seed => "math.seed",
            Builtin::Dist => "math.dist",
            Builtin::Rad => "math.rad",
            Builtin::Deg => "math.deg",
        }
    }
}

pub fn constant(path: &str) -> Option<f64> {
    match path {
        "math.pi" => Some(std::f64::consts::PI),
        "math.tau" => Some(std::f64::consts::TAU),
        "math.inf" => Some(f64::INFINITY),
        _ => None,
    }
}

fn num(args: &[Value], i: usize, what: &str) -> Result<f64, String> {
    match args.get(i) {
        Some(Value::Num(n)) => Ok(*n),
        Some(other) => Err(format!("{what}: argument {} must be a number, got {}", i + 1, other.type_name())),
        None => Err(format!("{what}: missing argument {}", i + 1)),
    }
}

fn opt_num(args: &[Value], i: usize, default: f64, what: &str) -> Result<f64, String> {
    match args.get(i) {
        None | Some(Value::Nil) => Ok(default),
        Some(_) => num(args, i, what),
    }
}

fn text<'a>(args: &'a [Value], i: usize, what: &str) -> Result<&'a str, String> {
    match args.get(i) {
        Some(Value::Str(s)) => Ok(s),
        Some(other) => Err(format!("{what}: argument {} must be a string, got {}", i + 1, other.type_name())),
        None => Err(format!("{what}: missing argument {}", i + 1)),
    }
}

fn vec(args: &[Value], i: usize, what: &str) -> Result<[f64; 3], String> {
    match args.get(i) {
        Some(Value::Vec3(v)) => Ok(*v),
        Some(other) => Err(format!("{what}: argument {} must be a vec3, got {}", i + 1, other.type_name())),
        None => Err(format!("{what}: missing argument {}", i + 1)),
    }
}

fn random01(rng: &mut Rng) -> f64 {
    (rng.next_u64() >> 11) as f64 * (1.0 / 9_007_199_254_740_992.0)
}

fn length(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn task_id(args: &[Value], what: &str) -> Result<Option<u32>, String> {
    match args.first() {
        None | Some(Value::Nil) => Ok(None),
        Some(Value::Num(n)) if *n >= 0.0 && *n <= f64::from(u32::MAX) => Ok(Some(*n as u32)),
        Some(other) => Err(format!("{what}: expected a task id, got {}", other.type_name())),
    }
}

pub fn format_text(fmt: &str, args: &[Value]) -> Result<String, String> {
    let mut out = String::with_capacity(fmt.len() + 16);
    let mut it = fmt.chars().peekable();
    let mut next = args.iter();
    while let Some(c) = it.next() {
        match c {
            '{' if it.peek() == Some(&'{') => {
                it.next();
                out.push('{');
            }
            '}' if it.peek() == Some(&'}') => {
                it.next();
                out.push('}');
            }
            '{' => {
                let mut spec = String::new();
                loop {
                    match it.next() {
                        Some('}') => break,
                        Some(ch) if spec.len() < 8 => spec.push(ch),
                        _ => return Err("format: unclosed '{' in format string".into()),
                    }
                }
                let Some(v) = next.next() else {
                    return Err("format: not enough arguments for the format string".into());
                };
                match spec.strip_prefix(":.") {
                    Some(p) => {
                        let prec: usize = p.parse().map_err(|_| format!("format: bad precision '{spec}'"))?;
                        match v {
                            Value::Num(n) => out.push_str(&format!("{n:.prec$}", prec = prec.min(12))),
                            other => out.push_str(&other.to_text()),
                        }
                    }
                    None if spec.is_empty() => out.push_str(&v.to_text()),
                    None => return Err(format!("format: unknown spec '{{{spec}}}'")),
                }
            }
            c => out.push(c),
        }
        if out.len() > MAX_STR {
            return Err("format: result too long".into());
        }
    }
    Ok(out)
}

pub fn builtin(b: Builtin, args: &[Value], ctx: &mut Ctx) -> Result<Value, String> {
    let what = b.name();
    let unary = |f: fn(f64) -> f64| -> Result<Value, String> { Ok(Value::Num(f(num(args, 0, what)?))) };
    match b {
        Builtin::Print => {
            let line = args.iter().map(Value::to_text).collect::<Vec<_>>().join(" ");
            crate::log_info!("[script] {line}");
            if ctx.output.len() >= MAX_OUTPUT {
                let n = (MAX_OUTPUT / 2).min(ctx.output.len());
                ctx.output.drain(..n);
            }
            ctx.output.push(line);
            Ok(Value::Nil)
        }
        Builtin::Len => match args.first() {
            Some(Value::Str(s)) => Ok(Value::Num(s.chars().count() as f64)),
            Some(Value::List(l)) => Ok(Value::Num(l.try_borrow().map(|l| l.items.len()).unwrap_or(0) as f64)),
            Some(Value::Map(m)) => Ok(Value::Num(m.try_borrow().map(|m| m.entries.len()).unwrap_or(0) as f64)),
            Some(Value::Vec3(v)) => Ok(Value::Num(length(*v))),
            Some(other) => Err(format!("len: a {} has no length", other.type_name())),
            None => Err("len: missing argument".into()),
        },
        Builtin::Type => Ok(Value::str(args.first().map_or("nil", Value::type_name))),
        Builtin::ToStr => Ok(match args.first() {
            Some(Value::Str(s)) => Value::Str(s.clone()),
            Some(v) => Value::Str(Rc::from(v.to_text())),
            None => Value::str("nil"),
        }),
        Builtin::ToNum => Ok(match args.first() {
            Some(Value::Num(n)) => Value::Num(*n),
            Some(Value::Bool(b)) => Value::Num(f64::from(u8::from(*b))),
            Some(Value::Str(s)) => s.trim().parse::<f64>().map(Value::Num).unwrap_or(Value::Nil),
            _ => Value::Nil,
        }),
        Builtin::Vec3 => Ok(Value::Vec3([opt_num(args, 0, 0.0, what)?, opt_num(args, 1, 0.0, what)?, opt_num(args, 2, 0.0, what)?])),
        Builtin::Fmt => {
            let f = text(args, 0, what)?;
            Ok(Value::Str(Rc::from(format_text(f, args.get(1..).unwrap_or(&[]))?)))
        }
        Builtin::Stop => {
            let id = task_id(args, what)?.unwrap_or(ctx.current);
            if id != 0 {
                ctx.live.remove(&id);
                ctx.stops.push(id);
            }
            Ok(Value::Nil)
        }
        Builtin::Running => Ok(Value::Bool(task_id(args, what)?.is_some_and(|id| ctx.live.contains(&id)))),
        Builtin::Emit => {
            let name = text(args, 0, what)?;
            if ctx.events.len() >= MAX_EVENTS {
                return Err("emit: too many events queued in one frame".into());
            }
            ctx.events.push((Rc::from(name), args.get(1..).unwrap_or(&[]).to_vec()));
            Ok(Value::Nil)
        }
        Builtin::Time => Ok(Value::Num(ctx.time)),
        Builtin::Sin => unary(f64::sin),
        Builtin::Cos => unary(f64::cos),
        Builtin::Tan => unary(f64::tan),
        Builtin::Asin => unary(|x| x.clamp(-1.0, 1.0).asin()),
        Builtin::Acos => unary(|x| x.clamp(-1.0, 1.0).acos()),
        Builtin::Atan => unary(f64::atan),
        Builtin::Atan2 => Ok(Value::Num(num(args, 0, what)?.atan2(num(args, 1, what)?))),
        Builtin::Sqrt => unary(|x| x.max(0.0).sqrt()),
        Builtin::Pow => Ok(Value::Num(num(args, 0, what)?.powf(num(args, 1, what)?))),
        Builtin::Exp => unary(f64::exp),
        Builtin::Log => {
            let x = num(args, 0, what)?;
            Ok(Value::Num(match args.get(1) {
                Some(_) => x.ln() / num(args, 1, what)?.ln(),
                None => x.ln(),
            }))
        }
        Builtin::Abs => unary(f64::abs),
        Builtin::Sign => unary(|x| {
            if x > 0.0 {
                1.0
            } else if x < 0.0 {
                -1.0
            } else {
                0.0
            }
        }),
        Builtin::Min | Builtin::Max => {
            let mut acc = num(args, 0, what)?;
            for i in 1..args.len() {
                let x = num(args, i, what)?;
                acc = if b == Builtin::Min { acc.min(x) } else { acc.max(x) };
            }
            Ok(Value::Num(acc))
        }
        Builtin::Clamp => {
            let (x, lo, hi) = (num(args, 0, what)?, num(args, 1, what)?, num(args, 2, what)?);
            Ok(Value::Num(if x < lo {
                lo
            } else if x > hi {
                hi
            } else {
                x
            }))
        }
        Builtin::Floor => unary(f64::floor),
        Builtin::Ceil => unary(f64::ceil),
        Builtin::Round => unary(f64::round),
        Builtin::Lerp => {
            let t = num(args, 2, what)?;
            match (args.first(), args.get(1)) {
                (Some(Value::Vec3(a)), Some(Value::Vec3(c))) => Ok(Value::Vec3(lerp3(*a, *c, t))),
                _ => {
                    let (a, c) = (num(args, 0, what)?, num(args, 1, what)?);
                    Ok(Value::Num(a + (c - a) * t))
                }
            }
        }
        Builtin::Random => {
            let r = random01(&mut ctx.rng);
            Ok(Value::Num(match args.len() {
                0 => r,
                1 => r * num(args, 0, what)?,
                _ => {
                    let lo = num(args, 0, what)?;
                    lo + (num(args, 1, what)? - lo) * r
                }
            }))
        }
        Builtin::RandomInt => {
            let lo = num(args, 0, what)?.floor();
            let hi = num(args, 1, what)?.floor();
            if hi < lo {
                return Ok(Value::Num(lo));
            }
            let r = random01(&mut ctx.rng);
            Ok(Value::Num((lo + (r * (hi - lo + 1.0)).floor()).min(hi)))
        }
        Builtin::Seed => {
            ctx.rng = Rng::new(num(args, 0, what)? as u64);
            Ok(Value::Nil)
        }
        Builtin::Dist => match (args.first(), args.get(1)) {
            (Some(Value::Vec3(a)), Some(Value::Vec3(c))) => Ok(Value::Num(length([a[0] - c[0], a[1] - c[1], a[2] - c[2]]))),
            _ => Ok(Value::Num((num(args, 0, what)? - num(args, 1, what)?).abs())),
        },
        Builtin::Rad => unary(f64::to_radians),
        Builtin::Deg => unary(f64::to_degrees),
    }
}

fn lerp3(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn resolve_index(i: f64, len: usize, allow_end: bool) -> Option<usize> {
    if i.fract() != 0.0 || i.is_nan() {
        return None;
    }
    let len_f = len as f64;
    let idx = if i < 0.0 { len_f + i } else { i };
    let max = if allow_end { len_f } else { len_f - 1.0 };
    (idx >= 0.0 && idx <= max).then_some(idx as usize)
}

fn char_range(len: usize, start: f64, end: f64) -> (usize, usize) {
    let fix = |x: f64| {
        let x = if x < 0.0 { len as f64 + x } else { x };
        x.clamp(0.0, len as f64) as usize
    };
    let (a, b) = (fix(start), fix(end));
    (a, b.max(a))
}

fn map_key(key: &Value) -> Result<Rc<str>, String> {
    match key {
        Value::Str(s) => Ok(s.clone()),
        Value::Num(_) | Value::Bool(_) => Ok(Rc::from(key.to_text())),
        other => Err(format!("a {} cannot be used as a map key", other.type_name())),
    }
}

pub fn method(recv: &Value, name: &str, args: &[Value]) -> Result<Value, String> {
    let what = name;
    match recv {
        Value::Str(s) => string_method(s, name, args),
        Value::List(l) => {
            let mut l = l.try_borrow_mut().map_err(|_| "list is busy".to_string())?;
            let items = &mut l.items;
            Ok(match name {
                "len" => Value::Num(items.len() as f64),
                "push" => {
                    if items.len() + args.len() > MAX_LIST {
                        return Err("push: list too long".into());
                    }
                    items.extend_from_slice(args);
                    Value::Nil
                }
                "pop" => items.pop().unwrap_or_default(),
                "insert" => {
                    let i = num(args, 0, what)?;
                    let Some(i) = resolve_index(i, items.len(), true) else {
                        return Err(format!("insert: index {i} out of range (len {})", items.len()));
                    };
                    if items.len() >= MAX_LIST {
                        return Err("insert: list too long".into());
                    }
                    items.insert(i, args.get(1).cloned().unwrap_or_default());
                    Value::Nil
                }
                "remove" => {
                    let i = num(args, 0, what)?;
                    let Some(i) = resolve_index(i, items.len(), false) else {
                        return Err(format!("remove: index {i} out of range (len {})", items.len()));
                    };
                    if i < items.len() { items.remove(i) } else { Value::Nil }
                }
                "clear" => {
                    items.clear();
                    Value::Nil
                }
                "contains" => Value::Bool(args.first().is_some_and(|v| items.contains(v))),
                "index_of" => args.first().and_then(|v| items.iter().position(|x| x == v)).map_or(Value::Nil, |i| Value::Num(i as f64)),
                "first" => items.first().cloned().unwrap_or_default(),
                "last" => items.last().cloned().unwrap_or_default(),
                "join" => {
                    let sep = if args.is_empty() { "" } else { text(args, 0, what)? };
                    let mut out = String::new();
                    for (i, v) in items.iter().enumerate() {
                        if i > 0 {
                            out.push_str(sep);
                        }
                        out.push_str(&v.to_text());
                        if out.len() > MAX_STR {
                            return Err("join: result too long".into());
                        }
                    }
                    Value::Str(Rc::from(out))
                }
                "slice" => {
                    let len = items.len();
                    let (a, b) = char_range(len, opt_num(args, 0, 0.0, what)?, opt_num(args, 1, len as f64, what)?);
                    Value::list(items.get(a..b).map(<[Value]>::to_vec).unwrap_or_default())
                }
                "copy" => Value::list(items.clone()),
                "reverse" => {
                    items.reverse();
                    Value::Nil
                }
                "sort" => {
                    let all_num = items.iter().all(|v| matches!(v, Value::Num(_)));
                    let all_str = items.iter().all(|v| matches!(v, Value::Str(_)));
                    if !all_num && !all_str {
                        return Err("sort: list must contain only numbers or only strings".into());
                    }
                    items.sort_by(|a, b| match (a, b) {
                        (Value::Num(x), Value::Num(y)) => x.partial_cmp(y).unwrap_or(Ordering::Equal),
                        (Value::Str(x), Value::Str(y)) => x.cmp(y),
                        _ => Ordering::Equal,
                    });
                    Value::Nil
                }
                _ => return Err(format!("list has no method '{name}'")),
            })
        }
        Value::Map(m) => {
            let mut m = m.try_borrow_mut().map_err(|_| "map is busy".to_string())?;
            let entries = &mut m.entries;
            Ok(match name {
                "len" => Value::Num(entries.len() as f64),
                "keys" => Value::list(entries.keys().map(|k| Value::Str(k.clone())).collect()),
                "values" => Value::list(entries.values().cloned().collect()),
                "has" => Value::Bool(entries.contains_key(&map_key(args.first().unwrap_or(&Value::Nil))?)),
                "get" => {
                    let k = map_key(args.first().unwrap_or(&Value::Nil))?;
                    entries.get(&k).cloned().or_else(|| args.get(1).cloned()).unwrap_or_default()
                }
                "remove" => {
                    let k = map_key(args.first().unwrap_or(&Value::Nil))?;
                    entries.remove(&k).unwrap_or_default()
                }
                "clear" => {
                    entries.clear();
                    Value::Nil
                }
                "copy" => Value::map(entries.iter().map(|(k, v)| (k.clone(), v.clone()))),
                _ => return Err(format!("map has no field or method '{name}'")),
            })
        }
        Value::Vec3(v) => {
            let v = *v;
            Ok(match name {
                "len" => Value::Num(length(v)),
                "dist" => {
                    let w = vec(args, 0, what)?;
                    Value::Num(length([v[0] - w[0], v[1] - w[1], v[2] - w[2]]))
                }
                "normalize" => {
                    let l = length(v);
                    if l > 1e-12 { Value::Vec3([v[0] / l, v[1] / l, v[2] / l]) } else { Value::Vec3([0.0; 3]) }
                }
                "dot" => {
                    let w = vec(args, 0, what)?;
                    Value::Num(v[0] * w[0] + v[1] * w[1] + v[2] * w[2])
                }
                "cross" => {
                    let w = vec(args, 0, what)?;
                    Value::Vec3([v[1] * w[2] - v[2] * w[1], v[2] * w[0] - v[0] * w[2], v[0] * w[1] - v[1] * w[0]])
                }
                "lerp" => Value::Vec3(lerp3(v, vec(args, 0, what)?, num(args, 1, what)?)),
                "with_y" => Value::Vec3([v[0], num(args, 0, what)?, v[2]]),
                _ => return Err(format!("vec3 has no method '{name}'")),
            })
        }
        Value::Num(n) => Ok(match name {
            "floor" => Value::Num(n.floor()),
            "round" => Value::Num(n.round()),
            "abs" => Value::Num(n.abs()),
            "fmt" => {
                let prec = opt_num(args, 0, 2.0, what)?.clamp(0.0, 12.0) as usize;
                Value::Str(Rc::from(format!("{n:.prec$}")))
            }
            _ => return Err(format!("number has no method '{name}'")),
        }),
        other => Err(format!("a {} has no method '{name}'", other.type_name())),
    }
}

fn string_method(s: &Rc<str>, name: &str, args: &[Value]) -> Result<Value, String> {
    let what = name;
    let checked =
        |out: String| -> Result<Value, String> { if out.len() > MAX_STR { Err(format!("{what}: result too long")) } else { Ok(Value::Str(Rc::from(out))) } };
    match name {
        "len" => Ok(Value::Num(s.chars().count() as f64)),
        "upper" => checked(s.to_uppercase()),
        "lower" => checked(s.to_lowercase()),
        "trim" => Ok(Value::str(s.trim())),
        "sub" => {
            let len = s.chars().count();
            let (a, b) = char_range(len, opt_num(args, 0, 0.0, what)?, opt_num(args, 1, len as f64, what)?);
            Ok(Value::Str(Rc::from(s.chars().skip(a).take(b - a).collect::<String>())))
        }
        "find" => {
            let needle = text(args, 0, what)?;
            Ok(s.find(needle).map_or(Value::Nil, |byte| Value::Num(s.get(..byte).map_or(0, |p| p.chars().count()) as f64)))
        }
        "contains" => Ok(Value::Bool(s.contains(text(args, 0, what)?))),
        "starts_with" => Ok(Value::Bool(s.starts_with(text(args, 0, what)?))),
        "ends_with" => Ok(Value::Bool(s.ends_with(text(args, 0, what)?))),
        "split" => {
            let sep = text(args, 0, what)?;
            let parts: Vec<Value> =
                if sep.is_empty() { s.chars().map(|c| Value::Str(Rc::from(c.to_string()))).collect() } else { s.split(sep).map(Value::str).collect() };
            Ok(Value::list(parts))
        }
        "replace" => {
            let (from, to) = (text(args, 0, what)?, text(args, 1, what)?);
            if from.is_empty() {
                return Ok(Value::Str(s.clone()));
            }
            let grows = to.len().saturating_sub(from.len()).saturating_mul(s.matches(from).count());
            if s.len().saturating_add(grows) > MAX_STR {
                return Err("replace: result too long".into());
            }
            Ok(Value::Str(Rc::from(s.replace(from, to))))
        }
        "repeat" => {
            let n = num(args, 0, what)?.max(0.0);
            if s.len() as f64 * n > MAX_STR as f64 {
                return Err("repeat: result too long".into());
            }
            Ok(Value::Str(Rc::from(s.repeat(n as usize))))
        }
        "format" => checked(format_text(s, args)?),
        _ => Err(format!("string has no method '{name}'")),
    }
}

pub fn get_field(obj: &Value, name: &str) -> Result<Value, String> {
    match obj {
        Value::Map(m) => Ok(m.try_borrow().ok().and_then(|m| m.entries.get(name).cloned()).unwrap_or_default()),
        Value::Vec3([x, y, z]) => match name {
            "x" => Ok(Value::Num(*x)),
            "y" => Ok(Value::Num(*y)),
            "z" => Ok(Value::Num(*z)),
            _ => Err(format!("vec3 has no field '{name}' (use x, y or z)")),
        },
        other => Err(format!("cannot read field '{name}' of a {}", other.type_name())),
    }
}

pub fn set_field(obj: &Value, name: &str, v: Value) -> Result<(), String> {
    match obj {
        Value::Map(m) => {
            m.try_borrow_mut().map_err(|_| "map is busy".to_string())?.entries.insert(Rc::from(name), v);
            Ok(())
        }
        Value::Vec3(_) => Err(format!("vec3 values are immutable; build a new one, e.g. p = vec3(p.x, p.y, p.z) with your change to '{name}'")),
        other => Err(format!("cannot set field '{name}' on a {}", other.type_name())),
    }
}

pub fn get_index(obj: &Value, key: &Value) -> Result<Value, String> {
    match (obj, key) {
        (Value::List(l), Value::Num(i)) => {
            let l = l.try_borrow().map_err(|_| "list is busy".to_string())?;
            resolve_index(*i, l.items.len(), false)
                .and_then(|i| l.items.get(i).cloned())
                .ok_or_else(|| format!("list index {} out of range (len {})", Value::Num(*i), l.items.len()))
        }
        (Value::Map(m), k) => {
            let k = map_key(k)?;
            Ok(m.try_borrow().ok().and_then(|m| m.entries.get(&k).cloned()).unwrap_or_default())
        }
        (Value::Str(s), Value::Num(i)) => {
            let len = s.chars().count();
            resolve_index(*i, len, false)
                .and_then(|i| s.chars().nth(i))
                .map(|c| Value::Str(Rc::from(c.to_string())))
                .ok_or_else(|| format!("string index {} out of range (len {len})", Value::Num(*i)))
        }
        (Value::Vec3(v), Value::Num(i)) => match *i as i64 {
            0 => Ok(Value::Num(v[0])),
            1 => Ok(Value::Num(v[1])),
            2 => Ok(Value::Num(v[2])),
            _ => Err("vec3 index must be 0, 1 or 2".into()),
        },
        (o, k) => Err(format!("cannot index a {} with a {}", o.type_name(), k.type_name())),
    }
}

pub fn set_index(obj: &Value, key: &Value, v: Value) -> Result<(), String> {
    match (obj, key) {
        (Value::List(l), Value::Num(i)) => {
            let mut l = l.try_borrow_mut().map_err(|_| "list is busy".to_string())?;
            let len = l.items.len();
            let slot = resolve_index(*i, len, false).and_then(|i| l.items.get_mut(i));
            match slot {
                Some(s) => {
                    *s = v;
                    Ok(())
                }
                None => Err(format!("list index {} out of range (len {len})", Value::Num(*i))),
            }
        }
        (Value::Map(m), k) => {
            let k = map_key(k)?;
            m.try_borrow_mut().map_err(|_| "map is busy".to_string())?.entries.insert(k, v);
            Ok(())
        }
        (o, k) => Err(format!("cannot assign into a {} with a {} index", o.type_name(), k.type_name())),
    }
}
