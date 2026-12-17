use super::vfs::Vfs;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct ModInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub priority: i32,
    pub enabled: bool,
    pub root: PathBuf,
}

pub struct ModManager {
    pub mods: Vec<ModInfo>,
}

impl ModManager {
    pub fn scan(dir: &std::path::Path) -> ModManager {
        let _ = dir;
        ModManager { mods: Vec::new() }
    }
    pub fn apply(&self, vfs: &mut Vfs) {
        for m in self.mods.iter().filter(|m| m.enabled) {
            vfs.add_root_front(m.root.clone());
        }
    }
}
