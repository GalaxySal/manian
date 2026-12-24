//! Shared by the launcher and the installer: a small painted window, Windows shell calls and the package format.
mod gdi;
mod gpu;
mod motion;
pub mod pack;
pub mod paint;
pub mod system;
pub mod window;

use std::collections::BTreeMap;
use std::path::Path;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const OWN: [&str; 2] = [
    "Bağımsız, özgün bir oyun. Rockstar Games, Take-Two veya başka bir şirketle bağlantısı ya da onayı yoktur.",
    "An independent, original game. Not affiliated with or endorsed by Rockstar Games, Take-Two or any other company.",
];
pub const GAME: &str = "manian.exe";
pub const LAUNCHER: &str = "launcher.exe";

pub fn read_map(path: &Path) -> BTreeMap<String, String> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    text.lines().filter_map(|l| l.split_once('=')).map(|(a, b)| (a.trim().to_string(), b.trim().to_string())).collect()
}
pub fn write_map(path: &Path, m: &BTreeMap<String, String>) -> std::io::Result<()> {
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p)?;
    }
    let text: String = m.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
    let temp = path.with_extension("txt.new");
    std::fs::write(&temp, text)?;
    std::fs::rename(&temp, path)
}
/// Folder this program was started from.
pub fn here() -> std::path::PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default()
}
