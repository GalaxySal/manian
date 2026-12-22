use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub enum Json {
    Null,
    Num(f64),
    Str(String),
    List(Vec<Json>),
    Map(BTreeMap<String, Json>),
}
impl Json {
    pub fn get(&self, k: &str) -> &Json {
        if let Json::Map(m) = self { m.get(k).unwrap_or(&Json::Null) } else { &Json::Null }
    }
    pub fn map(&self) -> impl Iterator<Item = (&String, &Json)> {
        let m = if let Json::Map(m) = self { Some(m) } else { None };
        m.into_iter().flatten()
    }
    pub fn list(&self) -> &[Json] {
        if let Json::List(l) = self { l } else { &[] }
    }
    pub fn num(&self) -> f64 {
        if let Json::Num(n) = self { *n } else { 0.0 }
    }
    pub fn str(&self) -> &str {
        if let Json::Str(s) = self { s } else { "" }
    }
    pub fn parse(text: &str) -> Json {
        value(text.as_bytes(), &mut 0)
    }
}
fn skip(b: &[u8], i: &mut usize) -> u8 {
    while b.get(*i).is_some_and(|c| c.is_ascii_whitespace() || *c == b',' || *c == b':') {
        *i += 1;
    }
    b.get(*i).copied().unwrap_or(0)
}
fn text(b: &[u8], i: &mut usize) -> String {
    *i += 1;
    let mut s = Vec::new();
    while let Some(c) = b.get(*i) {
        *i += 1;
        match c {
            b'"' => break,
            b'\\' => {
                s.extend(b.get(*i));
                *i += 1;
            }
            c => s.push(*c),
        }
    }
    String::from_utf8_lossy(&s).into_owned()
}
fn value(b: &[u8], i: &mut usize) -> Json {
    match skip(b, i) {
        b'{' => {
            *i += 1;
            let mut m = BTreeMap::new();
            while skip(b, i) == b'"' {
                let k = text(b, i);
                m.insert(k, value(b, i));
            }
            *i += 1;
            Json::Map(m)
        }
        b'[' => {
            *i += 1;
            let mut l = Vec::new();
            while !matches!(skip(b, i), b']' | 0) {
                l.push(value(b, i));
            }
            *i += 1;
            Json::List(l)
        }
        b'"' => Json::Str(text(b, i)),
        0 => Json::Null,
        _ => {
            let s = *i;
            while b.get(*i).is_some_and(|c| c.is_ascii_alphanumeric() || b"+-.".contains(c)) {
                *i += 1;
            }
            if *i == s {
                *i += 1;
            }
            std::str::from_utf8(&b[s..*i]).ok().and_then(|t| t.parse().ok()).map_or(Json::Null, Json::Num)
        }
    }
}
