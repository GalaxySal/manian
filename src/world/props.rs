use super::World;
use super::geo::{point_in_poly, polyline_point, rnd};
use super::mesh::{Layer, MeshBuilder, MeshPart, instance, surf};
use super::roads::{Control, RoadClass};
use super::zones::{TreeKind, Zone};
use crate::gfx::{Instance, Material};
use crate::math::{PI, Vec2, Vec3, vec2, vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PropKind {
    StreetLamp,
    Bench,
    Bin,
    BusStop,
    Bollard,
    TrafficLight,
    StopSign,
    YieldSign,
    PowerPole,
    Umbrella,
    Fountain,
    Tree(TreeKind),
}

pub const PROP_KINDS: [PropKind; 20] = [
    PropKind::StreetLamp,
    PropKind::Bench,
    PropKind::Bin,
    PropKind::BusStop,
    PropKind::Bollard,
    PropKind::TrafficLight,
    PropKind::StopSign,
    PropKind::YieldSign,
    PropKind::PowerPole,
    PropKind::Umbrella,
    PropKind::Fountain,
    PropKind::Tree(TreeKind::Pine),
    PropKind::Tree(TreeKind::Cypress),
    PropKind::Tree(TreeKind::Plane),
    PropKind::Tree(TreeKind::Oak),
    PropKind::Tree(TreeKind::Poplar),
    PropKind::Tree(TreeKind::Olive),
    PropKind::Tree(TreeKind::Fruit),
    PropKind::Tree(TreeKind::Palm),
    PropKind::Tree(TreeKind::Shrub),
];

#[derive(Clone, Copy, Debug)]
pub struct PropInstance {
    pub kind: PropKind,
    pub pos: Vec3,
    pub yaw: f32,
    pub scale: f32,
    pub tint: [f32; 4],
}

impl PropInstance {
    pub fn to_instance(&self) -> Instance {
        instance(self.pos, self.yaw, Vec3::splat(self.scale), self.tint)
    }
}

impl PropKind {
    /// Collision cylinder (radius, height) in unscaled model space; None for props you walk through.
    pub fn collider(self) -> Option<(f32, f32)> {
        match self {
            PropKind::StreetLamp | PropKind::TrafficLight | PropKind::StopSign | PropKind::YieldSign => Some((0.12, 4.0)),
            PropKind::PowerPole => Some((0.15, 9.0)),
            PropKind::Bollard => Some((0.12, 0.9)),
            PropKind::Bin => Some((0.3, 1.0)),
            PropKind::Fountain => Some((1.4, 2.6)),
            PropKind::Tree(TreeKind::Shrub) => None,
            PropKind::Tree(t) => Some((
                match t {
                    TreeKind::Plane | TreeKind::Oak => 0.35,
                    TreeKind::Olive => 0.3,
                    _ => 0.2,
                },
                3.0,
            )),
            _ => None,
        }
    }
}

fn wood(rgb: [u8; 3]) -> super::mesh::Surf {
    surf(Material::Wood, rgb, 0.85)
}

fn crown(mb: &mut MeshBuilder, c: Vec3, rx: f32, ry: f32, rgb: [u8; 3], segs: u32) {
    let rings = 5;
    let mut prof = Vec::new();
    for k in 0..=rings {
        let a = k as f32 / rings as f32 * PI;
        prof.push((a.sin() * rx + 0.001, -a.cos() * ry));
    }
    let s = surf(Material::Foliage, rgb, 0.9).ao(0.85);
    mb.lathe(Layer::Opaque, c, &prof, segs, &s);
}

/// Model-space mesh for a prop at a level of detail (0 near, 1 far); origin at ground, +Z forward.
pub fn prop_mesh(kind: PropKind, lod: u8) -> Vec<MeshPart> {
    let mut mb = MeshBuilder::new();
    let o = Layer::Opaque;
    let segs = if lod == 0 { 8 } else { 5 };
    let metal = surf(Material::Metal, [70, 74, 78], 0.5).metal(0.8);
    let paint = surf(Material::Metal, [40, 52, 46], 0.6).metal(0.4);
    match kind {
        PropKind::StreetLamp => {
            mb.cylinder(o, Vec3::ZERO, (0.12, 0.07, 7.2), segs.min(6), &paint, false);
            mb.obox(o, vec3(0.0, 7.15, 0.7), vec3(0.04, 0.0, 0.0), vec3(0.0, 0.04, 0.0), vec3(0.0, 0.0, 0.75), &paint);
            mb.obox(o, vec3(0.0, 7.05, 1.4), vec3(0.18, 0.0, 0.0), vec3(0.0, 0.08, 0.0), vec3(0.0, 0.0, 0.3), &paint);
            mb.quad(o, [vec3(-0.15, 6.96, 1.15), vec3(0.15, 6.96, 1.15), vec3(0.15, 6.96, 1.65), vec3(-0.15, 6.96, 1.65)], &surf(Material::Light, [255, 230, 190], 0.3).emissive(1.0));
        }
        PropKind::Bench => {
            let w = wood([120, 82, 50]);
            mb.abox(o, vec3(-0.9, 0.42, -0.22), vec3(0.9, 0.48, 0.22), &w);
            mb.abox(o, vec3(-0.9, 0.5, -0.24), vec3(0.9, 0.9, -0.2), &w);
            for x in [-0.8f32, 0.8] {
                mb.abox(o, vec3(x - 0.04, 0.0, -0.22), vec3(x + 0.04, 0.42, 0.2), &metal);
            }
        }
        PropKind::Bin => mb.cylinder(o, Vec3::ZERO, (0.28, 0.3, 1.0), segs, &surf(Material::Metal, [60, 80, 70], 0.6), true),
        PropKind::BusStop => {
            let glass = surf(Material::Glass, [170, 190, 200], 0.1).alpha(90);
            mb.abox(o, vec3(-2.2, 2.5, -0.9), vec3(2.2, 2.62, 0.7), &surf(Material::Metal, [200, 200, 196], 0.4));
            for x in [-2.1f32, 2.1] {
                mb.abox(o, vec3(x - 0.05, 0.0, -0.85), vec3(x + 0.05, 2.5, -0.75), &metal);
            }
            mb.quad2(Layer::Glass, [vec3(-2.1, 0.2, -0.8), vec3(2.1, 0.2, -0.8), vec3(2.1, 2.45, -0.8), vec3(-2.1, 2.45, -0.8)], &glass);
            mb.abox(o, vec3(-1.5, 0.45, -0.7), vec3(1.5, 0.5, -0.35), &metal);
            mb.abox(o, vec3(2.2, 0.0, 0.3), vec3(2.3, 2.9, 0.4), &metal);
            mb.abox(o, vec3(2.1, 2.3, 0.28), vec3(2.6, 2.9, 0.42), &surf(Material::Metal, [30, 90, 150], 0.5));
        }
        PropKind::Bollard => mb.cylinder(o, Vec3::ZERO, (0.1, 0.09, 0.9), segs.min(6), &surf(Material::Metal, [50, 50, 50], 0.5), true),
        PropKind::TrafficLight => {
            mb.cylinder(o, Vec3::ZERO, (0.09, 0.08, 3.2), 6, &paint, false);
            mb.abox(o, vec3(-0.17, 3.2, -0.15), vec3(0.17, 4.2, 0.15), &surf(Material::Metal, [30, 30, 30], 0.6));
            for (k, c) in [[220u8, 40, 30], [230, 170, 30], [40, 200, 80]].iter().enumerate() {
                let y = 4.05 - k as f32 * 0.3;
                mb.quad(o, [vec3(-0.1, y - 0.1, 0.16), vec3(0.1, y - 0.1, 0.16), vec3(0.1, y + 0.1, 0.16), vec3(-0.1, y + 0.1, 0.16)], &surf(Material::Light, *c, 0.3).emissive(0.8));
            }
        }
        PropKind::StopSign | PropKind::YieldSign => {
            mb.cylinder(o, Vec3::ZERO, (0.04, 0.04, 2.2), 5, &metal, false);
            let red = surf(Material::Metal, [190, 30, 30], 0.5);
            let n = if kind == PropKind::StopSign { 8 } else { 3 };
            let c = vec3(0.0, 2.45, 0.05);
            for i in 0..n {
                let a0 = i as f32 / n as f32 * 2.0 * PI + PI / n as f32 + if n == 3 { PI * 0.5 } else { 0.0 };
                let a1 = a0 + 2.0 * PI / n as f32;
                let p0 = c + vec3(a0.cos(), a0.sin(), 0.0) * 0.4;
                let p1 = c + vec3(a1.cos(), a1.sin(), 0.0) * 0.4;
                mb.tri(o, [c, p0, p1], &red);
                mb.tri(o, [c - Vec3::Z * 0.02, p1 - Vec3::Z * 0.02, p0 - Vec3::Z * 0.02], &metal);
            }
        }
        PropKind::PowerPole => {
            mb.cylinder(o, Vec3::ZERO, (0.16, 0.11, 9.5), 6, &wood([96, 74, 52]), false);
            mb.abox(o, vec3(-1.1, 8.9, -0.06), vec3(1.1, 9.05, 0.06), &wood([90, 70, 50]));
        }
        PropKind::Umbrella => {
            mb.cylinder(o, Vec3::ZERO, (0.03, 0.03, 2.3), 4, &metal, false);
            mb.lathe(o, vec3(0.0, 2.0, 0.0), &[(1.4, 0.0), (0.02, 0.45)], 8, &surf(Material::Fabric, [230, 220, 200], 0.9));
            mb.lathe(o, vec3(0.0, 2.0, 0.0), &[(0.02, 0.44), (1.38, -0.01)], 8, &surf(Material::Fabric, [200, 190, 170], 0.9));
        }
        PropKind::Fountain => {
            let st = surf(Material::Stone, [196, 186, 166], 0.8);
            mb.abox(o, vec3(-1.6, 0.0, -0.5), vec3(1.6, 0.6, 0.5), &st);
            mb.abox(o, vec3(-1.0, 0.6, -0.4), vec3(1.0, 2.4, 0.2), &st);
            mb.abox(o, vec3(-1.2, 2.4, -0.5), vec3(1.2, 2.6, 0.3), &st);
            mb.quad(Layer::Water, [vec3(-1.5, 0.55, -0.45), vec3(-1.5, 0.55, 0.45), vec3(1.5, 0.55, 0.45), vec3(1.5, 0.55, -0.45)], &surf(Material::Water, [90, 130, 140], 0.1));
        }
        PropKind::Tree(t) => tree(&mut mb, t, lod),
    }
    mb.finish()
}

fn tree(mb: &mut MeshBuilder, t: TreeKind, lod: u8) {
    let o = Layer::Opaque;
    let s = if lod == 0 { 7 } else { 5 };
    let bark = wood([92, 76, 60]);
    match t {
        TreeKind::Pine => {
            mb.cylinder(o, Vec3::ZERO, (0.25, 0.12, 9.0), 5, &bark, false);
            mb.lathe(o, vec3(0.0, 5.0, 0.0), &[(0.01, -0.8), (2.6, 0.0), (1.6, 2.2), (2.2, 2.3), (0.9, 4.6), (1.3, 4.7), (0.02, 7.2)], s, &surf(Material::Foliage, [52, 78, 50], 0.9));
        }
        TreeKind::Cypress => {
            mb.cylinder(o, Vec3::ZERO, (0.15, 0.1, 1.5), 5, &bark, false);
            crown(mb, vec3(0.0, 6.0, 0.0), 1.1, 5.4, [44, 70, 44], s);
        }
        TreeKind::Plane => {
            mb.cylinder(o, Vec3::ZERO, (0.32, 0.22, 6.0), 6, &wood([150, 140, 120]), false);
            crown(mb, vec3(0.0, 8.5, 0.0), 4.4, 3.6, [86, 118, 60], s + 1);
            if lod == 0 {
                crown(mb, vec3(1.8, 7.4, 1.0), 2.6, 2.2, [80, 112, 56], s);
                crown(mb, vec3(-1.6, 7.8, -1.2), 2.4, 2.2, [92, 124, 64], s);
            }
        }
        TreeKind::Oak => {
            mb.cylinder(o, Vec3::ZERO, (0.35, 0.25, 4.0), 6, &bark, false);
            crown(mb, vec3(0.0, 6.5, 0.0), 4.0, 3.0, [74, 100, 50], s + 1);
            if lod == 0 {
                crown(mb, vec3(-2.0, 5.5, 0.8), 2.4, 2.0, [70, 96, 46], s);
            }
        }
        TreeKind::Poplar => {
            mb.cylinder(o, Vec3::ZERO, (0.2, 0.1, 3.0), 5, &wood([150, 146, 130]), false);
            crown(mb, vec3(0.0, 9.0, 0.0), 1.6, 7.0, [96, 130, 66], s);
        }
        TreeKind::Olive => {
            mb.cylinder(o, Vec3::ZERO, (0.3, 0.2, 2.0), 5, &wood([110, 100, 86]), false);
            crown(mb, vec3(0.3, 3.4, 0.0), 2.6, 1.5, [120, 132, 96], s);
            if lod == 0 {
                crown(mb, vec3(-1.0, 3.0, 0.6), 1.6, 1.1, [112, 126, 90], s);
            }
        }
        TreeKind::Fruit => {
            mb.cylinder(o, Vec3::ZERO, (0.15, 0.1, 1.6), 5, &bark, false);
            crown(mb, vec3(0.0, 2.9, 0.0), 1.9, 1.6, [80, 118, 56], s);
        }
        TreeKind::Palm => {
            mb.cylinder(o, Vec3::ZERO, (0.28, 0.2, 8.0), 6, &wood([130, 110, 86]), false);
            let leaf = surf(Material::Foliage, [70, 110, 50], 0.8);
            let n = if lod == 0 { 9 } else { 6 };
            for i in 0..n {
                let a = i as f32 / n as f32 * 2.0 * PI;
                let d = vec3(a.cos(), 0.0, a.sin());
                let side = vec3(-d.z, 0.0, d.x) * 0.35;
                let top = vec3(0.0, 8.0, 0.0);
                let mid = top + d * 2.0 + Vec3::Y * 0.4;
                let tip = top + d * 3.6 - Vec3::Y * 1.1;
                mb.quad2(o, [top - side * 0.3, top + side * 0.3, mid + side, mid - side], &leaf);
                mb.quad2(o, [mid - side, mid + side, tip + side * 0.2, tip - side * 0.2], &leaf);
            }
        }
        TreeKind::Shrub => crown(mb, vec3(0.0, 0.6, 0.0), 1.0, 0.8, [84, 100, 56], 5),
    }
}

fn tint(seed: u32, a: i32, b: i32, amt: f32) -> [f32; 4] {
    let v = 1.0 - amt * 0.5 + rnd(seed, a, b) * amt;
    let g = 1.0 - amt * 0.3 + rnd(seed ^ 7, a, b) * amt * 0.6;
    [v, v * g, v * (2.0 - g) * 0.5 + v * 0.5, 1.0]
}

impl World {
    /// Deterministic props for a square region (tile), including vegetation.
    pub fn props_in(&self, min: Vec2, size: f32, out: &mut Vec<PropInstance>, trees: bool) {
        out.clear();
        let max = min + vec2(size, size);
        let inside = |p: Vec2| p.x >= min.x && p.y >= min.y && p.x < max.x && p.y < max.y;
        let seed = self.seed;
        let y = |p: Vec2| self.height_at(p.x, p.y);
        let c = |v: f32| (v / super::CELL).floor().clamp(0.0, (super::CELLS - 1) as f32) as usize;
        let mut edges: Vec<u32> = Vec::new();
        for z in c(min.y)..=c(max.y - 0.01) {
            for x in c(min.x)..=c(max.x - 0.01) {
                edges.extend(self.roads.segs_in_cell(x, z).iter().map(|s| s.0));
            }
        }
        edges.sort_unstable();
        edges.dedup();
        for &ei in &edges {
            let Some(e) = self.roads.edges.get(ei as usize) else { continue };
            let pts: Vec<Vec2> = e.pts2().collect();
            let (ta, tb) = self.roads.trim(ei);
            let ch = e.carriage_half();
            let put = |kind: PropKind, spacing: f32, off: f32, both: bool, phase: f32, out: &mut Vec<PropInstance>| {
                let mut s = ta + phase;
                while s < e.length - tb {
                    let (p, t) = polyline_point(&pts, s);
                    for side in [1.0f32, -1.0] {
                        if side < 0.0 && !both {
                            continue;
                        }
                        let q = p + t.perp() * (off * side);
                        if inside(q) {
                            let yaw = (-t.perp() * side).y.atan2((-t.perp() * side).x);
                            out.push(PropInstance { kind, pos: q.extend(y(q)), yaw: PI * 0.5 - yaw, scale: 1.0, tint: [1.0; 4] });
                        }
                    }
                    s += spacing;
                }
            };
            match e.class {
                RoadClass::Arterial => {
                    put(PropKind::StreetLamp, 30.0, ch + 0.6, true, 8.0, out);
                    if trees {
                        put(PropKind::Tree(TreeKind::Plane), 14.0, 0.0, false, 4.0, out);
                    }
                    put(PropKind::Bench, 70.0, ch + e.sidewalk - 0.7, true, 35.0, out);
                    put(PropKind::Bin, 70.0, ch + 1.0, true, 45.0, out);
                    put(PropKind::BusStop, 420.0, ch + e.sidewalk - 1.2, false, 120.0, out);
                }
                RoadClass::Collector => {
                    put(PropKind::StreetLamp, 32.0, ch + 0.5, true, 10.0, out);
                    put(PropKind::Bench, 90.0, ch + e.sidewalk - 0.6, false, 40.0, out);
                    put(PropKind::Bin, 80.0, ch + 0.8, true, 20.0, out);
                    put(PropKind::BusStop, 500.0, ch + e.sidewalk - 1.2, false, 200.0, out);
                    if trees && e.sidewalk >= 3.0 && ei % 3 == 0 {
                        put(PropKind::Tree(TreeKind::Plane), 16.0, ch + e.sidewalk - 0.9, true, 8.0, out);
                    }
                }
                RoadClass::Local => put(PropKind::StreetLamp, 36.0, ch + 0.4, false, 12.0, out),
                RoadClass::Lane => put(PropKind::StreetLamp, 28.0, ch + 0.2, false, 6.0, out),
                RoadClass::Country if self.plan.city_weight(pts.first().copied().unwrap_or_default()).0 < 0.5 => put(PropKind::PowerPole, 55.0, ch + 5.0, false, 20.0, out),
                RoadClass::Motorway => put(PropKind::StreetLamp, 45.0, 0.0, false, 0.0, out),
                _ => {}
            }
        }
        for (ni, n) in self.roads.nodes.iter().enumerate() {
            if !inside(n.pos) || n.control == Control::None || n.control == Control::Merge {
                continue;
            }
            let r = self.roads.junction_r.get(ni).copied().unwrap_or(0.0);
            for &ei in &n.edges {
                let Some(e) = self.roads.edges.get(ei as usize) else { continue };
                let away = if e.a == ni as u32 { e.pts.get(1) } else { e.pts.get(e.pts.len().wrapping_sub(2)) };
                let Some(aw) = away else { continue };
                let d = (aw.xz() - n.pos).normalize_or_zero();
                let kind = match n.control {
                    Control::Signals => PropKind::TrafficLight,
                    Control::Stop if !matches!(e.class, RoadClass::Arterial | RoadClass::Collector | RoadClass::Country) => PropKind::StopSign,
                    Control::Yield if e.class == RoadClass::Local || e.class == RoadClass::Lane => PropKind::YieldSign,
                    _ => continue,
                };
                let q = n.pos + d * (r + 1.0) - d.perp() * (e.carriage_half() + 0.7);
                out.push(PropInstance { kind, pos: q.extend(y(q)), yaw: d.x.atan2(d.y), scale: 1.0, tint: [1.0; 4] });
            }
        }
        for (p, rr) in &self.plazas {
            if !inside(*p) {
                continue;
            }
            out.push(PropInstance { kind: PropKind::Fountain, pos: p.extend(y(*p)), yaw: rnd(seed, p.x as i32, 1) * PI, scale: 1.0, tint: [1.0; 4] });
            if trees {
                out.push(PropInstance { kind: PropKind::Tree(TreeKind::Plane), pos: (*p + vec2(rr * 0.5, 3.0)).extend(y(*p)), yaw: 0.0, scale: 1.5, tint: [1.0; 4] });
            }
            for k in 0..10 {
                let a = k as f32 / 10.0 * 2.0 * PI;
                let q = *p + vec2(a.cos(), a.sin()) * (*rr * 0.75);
                if k % 3 == 0 {
                    out.push(PropInstance { kind: PropKind::Bench, pos: q.extend(y(q)), yaw: a + PI * 0.5, scale: 1.0, tint: [1.0; 4] });
                }
            }
        }
        if !trees {
            return;
        }
        let step = 7.0;
        let n = (size / step) as i32;
        let gx = (min.x / step) as i32;
        let gz = (min.y / step) as i32;
        let mut near = Vec::new();
        self.buildings_in_aabb(&crate::math::Aabb::new(vec3(min.x, -1e4, min.y), vec3(max.x, 1e4, max.y)), &mut near);
        for j in 0..n {
            for i in 0..n {
                let (ix, iz) = (gx + i, gz + j);
                let r0 = rnd(seed ^ 0xbee, ix, iz);
                if r0 > 0.75 {
                    continue;
                }
                let p = vec2((ix as f32 + rnd(seed, ix, iz)) * step, (iz as f32 + rnd(seed ^ 3, ix, iz)) * step);
                if !inside(p) {
                    continue;
                }
                let Some((kind, dens)) = self.vegetation_at(p) else { continue };
                if r0 > dens * step * step / 100.0 {
                    continue;
                }
                if self.is_water(p.x, p.y) || self.roads.nearest(p, 14.0, &|_| true).is_some_and(|h| self.roads.edges.get(h.edge as usize).is_some_and(|e| h.dist < e.half_width() + 1.5)) {
                    continue;
                }
                if near.iter().any(|b| self.buildings.get(*b as usize).is_some_and(|bd| point_in_poly(p, &bd.corners) || bd.center().distance(p) < 3.0)) {
                    continue;
                }
                let zone_tint = matches!(self.zone_at(p.x, p.y), Zone::PineForest);
                let sc = 0.75 + rnd(seed ^ 9, ix, iz) * 0.6;
                out.push(PropInstance { kind: PropKind::Tree(kind), pos: p.extend(y(p) - 0.1), yaw: rnd(seed ^ 11, ix, iz) * 2.0 * PI, scale: sc, tint: tint(seed, ix, iz, if zone_tint { 0.25 } else { 0.35 }) });
            }
        }
        if self.zone_at(min.x + size * 0.5, min.y + size * 0.5) == Zone::Beach || self.district_at(min.x + size * 0.5, min.y + size * 0.5).is_some_and(|d| d.kind == super::network::DistrictKind::BeachFront) {
            let n = (size / 9.0) as i32;
            for j in 0..n {
                for i in 0..n {
                    let p = min + vec2(i as f32 * 9.0 + 4.5, j as f32 * 9.0 + 4.5);
                    let d = self.terrain.coast_d(p);
                    if (15.0..55.0).contains(&d) && self.zone_at(p.x, p.y) == Zone::Beach && rnd(seed, i, j) < 0.6 {
                        let col = [[0.9, 0.3, 0.25, 1.0], [0.3, 0.5, 0.8, 1.0], [0.95, 0.9, 0.8, 1.0]];
                        let tnt = col.get((rnd(seed ^ 1, i, j) * 3.0) as usize).copied().unwrap_or([1.0; 4]);
                        out.push(PropInstance { kind: PropKind::Umbrella, pos: p.extend(y(p)), yaw: 0.0, scale: 1.0, tint: tnt });
                    }
                }
            }
        }
    }
}
