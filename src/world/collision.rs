use super::buildings::{Roof, Structure};
use super::meshing::structure_pos;
use super::props::PropInstance;
use super::{CHUNK, World};
use crate::math::{Aabb, PI, Vec2, vec2, vec3};

/// Vertical convex prism: CCW footprint (positive area in x/z) extruded from y0 to y1.
#[derive(Clone, Copy, Debug)]
pub struct Prism {
    pub pts: [Vec2; 4],
    pub y0: f32,
    pub y1: f32,
    pub building: Option<u32>,
}

#[derive(Clone, Copy, Debug)]
pub struct Cylinder {
    pub center: Vec2,
    pub radius: f32,
    pub y0: f32,
    pub y1: f32,
}

#[derive(Clone, Debug, Default)]
pub struct ChunkCollision {
    pub prisms: Vec<Prism>,
    pub cylinders: Vec<Cylinder>,
}

fn seg_prism(a: Vec2, b: Vec2, thick: f32, y0: f32, y1: f32) -> Prism {
    let n = (b - a).perp().normalize_or_zero() * (thick * 0.5);
    let mut pts = [a - n, b - n, b + n, a + n];
    if super::geo::signed_area(&pts) < 0.0 {
        pts.reverse();
    }
    Prism { pts, y0, y1, building: None }
}

impl World {
    /// Static colliders whose anchor lies in chunk (cx, cz). Terrain itself is `height_at` / `ground_at`.
    pub fn collision_chunk(&self, cx: usize, cz: usize) -> ChunkCollision {
        let org = vec2(cx as f32 * CHUNK, cz as f32 * CHUNK);
        let inside = |p: Vec2| p.x >= org.x && p.y >= org.y && p.x < org.x + CHUNK && p.y < org.y + CHUNK;
        let mut out = ChunkCollision::default();
        let mut ids = Vec::new();
        self.buildings_in_aabb(&Aabb::new(vec3(org.x, -1e4, org.y), vec3(org.x + CHUNK, 1e4, org.y + CHUNK)), &mut ids);
        for id in ids {
            let Some(b) = self.buildings.get(id as usize) else { continue };
            if !inside(b.center()) {
                continue;
            }
            let roof = if b.roof == Roof::Flat { 1.0 } else { (b.corners[1] - b.corners[0]).length().min((b.corners[2] - b.corners[1]).length()) * 0.25 };
            out.prisms.push(Prism { pts: b.corners, y0: b.base_y, y1: b.top_y() + roof, building: Some(id) });
        }
        let gy = |p: Vec2| self.height_at(p.x, p.y);
        for s in &self.structures {
            if !inside(structure_pos(s)) {
                continue;
            }
            match s {
                Structure::Wall { pts, height, thick, .. } => {
                    for w in pts.windows(2) {
                        if let [a, b] = w {
                            let y0 = gy(*a).min(gy(*b)) - 1.0;
                            out.prisms.push(seg_prism(*a, *b, *thick, y0, gy(*a).max(gy(*b)) + height));
                        }
                    }
                }
                Structure::Tower { pos, radius, height, .. } => out.cylinders.push(Cylinder { center: *pos, radius: *radius, y0: gy(*pos) - 1.0, y1: gy(*pos) + height }),
                Structure::CoolingTower { pos, radius, height } => out.cylinders.push(Cylinder { center: *pos, radius: radius * 0.85, y0: gy(*pos) - 1.0, y1: gy(*pos) + height }),
                Structure::Chimney { pos, radius, height } => out.cylinders.push(Cylinder { center: *pos, radius: radius * 1.2, y0: gy(*pos) - 1.0, y1: gy(*pos) + height }),
                Structure::Lighthouse { pos } => out.cylinders.push(Cylinder { center: *pos, radius: 3.0, y0: gy(*pos) - 1.0, y1: gy(*pos) + 22.0 }),
                Structure::Crane { pos, yaw } => {
                    let d = vec2(yaw.cos(), yaw.sin());
                    for (a, b) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                        let p = *pos + d * (a * 9.0) + d.perp() * (b * 8.0);
                        out.cylinders.push(Cylinder { center: p, radius: 0.7, y0: gy(p) - 1.0, y1: gy(p) + 34.0 });
                    }
                }
                Structure::Stadium { center, rx, rz, yaw, height } => {
                    let n = 32;
                    let y = gy(*center);
                    for k in 0..n {
                        let a0 = k as f32 / n as f32 * 2.0 * PI;
                        let a1 = (k + 1) as f32 / n as f32 * 2.0 * PI;
                        let p0 = *center + vec2(a0.cos() * rx, a0.sin() * rz).rotate(*yaw);
                        let p1 = *center + vec2(a1.cos() * rx, a1.sin() * rz).rotate(*yaw);
                        out.prisms.push(seg_prism(p0, p1, 3.0, y - 1.0, y + height));
                    }
                }
                Structure::Pier { a, b, width } => {
                    let mut p = seg_prism(*a, *b, *width, 1.8, 2.6);
                    p.building = None;
                    out.prisms.push(p);
                }
                Structure::Dam { a, b, crest } => out.prisms.push(seg_prism(*a, *b, 10.0, gy((*a + *b) * 0.5) - 60.0, *crest)),
                Structure::Containers { pos, yaw, rows, cols, tiers } => {
                    let d = vec2(yaw.cos(), yaw.sin());
                    let a = *pos - d * 3.05 + d.perp() * -1.22;
                    let len = f32::from(*cols) * 6.3;
                    let wid = f32::from(*rows) * 2.7;
                    let mid = a + d.perp() * (wid * 0.5);
                    out.prisms.push(seg_prism(mid, mid + d * len, wid, gy(*pos) - 0.5, gy(*pos) + f32::from(*tiers) * 2.6));
                }
                Structure::Canopy { corners, height } => {
                    let c = (corners[0] + corners[2]) * 0.5;
                    for p in corners {
                        let q = c + (*p - c) * 0.7;
                        out.cylinders.push(Cylinder { center: q, radius: 0.25, y0: gy(q) - 0.5, y1: gy(q) + height });
                    }
                }
            }
        }
        let mut props: Vec<PropInstance> = Vec::new();
        self.props_in(org, CHUNK, &mut props, true);
        for p in &props {
            if let Some((r, h)) = p.kind.collider() {
                out.cylinders.push(Cylinder { center: p.pos.xz(), radius: r * p.scale, y0: p.pos.y - 0.3, y1: p.pos.y + h * p.scale });
            }
        }
        out
    }

    /// Height a vehicle or pedestrian stands on: road and bridge decks where present, else terrain.
    pub fn ground_at(&self, x: f32, z: f32) -> f32 {
        let t = self.height_at(x, z);
        let p = vec2(x, z);
        match self.roads.nearest(p, 30.0, &|_| true) {
            Some(h) => {
                let Some(e) = self.roads.edges.get(h.edge as usize) else { return t };
                let deck = h.point.y + if h.dist <= e.carriage_half() { 0.08 } else { 0.23 };
                if h.dist <= e.half_width() && deck > t - 0.5 { deck.max(t) } else { t }
            }
            None => t,
        }
    }
}
