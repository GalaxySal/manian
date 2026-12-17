use crate::core::math::{Vec2, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RoadKind {
    Highway,
    Avenue,
    Street,
    Alley,
    Rural,
    Dirt,
}

impl RoadKind {
    pub fn speed_limit_kmh(self) -> f32 {
        match self {
            RoadKind::Highway => 110.0,
            RoadKind::Avenue => 70.0,
            RoadKind::Street => 50.0,
            RoadKind::Alley => 30.0,
            RoadKind::Rural => 80.0,
            RoadKind::Dirt => 40.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct RoadNode {
    pub pos: Vec3,
    pub edges: Vec<u32>,
    pub signalized: bool,
}

#[derive(Clone, Debug)]
pub struct RoadEdge {
    pub a: u32,
    pub b: u32,
    pub kind: RoadKind,
    pub lanes: u8,
    pub one_way: bool,
    pub width: f32,
    pub points: Vec<Vec3>,
    pub length: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoadHit {
    pub edge: u32,
    pub s: f32,
    pub distance: f32,
    pub pos: Vec3,
    pub dir: Vec3,
}

#[derive(Clone, Debug, Default)]
pub struct RoadNetwork {
    pub nodes: Vec<RoadNode>,
    pub edges: Vec<RoadEdge>,
}

impl RoadNetwork {
    pub fn point_at(&self, edge: u32, s: f32) -> Option<(Vec3, Vec3)> {
        let e = self.edges.get(edge as usize)?;
        let mut acc = 0.0;
        for w in e.points.windows(2) {
            let (Some(&a), Some(&b)) = (w.first(), w.get(1)) else { continue };
            let len = a.distance(b);
            if acc + len >= s || len <= 0.0 {
                let t = if len > 0.0 { ((s - acc) / len).clamp(0.0, 1.0) } else { 0.0 };
                return Some((a.lerp(b, t), (b - a).normalize_or(Vec3::Z)));
            }
            acc += len;
        }
        let last = e.points.last().copied()?;
        Some((last, Vec3::Z))
    }

    pub fn lane_point(&self, edge: u32, lane: i32, s: f32) -> Option<(Vec3, Vec3)> {
        let e = self.edges.get(edge as usize)?;
        let (p, d) = self.point_at(edge, s)?;
        let lane_w = e.width / f32::from((e.lanes.max(1)) * if e.one_way { 1 } else { 2 });
        let right = d.cross(Vec3::Y).normalize_or(Vec3::X);
        let offset = if e.one_way { (lane as f32 + 0.5) * lane_w - e.width * 0.5 } else { (lane as f32 + 0.5) * lane_w };
        Some((p + right * offset, d))
    }

    pub fn nearest(&self, p: Vec2, max_dist: f32) -> Option<RoadHit> {
        let mut best: Option<RoadHit> = None;
        for (ei, e) in self.edges.iter().enumerate() {
            let mut acc = 0.0;
            for w in e.points.windows(2) {
                let (Some(&a), Some(&b)) = (w.first(), w.get(1)) else { continue };
                let ab = b.xz() - a.xz();
                let len2 = ab.length_sq();
                let t = if len2 > 0.0 { ((p - a.xz()).dot(ab) / len2).clamp(0.0, 1.0) } else { 0.0 };
                let q = a.lerp(b, t);
                let d = q.xz().distance(p);
                let len = len2.sqrt();
                if d <= max_dist && best.as_ref().is_none_or(|h| d < h.distance) {
                    best = Some(RoadHit { edge: ei as u32, s: acc + t * len, distance: d, pos: q, dir: (b - a).normalize_or(Vec3::Z) });
                }
                acc += len;
            }
        }
        best
    }
}
