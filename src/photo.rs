//! Photographs taken with the phone: plain PNG files that any viewer opens.
use crate::ffi;
use crate::math::*;
use std::path::{Path, PathBuf};

pub const FOLDER: &str = "save/photos";
pub struct Picture {
    pub size: [u32; 2],
    pub rgba: Vec<u8>,
}

fn crc(parts: &[&[u8]]) -> u32 {
    let mut c = !0u32;
    for b in parts.iter().flat_map(|p| p.iter()) {
        c ^= u32::from(*b);
        for _ in 0..8 {
            c = c >> 1 ^ if c & 1 == 1 { 0xEDB8_8320 } else { 0 };
        }
    }
    !c
}
fn adler(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for part in data.chunks(5000) {
        for v in part {
            a += u32::from(*v);
            b += a;
        }
        (a, b) = (a % 65521, b % 65521);
    }
    b << 16 | a
}

/// Halves a picture until it is no wider than `limit`.
pub fn shrink(mut p: Picture, limit: u32) -> Picture {
    while p.size[0] > limit {
        let [w, h] = p.size.map(|v| v as usize);
        let (nw, nh) = (w / 2, h / 2);
        let mut out = Vec::with_capacity(nw * nh * 4);
        for (top, low) in p.rgba.chunks_exact(w * 4).step_by(2).zip(p.rgba.chunks_exact(w * 4).skip(1).step_by(2)).take(nh) {
            for (a, b) in top.as_chunks::<8>().0.iter().zip(low.as_chunks::<8>().0) {
                for c in 0..4 {
                    let sum: u32 = [a, b].iter().flat_map(|r| r.iter().skip(c).step_by(4)).map(|v| u32::from(*v)).sum();
                    out.push((sum / 4) as u8);
                }
            }
        }
        p = Picture { size: [nw as u32, nh as u32], rgba: out };
    }
    p
}

pub fn encode(p: &Picture) -> Vec<u8> {
    let row = p.size[0] as usize * 4;
    let mut raw = Vec::with_capacity((row + 1) * p.size[1] as usize);
    for line in p.rgba.chunks_exact(row) {
        raw.push(0);
        raw.extend(line.as_chunks::<4>().0.iter().flat_map(|c| [c[0], c[1], c[2], 255]));
    }
    let mut z = vec![0x78, 0x01];
    let blocks = raw.chunks(65535).count();
    for (i, b) in raw.chunks(65535).enumerate() {
        z.push(u8::from(i + 1 == blocks));
        z.extend((b.len() as u16).to_le_bytes());
        z.extend((!(b.len() as u16)).to_le_bytes());
        z.extend(b);
    }
    z.extend(adler(&raw).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut head: Vec<u8> = p.size.iter().flat_map(|v| v.to_be_bytes()).collect();
    head.extend([8, 6, 0, 0, 0]);
    for (kind, data) in [(b"IHDR", &head), (b"IDAT", &z), (b"IEND", &Vec::new())] {
        out.extend((data.len() as u32).to_be_bytes());
        out.extend(kind);
        out.extend(data);
        out.extend(crc(&[kind, data]).to_be_bytes());
    }
    out
}
/// Reads back a file written by `encode`; anything else gives nothing.
pub fn decode(b: &[u8]) -> Option<Picture> {
    let num = |at: usize| b.get(at..at + 4)?.try_into().ok().map(u32::from_be_bytes);
    let size = [num(16)?, num(20)?];
    let [w, h] = size.map(|v| v as usize);
    if !b.starts_with(b"\x89PNG") || w == 0 || h == 0 || w > 8192 || h > 8192 || b.get(24..26)? != [8, 6] || b.get(37..41)? != b"IDAT" {
        return None;
    }
    let mut z = b.get(43..)?;
    let mut raw = Vec::with_capacity((w * 4 + 1) * h);
    loop {
        let (last, kind) = (z.first()? & 1, z.first()? >> 1);
        let n = usize::from(u16::from_le_bytes([*z.get(1)?, *z.get(2)?]));
        if kind != 0 {
            return None;
        }
        raw.extend(z.get(5..5 + n)?);
        z = z.get(5 + n..)?;
        if last == 1 {
            break;
        }
    }
    let rgba: Vec<u8> = raw.chunks_exact(w * 4 + 1).flat_map(|l| l.iter().skip(1).copied()).collect();
    (rgba.len() == w * h * 4).then_some(Picture { size, rgba })
}

/// Files in the album, newest first.
fn album() -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(FOLDER).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "png")).collect();
    all.sort_by(|a, b| b.cmp(a));
    all
}
pub fn store(p: &Picture) -> Option<PathBuf> {
    std::fs::create_dir_all(FOLDER).ok()?;
    let last = album().first().and_then(|p| p.file_stem()?.to_str()?.parse::<u32>().ok()).unwrap_or(0);
    let path = Path::new(FOLDER).join(format!("{:05}.png", last + 1));
    std::fs::write(&path, encode(p)).ok()?;
    Some(path)
}

/// Photographs held as textures, shared by the phone and the laptop.
#[derive(Default)]
pub struct Album {
    pub list: Vec<Shot>,
    loaded: bool,
}
pub struct Shot {
    pub path: PathBuf,
    pub texture: u32,
    pub size: [u32; 2],
    /// A few coarse colours, row by row.
    mood: Vec<[u8; 4]>,
}
/// Columns and rows of the coarse colours.
const MOOD: [usize; 2] = [8, 5];
impl Shot {
    fn new(path: PathBuf, p: Picture) -> Self {
        let p = shrink(p, 480);
        let [w, h] = p.size.map(|v| v as usize);
        let pick = |i: usize, j: usize| p.rgba.as_chunks::<4>().0.get((j * 2 + 1) * h / (MOOD[1] * 2) * w + (i * 2 + 1) * w / (MOOD[0] * 2)).copied().unwrap_or_default();
        let mood = (0..MOOD[1]).flat_map(|j| (0..MOOD[0]).map(move |i| (i, j))).map(|(i, j)| pick(i, j)).collect();
        Self { path, texture: ffi::texture(p.size[0], p.size[1], 0, 1, Some(&p.rgba)), size: p.size, mood }
    }
    /// Rough colour of the picture at a point of its frame, both from 0 to 1.
    pub fn colour(&self, u: f32, v: f32) -> V3 {
        let cell = |t: f32, n: usize| ((t * n as f32) as usize).min(n - 1);
        let c = self.mood.at(cell(v, MOOD[1]) * MOOD[0] + cell(u, MOOD[0]));
        v3(f32::from(c[0]), f32::from(c[1]), f32::from(c[2])) * (1.0 / 255.0)
    }
    pub fn name(&self) -> String {
        self.path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
    }
    /// Texture coordinates that fill a frame of the given shape without stretching.
    pub fn cover(&self, w: f32, h: f32) -> [f32; 4] {
        let k = (w / h) / (self.size[0] as f32 / self.size[1] as f32);
        let (a, b) = (k.min(1.0) * 0.5, (1.0 / k).min(1.0) * 0.5);
        [0.5 - a, 0.5 - b, 0.5 + a, 0.5 + b]
    }
}
impl Album {
    pub fn load(&mut self) {
        if !std::mem::replace(&mut self.loaded, true) {
            let found = album().into_iter().filter_map(|p| decode(&std::fs::read(&p).ok()?).map(|x| (p, x)));
            self.list = found.take(24).map(|(p, x)| Shot::new(p, x)).collect();
        }
    }
    pub fn add(&mut self, path: PathBuf, p: Picture) {
        self.list.insert(0, Shot::new(path, p));
    }
    /// Deletes a photograph and tells which one it was.
    pub fn remove(&mut self, i: usize) -> Option<String> {
        if i >= self.list.len() {
            return None;
        }
        let s = self.list.remove(i);
        ffi::texture_free(s.texture);
        let _ = std::fs::remove_file(&s.path);
        Some(s.name())
    }
    pub fn find(&self, name: &str) -> Option<&Shot> {
        self.list.iter().find(|s| s.name() == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_survives_the_file() {
        let p = Picture { size: [300, 80], rgba: (0..300 * 80 * 4).map(|i| if i % 4 == 3 { 255 } else { (i * 7 % 251) as u8 }).collect() };
        let q = decode(&encode(&p)).map(|q| (q.size, q.rgba));
        assert_eq!(q, Some((p.size, p.rgba)));
    }
    #[test]
    fn checksums_match_known_values() {
        assert_eq!(crc(&[b"IEND"]), 0xAE42_6082);
        assert_eq!(adler(b"Wikipedia"), 0x11E6_0398);
    }
    #[test]
    fn shrinking_averages() {
        let p = shrink(Picture { size: [4, 2], rgba: vec![0, 0, 0, 255, 100, 0, 0, 255, 8, 8, 8, 255, 8, 8, 8, 255, 0, 0, 0, 255, 100, 0, 0, 255, 8, 8, 8, 255, 8, 8, 8, 255] }, 2);
        assert_eq!((p.size, p.rgba), ([2, 1], vec![50, 0, 0, 255, 8, 8, 8, 255]));
    }
}
