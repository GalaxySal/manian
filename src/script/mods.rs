use super::SCRIPT_EXT;
use super::vfs::Vfs;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const MAX_MODS: usize = 512;
const MAX_FILES_PER_MOD: usize = 20_000;
const MAX_DEPTH: u32 = 12;
const MAX_INI_BYTES: u64 = 64 << 10;

#[derive(Clone, Debug, PartialEq)]
pub struct ModInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub priority: i32,
    pub enabled: bool,
    pub root: PathBuf,
    pub description: String,
    pub scripts: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Conflict {
    pub path: String,
    pub mods: Vec<String>,
    pub winner: String,
}

pub struct ModManager {
    pub mods: Vec<ModInfo>,
    pub conflicts: Vec<Conflict>,
    pub warnings: Vec<String>,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')) && !id.starts_with('.')
}

fn parse_bool(v: &str) -> Option<bool> {
    match v.to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" | "evet" => Some(true),
        "0" | "false" | "no" | "off" | "hayır" | "hayir" => Some(false),
        _ => None,
    }
}

pub fn parse_ini(id: &str, root: PathBuf, text: &str, warnings: &mut Vec<String>) -> ModInfo {
    let mut m = ModInfo {
        id: id.to_string(),
        name: id.to_string(),
        version: "0.0.0".into(),
        author: String::new(),
        priority: 0,
        enabled: true,
        root,
        description: String::new(),
        scripts: Vec::new(),
    };
    for (n, raw) in text.lines().enumerate() {
        let line = raw.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with([';', '#']) || (line.starts_with('[') && line.ends_with(']')) {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            warnings.push(format!("{id}/mod.ini:{}: expected 'key = value'", n + 1));
            continue;
        };
        let v = v.trim().trim_matches('"').to_string();
        match k.trim().to_ascii_lowercase().as_str() {
            "name" => m.name = v,
            "version" => m.version = v,
            "author" => m.author = v,
            "description" => m.description = v,
            "priority" => match v.parse::<i32>() {
                Ok(p) => m.priority = p,
                Err(_) => warnings.push(format!("{id}/mod.ini:{}: priority must be a whole number", n + 1)),
            },
            "enabled" => match parse_bool(&v) {
                Some(b) => m.enabled = b,
                None => warnings.push(format!("{id}/mod.ini:{}: enabled must be true or false", n + 1)),
            },
            other => warnings.push(format!("{id}/mod.ini:{}: unknown key '{other}'", n + 1)),
        }
    }
    m
}

fn collect_files(root: &Path, rel: &str, depth: u32, out: &mut Vec<String>) {
    if depth > MAX_DEPTH || out.len() >= MAX_FILES_PER_MOD {
        return;
    }
    let dir = if rel.is_empty() { root.to_path_buf() } else { root.join(rel) };
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let Some(name) = e.file_name().to_str().map(str::to_string) else { continue };
        let path = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() {
            collect_files(root, &path, depth + 1, out);
        } else if ft.is_file() && !(rel.is_empty() && name.eq_ignore_ascii_case("mod.ini")) {
            out.push(path);
        }
        if out.len() >= MAX_FILES_PER_MOD {
            return;
        }
    }
}

impl ModManager {
    pub fn scan(dir: &std::path::Path) -> ModManager {
        let mut mm = ModManager { mods: Vec::new(), conflicts: Vec::new(), warnings: Vec::new() };
        let Ok(rd) = std::fs::read_dir(dir) else {
            return mm;
        };
        for e in rd.flatten() {
            if !e.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let Some(id) = e.file_name().to_str().map(str::to_string) else { continue };
            if !valid_id(&id) {
                mm.warnings.push(format!("skipping mod folder '{id}': use only letters, digits, '_', '-' and '.'"));
                continue;
            }
            if mm.mods.len() >= MAX_MODS {
                mm.warnings.push(format!("too many mods; ignoring '{id}'"));
                continue;
            }
            let root = e.path();
            let ini = root.join("mod.ini");
            let text = match std::fs::metadata(&ini) {
                Ok(md) if md.len() <= MAX_INI_BYTES => std::fs::read_to_string(&ini).unwrap_or_default(),
                Ok(_) => {
                    mm.warnings.push(format!("{id}/mod.ini is too large"));
                    String::new()
                }
                Err(_) => {
                    mm.warnings.push(format!("{id} has no mod.ini; using defaults"));
                    String::new()
                }
            };
            let mut info = parse_ini(&id, root, &text, &mut mm.warnings);
            let mut scripts = Vec::new();
            collect_files(&info.root, "scripts", 1, &mut scripts);
            scripts.retain(|s| s.to_ascii_lowercase().ends_with(SCRIPT_EXT));
            info.scripts = scripts;
            mm.mods.push(info);
        }
        mm.sort();
        mm.find_conflicts();
        mm
    }

    fn sort(&mut self) {
        self.mods.sort_by(|a, b| a.priority.cmp(&b.priority).then_with(|| a.id.cmp(&b.id)));
    }

    pub fn find_conflicts(&mut self) {
        let mut owners: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for m in self.mods.iter().filter(|m| m.enabled) {
            let mut files = Vec::new();
            collect_files(&m.root, "", 0, &mut files);
            for f in files {
                owners.entry(f.to_ascii_lowercase()).or_default().push(m.id.clone());
            }
        }
        self.conflicts = owners
            .into_iter()
            .filter(|(_, ids)| ids.len() > 1)
            .filter_map(|(path, mods)| {
                let winner = mods.last()?.clone();
                Some(Conflict { path, mods, winner })
            })
            .collect();
    }

    pub fn apply(&self, vfs: &mut Vfs) {
        for m in self.mods.iter().filter(|m| m.enabled) {
            vfs.add_root_front(m.root.clone());
        }
    }

    pub fn load_order(&self) -> impl Iterator<Item = &ModInfo> {
        self.mods.iter().rev()
    }

    pub fn get(&self, id: &str) -> Option<&ModInfo> {
        self.mods.iter().find(|m| m.id == id)
    }

    pub fn set_enabled(&mut self, id: &str, enabled: bool) -> bool {
        let Some(m) = self.mods.iter_mut().find(|m| m.id == id) else {
            return false;
        };
        m.enabled = enabled;
        self.find_conflicts();
        true
    }

    pub fn set_priority(&mut self, id: &str, priority: i32) -> bool {
        let Some(m) = self.mods.iter_mut().find(|m| m.id == id) else {
            return false;
        };
        m.priority = priority;
        self.sort();
        self.find_conflicts();
        true
    }

    pub fn save_ini(&self, id: &str) -> std::io::Result<()> {
        let Some(m) = self.get(id) else {
            return Err(std::io::Error::new(std::io::ErrorKind::NotFound, format!("no mod '{id}'")));
        };
        let clean = |s: &str| s.replace(['\r', '\n'], " ");
        let text = format!(
            "[mod]\nname = {}\nversion = {}\nauthor = {}\npriority = {}\nenabled = {}\ndescription = {}\n",
            clean(&m.name),
            clean(&m.version),
            clean(&m.author),
            m.priority,
            m.enabled,
            clean(&m.description)
        );
        std::fs::write(m.root.join("mod.ini"), text)
    }
}
