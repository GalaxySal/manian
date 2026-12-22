//! The package behind the installer: a compressed blob appended to the program, found through its last bytes.
use std::ffi::c_void;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::ptr::null_mut;

type Ptr = *mut c_void;
const MARK: &[u8; 8] = b"MNPACK01";
const TAIL: usize = 40;
/// The strongest method Windows offers for data of this kind.
const LZMS: u32 = 5;

#[link(name = "cabinet", kind = "raw-dylib")]
unsafe extern "system" {
    fn CreateCompressor(method: u32, memory: Ptr, out: *mut Ptr) -> i32;
    fn Compress(h: Ptr, data: *const u8, n: usize, out: *mut u8, room: usize, used: *mut usize) -> i32;
    fn CloseCompressor(h: Ptr) -> i32;
    fn CreateDecompressor(method: u32, memory: Ptr, out: *mut Ptr) -> i32;
    fn Decompress(h: Ptr, data: *const u8, n: usize, out: *mut u8, room: usize, used: *mut usize) -> i32;
    fn CloseDecompressor(h: Ptr) -> i32;
}

pub struct File {
    pub name: String,
    pub data: Vec<u8>,
}

fn sum(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf2_9ce4_8422_2325, |h, v| (h ^ u64::from(*v)).wrapping_mul(0x100_0000_01b3))
}
fn squeeze(data: &[u8]) -> Option<Vec<u8>> {
    let (mut h, mut used) = (null_mut(), 0);
    let mut out = vec![0u8; data.len() + data.len() / 8 + 4096];
    unsafe {
        if CreateCompressor(LZMS, null_mut(), &mut h) == 0 {
            return None;
        }
        let good = Compress(h, data.as_ptr(), data.len(), out.as_mut_ptr(), out.len(), &mut used) != 0;
        CloseCompressor(h);
        good.then(|| {
            out.truncate(used);
            out
        })
    }
}
fn expand(data: &[u8], size: usize) -> Option<Vec<u8>> {
    let (mut h, mut used) = (null_mut(), 0);
    let mut out = vec![0u8; size];
    unsafe {
        if CreateDecompressor(LZMS, null_mut(), &mut h) == 0 {
            return None;
        }
        let good = Decompress(h, data.as_ptr(), data.len(), out.as_mut_ptr(), size, &mut used) != 0;
        CloseDecompressor(h);
        (good && used == size).then_some(out)
    }
}
/// A name that stays inside the folder it is unpacked into.
fn tame(name: &str) -> bool {
    !name.is_empty() && Path::new(name).components().all(|c| matches!(c, Component::Normal(_)))
}

/// Appends the files to a program.
pub fn seal(stub: &[u8], files: &[File]) -> Option<Vec<u8>> {
    let mut raw = Vec::new();
    for f in files {
        raw.extend((f.name.len() as u32).to_le_bytes());
        raw.extend((f.data.len() as u64).to_le_bytes());
        raw.extend(f.name.as_bytes());
        raw.extend(&f.data);
    }
    let packed = squeeze(&raw)?;
    let mut out = stub.to_vec();
    out.extend(&packed);
    for v in [stub.len() as u64, packed.len() as u64, raw.len() as u64, sum(&packed)] {
        out.extend(v.to_le_bytes());
    }
    out.extend(MARK);
    Some(out)
}
/// Start of the package and its unpacked size, if the program carries one.
pub fn find(exe: &[u8]) -> Option<(usize, usize)> {
    let tail = exe.get(exe.len().checked_sub(TAIL)?..)?;
    let num = |i: usize| tail.get(i * 8..i * 8 + 8)?.try_into().ok().map(u64::from_le_bytes).map(|v| v as usize);
    (tail.ends_with(MARK) && num(0)?.checked_add(num(1)?)? == exe.len() - TAIL).then_some((num(0)?, num(2)?))
}
pub fn unpack(exe: &[u8]) -> Option<Vec<File>> {
    let (start, size) = find(exe)?;
    let end = exe.len() - TAIL;
    let packed = exe.get(start..end)?;
    if exe.get(end + 24..end + 32)? != sum(packed).to_le_bytes() || size > 1 << 31 {
        return None;
    }
    let raw = expand(packed, size)?;
    let mut rest = raw.as_slice();
    let mut files = Vec::new();
    while !rest.is_empty() {
        let n = u32::from_le_bytes(rest.get(..4)?.try_into().ok()?) as usize;
        let len = usize::try_from(u64::from_le_bytes(rest.get(4..12)?.try_into().ok()?)).ok()?;
        let name = String::from_utf8(rest.get(12..)?.get(..n)?.to_vec()).ok()?;
        let data = rest.get(12 + n..)?.get(..len)?.to_vec();
        if !tame(&name) {
            return None;
        }
        files.push(File { name, data });
        rest = rest.get(12 + n + len..)?;
    }
    Some(files)
}

const LIST: &str = "installed.txt";
fn beside(p: &Path) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(".new");
    s.into()
}
/// Writes everything next to its final place first, then swaps it in, so that a failure leaves an old version whole.
pub fn install(dir: &Path, files: &[File], step: &dyn Fn(f32)) -> io::Result<()> {
    let total = files.iter().map(|f| f.data.len()).sum::<usize>().max(1) as f32;
    let mut done = 0;
    let mut fresh = Vec::new();
    let written = files.iter().try_for_each(|f| {
        let to = dir.join(&f.name);
        if let Some(p) = to.parent() {
            std::fs::create_dir_all(p)?;
        }
        let temp = beside(&to);
        fresh.push(temp.clone());
        std::fs::write(&temp, &f.data)?;
        done += f.data.len();
        step(done as f32 / total * 0.9);
        Ok(())
    });
    let swapped = written.and_then(|()| {
        // A running game keeps its program locked; find that out before anything is replaced.
        for f in files {
            let to = dir.join(&f.name);
            if to.exists() {
                std::fs::OpenOptions::new().write(true).open(&to)?;
            }
        }
        files.iter().try_for_each(|f| std::fs::rename(beside(&dir.join(&f.name)), dir.join(&f.name)))
    });
    if swapped.is_err() {
        for t in fresh {
            let _ = std::fs::remove_file(t);
        }
        return swapped;
    }
    let list: String = files.iter().map(|f| f.name.clone() + "\n").collect();
    std::fs::write(dir.join(LIST), list)?;
    step(1.0);
    Ok(())
}
/// Removes only what was installed; saves go too when asked, and folders only once they are empty.
pub fn remove(dir: &Path, saves: bool) -> io::Result<()> {
    let list = std::fs::read_to_string(dir.join(LIST))?;
    let names: Vec<&str> = list.lines().filter(|n| tame(n)).collect();
    for n in &names {
        match std::fs::remove_file(dir.join(n)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    let save = dir.join("save");
    let _ = std::fs::remove_dir_all(save.join("shaders"));
    if saves && save.is_dir() {
        std::fs::remove_dir_all(&save)?;
    }
    std::fs::remove_file(dir.join(LIST))?;
    for n in names {
        if let Some(p) = Path::new(n).parent().filter(|p| !p.as_os_str().is_empty()) {
            let _ = std::fs::remove_dir(dir.join(p));
        }
    }
    let _ = std::fs::remove_dir(&save);
    let _ = std::fs::remove_dir(dir);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files() -> Vec<File> {
        vec![File { name: "a.txt".into(), data: b"merhaba".to_vec() }, File { name: "mods/b.bin".into(), data: (0..200_000u32).map(|v| (v / 7) as u8).collect() }]
    }
    #[test]
    fn a_package_comes_back_whole() {
        let sealed = seal(b"stub", &files()).unwrap_or_default();
        assert!(sealed.len() < 60_000);
        let back = unpack(&sealed).unwrap_or_default();
        assert!(back.len() == 2 && back.iter().zip(files()).all(|(a, b)| a.name == b.name && a.data == b.data));
        let mut hurt = sealed.clone();
        if let Some(b) = hurt.get_mut(40) {
            *b ^= 1;
        }
        assert!(unpack(&hurt).is_none() && find(b"MZ plain program").is_none());
    }
    #[test]
    fn names_cannot_escape() {
        assert!(tame("mods/x.mn") && !tame("../x") && !tame("C:\\x") && !tame("/x") && !tame(""));
    }
    #[test]
    fn install_then_remove_leaves_other_files() -> io::Result<()> {
        let dir = std::env::temp_dir().join(format!("manian-pack-{}", std::process::id()));
        install(&dir, &files(), &|_| {})?;
        install(&dir, &files(), &|_| {})?;
        std::fs::create_dir_all(dir.join("save"))?;
        std::fs::write(dir.join("save/slot.txt"), "money=5")?;
        std::fs::write(dir.join("mine.txt"), "x")?;
        remove(&dir, false)?;
        assert!(dir.join("mine.txt").exists() && dir.join("save/slot.txt").exists() && !dir.join("a.txt").exists() && !dir.join("mods").exists());
        std::fs::remove_dir_all(&dir)
    }
}
