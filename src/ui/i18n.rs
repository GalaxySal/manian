use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Lang {
    #[default]
    Tr,
    En,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::Tr => "tr",
            Lang::En => "en",
        }
    }
    pub fn parse(s: &str) -> Option<Lang> {
        match s.trim().to_ascii_lowercase().as_str() {
            "tr" => Some(Lang::Tr),
            "en" => Some(Lang::En),
            _ => None,
        }
    }
}

struct Tables {
    current: Lang,
    tr: HashMap<String, String>,
    en: HashMap<String, String>,
}

fn parse_table(src: &str) -> HashMap<String, String> {
    src.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().to_string(), v.trim().replace("\\n", "\n")))
        .collect()
}

fn tables() -> &'static RwLock<Tables> {
    static T: OnceLock<RwLock<Tables>> = OnceLock::new();
    T.get_or_init(|| {
        RwLock::new(Tables {
            current: Lang::Tr,
            tr: parse_table(include_str!("../../assets/lang/tr.txt")),
            en: parse_table(include_str!("../../assets/lang/en.txt")),
        })
    })
}

pub fn set_lang(l: Lang) {
    if let Ok(mut t) = tables().write() {
        t.current = l;
    }
}

pub fn lang() -> Lang {
    tables().read().map(|t| t.current).unwrap_or_default()
}

pub fn override_entry(l: Lang, key: &str, value: &str) {
    if let Ok(mut t) = tables().write() {
        let map = match l {
            Lang::Tr => &mut t.tr,
            Lang::En => &mut t.en,
        };
        map.insert(key.to_string(), value.to_string());
    }
}

pub fn tr(key: &str) -> String {
    let Ok(t) = tables().read() else { return key.to_string() };
    let (primary, fallback) = match t.current {
        Lang::Tr => (&t.tr, &t.en),
        Lang::En => (&t.en, &t.tr),
    };
    primary.get(key).or_else(|| fallback.get(key)).cloned().unwrap_or_else(|| key.to_string())
}
