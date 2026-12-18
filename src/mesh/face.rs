use super::human::{Body, FacialHair, HairStyle, Sex, inf};
use super::outfit::Headwear;
use super::{Geo, Influences, Lod, Surf, curve, curve5, mat_of, mix, rgb, shade, table};
use crate::anim::Bone;
use crate::gfx::Material;
use crate::math::{PI, TAU, Vec3, smoothstep, vec3};
use crate::noise::{hash2, unit};

struct Head {
    cache: std::cell::Cell<[(f32, [f32; 4]); 4]>,
    hs: f32,
    male: f32,
    width: f32,
    jaw: f32,
    len: f32,
    chin: f32,
    forehead: f32,
    nose_len: f32,
    nose_w: f32,
    bridge: f32,
    hook: f32,
    lips: f32,
    mouth_w: f32,
    eye_x: f32,
    eye_r: f32,
    brow: f32,
    cheek: f32,
    age: f32,
}

type K = (f32, f32, f32, f32, f32);
const MALE: [K; 12] = [
    (-0.132, 0.010, -0.080, -0.066, -0.073),
    (-0.120, 0.034, -0.090, -0.018, -0.050),
    (-0.100, 0.046, -0.089, 0.032, -0.020),
    (-0.075, 0.055, -0.090, 0.062, 0.000),
    (-0.045, 0.064, -0.093, 0.086, 0.005),
    (-0.010, 0.071, -0.093, 0.097, 0.010),
    (0.020, 0.073, -0.091, 0.103, 0.012),
    (0.045, 0.071, -0.093, 0.104, 0.012),
    (0.075, 0.065, -0.085, 0.098, 0.014),
    (0.098, 0.050, -0.064, 0.080, 0.014),
    (0.112, 0.026, -0.030, 0.050, 0.012),
    (0.118, 0.002, 0.008, 0.012, 0.010),
];
const FEMALE: [K; 12] = [
    (-0.128, 0.009, -0.076, -0.064, -0.070),
    (-0.116, 0.030, -0.086, -0.018, -0.048),
    (-0.097, 0.041, -0.086, 0.030, -0.020),
    (-0.072, 0.050, -0.088, 0.060, 0.000),
    (-0.043, 0.062, -0.091, 0.084, 0.005),
    (-0.010, 0.069, -0.091, 0.096, 0.010),
    (0.020, 0.071, -0.090, 0.102, 0.012),
    (0.045, 0.070, -0.092, 0.103, 0.012),
    (0.075, 0.064, -0.086, 0.098, 0.014),
    (0.098, 0.050, -0.066, 0.080, 0.014),
    (0.112, 0.026, -0.032, 0.050, 0.012),
    (0.118, 0.002, 0.008, 0.012, 0.010),
];

fn g2(dx: f32, dy: f32, sx: f32, sy: f32) -> f32 {
    (-(dx * dx) / (sx * sx) - (dy * dy) / (sy * sy)).exp()
}

impl Head {
    fn col(&self, k: usize, y: f32) -> f32 {
        let a = curve5(&MALE, k, y);
        let b = curve5(&FEMALE, k, y);
        b + (a - b) * self.male
    }

    /// Unscaled skull/face surface before features; `y` in reference head units.
    fn row(&self, y: f32) -> [f32; 4] {
        if let Some(r) = self.cache.get().iter().find(|r| r.0 == y) {
            return r.1;
        }
        let mut a = self.col(0, y) * (1.0 + 0.05 * self.width);
        let low = smoothstep(-0.03, -0.09, y);
        a *= 1.0 + 0.09 * self.jaw * low - 0.04 * (1.0 - self.male) * low;
        let mut zf = self.col(1, y);
        let zb = self.col(2, y);
        let zw = self.col(3, y);
        zf -= 0.008 * self.chin * smoothstep(-0.085, -0.115, y);
        zf += 0.008 * self.forehead * smoothstep(0.04, 0.09, y);
        let r = [a, zf, zb, zw];
        let mut c = self.cache.get();
        c.rotate_right(1);
        c[0] = (y, r);
        self.cache.set(c);
        r
    }

    fn base(&self, th: f32, y: f32) -> (Vec3, f32) {
        let [a, zf, zb, zw] = self.row(y);
        let (s, c) = th.sin_cos();
        let (d, e) = if s >= 0.0 { (zw - zf, 2.7) } else { (zb - zw, 2.1) };
        let k = (c.abs().powf(e) / a.max(1e-5).powf(e) + s.abs().powf(e) / d.max(1e-5).powf(e)).powf(-1.0 / e);
        let front = if s > 0.0 { (s * k / d.max(1e-5)).clamp(0.0, 1.0) } else { 0.0 };
        (vec3(c * k, y, zw - s * k), front)
    }

    /// Facial relief: outward offset (toward -z on the face) at reference coordinates.
    fn relief(&self, x: f32, y: f32) -> (f32, f32) {
        let nl = 1.0 + 0.12 * self.nose_len;
        let nw = (1.0 + 0.14 * self.nose_w) * (0.88 + 0.12 * self.male);
        let np = 0.85 * (0.85 + 0.15 * self.male);
        let p = table(&[(-0.048 * nl, 0.0), (-0.042 * nl, 0.009), (-0.034 * nl, 0.018), (-0.025 * nl, 0.019 + 0.002 * self.nose_len), (-0.004, 0.011 + 0.003 * self.bridge), (0.016, 0.005 + 0.002 * self.bridge), (0.03, 0.0)], y);
        let hook = 0.003 * self.hook * g2(0.0, y + 0.006, 1.0, 0.01);
        let w = table(&[(-0.042, 0.016), (-0.028, 0.012), (0.0, 0.0075), (0.03, 0.006)], y) * nw;
        let q = (1.0 - (x / w).powi(2)).max(0.0);
        let mut out = (p + hook) * np * q * q;
        for side in [-1.0f32, 1.0] {
            out += 0.006 * g2(x - side * 0.0155 * nw, y + 0.039 * nl, 0.008, 0.007);
            let ex = side * self.eye_x;
            let m = ((x - ex) / 0.0155).powi(2) + ((y - 0.016) / 0.0064).powi(2);
            out -= 0.011 * (1.0 - smoothstep(0.36, 1.56, m));
            out -= 0.004 * g2(x - ex, y - 0.024, 0.02, 0.011);
            out += 0.0045 * (0.4 + self.male + 0.5 * self.brow) * g2(x - side * 0.03, y - 0.034, 0.03, 0.008);
            out += 0.004 * (1.0 + 0.6 * self.cheek) * g2(x - side * 0.046, y + 0.004, 0.016, 0.016);
            out += 0.003 * self.age * g2(x - side * 0.045, y + 0.088, 0.016, 0.012);
            out -= 0.0025 * (0.5 + self.age) * g2(x - side * 0.024, y + 0.052, 0.004, 0.012);
        }
        let mw = 0.024 * (1.0 + 0.1 * self.mouth_w);
        let lip = 1.0 + 0.45 * self.lips - 0.3 * self.age;
        let upper = g2(x, y + 0.056, mw * 0.85, 0.0055);
        let lower = g2(x, y + 0.0705, mw * 0.75, 0.006);
        out += 0.0026 * lip * upper + 0.003 * lip * lower;
        let crease = g2(x, y + 0.0628, mw, 0.0022);
        out -= 0.0035 * crease;
        out += (0.005 + 0.003 * self.chin) * g2(x, y + 0.104, 0.019, 0.011);
        out -= 0.0025 * g2(x, y + 0.086, 0.02, 0.005);
        let lips_mask = (upper + lower).min(1.0) * (1.0 - crease);
        (out, lips_mask)
    }

    fn point(&self, th: f32, y: f32) -> Vec3 {
        let ly = if y < 0.0 { y / (1.0 + 0.06 * self.len) } else { y };
        let (b, front) = self.base(th, ly);
        let r = if front > 0.0 { self.relief(b.x, ly).0 * front.powf(0.7) } else { 0.0 };
        let cheek_side = 0.003 * (1.0 + 0.6 * self.cheek) * [-1.0f32, 1.0].iter().map(|s| g2(b.x - s * 0.06, ly + 0.004, 0.014, 0.016)).sum::<f32>();
        let side = vec3(b.x, 0.0, 0.0).normalize_or(Vec3::ZERO) * cheek_side;
        (vec3(b.x, y, b.z - r) + side) * self.hs
    }

    fn normal(&self, th: f32, y: f32) -> Vec3 {
        let e = 0.004;
        let p = self.point(th, y);
        let du = self.point(th + e, y) - p;
        let dv = self.point(th, y + e) - p;
        du.cross(dv).normalize_or(Vec3::Z)
    }

    /// Angle on the face whose surface x matches `x` at height `y` (front half).
    fn theta_at(&self, x: f32, y: f32) -> f32 {
        let (mut lo, mut hi) = (0.0f32, PI);
        for _ in 0..14 {
            let mid = 0.5 * (lo + hi);
            if self.base(mid, y).0.x > x { lo = mid } else { hi = mid }
        }
        0.5 * (lo + hi)
    }
}

fn warp(i: usize, n: usize) -> f32 {
    let s = -PI + TAU * i as f32 / n as f32;
    PI * 0.5 + s - 0.42 * s.sin()
}

fn head_weights(local: Vec3, hs: f32) -> Influences {
    let y = local.y / hs;
    let z = local.z / hs;
    let jaw = smoothstep(-0.058, -0.078, y) * smoothstep(0.0, -0.045, z);
    let neck = smoothstep(-0.085, -0.13, y) * smoothstep(-0.03, 0.02, z);
    inf(&[(Bone::Head, (1.0 - jaw) * (1.0 - neck)), (Bone::Jaw, jaw * (1.0 - neck)), (Bone::Neck, neck)])
}

fn hairline(phi: f32, style: HairStyle) -> f32 {
    let base = curve(&[(0.0, 0.072), (0.5, 0.066), (0.9, 0.044), (1.15, 0.004), (1.32, 0.034), (1.75, 0.034), (2.1, -0.004), (2.6, -0.044), (PI, -0.058)], phi);
    match style {
        HairStyle::Receding => base.max(0.09 - phi * 0.05),
        HairStyle::Bald => {
            if phi > 1.0 {
                base
            } else {
                1.0
            }
        }
        _ => base,
    }
}

fn hair_thickness(style: HairStyle, phi: f32, y: f32, th: f32, seed: u32) -> f32 {
    let top = smoothstep(0.03, 0.1, y);
    match style {
        HairStyle::Buzz => 0.0035,
        HairStyle::Short => 0.006 + 0.009 * top,
        HairStyle::SidePart => 0.006 + 0.012 * top + 0.004 * top * (th.cos() * 0.5 + 0.5),
        HairStyle::Long | HairStyle::Bun => 0.008 + 0.006 * top + if style == HairStyle::Long { 0.004 * smoothstep(1.2, 2.6, phi) } else { 0.0 },
        HairStyle::Curly => 0.016 + 0.01 * top + 0.006 * (unit(hash2((th * 9.0) as i32, (y * 120.0) as i32, seed)) - 0.5),
        HairStyle::Receding => 0.004 + 0.003 * top,
        HairStyle::Bald => 0.003,
    }
}

fn beard_mask(style: FacialHair, x: f32, y: f32, phi: f32, mw: f32) -> f32 {
    if phi > 1.62 {
        return 0.0;
    }
    let upper = curve(&[(0.0, -0.042), (0.3, -0.05), (0.6, -0.058), (1.05, -0.04), (1.45, -0.014)], phi);
    let mouth = x.abs() < mw * 1.25 && y > -0.08 && y < -0.047;
    let moustache = x.abs() < mw * 1.1 && (-0.051..=-0.043).contains(&y);
    let chin = x.abs() < 0.02 && y < -0.082 && y > -0.125;
    let full = y < upper && y > -0.14 && !mouth;
    let on = match style {
        FacialHair::None => false,
        FacialHair::Moustache => moustache,
        FacialHair::Goatee => moustache || chin,
        FacialHair::Stubble | FacialHair::ShortBeard | FacialHair::FullBeard => full || moustache,
    };
    if on { 1.0 } else { 0.0 }
}

pub(crate) fn head(b: &mut Body) {
    let p = *b.p;
    let f = p.face;
    let hs = b.d.hs;
    let origin = b.d.head_origin;
    let age = smoothstep(35.0, 75.0, p.age);
    let hd = Head {
        cache: std::cell::Cell::new([(f32::NAN, [0.0; 4]); 4]),
        hs,
        male: b.d.male,
        width: f.width + b.d.fat * 0.6,
        jaw: f.jaw + b.d.fat * 0.5,
        len: f.length,
        chin: f.chin,
        forehead: f.forehead,
        nose_len: f.nose_length + age * 0.3,
        nose_w: f.nose_width,
        bridge: f.nose_bridge,
        hook: f.nose_hook,
        lips: f.lips,
        mouth_w: f.mouth_width,
        eye_x: 0.032 * (1.0 + 0.05 * f.eye_spacing),
        eye_r: 0.0118 * (1.0 + 0.04 * f.eye_size),
        brow: f.brow,
        cheek: f.cheekbones,
        age,
    };
    let lod = b.lod;
    let ys: &[f32] = match lod {
        Lod::L0 => &[-0.134, -0.118, -0.100, -0.084, -0.072, -0.0625, -0.054, -0.044, -0.032, -0.018, -0.004, 0.008, 0.0165, 0.025, 0.036, 0.054, 0.076, 0.096, 0.11, 0.118],
        Lod::L1 => &[-0.134, -0.105, -0.075, -0.055, -0.03, -0.005, 0.016, 0.04, 0.075, 0.105, 0.118],
        Lod::L2 => &[-0.134, -0.09, -0.04, 0.016, 0.075, 0.118],
    };
    let len_k = 1.0 + 0.06 * f.length;
    let ys: Vec<f32> = ys.iter().map(|&y| if y < 0.0 { y * len_k } else { y }).collect();
    let n = lod.pick(20, 12, 8);
    let skin = p.skin;
    let mw = 0.024 * (1.0 + 0.1 * f.mouth_width);
    let lip_c = mix(skin, rgb(160, 72, 72), if p.sex == Sex::Female { 0.42 } else { 0.28 });
    let stubble = matches!(p.facial_hair, FacialHair::Stubble | FacialHair::ShortBeard | FacialHair::FullBeard) || (p.sex == Sex::Male && p.facial_hair == FacialHair::None);
    let stubble_k = match p.facial_hair {
        FacialHair::Stubble => 0.3,
        FacialHair::None => 0.08,
        _ => 0.2,
    };
    let skin_mat = mat_of(Material::Skin, 0.55);
    let paint = |th: f32, y: f32| -> [u8; 4] {
        let ly = if y < 0.0 { y / len_k } else { y };
        let (bp, front) = hd.base(th, ly);
        let x = bp.x;
        let mut c = skin;
        if front <= 0.0 {
            return c;
        }
        let (_, lips) = hd.relief(bp.x, ly);
        c = mix(c, rgb(200, 110, 100), 0.12 * front * [-1.0f32, 1.0].iter().map(|s| g2(x - s * 0.045, ly + 0.02, 0.02, 0.02)).sum::<f32>());
        c = mix(c, rgb(190, 100, 96), 0.12 * front * g2(x, ly + 0.03, 0.01, 0.01));
        c = mix(c, lip_c, (lips * front * 1.4).min(1.0));
        c = mix(c, shade(skin, 0.45), g2(x, ly + 0.0628, mw * 0.9, 0.0018) * front * 0.7);
        for s in [-1.0f32, 1.0] {
            c = mix(c, shade(skin, 0.78), 0.4 * front * g2(x - s * hd.eye_x, ly - 0.026, 0.016, 0.006));
            c = mix(c, shade(skin, 0.8), 0.25 * front * age * g2(x - s * hd.eye_x, ly - 0.004, 0.014, 0.005));
            c = mix(c, shade(skin, 0.35), 0.6 * front * g2(x - s * 0.0075, ly + 0.044, 0.004, 0.0025));
            if lod == Lod::L2 {
                c = mix(c, rgb(70, 50, 40), 0.7 * front * g2(x - s * hd.eye_x, ly - 0.016, 0.008, 0.004));
            }
        }
        let phi = (th - PI * 0.5).sin().atan2((th - PI * 0.5).cos()).abs();
        if stubble && beard_mask(FacialHair::FullBeard, x, ly, phi, mw) > 0.5 {
            c = mix(c, shade(p.hair_color, 0.8), stubble_k);
        }
        c
    };
    let g = &mut b.g;
    let vstart = g.len();
    let istart = g.idx.len();
    g.grid(n, ys.len(), true, false, |i, j| {
        let th = warp(i, n);
        let y = ys.get(j).copied().unwrap_or(0.0);
        Surf::new(origin + hd.point(th, y), paint(th, y), skin_mat)
    });
    let centers: Vec<Vec3> = (vstart..g.len()).map(|k| g.pos.get(k).map_or(origin, |p| vec3(origin.x, p.y, origin.z))).collect();
    g.orient_outward(vstart, istart, &centers);
    for k in vstart..g.len() {
        let local = g.pos.get(k).copied().unwrap_or(origin) - origin;
        let socket = [-1.0f32, 1.0].iter().map(|s| g2(local.x / hs - s * hd.eye_x, local.y / hs - 0.016, 0.014, 0.008)).sum::<f32>();
        if let Some(a) = g.ao.get_mut(k) {
            *a *= 1.0 - 0.35 * socket.min(1.0);
        }
        if let Some(s) = g.skin.get_mut(k) {
            *s = head_weights(local, hs);
        }
    }
    let covered = p.outfit.headwear == Headwear::Hijab;
    if lod != Lod::L2 {
        eyes(g, &hd, origin, p.eye_color, lod);
        brows(g, &hd, origin, p.hair_color, lod);
        if !covered {
            ears(g, &hd, origin, skin, lod, f.ears);
        }
    }
    let hat_line = match p.outfit.headwear {
        Headwear::None => 1.0,
        Headwear::Hijab => -1.0,
        Headwear::PoliceCap => 0.062,
        Headwear::Beret => 0.07,
        Headwear::FlatCap => 0.062,
        Headwear::Beanie => 0.04,
    };
    if hat_line > -0.5 {
        hair(g, &hd, origin, p.hair, p.hair_color, hat_line, lod, p.seed);
    }
    if p.facial_hair != FacialHair::Stubble && p.facial_hair != FacialHair::None {
        beard(g, &hd, origin, p.facial_hair, p.hair_color, mw, lod);
    }
    headwear(b, &hd);
}

#[allow(clippy::too_many_arguments)]
fn shell(g: &mut Geo, hd: &Head, origin: Vec3, ys: &[f32], n: usize, color: &dyn Fn(f32, f32) -> [u8; 4], mat: [u8; 4], offset: &dyn Fn(f32, f32) -> f32) {
    let vstart = g.len();
    let istart = g.idx.len();
    let mut keep = Vec::new();
    g.grid(n, ys.len(), true, false, |i, j| {
        let th = warp(i, n);
        let y = ys.get(j).copied().unwrap_or(0.0);
        let o = offset(th, y);
        keep.push(o > 0.0);
        let p = hd.point(th, y) + hd.normal(th, y) * (o.max(0.0) * hd.hs + 0.0015);
        Surf::new(origin + p, color(th, y), mat)
    });
    let centers: Vec<Vec3> = (vstart..g.len()).map(|k| g.pos.get(k).map_or(origin, |p| vec3(origin.x, p.y.min(origin.y + 0.02), origin.z + 0.01))).collect();
    g.orient_outward(vstart, istart, &centers);
    let tris: Vec<u32> = g.idx.get(istart..).unwrap_or(&[]).to_vec();
    g.idx.truncate(istart);
    for t in tris.as_chunks::<3>().0 {
        if t.iter().any(|&v| keep.get(v as usize - vstart).copied().unwrap_or(false)) {
            g.idx.extend_from_slice(t);
        }
    }
    for k in vstart..g.len() {
        let local = g.pos.get(k).copied().unwrap_or(origin) - origin;
        if let Some(s) = g.skin.get_mut(k) {
            *s = head_weights(local, hd.hs);
        }
    }
}

fn eyes(g: &mut Geo, hd: &Head, origin: Vec3, iris: [u8; 4], lod: Lod) {
    let (nu, nv) = lod.pick((8, 6), (5, 3), (4, 3));
    let mat = mat_of(Material::Ceramic, 0.12);
    for s in [-1.0f32, 1.0] {
        let th = hd.theta_at(s * hd.eye_x, 0.016);
        let surf = hd.base(th, 0.016).0;
        let c = origin + vec3(s * hd.eye_x, 0.016, surf.z + 0.0102) * hd.hs;
        let r = hd.eye_r * hd.hs;
        let vstart = g.len();
        let istart = g.idx.len();
        g.grid(nu, nv + 1, true, false, |i, j| {
            let a = i as f32 / nu as f32 * TAU;
            let el = j as f32 / nv as f32 * PI * 0.62;
            let d = vec3(el.sin() * a.cos(), el.sin() * a.sin(), -el.cos());
            let ang = el;
            let color = if ang < 0.24 {
                rgb(14, 10, 10)
            } else if ang < 0.64 {
                iris
            } else {
                rgb(226, 220, 210)
            };
            Surf::new(c + d * r, color, mat)
        });
        let centers = vec![c; g.len() - vstart];
        g.orient_outward(vstart, istart, &centers);
        g.set_skin(vstart, inf(&[(Bone::Head, 1.0)]));
    }
}

fn brows(g: &mut Geo, hd: &Head, origin: Vec3, color: [u8; 4], lod: Lod) {
    let segs = lod.pick(5, 3, 2);
    let mat = mat_of(Material::Hair, 0.8);
    let c = shade(color, 0.85);
    for s in [-1.0f32, 1.0] {
        let vstart = g.len();
        let istart = g.idx.len();
        g.grid(segs + 1, 2, false, false, |i, j| {
            let u = i as f32 / segs as f32;
            let x = s * (hd.eye_x - 0.019 + u * 0.039);
            let y = 0.0345 + 0.004 * (u * PI).sin() - 0.002 * u + if j == 1 { 0.0065 - 0.003 * u } else { 0.0 };
            let th = hd.theta_at(x, y);
            let pos = origin + hd.point(th, y) + hd.normal(th, y) * (0.0018 * hd.hs);
            Surf::new(pos, c, mat)
        });
        let centers: Vec<Vec3> = (vstart..g.len()).map(|_| origin).collect();
        g.orient_outward(vstart, istart, &centers);
        g.set_skin(vstart, inf(&[(Bone::Head, 1.0)]));
    }
}

fn ears(g: &mut Geo, hd: &Head, origin: Vec3, skin: [u8; 4], lod: Lod, size: f32) {
    let (nu, rings) = lod.pick((8, 4), (6, 3), (4, 2));
    let mat = mat_of(Material::Skin, 0.55);
    let k = 1.0 + 0.1 * size;
    let ry = 0.031 * k;
    let rz = 0.017 * k;
    let prof = [(1.0, 0.004, 0.9), (0.78, 0.0105, 1.0), (0.45, 0.004, 0.75), (0.0, 0.002, 0.7)];
    for s in [-1.0f32, 1.0] {
        let edge = hd.base(PI * 0.5 - s * PI * 0.5, 0.0).0;
        let x0 = edge.x.abs() - 0.004;
        let vstart = g.len();
        let istart = g.idx.len();
        g.grid(nu, rings, true, false, |i, j| {
            let a = i as f32 / nu as f32 * TAU;
            let (rho, out, tone) = prof.get(if rings == 4 { j } else if j == 0 { 0 } else if j + 1 == rings { 3 } else { 1 }).copied().unwrap_or((0.0, 0.0, 1.0));
            let y = 0.002 + a.sin() * ry * rho;
            let z = 0.014 + a.cos() * rz * rho;
            let flare = 0.006 * ((z - 0.004) / rz).clamp(0.0, 1.5);
            let pos = origin + vec3(s * (x0 + out + flare), y, z) * hd.hs;
            Surf::new(pos, shade(mix(skin, rgb(200, 120, 110), 0.12), tone), mat)
        });
        let centers: Vec<Vec3> = (vstart..g.len()).map(|_| origin + vec3(s * x0 * 0.2, 0.0, 0.014) * hd.hs).collect();
        g.orient_outward(vstart, istart, &centers);
        let iend = g.idx.len();
        g.double_side(vstart, istart, iend);
        g.set_skin(vstart, inf(&[(Bone::Head, 1.0)]));
    }
}

#[allow(clippy::too_many_arguments)]
fn hair(g: &mut Geo, hd: &Head, origin: Vec3, style: HairStyle, color: [u8; 4], hat_line: f32, lod: Lod, seed: u32) {
    let mat = mat_of(Material::Hair, 0.7);
    let ys: Vec<f32> = match lod {
        Lod::L0 => vec![-0.07, -0.045, -0.02, 0.004, 0.025, 0.045, 0.062, 0.08, 0.098, 0.11, 0.118],
        Lod::L1 => vec![-0.07, -0.02, 0.03, 0.07, 0.1, 0.118],
        Lod::L2 => vec![-0.06, 0.0, 0.06, 0.118],
    };
    let n = lod.pick(16, 10, 8);
    let col = |th: f32, y: f32| {
        let k = 1.0 + 0.12 * (unit(hash2((th * 20.0) as i32, (y * 300.0) as i32, seed)) - 0.5);
        shade(color, k * (0.85 + 0.15 * smoothstep(0.0, 0.1, y)))
    };
    let offset = |th: f32, y: f32| {
        let phi = (th - PI * 0.5).sin().atan2((th - PI * 0.5).cos()).abs();
        let hl = hairline(phi, style);
        if y < hl - 0.002 || y > hat_line {
            return -1.0;
        }
        let edge = smoothstep(hl - 0.002, hl + 0.01, y);
        hair_thickness(style, phi, y, th, seed) * edge
    };
    shell(g, hd, origin, &ys, n, &col, mat, &offset);
    if style == HairStyle::Long && hat_line > 0.5 {
        let rows = lod.pick(6, 4, 2);
        let cols = lod.pick(10, 6, 4);
        let hs = hd.hs;
        let vstart = g.len();
        let istart = g.idx.len();
        g.grid(cols + 1, rows + 1, false, false, |i, j| {
            let v = j as f32 / rows as f32;
            let ang = PI * 1.5 + (i as f32 / cols as f32 - 0.5) * PI * 1.25;
            let y = 0.0 - v * 0.27;
            let top = hd.base(ang, 0.0).0;
            let r0 = vec3(top.x, 0.0, top.z).length() + 0.012;
            let (sn, cs) = ang.sin_cos();
            let r = r0 + v * 0.04;
            let zc = 0.012 + v * 0.03;
            let pos = origin + vec3(cs * r * (1.0 + v * 0.25), y, zc - sn * r) * hs;
            Surf::new(pos, col(ang, y), mat)
        });
        let centers: Vec<Vec3> = (vstart..g.len()).map(|k| g.pos.get(k).map_or(origin, |p| vec3(origin.x, p.y, origin.z))).collect();
        g.orient_outward(vstart, istart, &centers);
        let iend = g.idx.len();
        g.double_side(vstart, istart, iend);
        for k in vstart..g.len() {
            let dy = (origin.y - g.pos.get(k).map_or(origin.y, |p| p.y)) / hs;
            if let Some(s) = g.skin.get_mut(k) {
                let wn = smoothstep(0.03, 0.12, dy);
                let wc = smoothstep(0.14, 0.24, dy);
                *s = inf(&[(Bone::Head, 1.0 - wn), (Bone::Neck, wn * (1.0 - wc)), (Bone::Chest, wc)]);
            }
        }
    }
    if style == HairStyle::Bun && hat_line > 0.5 {
        let c = origin + vec3(0.0, 0.07, 0.1) * hd.hs;
        let (nu, nv) = lod.pick((8, 5), (6, 4), (4, 3));
        let vstart = g.len();
        let istart = g.idx.len();
        g.grid(nu, nv + 1, true, false, |i, j| {
            let a = i as f32 / nu as f32 * TAU;
            let el = j as f32 / nv as f32 * PI;
            let d = vec3(el.sin() * a.cos(), -el.cos(), el.sin() * a.sin());
            Surf::new(c + vec3(d.x * 0.034, d.y * 0.03, d.z * 0.03) * hd.hs, col(a, 0.08), mat)
        });
        let centers = vec![c; g.len() - vstart];
        g.orient_outward(vstart, istart, &centers);
        g.set_skin(vstart, inf(&[(Bone::Head, 1.0)]));
    }
}

fn beard(g: &mut Geo, hd: &Head, origin: Vec3, style: FacialHair, color: [u8; 4], mw: f32, lod: Lod) {
    let mat = mat_of(Material::Hair, 0.8);
    let ys: Vec<f32> = match lod {
        Lod::L0 => vec![-0.14, -0.125, -0.108, -0.09, -0.076, -0.0625, -0.053, -0.044, -0.032, -0.018, -0.004, 0.008],
        Lod::L1 => vec![-0.14, -0.1, -0.07, -0.05, -0.02, 0.008],
        Lod::L2 => vec![-0.14, -0.09, -0.04, 0.008],
    };
    let n = lod.pick(20, 12, 8);
    let c = shade(color, 0.9);
    let col = |_: f32, _: f32| c;
    let thick = match style {
        FacialHair::FullBeard => 0.011,
        FacialHair::ShortBeard => 0.0045,
        FacialHair::Moustache => 0.004,
        _ => 0.004,
    };
    let offset = |th: f32, y: f32| {
        let (b, _) = hd.base(th, y);
        let phi = (th - PI * 0.5).sin().atan2((th - PI * 0.5).cos()).abs();
        let m = beard_mask(style, b.x, y, phi, mw);
        if m <= 0.0 {
            return -1.0;
        }
        thick * (1.0 + 0.8 * smoothstep(-0.08, -0.12, y) * if style == FacialHair::FullBeard { 1.0 } else { 0.2 })
    };
    shell(g, hd, origin, &ys, n, &col, mat, &offset);
}

fn ring_skin(g: &mut Geo, vstart: usize, w: Influences) {
    g.set_skin(vstart, w);
}

fn headwear(b: &mut Body, hd: &Head) {
    let p = *b.p;
    let o = p.outfit;
    let origin = b.d.head_origin;
    let lod = b.lod;
    let hs = hd.hs;
    let c = o.head_color;
    let g = &mut b.g;
    match o.headwear {
        Headwear::None => {}
        Headwear::Hijab => {
            let mat = mat_of(Material::Fabric, 0.9);
            let ys: Vec<f32> = match lod {
                Lod::L0 => vec![-0.14, -0.12, -0.1, -0.08, -0.06, -0.04, -0.02, 0.0, 0.02, 0.04, 0.06, 0.08, 0.1, 0.112, 0.118],
                Lod::L1 => vec![-0.14, -0.1, -0.06, -0.02, 0.02, 0.06, 0.1, 0.118],
                Lod::L2 => vec![-0.14, -0.05, 0.04, 0.118],
            };
            let n = lod.pick(20, 12, 8);
            let col = |th: f32, y: f32| shade(c, 0.92 + 0.08 * (th * 3.0 + y * 40.0).sin());
            let offset = |th: f32, y: f32| {
                let (bp, front) = hd.base(th, y);
                let face = (bp.x / 0.058).powi(2) + ((y + 0.03) / 0.083).powi(2);
                if front > 0.35 && face < 1.0 { -1.0 } else { 0.012 + 0.004 * smoothstep(0.0, -0.12, y) }
            };
            shell(g, hd, origin, &ys, n, &col, mat, &offset);
            let rows = lod.pick(4, 3, 2);
            let cols = lod.pick(16, 10, 6);
            let h = b.d.h;
            let vstart = g.len();
            let istart = g.idx.len();
            g.grid(cols, rows + 1, true, false, |i, j| {
                let v = j as f32 / rows as f32;
                let th = i as f32 / cols as f32 * TAU;
                let y = origin.y - (0.115 + v * 0.13) * hs;
                let a = (0.062 + v * 0.07) * hs + v * v * 0.02 * h;
                let f = (0.07 + v * 0.05) * hs;
                let bk = (0.07 + v * 0.06) * hs;
                let s = super::section(a, f, bk, 2.2, th);
                Surf::new(vec3(s.x, y, s.z + 0.004 * h * v - 0.01 * hs * (1.0 - v)), col(th, -v), mat)
            });
            let centers: Vec<Vec3> = (vstart..g.len()).map(|k| g.pos.get(k).map_or(origin, |q| vec3(0.0, q.y, 0.0))).collect();
            g.orient_outward(vstart, istart, &centers);
            for k in vstart..g.len() {
                let dy = (origin.y - g.pos.get(k).map_or(origin.y, |q| q.y)) / hs;
                if let Some(s) = g.skin.get_mut(k) {
                    let wc = smoothstep(0.15, 0.24, dy);
                    *s = inf(&[(Bone::Head, (1.0 - wc) * 0.4), (Bone::Neck, (1.0 - wc) * 0.6), (Bone::Chest, wc)]);
                }
            }
        }
        Headwear::PoliceCap | Headwear::FlatCap | Headwear::Beanie => {
            let (low, off, cmat) = match o.headwear {
                Headwear::PoliceCap => (0.056, 0.01, mat_of(Material::Cloth, 0.6)),
                Headwear::FlatCap => (0.056, 0.008, mat_of(Material::Cloth, 0.9)),
                _ => (0.032, 0.011, mat_of(Material::Fabric, 0.95)),
            };
            let ys: Vec<f32> = (0..lod.pick(7, 5, 3)).map(|k| low + (0.118 - low) * k as f32 / lod.pick(6, 4, 2) as f32).collect();
            let n = lod.pick(20, 12, 8);
            let crown = o.headwear == Headwear::PoliceCap;
            let col = |th: f32, y: f32| {
                let band = crown && y < low + 0.018;
                let badge = crown && band && (th - PI * 0.5).abs() < 0.15;
                if badge {
                    rgb(200, 170, 80)
                } else if band {
                    shade(c, 0.55)
                } else if o.headwear == Headwear::Beanie && y < low + 0.016 {
                    shade(c, 0.85)
                } else {
                    c
                }
            };
            let offset = |th: f32, y: f32| {
                let lift = if crown { 0.035 * smoothstep(0.07, 0.118, y) * (1.0 + 0.4 * th.sin()) } else { 0.0 };
                let roll = if o.headwear == Headwear::Beanie { 0.004 * (1.0 - smoothstep(low, low + 0.016, y)) } else { 0.0 };
                off + lift + roll
            };
            shell(g, hd, origin, &ys, n, &col, cmat, &offset);
            if o.headwear != Headwear::Beanie {
                let peak = if crown { 0.05 } else { 0.045 };
                let vstart = g.len();
                let istart = g.idx.len();
                let cols = lod.pick(8, 5, 3);
                g.grid(cols + 1, 2, false, false, |i, j| {
                    let th = PI * 0.5 + (i as f32 / cols as f32 - 0.5) * 1.9;
                    let rim = hd.point(th, low) + hd.normal(th, low) * (off * hs);
                    let out = vec3(th.cos(), 0.0, -th.sin()) * (peak * hs * j as f32 * (0.4 + 0.6 * th.sin().max(0.0)));
                    let drop = vec3(0.0, -0.022 * hs * j as f32, 0.0);
                    Surf::new(origin + rim + out + drop, shade(c, if crown { 0.4 } else { 0.9 }), mat_of(Material::Leather, 0.3))
                });
                let centers: Vec<Vec3> = (vstart..g.len()).map(|_| origin + vec3(0.0, 1.0, 0.0)).collect();
                g.orient_outward(vstart, istart, &centers);
                let iend = g.idx.len();
                g.double_side(vstart, istart, iend);
                ring_skin(g, vstart, inf(&[(Bone::Head, 1.0)]));
            }
        }
        Headwear::Beret => {
            let (nu, nv) = lod.pick((14, 5), (10, 4), (6, 3));
            let ctr = origin + vec3(0.012, 0.096, 0.004) * hs;
            let vstart = g.len();
            let istart = g.idx.len();
            g.grid(nu, nv + 1, true, false, |i, j| {
                let a = i as f32 / nu as f32 * TAU;
                let el = j as f32 / nv as f32 * PI;
                let d = vec3(el.sin() * a.cos(), -el.cos(), el.sin() * a.sin());
                let tilt = d.x * 0.25;
                let q = vec3(d.x * 0.098, d.y * 0.026 - tilt * 0.04, d.z * 0.096) * hs;
                Surf::new(ctr + q, if j == 0 { shade(c, 0.6) } else { c }, mat_of(Material::Fabric, 0.95))
            });
            let centers = vec![ctr; g.len() - vstart];
            g.orient_outward(vstart, istart, &centers);
            g.set_skin(vstart, inf(&[(Bone::Head, 1.0)]));
        }
    }
}
