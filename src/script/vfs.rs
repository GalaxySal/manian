use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

const MAX_FILE_BYTES: u64 = 256 << 20;

pub struct Vfs {
    roots: Vec<PathBuf>,
}

impl Vfs {
    pub fn new(roots: Vec<PathBuf>) -> Vfs {
        Vfs { roots }
    }

    pub fn with_default_roots() -> Vfs {
        let mut roots: Vec<PathBuf> = Vec::new();
        if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
            roots.push(dir.join("assets"));
        }
        if let Ok(cwd) = std::env::current_dir() {
            roots.push(cwd.join("assets"));
        }
        roots.dedup();
        roots.retain(|r| r.is_dir());
        Vfs { roots }
    }

    pub fn add_root_front(&mut self, root: PathBuf) {
        self.roots.insert(0, root);
    }

    pub fn add_root_back(&mut self, root: PathBuf) {
        self.roots.push(root);
    }

    pub fn roots(&self) -> &[PathBuf] {
        &self.roots
    }

    pub fn sanitize(path: &str) -> Option<PathBuf> {
        if path.is_empty() || path.contains(['\0', ':']) || path.starts_with(['/', '\\']) {
            return None;
        }
        let mut out = PathBuf::new();
        for part in path.split(['/', '\\']) {
            match part {
                "" | "." => {}
                ".." => return None,
                p => out.push(p),
            }
        }
        let relative = out.components().all(|c| matches!(c, Component::Normal(_)));
        (relative && out.components().next().is_some()).then_some(out)
    }

    pub fn resolve(&self, path: &str) -> Option<PathBuf> {
        let rel = Vfs::sanitize(path)?;
        self.roots.iter().map(|r| r.join(&rel)).find(|p| p.is_file())
    }

    pub fn exists(&self, path: &str) -> bool {
        self.resolve(path).is_some()
    }

    pub fn read(&self, path: &str) -> Option<Vec<u8>> {
        let full = self.resolve(path)?;
        let len = std::fs::metadata(&full).ok()?.len();
        if len > MAX_FILE_BYTES {
            return None;
        }
        std::fs::read(full).ok()
    }

    pub fn read_string(&self, path: &str) -> Option<String> {
        self.read(path).and_then(|b| String::from_utf8(b).ok())
    }

    pub fn list(&self, dir: &str, ext: &str) -> Vec<String> {
        let rel = if dir.is_empty() { Some(PathBuf::new()) } else { Vfs::sanitize(dir) };
        let Some(rel) = rel else {
            return Vec::new();
        };
        let prefix: String = rel.components().filter_map(|c| c.as_os_str().to_str()).collect::<Vec<_>>().join("/");
        let ext = ext.to_ascii_lowercase();
        let mut seen: HashSet<String> = HashSet::new();
        let mut out: Vec<String> = Vec::new();
        for r in &self.roots {
            let Ok(rd) = std::fs::read_dir(r.join(&rel)) else { continue };
            for e in rd.flatten() {
                if !e.file_type().is_ok_and(|t| t.is_file()) {
                    continue;
                }
                let Some(name) = e.file_name().to_str().map(str::to_string) else { continue };
                let lower = name.to_ascii_lowercase();
                if !lower.ends_with(&ext) || !seen.insert(lower) {
                    continue;
                }
                out.push(if prefix.is_empty() { name } else { format!("{prefix}/{name}") });
            }
        }
        out.sort();
        out
    }
}
