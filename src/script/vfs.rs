use std::path::PathBuf;

pub struct Vfs {
    roots: Vec<PathBuf>,
}

impl Vfs {
    pub fn new(roots: Vec<PathBuf>) -> Vfs {
        Vfs { roots }
    }
    pub fn add_root_front(&mut self, root: PathBuf) {
        self.roots.insert(0, root);
    }
    pub fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.roots.iter().find_map(|r| std::fs::read(r.join(path)).ok())
    }
    pub fn read_string(&self, path: &str) -> Option<String> {
        self.read(path).and_then(|b| String::from_utf8(b).ok())
    }
    pub fn list(&self, dir: &str, ext: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for r in &self.roots {
            let Ok(rd) = std::fs::read_dir(r.join(dir)) else { continue };
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if name.ends_with(ext) {
                    let p = format!("{dir}/{name}");
                    if !out.contains(&p) {
                        out.push(p);
                    }
                }
            }
        }
        out.sort();
        out
    }
}
