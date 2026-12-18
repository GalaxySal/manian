use super::buildings::{Building, F_BALCONY, F_BAY, F_CORNICE, F_SHUTTERS, F_SOLAR, GroundUse, Roof, Structure, Style};
use super::geo::{outward, rnd_u};
use super::mesh::{Layer, MeshBuilder, Surf, surf};
use super::terrain::Terrain;
use crate::gfx::Material;
use crate::math::{PI, Vec2, Vec3, vec2, vec3};
use crate::noise::unit;

const O: Layer = Layer::Opaque;

pub fn face(mb: &mut MeshBuilder, l: Layer, p: [Vec3; 4], want: Vec3, s: &Surf) {
    let n = (p[1] - p[0]).cross(p[3] - p[0]);
    if n.dot(want) >= 0.0 {
        mb.quad(l, p, s);
    } else {
        mb.quad(l, [p[3], p[2], p[1], p[0]], s);
    }
}

pub fn tri_face(mb: &mut MeshBuilder, l: Layer, p: [Vec3; 3], want: Vec3, s: &Surf) {
    let n = (p[1] - p[0]).cross(p[2] - p[0]);
    if n.dot(want) >= 0.0 {
        mb.tri(l, p, s);
    } else {
        mb.tri(l, [p[0], p[2], p[1]], s);
    }
}

fn wall_mat(style: Style) -> Material {
    match style {
        Style::StoneHouse | Style::Mosque | Style::Church => Material::Stone,
        Style::Warehouse => Material::Brick,
        Style::Factory | Style::Shed | Style::Block | Style::Prison => Material::Concrete,
        Style::Tower => Material::Glass,
        _ => Material::Plaster,
    }
}

struct Frame {
    o: Vec3,
    u: Vec3,
    n: Vec3,
    w: f32,
}

impl Frame {
    fn p(&self, u: f32, v: f32, d: f32) -> Vec3 {
        self.o + self.u * u + Vec3::Y * v + self.n * d
    }
    fn rect(&self, mb: &mut MeshBuilder, l: Layer, (u0, u1): (f32, f32), (v0, v1): (f32, f32), d: f32, s: &Surf) {
        if u1 - u0 < 0.01 || v1 - v0 < 0.01 {
            return;
        }
        mb.quad(l, [self.p(u0, v0, d), self.p(u1, v0, d), self.p(u1, v1, d), self.p(u0, v1, d)], s);
    }
    fn boxed(&self, mb: &mut MeshBuilder, (u0, u1): (f32, f32), (v0, v1): (f32, f32), (d0, d1): (f32, f32), s: &Surf) {
        let c = self.p((u0 + u1) * 0.5, (v0 + v1) * 0.5, (d0 + d1) * 0.5);
        mb.obox(O, c, self.u * ((u1 - u0) * 0.5), Vec3::Y * ((v1 - v0) * 0.5), self.n * ((d1 - d0) * 0.5), s);
    }
    fn ledge(&self, mb: &mut MeshBuilder, (u0, u1): (f32, f32), (v0, v1): (f32, f32), d: f32, s: &Surf, under: bool) {
        mb.quad(O, [self.p(u0, v1, d), self.p(u1, v1, d), self.p(u1, v1, 0.0), self.p(u0, v1, 0.0)], s);
        self.rect(mb, O, (u0, u1), (v0, v1), d, s);
        if under {
            mb.quad(O, [self.p(u0, v0, 0.0), self.p(u1, v0, 0.0), self.p(u1, v0, d), self.p(u0, v0, d)], &s.shade(0.7));
        }
    }
    fn hole(&self, mb: &mut MeshBuilder, (u0, u1): (f32, f32), (v0, v1): (f32, f32), depth: f32, reveal: &Surf, glass: &Surf) {
        let r = -depth;
        face(mb, O, [self.p(u0, v0, 0.0), self.p(u0, v0, r), self.p(u0, v1, r), self.p(u0, v1, 0.0)], self.u, reveal);
        face(mb, O, [self.p(u1, v0, 0.0), self.p(u1, v1, 0.0), self.p(u1, v1, r), self.p(u1, v0, r)], -self.u, reveal);
        face(mb, O, [self.p(u0, v1, 0.0), self.p(u0, v1, r), self.p(u1, v1, r), self.p(u1, v1, 0.0)], -Vec3::Y, reveal);
        face(mb, O, [self.p(u0, v0, 0.0), self.p(u1, v0, 0.0), self.p(u1, v0, r), self.p(u0, v0, r)], Vec3::Y, reveal);
        self.rect(mb, O, (u0, u1), (v0, v1), r, glass);
    }
}

fn band(fr: &Frame, mb: &mut MeshBuilder, v0: f32, v1: f32, holes: &[(f32, f32)], wy: (f32, f32), wall: &Surf) {
    if holes.is_empty() {
        fr.rect(mb, O, (0.0, fr.w), (v0, v1), 0.0, wall);
        return;
    }
    fr.rect(mb, O, (0.0, fr.w), (v0, wy.0), 0.0, wall);
    fr.rect(mb, O, (0.0, fr.w), (wy.1, v1), 0.0, wall);
    let mut u = 0.0;
    for &(a, b) in holes {
        fr.rect(mb, O, (u, a), (wy.0, wy.1), 0.0, wall);
        u = b;
    }
    fr.rect(mb, O, (u, fr.w), (wy.0, wy.1), 0.0, wall);
}

fn glass_surf(h: u32) -> Surf {
    let lit = unit(h) < 0.35;
    surf(Material::Glass, [52, 62, 70], 0.08).emissive(if lit { 0.55 } else { 0.0 })
}

fn facade(mb: &mut MeshBuilder, b: &Building, side: usize, lod: u8) {
    let (a, c) = b.side(side);
    let n = outward(a, c);
    let w = a.distance(c);
    if w < 0.5 {
        return;
    }
    let fr = Frame { o: vec3(c.x, b.ground_y, c.y), u: ((a - c) * (1.0 / w)).extend(0.0), n: n.extend(0.0), w };
    let h = b.height();
    let seed = b.seed() ^ (side as u32 * 7919);
    let wall = surf(wall_mat(b.style), b.wall, 0.85);
    let plinth = surf(Material::Stone, [150, 142, 130], 0.9).ao(0.8);
    let drop = b.ground_y - b.base_y;
    if drop > 0.05 {
        fr.rect(mb, O, (0.0, w), (-drop, 0.0), 0.0, &plinth);
    }
    if b.party.get(side).copied().unwrap_or(false) {
        fr.rect(mb, O, (0.0, w), (0.0, h), 0.0, &wall.shade(0.92));
        return;
    }
    if lod > 0 {
        fr.rect(mb, O, (0.0, w), (0.0, h), 0.0, &wall);
        if matches!(b.ground, GroundUse::Shop(_)) && side == 0 {
            fr.rect(mb, O, (0.4, w - 0.4), (0.3, b.ground_h - 0.9), 0.02, &glass_surf(seed));
        }
        return;
    }
    let detail = side == 0 || matches!(b.style, Style::Mosque | Style::Church | Style::Civic);
    let bay_w = match b.style {
        Style::Tower => 1.6,
        Style::Factory | Style::Warehouse => 6.0,
        Style::Block => 3.3,
        Style::Belle => 3.4,
        _ => 3.2,
    };
    let bays = ((w / bay_w).round() as usize).clamp(1, 40);
    let bw = w / bays as f32;
    let reveal = surf(wall_mat(b.style), b.trim, 0.8).ao(0.7);
    let trim = surf(Material::Stone, b.trim, 0.7);
    let shutter = surf(Material::Wood, [60, 86, 70], 0.8);
    let gh = b.ground_h;
    let shop = matches!(b.ground, GroundUse::Shop(_) | GroundUse::Office) && side == 0;
    let worship = matches!(b.style, Style::Mosque | Style::Church);
    if shop {
        let k = match b.ground {
            GroundUse::Shop(k) => k.awning_rgb(),
            _ => [90, 100, 110],
        };
        let door_bay = (seed as usize) % bays;
        let mut holes = Vec::new();
        for i in 0..bays {
            let u0 = i as f32 * bw + 0.3;
            let u1 = (i + 1) as f32 * bw - 0.3;
            holes.push((u0, u1));
        }
        band(&fr, mb, 0.0, gh, &holes, (0.15, gh - 0.9), &surf(Material::Stone, [96, 90, 84], 0.7));
        for (i, &(u0, u1)) in holes.iter().enumerate() {
            let g = if i == door_bay { surf(Material::Wood, [70, 50, 38], 0.6) } else { surf(Material::Glass, [60, 72, 80], 0.06).emissive(0.5) };
            fr.hole(mb, (u0, u1), (if i == door_bay { 0.0 } else { 0.15 }, gh - 0.9), 0.25, &surf(Material::Metal, [60, 60, 60], 0.5), &g);
        }
        fr.boxed(mb, (0.1, w - 0.1), (gh - 0.85, gh - 0.2), (0.0, 0.12), &surf(Material::Metal, k, 0.6));
        let aw = surf(Material::Fabric, k, 0.9);
        let y = gh - 0.95;
        face(mb, O, [fr.p(0.2, y + 0.3, 0.0), fr.p(w - 0.2, y + 0.3, 0.0), fr.p(w - 0.2, y - 0.25, 1.3), fr.p(0.2, y - 0.25, 1.3)], Vec3::Y + fr.n, &aw);
        face(mb, O, [fr.p(0.2, y + 0.3, 0.0), fr.p(w - 0.2, y + 0.3, 0.0), fr.p(w - 0.2, y - 0.25, 1.3), fr.p(0.2, y - 0.25, 1.3)], -Vec3::Y - fr.n, &aw.shade(0.7));
        fr.rect(mb, O, (0.2, w - 0.2), (y - 0.5, y - 0.25), 1.3, &aw);
    } else {
        let door = if side == 0 { Some((seed as usize / 3) % bays) } else { None };
        let mut holes = Vec::new();
        for i in 0..bays {
            let cu = (i as f32 + 0.5) * bw;
            let hw = if Some(i) == door { 0.6 } else { (bw * 0.24).min(0.7) };
            holes.push((cu - hw, cu + hw));
        }
        let wy = if worship { (1.2, gh - 2.0) } else { (0.9, gh - 0.7) };
        fr.rect(mb, O, (0.0, w), (0.0, gh), 0.0, &wall);
        for (i, &(u0, u1)) in holes.iter().enumerate() {
            if Some(i) == door {
                fr.rect(mb, O, (u0, u1), (0.0, 2.3), 0.04, &surf(Material::Wood, [84, 58, 40], 0.6));
                if detail {
                    fr.boxed(mb, (u0 - 0.15, u1 + 0.15), (2.3, 2.5), (0.0, 0.1), &trim);
                }
            } else {
                fr.rect(mb, O, (u0, u1), (wy.0, wy.1), 0.03, &glass_surf(seed ^ i as u32));
            }
        }
    }
    let uppers = b.floors.saturating_sub(1) as usize;
    let fh = b.floor_h;
    let tower = b.style == Style::Tower;
    for f in 0..uppers {
        let v0 = gh + f as f32 * fh;
        let v1 = v0 + fh;
        let fseed = rnd_u(seed, f as u32 + 1);
        if tower {
            fr.rect(mb, O, (0.0, w), (v0, v0 + 0.9), 0.0, &wall.shade(0.8));
            if detail {
                fr.hole(mb, (0.0, w), (v0 + 0.9, v1), 0.25, &reveal, &glass_surf(fseed));
            } else {
                fr.rect(mb, O, (0.0, w), (v0 + 0.9, v1), 0.0, &glass_surf(fseed));
            }
            continue;
        }
        let ww = match b.style {
            Style::Factory | Style::Warehouse => bw * 0.6,
            Style::Belle | Style::Civic => (bw * 0.42).min(1.4),
            _ => (bw * 0.44).min(1.5),
        };
        let wy = (v0 + 0.85, v0 + 0.85 + (fh - 1.45).max(0.8));
        let holes: Vec<(f32, f32)> = (0..bays).map(|i| ((i as f32 + 0.5) * bw - ww * 0.5, (i as f32 + 0.5) * bw + ww * 0.5)).collect();
        if detail {
            band(&fr, mb, v0, v1, &holes, wy, &wall);
            for (i, &(u0, u1)) in holes.iter().enumerate() {
                let g = glass_surf(fseed ^ i as u32);
                fr.hole(mb, (u0, u1), (wy.0, wy.1), 0.22, &reveal, &g);
                if matches!(b.style, Style::Belle | Style::Civic | Style::Timber) {
                    fr.ledge(mb, (u0 - 0.1, u1 + 0.1), (wy.0 - 0.12, wy.0), 0.12, &trim, false);
                }
                if b.flags & F_SHUTTERS != 0 {
                    fr.rect(mb, O, (u0 - ww * 0.5, u0), (wy.0, wy.1), 0.05, &shutter);
                    fr.rect(mb, O, (u1, u1 + ww * 0.5), (wy.0, wy.1), 0.05, &shutter);
                }
                if b.flags & F_BALCONY != 0 && (i + f) % 2 == 0 {
                    let bs = surf(Material::Concrete, [200, 198, 190], 0.8).ao(0.8);
                    fr.ledge(mb, (u0 - 0.6, u1 + 0.6), (v0 - 0.05, v0 + 0.13), 1.1, &bs, true);
                    let rail = surf(Material::Metal, [70, 70, 72], 0.5).metal(0.5);
                    mb.quad2(O, [fr.p(u0 - 0.6, v0 + 0.13, 1.08), fr.p(u1 + 0.6, v0 + 0.13, 1.08), fr.p(u1 + 0.6, v0 + 1.05, 1.08), fr.p(u0 - 0.6, v0 + 1.05, 1.08)], &rail);
                }
            }
            if b.flags & F_BAY != 0 && bays >= 3 {
                let u0 = bw;
                let u1 = w - bw;
                let bay_wall = wall.shade(1.04);
                fr.boxed(mb, (u0, u1), (v0 + 0.05, v1), (0.0, 0.7), &bay_wall);
                fr.rect(mb, O, (u0 + 0.3, u1 - 0.3), (wy.0, wy.1), 0.73, &glass_surf(fseed));
            }
        } else {
            fr.rect(mb, O, (0.0, w), (v0, v1), 0.0, &wall);
            for (i, &(u0, u1)) in holes.iter().enumerate() {
                fr.rect(mb, O, (u0, u1), (wy.0, wy.1), 0.03, &glass_surf(fseed ^ i as u32));
            }
        }
    }
    if b.flags & F_CORNICE != 0 {
        fr.boxed(mb, (-0.2, w + 0.2), (h - 0.45, h), (0.0, 0.35), &trim);
    }
}

fn roof_y(b: &Building) -> f32 {
    b.top_y()
}

fn long_axis(b: &Building) -> (Vec2, Vec2, f32, f32) {
    let c = b.center();
    let s0 = b.corners[1] - b.corners[0];
    let s1 = b.corners[2] - b.corners[1];
    if s0.length() >= s1.length() {
        (c, s0.normalize_or_zero(), s0.length(), s1.length())
    } else {
        (c, s1.normalize_or_zero(), s1.length(), s0.length())
    }
}

fn roof(mb: &mut MeshBuilder, b: &Building, lod: u8) {
    let y = roof_y(b);
    let tile = surf(Material::RoofTile, b.roof_rgb, 0.8);
    let (c, ax, len, wid) = long_axis(b);
    let side = ax.perp();
    match b.roof {
        Roof::Flat => {
            let top = surf(Material::Concrete, [128, 126, 120], 0.95);
            mb.prism(O, &b.corners, y, y, &top, true);
            if lod == 0 {
                let par = surf(wall_mat(b.style), b.wall, 0.85);
                for i in 0..4 {
                    let (a, e) = b.side(i);
                    let n = outward(a, e);
                    let m = (a + e) * 0.5 - n * 0.12;
                    let t = (e - a) * 0.5;
                    mb.obox(O, m.extend(y + 0.45), t.extend(0.0), Vec3::Y * 0.45, n.extend(0.0) * 0.12, &par);
                }
                if b.flags & F_SOLAR != 0 {
                    let k = 1 + (b.seed() % 3) as usize;
                    for i in 0..k {
                        let p = c + ax * ((i as f32 - (k as f32 - 1.0) * 0.5) * 2.6) + side * (wid * 0.2);
                        let base = p.extend(y);
                        let sv = surf(Material::Glass, [40, 50, 80], 0.2).metal(0.3);
                        let u = ax.extend(0.0);
                        let sd = side.extend(0.0);
                        face(mb, O, [base - u * 0.9 - sd * 0.7, base + u * 0.9 - sd * 0.7, base + u * 0.9 + sd * 0.5 + Vec3::Y * 1.0, base - u * 0.9 + sd * 0.5 + Vec3::Y * 1.0], Vec3::Y - sd, &sv);
                        let tank = surf(Material::Metal, [220, 220, 216], 0.4).metal(0.6);
                        mb.obox(O, base + sd * 0.8 + Vec3::Y * 1.25, u * 0.9, Vec3::Y * 0.25, sd * 0.25, &tank);
                    }
                }
            }
        }
        Roof::Hip | Roof::Gable => {
            let e = 0.45;
            let hl = len * 0.5 + e;
            let hw = wid * 0.5 + e;
            let rise = (wid * 0.5) * if b.style == Style::Timber { 0.42 } else { 0.5 };
            let p = |a: f32, s: f32, h: f32| (c + ax * a + side * s).extend(y + h);
            let inset = if b.roof == Roof::Hip { (hl - hw).max(0.5) } else { hl };
            let ridge0 = p(-inset, 0.0, rise);
            let ridge1 = p(inset, 0.0, rise);
            let (c00, c10, c11, c01) = (p(-hl, -hw, -0.15), p(hl, -hw, -0.15), p(hl, hw, -0.15), p(-hl, hw, -0.15));
            let sd = vec3(side.x, 0.0, side.y);
            let axv = vec3(ax.x, 0.0, ax.y);
            face(mb, O, [c00, c10, ridge1, ridge0], Vec3::Y - sd, &tile);
            face(mb, O, [c11, c01, ridge0, ridge1], Vec3::Y + sd, &tile);
            if b.roof == Roof::Hip {
                tri_face(mb, O, [c10, c11, ridge1], Vec3::Y + axv, &tile.shade(0.95));
                tri_face(mb, O, [c01, c00, ridge0], Vec3::Y - axv, &tile.shade(0.95));
            } else {
                let wall = surf(wall_mat(b.style), b.wall, 0.85);
                let g = |a: f32, s: f32, h: f32| (c + ax * a + side * s).extend(y + h);
                tri_face(mb, O, [g(len * 0.5, -wid * 0.5, 0.0), g(len * 0.5, wid * 0.5, 0.0), g(len * 0.5, 0.0, rise * (wid * 0.5) / hw)], axv, &wall);
                tri_face(mb, O, [g(-len * 0.5, wid * 0.5, 0.0), g(-len * 0.5, -wid * 0.5, 0.0), g(-len * 0.5, 0.0, rise * (wid * 0.5) / hw)], -axv, &wall);
            }
            face(mb, O, [c00, c10, c11, c01], -Vec3::Y, &surf(Material::Wood, [90, 74, 60], 0.9).ao(0.6));
            if lod == 0 && matches!(b.style, Style::StoneHouse | Style::Timber | Style::Villa | Style::Whitewashed) {
                let ch = c + ax * (len * 0.25) + side * (wid * 0.2);
                mb.post(O, ch.extend(y), axv, (0.35, 0.35), rise + 0.9, &surf(Material::Brick, [140, 90, 70], 0.9));
            }
        }
        Roof::Sawtooth => {
            let teeth = ((len / 8.0).round() as usize).max(1);
            let tl = len / teeth as f32;
            let sd = vec3(side.x, 0.0, side.y);
            let axv = vec3(ax.x, 0.0, ax.y);
            let metal = surf(Material::Metal, [150, 150, 148], 0.5).metal(0.6);
            let glass = surf(Material::Glass, [70, 84, 90], 0.1);
            for t in 0..teeth {
                let a0 = -len * 0.5 + t as f32 * tl;
                let a1 = a0 + tl;
                let p = |a: f32, s: f32, h: f32| (c + ax * a + side * s).extend(y + h);
                face(mb, O, [p(a0, -wid * 0.5, 0.0), p(a1, -wid * 0.5, 2.8), p(a1, wid * 0.5, 2.8), p(a0, wid * 0.5, 0.0)], Vec3::Y - axv, &metal);
                face(mb, O, [p(a1, -wid * 0.5, 0.0), p(a1, wid * 0.5, 0.0), p(a1, wid * 0.5, 2.8), p(a1, -wid * 0.5, 2.8)], axv, &glass);
                tri_face(mb, O, [p(a0, -wid * 0.5, 0.0), p(a1, -wid * 0.5, 0.0), p(a1, -wid * 0.5, 2.8)], -sd, &metal);
                tri_face(mb, O, [p(a0, wid * 0.5, 0.0), p(a1, wid * 0.5, 0.0), p(a1, wid * 0.5, 2.8)], sd, &metal);
            }
        }
    }
}

fn worship(mb: &mut MeshBuilder, b: &Building, lod: u8) {
    let y = roof_y(b);
    let (c, ax, len, wid) = long_axis(b);
    let segs = if lod == 0 { 16 } else { 8 };
    let stone = surf(Material::Stone, b.wall, 0.8);
    if b.style == Style::Mosque {
        mb.prism(O, &b.corners, y, y, &surf(Material::Concrete, [150, 146, 140], 0.9), true);
        let r = wid.min(len) * 0.4;
        mb.cylinder(O, c.extend(y), (r, r, 1.6), segs, &stone, false);
        let dome: Vec<(f32, f32)> = (0..=6).map(|k| {
            let a = k as f32 / 6.0 * PI * 0.5;
            (a.cos() * r + 0.001, a.sin() * r * 0.9)
        })
        .collect();
        mb.lathe(O, c.extend(y + 1.6), &dome, segs, &surf(Material::Metal, [120, 130, 136], 0.5).metal(0.6));
        let m = b.corners[2] + (c - b.corners[2]).normalize_or_zero() * 2.0;
        let mh = b.height() + 22.0;
        mb.cylinder(O, m.extend(b.ground_y), (1.4, 1.2, mh), segs.min(10), &stone, false);
        mb.cylinder(O, m.extend(b.ground_y + mh * 0.78), (1.9, 1.9, 0.5), segs.min(10), &stone, true);
        mb.lathe(O, m.extend(b.ground_y + mh), &[(1.25, 0.0), (0.02, 4.5)], segs.min(10), &surf(Material::Metal, [110, 120, 126], 0.5).metal(0.6));
    } else {
        let mut gb = b.clone();
        gb.roof = Roof::Gable;
        roof(mb, &gb, lod);
        let t = b.corners[0] + (c - b.corners[0]).normalize_or_zero() * 3.5;
        let th = b.height() + 14.0;
        let axv = vec3(ax.x, 0.0, ax.y);
        mb.post(O, t.extend(b.ground_y), axv, (2.6, 2.6), th, &stone);
        let top = t.extend(b.ground_y + th);
        let sq = [vec2(-2.8, -2.8), vec2(2.8, -2.8), vec2(2.8, 2.8), vec2(-2.8, 2.8)];
        let tile = surf(Material::RoofTile, b.roof_rgb, 0.8);
        for i in 0..4 {
            let (Some(a), Some(e)) = (sq.get(i), sq.get((i + 1) % 4)) else { continue };
            let pa = top + vec3(a.x, 0.0, a.y);
            let pe = top + vec3(e.x, 0.0, e.y);
            let mid = (*a + *e) * 0.5;
            tri_face(mb, O, [pa, pe, top + Vec3::Y * 6.0], vec3(mid.x, 1.0, mid.y), &tile);
        }
    }
}

/// Exterior mesh for one building. lod 0: full facade detail, lod 1: walls and roof shapes only.
pub fn building_mesh(mb: &mut MeshBuilder, b: &Building, lod: u8) {
    for side in 0..4 {
        facade(mb, b, side, lod);
    }
    if matches!(b.style, Style::Mosque | Style::Church) {
        worship(mb, b, lod);
    } else {
        roof(mb, b, lod);
    }
}

/// Coarse box for far LOD massing.
pub fn building_box(mb: &mut MeshBuilder, b: &Building) {
    let s = surf(wall_mat(b.style), b.wall, 0.9);
    mb.prism(O, &b.corners, b.base_y, b.top_y(), &s, false);
    let top = if b.roof == Roof::Flat { surf(Material::Concrete, [130, 128, 122], 0.9) } else { surf(Material::RoofTile, b.roof_rgb, 0.8) };
    mb.prism(O, &b.corners, b.top_y(), b.top_y(), &top, true);
}

pub fn structure_mesh(mb: &mut MeshBuilder, s: &Structure, ter: &Terrain, lod: u8) {
    let gy = |p: Vec2| ter.height_at(p.x, p.y);
    let segs = if lod == 0 { 20 } else { 10 };
    let concrete = surf(Material::Concrete, [190, 188, 180], 0.9);
    match s {
        Structure::Wall { pts, height, thick, stone } => {
            let m = if *stone { surf(Material::Stone, [178, 166, 146], 0.9) } else { concrete };
            for w in pts.windows(2) {
                let [a, b] = w else { continue };
                let d = *b - *a;
                let l = d.length();
                if l < 0.1 {
                    continue;
                }
                let n = (l / 12.0).ceil().max(1.0) as usize;
                for k in 0..n {
                    let p0 = a.lerp(*b, k as f32 / n as f32);
                    let p1 = a.lerp(*b, (k + 1) as f32 / n as f32);
                    let y0 = gy(p0).min(gy(p1)) - 1.0;
                    let y1 = gy(p0).max(gy(p1)) + height;
                    let c = ((p0 + p1) * 0.5).extend((y0 + y1) * 0.5);
                    let u = ((p1 - p0) * 0.5).extend(0.0);
                    let nn = d.perp().normalize_or_zero() * (thick * 0.5);
                    mb.obox(O, c, vec3(u.x, 0.0, u.y), Vec3::Y * ((y1 - y0) * 0.5), vec3(nn.x, 0.0, nn.y), &m);
                }
            }
        }
        Structure::Tower { pos, radius, height, stone } => {
            let y = gy(*pos) - 1.0;
            if *stone {
                mb.cylinder(O, pos.extend(y), (radius * 1.05, *radius, *height + 1.0), segs.min(12), &surf(Material::Stone, [170, 158, 138], 0.9), true);
            } else {
                mb.cylinder(O, pos.extend(y), (*radius * 0.4, *radius * 0.4, *height), 6, &concrete, false);
                mb.abox(O, pos.extend(y + height) - vec3(*radius, 0.0, *radius), pos.extend(y + height + 3.0) + vec3(*radius, 0.0, *radius), &surf(Material::Concrete, [150, 150, 146], 0.8));
            }
        }
        Structure::CoolingTower { pos, radius, height } => {
            let r = *radius;
            let h = *height;
            let prof = [(r, 0.0), (r * 0.86, h * 0.3), (r * 0.66, h * 0.7), (r * 0.68, h * 0.85), (r * 0.72, h)];
            mb.lathe(O, pos.extend(gy(*pos) - 1.0), &prof, segs + 8, &surf(Material::Concrete, [196, 194, 188], 0.95));
            let inner: Vec<(f32, f32)> = prof.iter().rev().map(|(a, b)| (a * 0.97, *b)).collect();
            mb.lathe(O, pos.extend(gy(*pos) - 1.0), &inner, segs, &surf(Material::Concrete, [90, 90, 88], 0.95));
        }
        Structure::Chimney { pos, radius, height } => {
            let y = gy(*pos) - 1.0;
            let bands = 6;
            for k in 0..bands {
                let f0 = k as f32 / bands as f32;
                let f1 = (k + 1) as f32 / bands as f32;
                let c = if k % 2 == 0 { [200, 60, 50] } else { [230, 228, 220] };
                mb.lathe(O, pos.extend(y), &[(radius * (1.3 - 0.4 * f0), height * f0), (radius * (1.3 - 0.4 * f1), height * f1)], 10, &surf(Material::Concrete, c, 0.9));
            }
        }
        Structure::Crane { pos, yaw } => {
            let y = gy(*pos);
            let d = vec2(yaw.cos(), yaw.sin());
            let n = d.perp();
            let red = surf(Material::Metal, [180, 60, 40], 0.5).metal(0.6);
            for (a, b) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let p = *pos + d * (a * 9.0) + n * (b * 8.0);
                mb.post(O, p.extend(y), vec3(d.x, 0.0, d.y), (0.5, 0.5), 34.0, &red);
            }
            let c = pos.extend(y + 36.0);
            mb.obox(O, c + vec3(n.x, 0.0, n.y) * 12.0, vec3(d.x, 0.0, d.y) * 2.0, Vec3::Y * 1.5, vec3(n.x, 0.0, n.y) * 42.0, &red);
            mb.obox(O, pos.extend(y + 30.0), vec3(d.x, 0.0, d.y) * 9.5, Vec3::Y * 1.0, vec3(n.x, 0.0, n.y) * 8.5, &red);
            mb.obox(O, c - vec3(n.x, 0.0, n.y) * 4.0 - Vec3::Y * 3.0, vec3(d.x, 0.0, d.y) * 1.8, Vec3::Y * 1.4, vec3(n.x, 0.0, n.y) * 1.8, &surf(Material::Metal, [220, 220, 210], 0.4));
        }
        Structure::Stadium { center, rx, rz, yaw, height } => {
            let y = gy(*center);
            let n = segs * 2;
            let st = surf(Material::Concrete, [200, 198, 192], 0.9);
            let seats = surf(Material::Concrete, [150, 40, 40], 0.8);
            let pt = |k: u32, s: f32, h: f32| {
                let a = k as f32 / n as f32 * 2.0 * PI;
                (*center + vec2(a.cos() * rx * s, a.sin() * rz * s).rotate(*yaw)).extend(y + h)
            };
            for k in 0..n {
                let k1 = (k + 1) % n;
                let out = (pt(k, 1.0, 0.0) - center.extend(y)).normalize_or_zero();
                face(mb, O, [pt(k, 1.0, -1.0), pt(k1, 1.0, -1.0), pt(k1, 1.0, *height), pt(k, 1.0, *height)], out, &st);
                face(mb, O, [pt(k, 0.62, 1.0), pt(k1, 0.62, 1.0), pt(k1, 1.0, *height), pt(k, 1.0, *height)], Vec3::Y - out, &seats);
                face(mb, O, [pt(k, 0.62, -1.0), pt(k1, 0.62, -1.0), pt(k1, 0.62, 1.0), pt(k, 0.62, 1.0)], -out, &st);
                tri_face(mb, O, [center.extend(y + 0.15), pt(k, 0.62, 0.15), pt(k1, 0.62, 0.15)], Vec3::Y, &surf(Material::Grass, [70, 130, 60], 0.9));
            }
        }
        Structure::Pier { a, b, width } => {
            let d = (*b - *a).normalize_or_zero();
            let l = a.distance(*b);
            let c = ((*a + *b) * 0.5).extend(2.2);
            let wood_s = surf(Material::Wood, [120, 100, 80], 0.9);
            mb.obox(O, c, vec3(d.x, 0.0, d.y) * (l * 0.5), Vec3::Y * 0.4, vec3(-d.y, 0.0, d.x) * (width * 0.5), &concrete);
            let piles = (l / 10.0) as i32;
            for k in 0..=piles {
                for sgn in [-1.0f32, 1.0] {
                    let p = *a + d * (k as f32 * 10.0) + d.perp() * (sgn * (width * 0.5 - 0.6));
                    mb.post(O, p.extend(-6.0), vec3(d.x, 0.0, d.y), (0.35, 0.35), 8.0, &wood_s);
                }
            }
            let hp = *b - d * 8.0;
            mb.post(O, hp.extend(2.6), vec3(d.x, 0.0, d.y), (4.0, 3.0), 3.2, &surf(Material::Wood, [200, 190, 170], 0.8));
        }
        Structure::Dam { a, b, crest } => {
            let d = *b - *a;
            let l = d.length();
            let n = (l / 10.0).ceil().max(1.0) as usize;
            let nn = d.perp().normalize_or_zero();
            for k in 0..n {
                let p0 = a.lerp(*b, k as f32 / n as f32);
                let p1 = a.lerp(*b, (k + 1) as f32 / n as f32);
                let base = gy(p0).min(gy(p1)).min(gy(p0 + nn * 12.0)).min(gy(p0 - nn * 12.0)) - 2.0;
                if base > crest - 0.5 {
                    continue;
                }
                let c = ((p0 + p1) * 0.5).extend((base + crest) * 0.5);
                let u = (p1 - p0) * 0.5;
                let th = 4.0 + (crest - base) * 0.25;
                mb.obox(O, c, vec3(u.x, 0.0, u.y), Vec3::Y * ((crest - base) * 0.5), vec3(nn.x, 0.0, nn.y) * th, &concrete);
            }
        }
        Structure::Lighthouse { pos } => {
            let y = gy(*pos).max(2.6);
            mb.cylinder(O, pos.extend(y), (3.0, 2.2, 18.0), 12, &surf(Material::Plaster, [236, 234, 228], 0.8), false);
            mb.cylinder(O, pos.extend(y + 18.0), (2.6, 2.6, 0.4), 12, &surf(Material::Metal, [60, 60, 60], 0.5), true);
            mb.cylinder(O, pos.extend(y + 18.4), (1.6, 1.6, 2.2), 10, &surf(Material::Light, [255, 240, 200], 0.2).emissive(1.0), false);
            mb.lathe(O, pos.extend(y + 20.6), &[(2.0, 0.0), (0.05, 1.8)], 10, &surf(Material::Metal, [170, 40, 40], 0.5));
        }
        Structure::Containers { pos, yaw, rows, cols, tiers } => {
            let y = gy(*pos);
            let d = vec2(yaw.cos(), yaw.sin());
            let n = d.perp();
            let colors = [[170, 60, 40], [40, 90, 150], [60, 120, 70], [200, 160, 40], [150, 150, 150], [110, 50, 90]];
            for r in 0..*rows {
                for c in 0..*cols {
                    let h = rnd_u(u32::from(r) * 131 + u32::from(c), pos.x as u32);
                    let t = if lod > 0 { *tiers } else { 1 + (h % u32::from((*tiers).max(1))) as u8 };
                    let p = *pos + d * (f32::from(c) * 6.3) + n * (f32::from(r) * 2.7);
                    let col = colors.get(h as usize % colors.len()).copied().unwrap_or([150, 150, 150]);
                    let ht = f32::from(t) * 2.6;
                    mb.obox(O, p.extend(y + ht * 0.5), vec3(d.x, 0.0, d.y) * 3.05, Vec3::Y * (ht * 0.5), vec3(n.x, 0.0, n.y) * 1.22, &surf(Material::Metal, col, 0.6).metal(0.5));
                }
            }
        }
        Structure::Canopy { corners, height } => {
            let c = (corners[0] + corners[2]) * 0.5;
            let y = gy(c);
            mb.prism(O, corners, y + height, y + height + 0.8, &surf(Material::Metal, [230, 230, 226], 0.4), true);
            for p in corners {
                let q = c + (*p - c) * 0.7;
                mb.post(O, q.extend(y), Vec3::X, (0.2, 0.2), *height, &concrete);
            }
        }
    }
}
