use crate::Res;
use crate::json::Json;
use crate::reduce::{normals, reduce};
use std::collections::{HashMap, HashSet};
use std::fs;

pub type V = [f32; 3];
pub fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn scale(a: V, k: f32) -> V {
    a.map(|v| v * k)
}
pub fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn norm(a: V) -> V {
    let l = dot(a, a).sqrt();
    if l > 0.0 { scale(a, 1.0 / l) } else { a }
}
/// Spans cloth across the hollow of the back instead of following the skin.
fn bridge(p: &mut [V], body: &HashSet<u32>, on: &dyn Fn(usize) -> bool, reach: &dyn Fn(usize) -> bool) {
    let slot = |y: f32| (y * 80.0).clamp(0.0, 170.0) as usize;
    let mut peak = [f32::MIN; 172];
    for i in body.iter().map(|i| *i as usize).filter(|i| on(*i)) {
        let q = p[i];
        if q[0].abs() < 0.13 {
            for top in &mut peak[slot(q[1]).saturating_sub(2)..=slot(q[1]) + 1] {
                *top = top.max(q[2]);
            }
        }
    }
    for i in body.iter().map(|i| *i as usize).filter(|i| reach(*i)) {
        let q = p[i];
        let k = slot(q[1]);
        let mean = (peak[k] + peak[k.saturating_sub(1)] + peak[(k + 1).min(171)]) / 3.0;
        if q[2] > 0.0 && q[0].abs() < 0.13 && mean > -1.0 {
            p[i][2] = q[2].max(mean - q[0] * q[0] * 2.2);
        }
    }
}
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

const SKIN: u8 = 0;
const TOP: u8 = 1;
const BOTTOM: u8 = 2;
const SHOE: u8 = 3;
const HAIR: u8 = 4;
const WHITE: u8 = 5;
const IRIS: u8 = 6;
const LIP: u8 = 7;
const DARK: u8 = 8;
const ACCENT: u8 = 9;
const SHIRT: u8 = 10;
const HAT: u8 = 11;
const MOUTH: u8 = 12;
const TOOTH: u8 = 13;
/// Regions that only the baker knows: shades of the skin and of the hair.
const INK: u8 = 32;
const BROW: u8 = 33;

/// Game skeleton as source joints. The game keeps the matching parent table in `src/people.rs`.
/// 0..24 body, 24..38 left fingers, 38..52 right fingers, 52..66 face.
const BONES: [&str; 66] = [
    "root", "spine04", "spine02", "neck01", "head", "jaw",
    "clavicle.L", "upperarm01.L", "lowerarm01.L", "wrist.L", "finger3-1.L", "clavicle.R",
    "upperarm01.R", "lowerarm01.R", "wrist.R", "finger3-1.R", "upperleg01.L", "lowerleg01.L",
    "foot.L", "toe2-1.L", "upperleg01.R", "lowerleg01.R", "foot.R", "toe2-1.R",
    "finger1-1.L", "finger1-2.L", "finger1-3.L", "finger2-1.L", "finger2-2.L", "finger2-3.L",
    "finger3-2.L", "finger3-3.L", "finger4-1.L", "finger4-2.L", "finger4-3.L", "finger5-1.L",
    "finger5-2.L", "finger5-3.L", "finger1-1.R", "finger1-2.R", "finger1-3.R", "finger2-1.R",
    "finger2-2.R", "finger2-3.R", "finger3-2.R", "finger3-3.R", "finger4-1.R", "finger4-2.R",
    "finger4-3.R", "finger5-1.R", "finger5-2.R", "finger5-3.R", "oculi01.L", "oculi01.R",
    "orbicularis03.L", "orbicularis03.R", "orbicularis04.L", "orbicularis04.R", "eye.L", "eye.R",
    "oris05", "oris01", "levator05.L", "levator05.R", "risorius03.L", "risorius03.R",
];
/// Body bone that owns a finger or face bone.
fn home(b: u8) -> u8 {
    match b {
        0..24 => b,
        24..38 => 9,
        38..52 => 14,
        61 => 5,
        _ => 4,
    }
}

/// How a face departs from the average one. All are small shares; zero leaves it alone.
#[derive(Clone, Copy)]
struct Face {
    eyes: f32,
    nose: f32,
    lips: f32,
    /// Metres the cheekbones stand out.
    cheek: f32,
    /// Width of the jaw and the chin.
    jaw: f32,
    chin: f32,
    /// Metres the brows are thicker.
    brow: f32,
    /// Dark make-up around the eyes.
    smoke: f32,
    /// Metres the corners of the mouth are raised.
    smile: f32,
}
const PLAIN: Face = Face { eyes: 0.0, nose: 0.0, lips: 0.0, cheek: 0.0, jaw: 0.0, chin: 0.0, brow: 0.0, smoke: 0.0, smile: 0.0 };

struct Look {
    female: bool,
    face: Face,
    /// Fuller hips and a narrower waist.
    hips: f32,
    /// A jacket worn open over a blouse.
    open: bool,
    /// A turned-down collar with a short placket.
    polo: bool,
    /// Drawings on the right arm, and a watch on the other wrist.
    ink: bool,
    mix: &'static [(&'static str, f32)],
    sleeve: f32,
    top: f32,
    hem: f32,
    skirt: f32,
    hair: f32,
    long_hair: f32,
    vee: bool,
    vest: bool,
    /// How far the neckline sits below the usual collar.
    neck: f32,
    cap: bool,
    /// Trouser legs that end above the knee.
    short: bool,
    /// Long socks up to the knee over low boots.
    sock: bool,
    /// No shoes.
    bare: bool,
    height: f32,
}
const BASE: Look = Look { female: false, face: PLAIN, hips: 0.0, open: false, polo: false, ink: false, mix: &[], sleeve: 1.0, top: 0.01, hem: 0.0, skirt: 0.0, hair: 0.012, long_hair: 0.0, vee: false, vest: false, cap: false, short: false, sock: false, bare: false, height: 1.79, neck: 0.0 };

/// The two main characters: all their clothes go over the same body and face.
const SELIM: Look = Look {
    mix: &[("young-averagemuscle-averageweight", 0.42), ("young-maxmuscle-averageweight", 0.58)],
    face: Face { eyes: 0.05, nose: 0.1, lips: 0.12, cheek: 0.0035, jaw: 0.07, chin: 0.09, brow: 0.0006, smoke: 0.0, smile: 0.0012 },
    ink: true,
    hair: 0.0,
    height: 1.91,
    ..BASE
};
const DEFNE: Look = Look {
    female: true,
    mix: &[("young-averagemuscle-averageweight", 0.8), ("young-averagemuscle-minweight", 0.2)],
    face: Face { eyes: 0.14, nose: 0.2, lips: 0.42, cheek: 0.003, jaw: -0.09, chin: -0.1, brow: 0.001, smoke: 0.72, smile: 0.0032 },
    hips: 1.15,
    hair: 0.0,
    height: 1.78,
    ..BASE
};

const LOOKS: [Look; 30] = [
    Look { top: 0.02, vee: true, hem: 0.05, neck: 0.02, ..SELIM },
    Look { mix: &[("young-averagemuscle-averageweight", 1.0)], sleeve: 0.36, hair: 0.02, ..BASE },
    Look { mix: &[("young-averagemuscle-maxweight", 0.7), ("young-averagemuscle-averageweight", 0.3)], top: 0.012, height: 1.76, hair: 0.008, ..BASE },
    Look { mix: &[("young-minmuscle-averageweight", 0.8), ("young-averagemuscle-minweight", 0.2)], top: 0.022, hem: 0.06, hair: 0.026, height: 1.74, ..BASE },
    Look { mix: &[("old-averagemuscle-averageweight", 0.6), ("old-averagemuscle-maxweight", 0.4)], top: 0.018, vee: true, hem: 0.08, hair: 0.006, height: 1.72, ..BASE },
    Look { mix: &[("young-maxmuscle-averageweight", 0.6), ("young-averagemuscle-averageweight", 0.4)], vest: true, cap: true, top: 0.012, hair: 0.007, height: 1.82, ..BASE },
    Look { mix: &[("young-averagemuscle-averageweight", 0.8), ("young-maxmuscle-averageweight", 0.2)], top: 0.02, vee: true, hem: 0.1, hair: 0.014, height: 1.8, ..BASE },
    Look { female: true, mix: &[("young-averagemuscle-averageweight", 1.0)], top: 0.008, long_hair: 0.62, height: 1.68, ..BASE },
    Look { female: true, mix: &[("young-averagemuscle-minweight", 0.5), ("young-averagemuscle-averageweight", 0.5)], sleeve: 0.4, top: 0.006, hem: -0.07, skirt: 0.55, long_hair: 0.3, height: 1.71, ..BASE },
    Look { female: true, mix: &[("young-averagemuscle-maxweight", 0.6), ("young-averagemuscle-averageweight", 0.4)], top: 0.014, hem: -0.06, skirt: 0.92, long_hair: 0.0, hair: 0.024, height: 1.64, ..BASE },
    Look { female: true, mix: &[("old-averagemuscle-averageweight", 0.5), ("old-averagemuscle-maxweight", 0.5)], top: 0.016, hem: -0.06, skirt: 0.8, hair: 0.022, height: 1.6, ..BASE },
    Look { female: true, mix: &[("young-averagemuscle-averageweight", 0.7), ("young-maxmuscle-averageweight", 0.3)], top: 0.022, vee: true, hem: 0.13, long_hair: 0.45, height: 1.72, ..BASE },
    // Further garments for the player: T-shirt, jumper, tucked shirt, long coat, bodywarmer.
    Look { sleeve: 0.36, top: 0.009, hem: 0.02, neck: 0.05, ..SELIM },
    Look { top: 0.026, hem: 0.03, neck: 0.03, ..SELIM },
    Look { top: 0.012, hem: -0.045, neck: 0.015, ..SELIM },
    Look { top: 0.027, vee: true, hem: 0.26, neck: 0.02, ..SELIM },
    Look { top: 0.012, vest: true, ..SELIM },
    // Selim's wife, his nightclothes, and four people dressed for the beach.
    Look { top: 0.012, hem: -0.08, neck: 0.03, open: true, ..DEFNE },
    Look { sleeve: 0.36, top: 0.012, hem: 0.03, neck: 0.04, bare: true, ..SELIM },
    Look { mix: &[("young-averagemuscle-averageweight", 0.7), ("young-maxmuscle-averageweight", 0.3)], sleeve: 0.2, top: 0.004, hem: 0.0, neck: 0.03, short: true, bare: true, hair: 0.014, height: 1.8, ..BASE },
    Look { mix: &[("old-averagemuscle-averageweight", 0.5), ("old-averagemuscle-maxweight", 0.5)], sleeve: 0.34, top: 0.008, hem: 0.03, neck: 0.03, short: true, bare: true, hair: 0.007, height: 1.74, ..BASE },
    Look { female: true, mix: &[("young-averagemuscle-averageweight", 1.0)], sleeve: 0.26, top: 0.005, hem: 0.0, neck: 0.015, short: true, bare: true, long_hair: 0.4, height: 1.69, ..BASE },
    Look { female: true, mix: &[("young-averagemuscle-averageweight", 0.5), ("young-averagemuscle-maxweight", 0.5)], top: 0.007, hem: 0.12, bare: true, cap: true, height: 1.66, ..BASE },
    // Schoolchildren in polo shirts and long trousers: two boys and two girls, ten and seven years old.
    Look { mix: &[("child-averagemuscle-averageweight", 1.0)], sleeve: 0.38, top: 0.008, hem: 0.02, neck: 0.01, hair: 0.014, height: 1.38, ..BASE },
    Look { mix: &[("child-averagemuscle-averageweight", 0.6), ("child-averagemuscle-minweight", 0.4)], sleeve: 0.38, top: 0.009, hem: 0.02, neck: 0.01, hair: 0.018, height: 1.23, ..BASE },
    Look { female: true, mix: &[("child-averagemuscle-averageweight", 1.0)], sleeve: 0.38, top: 0.008, hem: 0.02, neck: 0.01, long_hair: 0.35, height: 1.39, ..BASE },
    Look { female: true, mix: &[("child-averagemuscle-averageweight", 0.6), ("child-averagemuscle-minweight", 0.4)], sleeve: 0.38, top: 0.009, hem: 0.02, neck: 0.01, long_hair: 0.2, height: 1.24, ..BASE },
    // Selim's polo shirt and Defne's nightclothes.
    Look { sleeve: 0.34, top: 0.009, hem: 0.03, neck: 0.012, polo: true, ..SELIM },
    Look { sleeve: 0.34, top: 0.013, hem: 0.04, neck: 0.03, bare: true, ..DEFNE },
    // Footballer.
    Look { mix: &[("young-averagemuscle-averageweight", 0.6), ("young-maxmuscle-averageweight", 0.25), ("young-averagemuscle-minweight", 0.15)], sleeve: 0.36, top: 0.01, hem: 0.02, neck: 0.008, short: true, sock: true, hair: 0.01, height: 1.81, ..BASE },
];

struct Source {
    pos: Vec<V>,
    groups: HashMap<String, Vec<Vec<u32>>>,
    joints: HashMap<String, Vec<u32>>,
    weights: Vec<Vec<(u8, f32)>>,
}

fn load(dir: &str) -> Res<Source> {
    let obj = fs::read_to_string(format!("{dir}/base.obj"))?;
    let (mut pos, mut groups, mut name) = (Vec::new(), HashMap::<String, Vec<Vec<u32>>>::new(), String::new());
    for l in obj.lines() {
        let mut it = l.split_whitespace();
        match it.next() {
            Some("v") => {
                let c: Vec<f32> = it.filter_map(|x| x.parse().ok()).collect();
                pos.push([c[0], c[1], c[2]]);
            }
            Some("g") => name = it.next().unwrap_or("").to_string(),
            Some("f") => groups.entry(name.clone()).or_default().push(it.filter_map(|x| x.split('/').next()?.parse::<u32>().ok()).map(|i| i - 1).collect()),
            _ => {}
        }
    }
    let skel = Json::parse(&fs::read_to_string(format!("{dir}/default.mhskel"))?);
    let joints = skel.get("joints").map().map(|(k, v)| (k.clone(), v.list().iter().map(|n| n.num() as u32).collect())).collect();
    let bones = skel.get("bones");
    let to_game = |start: &str| -> u8 {
        let mut n = start.to_string();
        while !n.is_empty() {
            let base = n.split('.').next().unwrap_or("");
            let side = n.split('.').nth(1).unwrap_or("");
            if base.starts_with("toe") {
                return if side == "L" { 19 } else { 23 };
            }
            let direct = match base {
                "spine05" => Some(0),
                "spine03" | "spine04" => Some(1),
                "spine02" | "spine01" => Some(2),
                "neck01" | "neck02" => Some(3),
                "neck03" => Some(4),
                "pelvis" => Some(0),
                "oris03" => Some(60),
                "oris07" => Some(61),
                _ => None,
            };
            if let Some(d) = direct {
                return d;
            }
            if let Some(i) = BONES.iter().position(|b| *b == n) {
                return i as u8;
            }
            n = bones.get(&n).get("parent").str().to_string();
        }
        0
    };
    let mut weights = vec![Vec::new(); pos.len()];
    let w = Json::parse(&fs::read_to_string(format!("{dir}/default_weights.mhw"))?);
    for (bone, list) in w.get("weights").map() {
        let g = to_game(bone);
        for p in list.list() {
            let l: &mut Vec<(u8, f32)> = &mut weights[p.list()[0].num() as usize];
            let v = p.list()[1].num() as f32;
            match l.iter_mut().find(|x| x.0 == g) {
                Some(x) => x.1 += v,
                None => l.push((g, v)),
            }
        }
    }
    // Towards the sides the lips follow the corner of the mouth.
    for (l, p) in weights.iter_mut().zip(&pos) {
        let t = smooth(0.04, 0.23, p[0].abs()) * 0.92;
        let lip: f32 = l.iter_mut().filter(|x| x.0 == 60 || x.0 == 61).map(|x| { let v = x.1 * t; x.1 -= v; v }).sum();
        if lip > 0.0 {
            let c = if p[0] > 0.0 { 62 } else { 63 };
            match l.iter_mut().find(|x| x.0 == c) {
                Some(x) => x.1 += lip,
                None => l.push((c, lip)),
            }
        }
    }
    Ok(Source { pos, groups, joints, weights })
}

fn morph(dir: &str, file: &str, k: f32, pos: &mut [V]) -> Res<()> {
    for l in fs::read_to_string(format!("{dir}/{file}.target"))?.lines().filter(|l| !l.starts_with('#')) {
        let c: Vec<f32> = l.split_whitespace().filter_map(|x| x.parse().ok()).collect();
        if let [i, x, y, z] = c[..] {
            let p = &mut pos[i as usize];
            *p = add(*p, scale([x, y, z], k));
        }
    }
    Ok(())
}

#[derive(Default)]
struct Shape {
    pos: Vec<V>,
    weights: Vec<Vec<(u8, f32)>>,
    keep: Vec<f32>,
    faces: Vec<([u32; 3], u8)>,
    /// Irises, for close by and for further off.
    caps: [Vec<([u32; 3], u8)>; 2],
}

const GONE: u8 = 255;
#[derive(Clone)]
struct Knot {
    pos: V,
    rest: V,
    nrm: V,
    field: f32,
    weights: Vec<(u8, f32)>,
    keep: f32,
}
impl Knot {
    fn mix(&self, o: &Knot, t: f32) -> Knot {
        let m = |a: V, b: V| add(a, scale(sub(b, a), t));
        let mut w: Vec<(u8, f32)> = self.weights.iter().map(|x| (x.0, x.1 * (1.0 - t))).collect();
        for (b, v) in &o.weights {
            match w.iter_mut().find(|x| x.0 == *b) {
                Some(x) => x.1 += v * t,
                None => w.push((*b, v * t)),
            }
        }
        Knot { pos: m(self.pos, o.pos), rest: m(self.rest, o.rest), nrm: m(self.nrm, o.nrm), field: self.field + (o.field - self.field) * t, weights: w, keep: self.keep.max(o.keep) * 1.5 }
    }
}
#[derive(Default)]
struct Cloth {
    verts: Vec<Knot>,
    faces: Vec<([u32; 3], u8)>,
}
impl Cloth {
    /// Cuts faces of region `from` along f = 0; the positive side becomes `to`. Faces with a corner where f is not a number stay whole.
    fn split(&mut self, from: u8, to: u8, f: &dyn Fn(&Knot) -> f32) {
        let val: Vec<f32> = self.verts.iter().map(f).collect();
        let mut cuts: HashMap<(u32, u32), u32> = HashMap::new();
        let mut done = Vec::new();
        for (t, r) in std::mem::take(&mut self.faces) {
            if r != from {
                done.push((t, r));
                continue;
            }
            let v = t.map(|i| val[i as usize]);
            if v.iter().any(|x| x.is_nan()) {
                done.push((t, r));
                continue;
            }
            let n = v.iter().filter(|x| **x > 0.0).count();
            if n == 0 || n == 3 {
                done.push((t, if n == 3 { to } else { from }));
                continue;
            }
            let k = (0..3).find(|k| (v[*k] > 0.0) == (n == 1)).unwrap_or(0);
            let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
            let mut cut = |a: u32, b: u32| *cuts.entry((a.min(b), a.max(b))).or_insert_with(|| {
                let (x, y) = (val[a as usize], val[b as usize]);
                let k = self.verts[a as usize].mix(&self.verts[b as usize], (x / (x - y)).clamp(0.02, 0.98));
                self.verts.push(k);
                self.verts.len() as u32 - 1
            });
            let (p, q) = (cut(a, b), cut(a, c));
            let (tip, rest) = if n == 1 { (to, from) } else { (from, to) };
            done.extend([([a, p, q], tip), ([p, b, c], rest), ([p, c, q], rest)]);
        }
        assert!(done.len() < 2_000_000, "a cut runs away");
        self.faces = done;
    }
    fn rim(&mut self) {
        let mut edge: HashMap<(u32, u32), u8> = HashMap::new();
        for (t, r) in &self.faces {
            for k in 0..3 {
                edge.insert((t[k], t[(k + 1) % 3]), *r);
            }
        }
        let mut inner: HashMap<u32, u32> = HashMap::new();
        let open: Vec<_> = edge.iter().filter(|((a, b), _)| !edge.contains_key(&(*b, *a))).map(|(e, r)| (*e, *r)).collect();
        for ((a, b), r) in open {
            let [ia, ib] = [a, b].map(|i| *inner.entry(i).or_insert_with(|| {
                let mut k = self.verts[i as usize].clone();
                k.pos = add(k.rest, scale(k.nrm, -0.004));
                self.verts.push(k);
                self.verts.len() as u32 - 1
            }));
            self.faces.push(([b, a, ia], r));
            self.faces.push(([b, ia, ib], r));
        }
    }
}
impl Shape {
    fn absorb(&mut self, c: Cloth) {
        let base = self.pos.len() as u32;
        for k in c.verts {
            self.pos.push(k.pos);
            self.weights.push(k.weights);
            self.keep.push(k.keep);
        }
        self.faces.extend(c.faces.into_iter().map(|(t, r)| (t.map(|i| i + base), r)));
    }
}

fn neighbours(n: usize, faces: &[Vec<u32>]) -> Vec<Vec<u32>> {
    let mut l = vec![HashSet::new(); n];
    for f in faces {
        for k in 0..f.len() {
            let (a, b) = (f[k], f[(k + 1) % f.len()]);
            l[a as usize].insert(b);
            l[b as usize].insert(a);
        }
    }
    l.into_iter().map(|s| s.into_iter().collect()).collect()
}
fn relax(pos: &mut [V], near: &[Vec<u32>], on: &dyn Fn(usize) -> f32, steps: usize) {
    for _ in 0..steps {
        let old = pos.to_vec();
        for i in 0..pos.len() {
            let k = on(i);
            if k > 0.0 && !near[i].is_empty() {
                let m = scale(near[i].iter().fold([0.0; 3], |a, j| add(a, old[*j as usize])), 1.0 / near[i].len() as f32);
                pos[i] = add(old[i], scale(sub(m, old[i]), k));
            }
        }
    }
}
fn wave(p: V, f: f32) -> f32 {
    ((p[1] * f + p[0] * f * 0.6).sin() * (p[1] * f * 0.43 - p[2] * f * 0.9 + 1.7).sin() + (p[0] * f * 1.3 + p[2] * f + p[1] * f * 1.7).sin() * 0.5) * 0.66
}

/// Places of a body that its shaping is measured from.
struct Marks {
    eye: V,
    mouth: V,
    neck: f32,
    hip: V,
    waist: f32,
}
impl Marks {
    /// Moves a point of the average body to where this look has it.
    fn sculpt(&self, p: V, trunk: f32, look: &Look) -> V {
        let (f, mut q) = (look.face, p);
        let near = |c: V, r: f32| (-((p[0].abs() - c[0].abs()).powi(2) + (p[1] - c[1]).powi(2) + (p[2] - c[2]).powi(2)) / (r * r)).exp();
        let side = p[0].signum();
        if p[1] > self.neck {
            let (eye, mouth) = (self.eye, self.mouth);
            let e = f.eyes * near(eye, 0.024);
            q[0] += (p[0] - side * eye[0].abs()) * e;
            q[1] += (p[1] - eye[1]) * e;
            let bridge = mouth[1] + (eye[1] - mouth[1]) * 0.45;
            q[0] *= 1.0 - f.nose * near([0.0, bridge, mouth[2] - 0.012], 0.026);
            let l = f.lips * near(mouth, 0.026);
            q[1] += (p[1] - mouth[1]) * l;
            q[2] -= 0.006 * l;
            q[1] += f.smile * near([0.026, mouth[1], mouth[2] + 0.012], 0.013);
            q[0] += side * f.cheek * near([0.055, eye[1] - 0.026, eye[2] + 0.022], 0.026);
            q[0] -= side * f.cheek * 0.9 * near([0.05, mouth[1] + 0.008, mouth[2] + 0.04], 0.022);
            q[0] *= 1.0 + f.jaw * near([0.058, mouth[1] - 0.012, eye[2] + 0.055], 0.042);
            let c = near([0.0, mouth[1] - 0.038, mouth[2] + 0.004], 0.03);
            q[0] *= 1.0 + f.chin * c;
            q[2] -= 0.02 * f.chin.max(0.0) * c;
        }
        let at = |y: f32, r: f32| trunk.min(1.0) * (-((p[1] - y) / r).powi(2)).exp() * look.hips;
        let h = at(self.hip[1] - 0.07, 0.13);
        q[0] *= 1.0 + 0.07 * h - 0.05 * at(self.waist + 0.04, 0.07);
        q[2] += 0.016 * h * smooth(self.hip[2], self.hip[2] + 0.08, p[2]);
        q
    }
}

/// How deep inside the drawing on an arm a point lies: `s` metres below the shoulder, `turn` about the arm.
/// Sea waves above the elbow, two olive branches winding down, and a border near the wrist.
fn drawing(s: f32, turn: f32, top: f32, low: f32) -> f32 {
    const ROUND: f32 = 0.042;
    let swell = 0.006 * (turn * 5.0).sin();
    let mut ink = (s - top + 0.008 - swell).min(top + 0.016 + swell - s);
    ink = ink.max(0.0024 - (s - top - 0.034 - swell).abs());
    for branch in 0..2 {
        let a = (turn + branch as f32 * std::f32::consts::PI + 0.4 + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        let (from, to) = (top + 0.055, low - 0.02);
        let middle = |s: f32| 0.011 * ((s - from) * 19.0 + branch as f32 * 1.6).sin();
        let arc = a * ROUND;
        ink = ink.max((0.0021 - (arc - middle(s)).abs()).min(s - from).min(to - s));
        let mut k = 0;
        while from + 0.006 + k as f32 * 0.0165 < to - 0.012 {
            let (at, side) = (from + 0.006 + k as f32 * 0.0165, if k % 2 == 0 { 1.0 } else { -1.0 });
            // Leaves point back up the twig.
            let (x, y) = (arc - middle(at) - side * 0.0125, s - at - 0.006);
            let (co, si) = (0.62f32, 0.785 * side);
            let (u, v) = (x * si * 1.0 + y * co, x * co - y * si);
            let r = ((u / 0.0135).powi(2) + (v / 0.0052).powi(2)).sqrt();
            ink = ink.max((1.0 - r) * 0.0052);
            k += 1;
        }
    }
    let teeth = ((turn * 7.0 / std::f32::consts::PI).rem_euclid(2.0) - 1.0).abs() * 0.011;
    ink.max((s - low).min(low + 0.005 + teeth - s)).max(0.002 - (s - low - 0.022).abs())
}

fn person(src: &Source, dir: &str, look: &Look) -> Res<(Vec<V>, Shape, Roots)> {
    let sex = if look.female && look.height > 1.5 { "female" } else { "male" };
    let mut pos = src.pos.clone();
    for (name, k) in look.mix {
        let age = name.split('-').next().unwrap_or("young");
        morph(dir, &format!("caucasian-{sex}-{age}"), *k, &mut pos)?;
        morph(dir, &format!("universal-{sex}-{name}"), *k, &mut pos)?;
    }
    let teeth = &src.groups["helper-upper-teeth"];
    let bite = |pos: &[V]| -> V {
        let p = teeth.iter().flatten().map(|i| pos[*i as usize]).fold([0.0f32, 0.0, 1.0], |a, p| [0.0, a[1] + p[1], a[2].min(p[2])]);
        [0.0, p[1] / teeth.iter().flatten().count() as f32 - 0.008, p[2]]
    };
    let body_faces = &src.groups["body"];
    let body: HashSet<u32> = body_faces.iter().flatten().copied().collect();
    let (lo, hi) = body.iter().fold((f32::MAX, f32::MIN), |a, i| (a.0.min(pos[*i as usize][1]), a.1.max(pos[*i as usize][1])));
    let k = look.height / (hi - lo);
    for p in &mut pos {
        *p = [-p[0] * k, (p[1] - lo) * k, -p[2] * k];
    }
    let spot = |pos: &[V], n: &str| -> V {
        let l = &src.joints[&format!("{n}____head")];
        scale(l.iter().fold([0.0; 3], |a, i| add(a, pos[*i as usize])), 1.0 / l.len() as f32)
    };
    let marks = Marks { eye: spot(&pos, "eye.L"), mouth: bite(&pos), neck: spot(&pos, BONES[3])[1], hip: spot(&pos, BONES[0]), waist: spot(&pos, BONES[1])[1] };
    let (plain, bitten) = (pos.clone(), marks.mouth);
    for (p, w) in pos.iter_mut().zip(&src.weights) {
        let trunk = w.iter().filter(|x| matches!(home(x.0), 0 | 1 | 16 | 20)).map(|x| x.1).sum::<f32>();
        *p = marks.sculpt(*p, trunk, look);
    }
    let pos = pos;
    let joint = |n: &str| spot(&pos, n);
    let joints: Vec<V> = BONES.iter().map(|b| joint(b)).collect();
    let near = neighbours(pos.len(), body_faces);
    let tri = |f: &Vec<u32>| (1..f.len() - 1).map(|i| [f[0], f[i], f[i + 1]]).collect::<Vec<_>>();
    let raw: Vec<([u32; 3], u8)> = body_faces.iter().flat_map(tri).map(|t| (t, 0)).collect();
    let nrm = normals(&pos, &raw);
    let w = |i: usize, set: &[u8]| src.weights[i].iter().filter(|x| set.contains(&home(x.0))).map(|x| x.1).sum::<f32>();

    let head_y = joints[4][1];
    let eye = joint("eye.L");
    let crown = look.height;
    let hip_y = joints[0][1];
    let ankle = joints[18][1];
    let waist = joints[1][1] + 0.02;
    let hands: [u8; 4] = [9, 10, 14, 15];
    let along = |p: V, a: usize, b: usize| {
        let d = sub(joints[b], joints[a]);
        dot(sub(p, joints[a]), d) / dot(d, d)
    };
    let sleeve_at = |i: usize| -> f32 {
        let p = pos[i];
        let s = if p[0] < 0.0 { 6 } else { 11 };
        let up = along(p, s + 1, s + 2);
        let fore = along(p, s + 2, s + 3);
        if w(i, &hands) > 0.5 { 1.2 } else if w(i, &[8, 13]) > 0.5 { 0.5 + fore.clamp(0.0, 1.0) * 0.5 } else if w(i, &[7, 12]) > 0.3 { up.clamp(0.0, 1.0) * 0.5 } else { 0.0 }
    };
    let collar = joints[3][1] + 0.035 - look.neck;
    let crotch = body.iter().map(|i| pos[*i as usize]).filter(|p| p[0].abs() < 0.012 && p[1] > hip_y - 0.25).fold(f32::MAX, |a, p| a.min(p[1]));
    let hem_y = (hip_y - 0.02 - look.hem).max(crotch + 0.022);
    // Distance below the neckline.
    let below = |p: V| collar - (p[2] * -0.35).max(-0.02) - p[1];
    let breast = joints[2][2];
    let notch = |p: V, wide: f32, long: f32| if look.polo && p[2] < breast { wide * (1.0 - below(p) / long) - p[0].abs() } else { -0.01 };
    // How far apart the two halves of an open jacket hang.
    let gap = |p: V| 0.052 + 0.024 * smooth(joints[2][1], collar, p[1]);
    let garment = |i: usize, limit: f32, raise: f32, low: f32| -> f32 {
        let p = pos[i];
        let hem_y = hem_y - low;
        let neck = below(p) + raise;
        if w(i, &[4, 5]) > 0.3 {
            return -0.05;
        }
        let arm = sleeve_at(i);
        // Between the buttocks the hem parts like a vent instead of following the cleft.
        let cleft = if !look.open && arm <= 0.0 && p[0].abs() < 0.05 && p[2] > 0.0 { hem_y + 0.055 - p[0].abs() * 1.1 } else { hem_y };
        neck.min((limit - arm) * 0.4).min(if arm > 0.0 { 1.0 } else { p[1] - cleft })
    };
    let top_f = |i: usize| -> f32 {
        let whole = garment(i, if look.sleeve >= 1.0 { 0.965 } else { look.sleeve }, 0.0, 0.0);
        if look.open && pos[i][2] < breast { whole.min(pos[i][0].abs() - gap(pos[i])) } else { whole }
    };
    let blouse_f = |i: usize| if look.open { garment(i, 0.05, 0.045, 0.09) } else { -0.05 };
    let leg_f = |i: usize| -> f32 {
        if w(i, &[0, 1, 16, 17, 18, 19, 20, 21, 22, 23]) < 0.5 || sleeve_at(i) > 0.0 {
            return -0.05;
        }
        let y = pos[i][1];
        let end = if look.skirt > 0.0 {
            hip_y - 0.14
        } else if look.short {
            joints[17][1] + 0.07
        } else {
            ankle - 0.04 + if look.bare { 0.03 } else { 0.0 }
        };
        (waist + 0.03 - y).min(y - end)
    };
    let shoe_f = |i: usize| if !look.bare && w(i, &[17, 18, 19, 21, 22, 23]) > 0.5 { (if look.sock { joints[17][1] - 0.05 } else { ankle + 0.03 }) - pos[i][1] } else { -0.05 };
    let field = |f: &dyn Fn(usize) -> f32| -> Vec<f32> { (0..pos.len()).map(|i| if body.contains(&(i as u32)) { f(i) } else { -1.0 }).collect() };
    let (top_v, leg_v, shoe_v, blouse_v) = (field(&top_f), field(&leg_f), field(&shoe_f), field(&blouse_f));
    let grown = |v: &[f32]| -> Vec<bool> { (0..pos.len()).map(|i| v[i] > 0.0 || near[i].iter().any(|j| v[*j as usize] > 0.0)).collect() };
    let (top_g, leg_g, shoe_g) = (grown(&top_v), grown(&leg_v), grown(&shoe_v));
    let in_top = |i: usize| top_g[i];
    let in_bottom = |i: usize| leg_g[i];
    let in_shoe = |i: usize| shoe_g[i];

    let mut out = Shape::default();
    let mouth = bite(&pos);
    let mut flesh_pos = pos.clone();
    for i in 0..pos.len() {
        let p = pos[i];
        let d = ((p[0].abs() - 0.024) / 0.012).powi(2) + ((p[1] - mouth[1]) / 0.012).powi(2);
        if p[2] < mouth[2] + 0.03 {
            flesh_pos[i][1] += 0.0028 * (-d).exp();
        }
    }
    // The lining of the mouth: spreads from the throat and stops at the lips.
    let mut lining: HashSet<u32> = HashSet::new();
    let throat = [0.0, mouth[1], mouth[2] + 0.09];
    let far = |i: u32| { let d = sub(pos[i as usize], throat); dot(d, d) };
    let mut open: Vec<u32> = body.iter().copied().min_by(|a, b| far(*a).total_cmp(&far(*b))).into_iter().collect();
    while let Some(i) = open.pop() {
        let (p, n) = (pos[i as usize], nrm[i as usize]);
        let out = p[0].abs() > 0.014 && n[0] * p[0].signum() > 0.2;
        if plain[i as usize][2] > bitten[2] + 0.0015 + p[0] * p[0] * 14.0 && !out && lining.insert(i) {
            open.extend(near[i as usize].iter().copied());
        }
    }
    let brow = |p: V| {
        let x = p[0].abs() - eye[0].abs();
        let arch = if look.face.smoke > 0.0 {
            // Rises to a soft peak two thirds of the way out.
            eye[1] + 0.0212 + 0.0034 * (1.0 - ((x - 0.008) / 0.02).powi(2)).max(-1.6)
        } else {
            eye[1] + 0.0215 + 0.004 * (1.0 - (x / 0.022).powi(2)) - x * 0.1
        };
        let thick = (if look.female { 0.0022 } else { 0.0034 } + look.face.brow) * (1.0 - (x / 0.026).powi(2));
        if p[2] < eye[2] + 0.004 { thick - (p[1] - arch).abs() } else { -0.01 }
    };
    let own = look.hair <= 0.0 && look.long_hair <= 0.0;
    let (low, drop) = if own { (0.074, 0.03) } else { (0.088, 0.02) };
    let hairline = |p: V| -> f32 {
        let back = p[2] - joints[4][2];
        let front = smooth(-0.02, -0.075, back);
        let side = smooth(0.02, 0.06, p[0].abs());
        let limit = head_y + if back > -0.015 { 0.012 - back * 0.2 } else { 0.05 + front * (low - side * drop) };
        let ear = if p[0].abs() > 0.068 && back.abs() < 0.045 { p[1] - eye[1] - 0.012 } else { 1.0 };
        (p[1] - limit).min(ear)
    };
    let scalp = field(&|i| if w(i, &[4]) > 0.5 { hairline(pos[i]) } else { -0.05 });
    let covered: Vec<bool> = (0..pos.len()).map(|i| top_v[i] > 0.0 && notch(pos[i], 0.03, 0.095) <= 0.0 || blouse_v[i] > 0.0 || leg_v[i] > 0.0 || shoe_v[i] > 0.0).collect();
    let deep = |i: u32| covered[i as usize] && near[i as usize].iter().all(|j| covered[*j as usize]);
    let mut flesh = Cloth::default();
    let mut ids: HashMap<u32, u32> = HashMap::new();
    for f in body_faces.iter().filter(|f| !f.iter().all(|i| deep(*i))) {
        let l: Vec<u32> = f.iter().map(|i| *ids.entry(*i).or_insert_with(|| {
            let i = *i as usize;
            let p = pos[i];
            let by = |c: V, r: f32| (p[0].abs() - c[0].abs()).powi(2) + (p[1] - c[1]).powi(2) < r * r;
            let keep = if lining.contains(&(i as u32)) {
                0.5
            } else if w(i, &[4, 5]) > 0.5 {
                if p[2] < eye[2] + 0.02 && (by([eye[0], eye[1] + 0.012, 0.0], 0.034) || by(mouth, 0.034)) { 22.0 } else if look.hair > 0.0 || look.long_hair > 0.0 { 9.0 } else { 20.0 }
            } else if w(i, &hands) > 0.5 {
                5.0
            } else {
                1.0
            };
            flesh.verts.push(Knot { pos: flesh_pos[i], rest: pos[i], nrm: nrm[i], field: w(i, &[4, 5]) - 0.5, weights: src.weights[i].clone(), keep });
            flesh.verts.len() as u32 - 1
        })).collect();
        let r = if f.iter().all(|i| lining.contains(i)) { MOUTH } else { SKIN };
        flesh.faces.extend(tri(&l).into_iter().map(|t| (t, r)));
    }
    // Extra cuts along the brows and lips give their outlines enough points to look smooth.
    let front = |k: &Knot| k.field > 0.0 && k.rest[2] < eye[2] + 0.004;
    for step in -5..=5 {
        let x = eye[0].abs() + step as f32 * 0.0052;
        flesh.split(SKIN, SKIN, &|k| if front(k) && (k.rest[1] - eye[1] - 0.022).abs() < 0.012 { k.rest[0].abs() - x } else { -1.0 });
    }
    for y in [0.0165, 0.0225, 0.0265] {
        flesh.split(SKIN, SKIN, &|k| if front(k) && (k.rest[0].abs() - eye[0].abs()).abs() < 0.03 { k.rest[1] - eye[1] - y } else { -1.0 });
    }
    // Brows of somebody who dyes their hair keep their own colour.
    flesh.split(SKIN, if !own { HAIR } else if look.female { BROW } else { DARK }, &|k| if k.field > 0.0 { brow(k.rest) } else { -0.01 });
    if look.face.lips > 0.0 {
        for x in -7..=7 {
            let x = x as f32 * 0.0037;
            flesh.split(SKIN, SKIN, &|k| if k.field > 0.0 && k.rest[2] < mouth[2] + 0.01 && (k.rest[1] - mouth[1]).abs() < 0.016 { k.rest[0] - x } else { f32::NAN });
        }
    }
    // Full in the middle below, a shallow bow above.
    let shape = |p: V| {
        let (x, y) = (p[0].abs(), p[1] - mouth[1] - look.face.smile * (p[0] / 0.026).powi(2));
        let round = (1.0 - (x / 0.0262).powi(2)).max(-1.0);
        let lips = 1.0 + 0.45 * look.face.lips;
        if y > 0.0 { 0.0072 * lips * round - 0.0011 * (1.0 - x / 0.005).max(0.0) - y } else { 0.0086 * lips * round + y }
    };
    flesh.split(SKIN, LIP, &|k| {
        let p = k.rest;
        let inner = k.nrm[1] * (mouth[1] - p[1]).signum();
        if k.field > 0.0 && p[0].abs() < 0.029 && (p[1] - mouth[1]).abs() < 0.012 && p[2] > mouth[2] - 0.008 && inner > 0.0 && (look.face.lips <= 0.0 || p[0].abs() < 0.021) {
            return if look.face.lips > 0.0 { (inner - 0.25).max(shape(p)) } else { inner - 0.25 };
        }
        if look.face.lips > 0.0 && k.field > 0.0 && p[2] < mouth[2] + 0.008 {
            shape(p)
        } else if k.field > 0.0 && p[2] < mouth[2] + 0.008 { 0.0078 * (1.0 + 0.45 * look.face.lips) * (1.0 - (p[0] / 0.025).powi(2)) - (p[1] - mouth[1]).abs() } else { -0.01 }
    });
    if look.ink && look.sleeve < 1.0 {
        let (a, b, c) = (joints[12], joints[13], joints[14]);
        let span = |a: V, b: V| { let d = sub(b, a); dot(d, d).sqrt() };
        let (upper, fore) = (span(a, b), span(b, c));
        // Metres down the arm, and the point as seen along it.
        let arm = |k: &Knot| -> Option<(f32, f32, f32)> {
            let p = k.rest;
            let f = along(p, 13, 14);
            let (o, d, s) = if f > 0.0 { (b, norm(sub(c, b)), upper + f * fore) } else { (a, norm(sub(b, a)), along(p, 12, 13) * upper) };
            let r = sub(p, o);
            let r = sub(r, scale(d, dot(r, d)));
            let u = norm(sub([1.0, 0.3, 0.0], scale(d, dot([1.0, 0.3, 0.0], d))));
            let on = p[0] > 0.0 && dot(r, r) < 0.0049 && k.weights.iter().filter(|x| matches!(home(x.0), 12..=14)).map(|x| x.1).sum::<f32>() > 0.5;
            on.then(|| (s, dot(r, u), dot(r, cross(d, u))))
        };
        let (top, low) = (upper * 0.8, upper + fore * 0.7);
        for n in 0..=(((low + 0.03 - top + 0.035) / 0.0048) as i32) {
            let at = top - 0.035 + n as f32 * 0.0048;
            flesh.split(SKIN, SKIN, &|k| arm(k).map_or(f32::NAN, |x| x.0 - at));
        }
        for n in 0..26 {
            let (si, co) = (n as f32 * std::f32::consts::PI / 26.0).sin_cos();
            flesh.split(SKIN, SKIN, &|k| arm(k).filter(|x| x.0 > top - 0.035 && x.0 < low + 0.03).map_or(f32::NAN, |x| x.1 * co + x.2 * si));
        }
        flesh.split(SKIN, INK, &|k| arm(k).map_or(f32::NAN, |x| drawing(x.0, x.2.atan2(x.1), top, low)));
    }
    out.absorb(flesh);

    let shell = |out: &mut Shape, field: &[f32], moved: &[V], base: u8, rules: &[(u8, u8, &dyn Fn(V) -> f32)], keep: f32| {
        let mut cloth = Cloth::default();
        let mut ids: HashMap<u32, u32> = HashMap::new();
        for f in body_faces.iter().filter(|f| f.iter().any(|i| field[*i as usize] > 0.0)) {
            let l: Vec<u32> = f.iter().map(|i| *ids.entry(*i).or_insert_with(|| {
                let i = *i as usize;
                cloth.verts.push(Knot { pos: moved[i], rest: pos[i], nrm: nrm[i], field: field[i], weights: src.weights[i].clone(), keep });
                cloth.verts.len() as u32 - 1
            })).collect();
            cloth.faces.extend(tri(&l).into_iter().map(|t| (t, base)));
        }
        cloth.split(base, GONE, &|k| -k.field);
        cloth.faces.retain(|f| f.1 != GONE);
        if base == TOP || base == SHIRT {
            let verts = &cloth.verts;
            cloth.faces.retain(|(t, _)| {
                let [a, b, c] = t.map(|i| verts[i as usize].pos);
                let n = norm(cross(sub(b, a), sub(c, a)));
                let mid = (a[1] + b[1] + c[1]) / 3.0;
                n[1] > -0.55 || mid > hem_y + 0.04 || (a[0] + b[0] + c[0]).abs() > 0.4
            });
        }
        for (from, to, f) in rules {
            cloth.split(*from, *to, &|k| f(k.rest));
        }
        cloth.faces.retain(|f| f.1 != GONE);
        cloth.rim();
        out.absorb(cloth);
    };

    let mut shoe = pos.clone();
    for side in [18usize, 22] {
        let ids: Vec<usize> = body.iter().map(|i| *i as usize).filter(|i| in_shoe(*i) && (pos[*i][0] < 0.0) == (joints[side][0] < 0.0)).collect();
        let (z0, z1) = ids.iter().fold((f32::MAX, f32::MIN), |a, i| (a.0.min(pos[*i][2]), a.1.max(pos[*i][2])));
        const SL: usize = 16;
        const AN: usize = 20;
        let slice = |z: f32| ((z - z0) / (z1 - z0) * (SL - 1) as f32).clamp(0.0, (SL - 1) as f32);
        let mut mid = vec![([f32::MAX; 2], [f32::MIN; 2]); SL];
        for i in &ids {
            let m = &mut mid[slice(pos[*i][2]).round() as usize];
            let p = pos[*i];
            m.0 = [m.0[0].min(p[0]), m.0[1].min(p[1])];
            m.1 = [m.1[0].max(p[0]), m.1[1].max(p[1])];
        }
        let centre = |s: usize| [(mid[s].0[0] + mid[s].1[0]) * 0.5, (mid[s].0[1] + mid[s].1[1].min(0.09)) * 0.5];
        let mut env = vec![[0.012f32; AN]; SL];
        let polar = |p: V, s: usize| {
            let c = centre(s);
            let (x, y) = (p[0] - c[0], p[1] - c[1]);
            ((y.atan2(x) / std::f32::consts::TAU + 1.0).fract() * AN as f32, (x * x + y * y).sqrt())
        };
        for i in &ids {
            let s = slice(pos[*i][2]).round() as usize;
            let (a, r) = polar(pos[*i], s);
            let a = a.round() as usize % AN;
            env[s][a] = env[s][a].max(r);
        }
        for _ in 0..3 {
            let old = env.clone();
            for s in 0..SL {
                for a in 0..AN {
                    let ring = (old[s][(a + 1) % AN] + old[s][(a + AN - 1) % AN]) * 0.5;
                    let axial = (old[s.saturating_sub(1)][a] + old[(s + 1).min(SL - 1)][a]) * 0.5;
                    env[s][a] = old[s][a].max(ring * 0.97).max(axial * 0.93);
                }
            }
        }
        for i in &ids {
            let p = pos[*i];
            let s = slice(p[2]).round() as usize;
            let (a, r) = polar(p, s);
            let e = env[s][a.round() as usize % AN];
            let k = smooth(ankle + 0.02, ankle - 0.03, p[1]);
            let c = centre(s);
            let g = if r > 1e-5 { 1.0 + ((e + 0.006) / r - 1.0) * k } else { 1.0 };
            let q = [c[0] + (p[0] - c[0]) * g, c[1] + (p[1] - c[1]) * g, p[2] + if p[2] < z0 + 0.03 { -0.012 } else { 0.004 }];
            shoe[*i] = [q[0], if q[1] < 0.02 { -0.012 } else { q[1] }, q[2]];
            shoe[*i] = add(shoe[*i], scale(nrm[*i], 0.006 * (1.0 - k)));
        }
    }
    relax(&mut shoe, &near, &|i| if in_shoe(i) && shoe_flat(pos[i]) { 0.4 } else { 0.0 }, 3);
    shell(&mut out, &shoe_v, &shoe, SHOE, &[(SHOE, DARK, &|p| (if look.sock { ankle } else { 0.02 }) - p[1])], 1.0);

    let mut leg = pos.clone();
    relax(&mut leg, &near, &|i| if in_bottom(i) { 0.5 } else { 0.0 }, 14);
    for i in body.iter().map(|i| *i as usize).filter(|i| in_bottom(*i)) {
        let p = pos[i];
        let down = smooth(hip_y - 0.1, ankle, p[1]);
        let s = if p[0] < 0.0 { 16 } else { 20 };
        let c = add(joints[s + 1], scale(sub(joints[s + 2], joints[s + 1]), along(p, s + 1, s + 2).clamp(-1.0, 1.0)));
        let out_dir = norm([p[0] - c[0], 0.0, p[2] - c[2]]);
        let fold = wave(p, 46.0) * (0.0035 + 0.005 * smooth(0.6, 1.0, down));
        let loose = if look.female { 0.006 + 0.012 * down } else { 0.01 + 0.026 * down };
        let wide = if look.short { 0.024 * smooth(hip_y - 0.08, joints[17][1] + 0.1, p[1]) } else { 0.0 };
        leg[i] = add(leg[i], add(scale(nrm[i], 0.007 + fold), scale(out_dir, loose * smooth(0.05, 0.4, down) + wide)));
    }
    bridge(&mut leg, &body, &|i| in_bottom(i) && pos[i][1] > hip_y - 0.08, &|i| in_bottom(i) && pos[i][1] > hip_y - 0.08);
    for i in body.iter().map(|i| *i as usize).filter(|i| in_bottom(*i)) {
        let tuck = smooth(hem_y + 0.03, hem_y + 0.09, pos[i][1]);
        let inside = add(pos[i], scale(nrm[i], -0.012));
        leg[i] = add(scale(leg[i], 1.0 - tuck), scale(inside, tuck));
    }
    shell(&mut out, &leg_v, &leg, BOTTOM, &[(BOTTOM, DARK, &|p| p[1] - waist + 0.008)], 1.0);

    let mut top = pos.clone();
    let child = look.height < 1.5;
    let steps = if child { 60 } else if look.top > 0.015 { 22 } else { 12 };
    relax(&mut top, &near, &|i| if in_top(i) { 0.5 } else { 0.0 }, steps);
    for i in body.iter().map(|i| *i as usize).filter(|i| in_top(*i)) {
        let p = pos[i];
        let arm = sleeve_at(i);
        let low = smooth(joints[2][1], hem_y, p[1]) * f32::from(arm <= 0.0);
        // A child's shirt hangs straight from the shoulders.
        let fold = if child { wave(p, 40.0) * 0.003 * low } else { wave(p, 40.0) * (0.002 + 0.12 * look.top * (0.4 + low * 0.6)) };
        let n = [nrm[i][0], nrm[i][1] * 0.5, nrm[i][2]];
        let belly = if look.vee || look.hem > 0.0 { 0.016 * low } else { 0.007 * low };
        top[i] = add(top[i], scale(n, 0.006 + look.top + fold + belly + arm * look.top * 0.5));
        if look.vest && p[1] > waist {
            top[i] = add(top[i], scale(n, 0.02 * smooth(0.24, 0.15, p[0].abs())));
        }
    }
    bridge(&mut top, &body, &|i| in_top(i) && sleeve_at(i) <= 0.0 && pos[i][1] < joints[2][1], &|i| sleeve_at(i) <= 0.0 && pos[i][1] < joints[2][1] && pos[i][1] > hem_y - 0.07);
    if child {
        // The front falls in one plane from collar to waist, rounded only towards the sides.
        let ids: Vec<usize> = body.iter().map(|i| *i as usize).filter(|i| in_top(*i) && sleeve_at(*i) <= 0.0 && pos[*i][2] < joints[2][2]).collect();
        let depth = |y: f32| {
            let l: Vec<f32> = ids.iter().filter(|i| pos[**i][0].abs() < 0.02 && (pos[**i][1] - y).abs() < 0.03).map(|i| top[*i][2]).collect();
            l.iter().sum::<f32>() / l.len().max(1) as f32
        };
        let (y0, y1) = (waist, collar - 0.045);
        let (d0, d1) = (depth(y0), depth(y1));
        for i in &ids {
            let p = top[*i];
            let k = ((p[1] - y0) / (y1 - y0)).clamp(0.0, 1.0);
            top[*i][2] = p[2].max(d0 + (d1 - d0) * k + p[0] * p[0] * 3.4);
        }
        relax(&mut top, &near, &|i| if ids.contains(&i) && top_v[i] > 0.02 { 0.5 } else { 0.0 }, 8);
    }
    let chest = joints[2][1];
    let front = joints[2][2];
    let rise = |p: V| ((p[1] - chest) / (collar - chest)).clamp(-1.0, 1.0);
    let opening = |p: V| if look.vee && p[2] < front { (0.004 + 0.056 * rise(p) - p[0].abs()).min(rise(p) * 0.1) } else { -0.01 };
    let tie = |p: V| if look.female || look.hem < 0.07 { -0.01 } else { 0.013 + 0.006 * (1.0 - rise(p)) - p[0].abs() };
    let vest = |p: V| if look.vest { (p[1] - waist).min(0.185 - p[0].abs()) } else { -0.01 };
    let front_of = |p: V, v: f32| if look.polo && p[2] < front { v } else { 1.0 };
    let button = |p: V| [0.088, 0.112].iter().map(|y| front_of(p, 0.0042 - p[0].abs().max((below(p) - y).abs()))).fold(-0.01f32, |a, v| if v < 0.5 { a.max(v) } else { a });
    let mut rules: Vec<(u8, u8, &dyn Fn(V) -> f32)> = vec![(TOP, SHIRT, &opening), (SHIRT, ACCENT, &tie), (TOP, ACCENT, &vest)];
    let (cut_l, cut_r, cut_a, cut_b, cut_c, cut_d);
    let slit = |p: V| notch(p, 0.013, 0.075);
    if look.polo {
        cut_l = |p: V| front_of(p, p[0] + 0.0045);
        cut_r = |p: V| front_of(p, p[0] - 0.0045);
        cut_a = |p: V| front_of(p, below(p) - 0.0835);
        cut_b = |p: V| front_of(p, below(p) - 0.0925);
        cut_c = |p: V| front_of(p, below(p) - 0.1075);
        cut_d = |p: V| front_of(p, below(p) - 0.1165);
        rules.extend([(TOP, GONE, &slit as &dyn Fn(V) -> f32), (TOP, TOP, &cut_l), (TOP, TOP, &cut_r), (TOP, TOP, &cut_a), (TOP, TOP, &cut_b), (TOP, TOP, &cut_c), (TOP, TOP, &cut_d), (TOP, DARK, &button)]);
    }
    shell(&mut out, &top_v, &top, TOP, &rules, 1.0);
    if look.open {
        // A black blouse, its yoke of thinner cloth between the bust and the band round the neck.
        let mut blouse = pos.clone();
        relax(&mut blouse, &near, &|i| if blouse_v[i] > -0.02 { 0.5 } else { 0.0 }, 8);
        for i in body.iter().map(|i| *i as usize).filter(|i| blouse_v[*i] > -0.03) {
            let under = smooth(0.0, 0.03, top_v[i]);
            blouse[i] = add(blouse[i], scale(nrm[i], (0.005 + wave(pos[i], 40.0) * 0.001) * (1.0 - 0.9 * under)));
        }
        bridge(&mut blouse, &body, &|i| blouse_v[i] > 0.0 && pos[i][1] < joints[2][1], &|i| sleeve_at(i) <= 0.0 && pos[i][1] < joints[2][1] && pos[i][1] > hem_y - 0.07);
        let yoke = |p: V| p[1] - chest - 0.062 - 0.25 * p[0].abs();
        let band = |p: V| 0.0 - below(p) - 0.031;
        shell(&mut out, &blouse_v, &blouse, SHIRT, &[(SHIRT, ACCENT, &yoke), (ACCENT, SHIRT, &band)], 1.0);
    }
    if look.polo {
        let fall_v = field(&|i| if w(i, &[4, 5]) > 0.3 || sleeve_at(i) > 0.0 { -0.05 } else {
            let d = below(pos[i]);
            (0.036 - d).min(d + 0.016).min(if pos[i][2] < front { pos[i][0].abs() - 0.012 - 0.55 * (d + 0.016).max(0.0) } else { 1.0 })
        });
        let mut fold = top.clone();
        for i in body.iter().map(|i| *i as usize).filter(|i| fall_v[*i] > -0.03) {
            fold[i] = add(fold[i], scale(nrm[i], 0.005 + 0.007 * smooth(-0.016, 0.036, below(pos[i]))));
        }
        shell(&mut out, &fall_v, &fold, ACCENT, &[], 2.0);
    }

    let hair_len = if look.cap { 0.014 } else { look.hair };
    let mut hair = pos.clone();
    for i in 0..pos.len() {
        if scalp[i] > -0.03 {
            let p = pos[i];
            let up = smooth(head_y + 0.05, crown, p[1]);
            let edge = smooth(0.0, 0.022, scalp[i]);
            let l = hair_len * edge * (0.55 + 0.6 * up) * (1.0 + 0.35 * wave(p, 90.0)) + 0.002;
            hair[i] = add(p, scale(nrm[i], l));
        }
    }
    if hair_len > 0.0 {
        shell(&mut out, &scalp, &hair, HAIR, &[(HAIR, HAT, &|p| if look.cap { p[1] - eye[1] - 0.034 } else { -0.01 })], 3.0);
    }
    let extra = |out: &mut Shape, faces: Vec<Vec<u32>>, moved: &dyn Fn(V) -> V, bones: &dyn Fn(usize, V) -> Vec<(u8, f32)>, region: &dyn Fn(V) -> u8, keep: f32, both: bool| {
        let mut ids: HashMap<u32, u32> = HashMap::new();
        for f in faces {
            let mut l = Vec::new();
            for i in &f {
                l.push(*ids.entry(*i).or_insert_with(|| {
                    let p = moved(pos[*i as usize]);
                    out.pos.push(p);
                    out.weights.push(bones(*i as usize, p));
                    out.keep.push(keep);
                    out.pos.len() as u32 - 1
                }));
            }
            let c = scale(f.iter().fold([0.0; 3], |a, i| add(a, pos[*i as usize])), 1.0 / f.len() as f32);
            let r = region(c);
            for t in tri(&l) {
                out.faces.push((t, r));
                if both {
                    out.faces.push(([t[2], t[1], t[0]], r));
                }
            }
        }
    };
    if look.long_hair > 0.0 {
        let end = crown - 0.16 - look.long_hair * 0.32;
        let list = src.groups["helper-hair"].iter().filter(|f| f.iter().all(|i| pos[*i as usize][1] > end) && f.iter().any(|i| {
            let p = pos[*i as usize];
            p[1] > eye[1] + 0.105 || p[2] > joints[4][2] - 0.03
        })).cloned().collect();
        extra(&mut out, list, &|p| [p[0] * 0.97, p[1] + 0.004, p[2]], &|_, p| if p[1] > head_y - 0.06 { vec![(4, 1.0)] } else { vec![(4, 0.55), (2, 0.45)] }, &|_| HAIR, 2.0, true);
    }
    if look.skirt > 0.0 {
        let end = hip_y - 0.1 - look.skirt * (hip_y - ankle - 0.16);
        let list = src.groups["helper-skirt"].iter().filter(|f| f.iter().all(|i| pos[*i as usize][1] > end)).cloned().collect();
        let legs = |_: usize, p: V| {
            let t = smooth(hip_y + 0.02, hip_y - 0.3, p[1]) * 0.8;
            let side = smooth(-0.1, 0.1, p[0]);
            vec![(0, 1.0 - t), (16, t * (1.0 - side)), (20, t * side)]
        };
        extra(&mut out, list, &|p| {
            let down = smooth(hip_y + 0.05, hip_y - 0.35, p[1]);
            add(p, scale(norm([p[0], 0.0, p[2]]), 0.016 + look.top + down * (0.01 + (p[0].atan2(p[2]) * 13.0).sin() * 0.005)))
        }, &legs, &|_| BOTTOM, 1.0, true);
    }
    for (g, c, ball) in [("helper-l-eye", eye, 58), ("helper-r-eye", joint("eye.R"), 59)] {
        let mut eyeball = Cloth::default();
        let mut ids: HashMap<u32, u32> = HashMap::new();
        for f in &src.groups[g] {
            let l: Vec<u32> = f.iter().map(|i| *ids.entry(*i).or_insert_with(|| {
                let p = pos[*i as usize];
                eyeball.verts.push(Knot { pos: p, rest: p, nrm: norm(sub(p, c)), field: 0.0, weights: vec![(ball, 1.0)], keep: 60.0 });
                eyeball.verts.len() as u32 - 1
            })).collect();
            eyeball.faces.extend(tri(&l).into_iter().map(|t| (t, WHITE)));
        }
        out.absorb(eyeball);
        // Iris and pupil: a round cap just proud of the ball, kept out of the thinning, fine and coarse.
        let ball_r = src.groups[g].iter().flatten().map(|i| { let d = sub(pos[*i as usize], c); dot(d, d).sqrt() }).fold(0.0, f32::max);
        for (k, n) in [28u32, 8].into_iter().enumerate() {
            let base = out.pos.len() as u32;
            let mut dot_at = |rim: f32, a: u32, lift: f32| {
                let (s, co) = (a as f32 * std::f32::consts::TAU / n as f32).sin_cos();
                out.pos.push(add(c, scale([co * rim, s * rim, -(1.0 - rim * rim).sqrt()], ball_r + lift)));
                out.weights.push(vec![(ball, 1.0)]);
                out.keep.push(60.0);
            };
            dot_at(0.0, 0, 0.0003);
            for (rim, lift) in [(0.23, 0.0003), (0.23, 0.0003), (0.4, 0.0003), (0.52, -0.0001)] {
                for a in 0..n {
                    dot_at(rim, a, lift);
                }
            }
            let at = |ring: u32, a: u32| base + 1 + ring * n + a % n;
            for a in 0..n {
                out.caps[k].push(([base, at(0, a + 1), at(0, a)], DARK));
                for ring in [1, 2] {
                    out.caps[k].extend([([at(ring, a), at(ring, a + 1), at(ring + 1, a)], IRIS), ([at(ring, a + 1), at(ring + 1, a + 1), at(ring + 1, a)], IRIS)]);
                }
            }
        }
    }
    for (g, bone, r, keep) in [("helper-upper-teeth", 4, TOOTH, 6.0), ("helper-lower-teeth", 5, TOOTH, 6.0), ("helper-tongue", 5, MOUTH, 0.6)] {
        extra(&mut out, src.groups[g].clone(), &|p| [p[0] * 0.9, p[1] + if r == TOOTH { if bone == 5 { -0.0025 } else { 0.001 } } else { -0.004 }, p[2] + 0.0065], &|_, _| vec![(bone, 1.0)], &|_| r, keep, false);
    }
    if look.ink && look.sleeve < 1.0 && !look.bare {
        let (wrist, elbow) = (joints[9], joints[8]);
        let d = norm(sub(wrist, elbow));
        let c = add(wrist, scale(d, -0.028));
        let u = norm(sub([-1.0, 0.35, 0.0], scale(d, dot([-1.0, 0.35, 0.0], d))));
        let v = cross(d, u);
        const AROUND: usize = 28;
        let mut reach = [0.02f32; AROUND];
        for i in body.iter().map(|i| *i as usize) {
            let r = sub(pos[i], c);
            let (h, x, y) = (dot(r, d), dot(r, u), dot(r, v));
            let l = (x * x + y * y).sqrt();
            if h.abs() < 0.02 && l < 0.05 {
                let a = (y.atan2(x) / std::f32::consts::TAU * AROUND as f32).round() as i32;
                for k in -2..=2 {
                    let r = &mut reach[(a + k).rem_euclid(AROUND as i32) as usize];
                    *r = r.max(l);
                }
            }
        }
        let mut add_ring = |list: &[(f32, f32)], at: &dyn Fn(usize, f32) -> V, region: u8| {
            let base = out.pos.len() as u32;
            for (h, r) in list {
                for a in 0..AROUND {
                    out.pos.push(add(at(a, *r), scale(d, *h)));
                    out.weights.push(vec![(8, 0.7), (9, 0.3)]);
                    out.keep.push(8.0);
                }
            }
            for k in 0..list.len() as u32 - 1 {
                for a in 0..AROUND as u32 {
                    let (p, q) = (base + k * AROUND as u32 + a, base + k * AROUND as u32 + (a + 1) % AROUND as u32);
                    out.faces.extend([([p, q, p + AROUND as u32], region), ([q, q + AROUND as u32, p + AROUND as u32], region)]);
                }
            }
        };
        let turn = |a: usize| (a as f32 * std::f32::consts::TAU / AROUND as f32).sin_cos();
        let strap = |a: usize, r: f32| { let (s, co) = turn(a); add(c, scale(add(scale(u, co), scale(v, s)), reach[a] + r)) };
        add_ring(&[(-0.0105, 0.0), (-0.0095, 0.0028), (0.0095, 0.0028), (0.0105, 0.0)], &strap, DARK);
        // The case: a rounded square, dark glass over it.
        let lift = reach[0] + 0.001;
        for (rings, region) in [(vec![(0.0, 1.0), (0.0075, 1.0), (0.0092, 0.9)], ACCENT), (vec![(0.0093, 0.9), (0.0099, 0.8), (0.0099, 0.0)], DARK)] {
            let base = out.pos.len() as u32;
            for (h, k) in &rings {
                for a in 0..AROUND {
                    let (s, co) = turn(a);
                    let sq = |v: f32| v.signum() * v.abs().powf(0.55);
                    out.pos.push(add(c, add(scale(u, lift + h), add(scale(v, sq(co) * 0.0165 * k), scale(d, sq(s) * 0.0195 * k)))));
                    out.weights.push(vec![(8, 0.7), (9, 0.3)]);
                    out.keep.push(8.0);
                }
            }
            for k in 0..rings.len() as u32 - 1 {
                for a in 0..AROUND as u32 {
                    let n = AROUND as u32;
                    let (p, q) = (base + k * n + a, base + k * n + (a + 1) % n);
                    out.faces.extend([([p, q, p + n], region), ([q, q + n, p + n], region)]);
                }
            }
        }
    }
    // Roots of head and facial hair, which the game grows and cuts itself.
    let mut roots = Roots { eye, mouth, crown, ..Roots::default() };
    if look.hair <= 0.0 && look.long_hair <= 0.0 {
        let zone = |i: u32| {
            let (p, i) = (pos[i as usize], i as usize);
            scalp[i] > -0.02 || w(i, &[4, 5]) > 0.4 && p[1] < eye[1] + 0.008 && p[1] > mouth[1] - 0.1 && p[2] < joints[4][2] + 0.012 && !lining.contains(&(i as u32))
        };
        let mut coarse: Vec<[u32; 3]> = Vec::new();
        let mut ids: HashMap<u32, u32> = HashMap::new();
        for f in body_faces.iter().filter(|f| f.iter().any(|i| zone(*i)) && !f.iter().any(|i| lining.contains(i))) {
            let l: Vec<u32> = f.iter().map(|i| *ids.entry(*i).or_insert_with(|| {
                let i = *i as usize;
                roots.verts.push(Knot { pos: flesh_pos[i], rest: pos[i], nrm: nrm[i], field: scalp[i], weights: src.weights[i].clone(), keep: 1.0 });
                roots.verts.len() as u32 - 1
            })).collect();
            coarse.extend(tri(&l));
        }
        let mut mids: HashMap<(u32, u32), u32> = HashMap::new();
        for t in &coarse {
            let m = [0, 1, 2].map(|k| {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                *mids.entry((a.min(b), a.max(b))).or_insert_with(|| {
                    let mut k = roots.verts[a as usize].mix(&roots.verts[b as usize], 0.5);
                    k.nrm = norm(k.nrm);
                    roots.verts.push(k);
                    roots.verts.len() as u32 - 1
                })
            });
            roots.faces.extend([[t[0], m[0], m[2]], [m[0], t[1], m[1]], [m[2], m[1], t[2]], m]);
        }
    }
    Ok((joints, out, roots))
}
#[derive(Default)]
struct Roots {
    eye: V,
    mouth: V,
    crown: f32,
    verts: Vec<Knot>,
    faces: Vec<[u32; 3]>,
}
impl Roots {
    /// Strength of make-up at a point: from the lashes up to the crease, drawn out at the corner.
    fn lid(&self, p: V) -> f32 {
        let (x, y) = (p[0].abs() - self.eye[0].abs(), p[1] - self.eye[1]);
        if p[2] > self.eye[2] + 0.02 {
            return 0.0;
        }
        let y = y - 0.12 * x.max(0.0);
        let r = (x / if x > 0.0 { 0.0225 } else { 0.0165 }).powi(2) + (y / if y > 0.0 { 0.0118 } else { 0.0064 }).powi(2);
        (-r.powf(1.5)).exp()
    }
    fn write(&self) -> Vec<u8> {
        let mut o = Vec::new();
        for v in self.eye.iter().chain(&self.mouth).chain([&self.crown]) {
            o.extend(v.to_le_bytes());
        }
        for n in [self.verts.len(), self.faces.len() * 3] {
            o.extend((n as u32).to_le_bytes());
        }
        for k in &self.verts {
            for v in k.pos.iter().chain(&k.nrm).chain([&k.field]) {
                o.extend(v.to_le_bytes());
            }
            o.extend(pack(&k.weights));
        }
        for i in self.faces.iter().flatten() {
            o.extend((*i as u16).to_le_bytes());
        }
        while !o.len().is_multiple_of(4) {
            o.push(0);
        }
        o
    }
}
/// The four strongest bones and their shares of 255.
fn pack(list: &[(u8, f32)]) -> [u8; 8] {
    let mut w = list.to_vec();
    w.sort_by(|a, b| b.1.total_cmp(&a.1));
    w.truncate(4);
    let sum: f32 = w.iter().map(|x| x.1).sum::<f32>().max(1e-6);
    w.resize(4, (0, 0.0));
    let mut q: Vec<i32> = w.iter().map(|x| (x.1 / sum * 255.0).round() as i32).collect();
    q[0] += 255 - q.iter().sum::<i32>();
    std::array::from_fn(|i| if i < 4 { w[i].0 } else { q[i - 4] as u8 })
}
fn shoe_flat(p: V) -> bool {
    p[1] > 0.03
}

pub fn bake(dir: &str, dest: &str) -> Res<()> {
    let src = load(dir)?;
    let mut file: Vec<u8> = Vec::new();
    file.extend((LOOKS.len() as u32).to_le_bytes());
    // A few at a time: each body takes a good deal of memory while it is reduced.
    let mut built: Vec<Res<(Vec<u8>, Vec<u8>)>> = Vec::new();
    for few in LOOKS.chunks(3) {
        built.extend(std::thread::scope(|s| {
            let jobs: Vec<_> = few.iter().map(|l| s.spawn(|| one(&src, dir, l).map_err(|e| e.to_string()))).collect();
            jobs.into_iter().map(|j| j.join().map_err(|_| "worker failed".into()).and_then(|r| r.map_err(Into::into))).collect::<Vec<_>>()
        }));
    }
    // The hair roots of Selim and Defne follow all bodies.
    let mut roots = Vec::new();
    for (i, b) in built.into_iter().enumerate() {
        let (body, hair) = b?;
        file.extend(body);
        if i == 0 || i == 17 {
            roots.extend(hair);
        }
    }
    file.extend(roots);
    fs::write(dest, &file)?;
    println!("{dest}: {} bytes", file.len());
    Ok(())
}

fn one(src: &Source, dir: &str, look: &Look) -> Res<(Vec<u8>, Vec<u8>)> {
    let (joints, shape, roots) = person(src, dir, look)?;
    let mut o: Vec<u8> = Vec::new();
    o.push(u8::from(look.female));
    o.extend([0u8; 3]);
    for j in &joints {
        j.iter().for_each(|v| o.extend(v.to_le_bytes()));
    }
    let whole: Vec<_> = shape.faces.iter().chain(shape.caps.iter().flatten()).copied().collect();
    let full = normals(&shape.pos, &whole);
    let mut lap = vec![([0.0f32; 3], 0.0f32); shape.pos.len()];
    for (t, _) in &shape.faces {
        for k in 0..3 {
            let (a, b) = (t[k] as usize, t[(k + 1) % 3] as usize);
            for (i, j) in [(a, b), (b, a)] {
                lap[i] = (add(lap[i].0, sub(shape.pos[j], shape.pos[i])), lap[i].1 + 1.0);
            }
        }
    }
    let shade: Vec<f32> = (0..shape.pos.len()).map(|i| {
        let c = dot(scale(lap[i].0, 1.0 / lap[i].1.max(1.0)), full[i]);
        (0.82 - c * 60.0).clamp(0.58, 0.92)
    }).collect();
    let mut last = shape.faces.clone();
    let near = if roots.faces.is_empty() { 9000 } else if look.ink && look.sleeve < 1.0 { 21000 } else if look.face.lips > 0.0 { 17000 } else { 13500 };
    for (lod, target) in [near, 2300usize, 620].into_iter().enumerate() {
        if lod > 0 {
            last.retain(|f| f.1 != MOUTH && f.1 != TOOTH);
        }
        last = reduce(&shape.pos, &shape.keep, &last, target);
        let shown: Vec<_> = last.iter().chain(&shape.caps[lod.min(1)]).copied().collect();
        let n = normals(&shape.pos, &shown);
        let mut ids: HashMap<(u32, u8), u16> = HashMap::new();
        let (mut verts, mut idx) = (Vec::new(), Vec::new());
        for (t, r) in &shown {
            for i in t {
                let next = ids.len() as u16;
                let id = *ids.entry((*i, *r)).or_insert_with(|| {
                    let i = *i as usize;
                    let p = shape.pos[i];
                    p.iter().for_each(|v| verts.extend(v.to_le_bytes()));
                    let m = if dot(n[i], full[i]) > 0.0 { norm(add(n[i], full[i])) } else { n[i] };
                    verts.extend(m.map(|v| ((v * 0.5 + 0.5) * 255.0) as u8));
                    verts.push(255);
                    for v in [p[0] * 5.0 + p[2] * 3.0, p[1] * 5.0] {
                        verts.extend(v.to_le_bytes());
                    }
                    // The game multiplies a colour by 1.6 shade − 0.3.
                    let dim = |k: f32| ((shade[i] * 1.6 - 0.3) * k + 0.3) / 1.6;
                    let (r, tone) = match *r {
                        INK => (SKIN, dim(0.3)),
                        BROW => (HAIR, dim(0.62)),
                        SKIN => (SKIN, dim(1.0 - 0.72 * look.face.smoke * roots.lid(p))),
                        // Folds of cloth are seen by the light on them; crevices only darken a little.
                        TOP | BOTTOM | SHIRT | ACCENT if look.face.lips > 0.0 => (*r, 0.8 + (shade[i] - 0.82) * 0.3),
                        r => (r, shade[i]),
                    };
                    verts.extend([r, (tone * 255.0) as u8, 0, 255]);
                    verts.extend(pack(&shape.weights[i]));
                    next
                });
                idx.extend(id.to_le_bytes());
            }
        }
        o.extend((ids.len() as u32).to_le_bytes());
        o.extend((shown.len() as u32 * 3).to_le_bytes());
        o.extend(verts);
        o.extend(idx);
        while !o.len().is_multiple_of(4) {
            o.push(0);
        }
        print!("{}t/{}v ", shown.len(), ids.len());
    }
    println!();
    Ok((o, roots.write()))
}
