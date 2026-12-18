use super::geo::{polyline_length, resample, seg_closest, seg_intersect};
use super::terrain::{CorrSeg, LAYER_MAJOR, LAYER_MINOR, LAYER_MOTORWAY, LAYER_RAIL, Terrain};
use super::{CELL, CELLS, MAP};
use crate::math::{Vec2, Vec3, lerp, smoothstep, vec2, vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RoadClass {
    Motorway,
    Arterial,
    Collector,
    Local,
    Lane,
    Country,
    Track,
    Stairs,
    Promenade,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoadSurface {
    Asphalt,
    Cobble,
    Dirt,
    Paving,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    None,
    Signals,
    Stop,
    Yield,
    Merge,
}

impl RoadClass {
    pub fn lanes(self) -> (u8, u8) {
        match self {
            RoadClass::Motorway | RoadClass::Arterial => (2, 2),
            RoadClass::Lane => (1, 0),
            RoadClass::Stairs | RoadClass::Promenade => (0, 0),
            _ => (1, 1),
        }
    }
    pub fn lane_width(self) -> f32 {
        match self {
            RoadClass::Motorway => 3.6,
            RoadClass::Arterial | RoadClass::Collector => 3.3,
            RoadClass::Country => 3.25,
            RoadClass::Local => 3.0,
            RoadClass::Lane => 3.4,
            RoadClass::Track => 1.6,
            RoadClass::Stairs => 4.0,
            RoadClass::Promenade => 9.0,
        }
    }
    pub fn median(self) -> f32 {
        match self {
            RoadClass::Motorway => 3.0,
            RoadClass::Arterial => 4.0,
            _ => 0.0,
        }
    }
    pub fn shoulder(self) -> f32 {
        match self {
            RoadClass::Motorway => 2.5,
            RoadClass::Country => 0.75,
            _ => 0.0,
        }
    }
    pub fn sidewalk(self) -> f32 {
        match self {
            RoadClass::Arterial => 4.0,
            RoadClass::Collector => 3.0,
            RoadClass::Local => 2.0,
            RoadClass::Lane => 0.8,
            _ => 0.0,
        }
    }
    pub fn speed_kmh(self) -> u8 {
        match self {
            RoadClass::Motorway => 120,
            RoadClass::Arterial | RoadClass::Collector => 50,
            RoadClass::Local => 30,
            RoadClass::Lane => 20,
            RoadClass::Country => 90,
            RoadClass::Track => 30,
            RoadClass::Stairs | RoadClass::Promenade => 0,
        }
    }
    pub fn surface(self) -> RoadSurface {
        match self {
            RoadClass::Lane => RoadSurface::Cobble,
            RoadClass::Track => RoadSurface::Dirt,
            RoadClass::Stairs | RoadClass::Promenade => RoadSurface::Paving,
            _ => RoadSurface::Asphalt,
        }
    }
    pub fn drivable(self) -> bool {
        !matches!(self, RoadClass::Stairs | RoadClass::Promenade)
    }
    pub fn layer(self) -> u8 {
        match self {
            RoadClass::Motorway => LAYER_MOTORWAY,
            RoadClass::Arterial | RoadClass::Country => LAYER_MAJOR,
            _ => LAYER_MINOR,
        }
    }
    pub fn street_suffix(self) -> &'static str {
        match self {
            RoadClass::Motorway => "Otoyolu",
            RoadClass::Arterial => "Bulvarı",
            RoadClass::Collector => "Caddesi",
            RoadClass::Local => "Sokak",
            RoadClass::Lane => "Aralığı",
            RoadClass::Country => "Yolu",
            RoadClass::Track => "Patika",
            RoadClass::Stairs => "Merdivenleri",
            RoadClass::Promenade => "Kordonu",
        }
    }
    fn grade_separable(self) -> bool {
        matches!(self, RoadClass::Arterial | RoadClass::Country | RoadClass::Collector)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub class: RoadClass,
    pub name: u32,
}

#[derive(Clone, Debug)]
pub struct RoadNode {
    pub pos: Vec2,
    pub y: f32,
    pub edges: Vec<u32>,
    pub control: Control,
}

#[derive(Clone, Debug)]
pub struct RoadEdge {
    pub a: u32,
    pub b: u32,
    pub class: RoadClass,
    pub pts: Vec<Vec3>,
    pub lanes_fwd: u8,
    pub lanes_bwd: u8,
    pub lane_width: f32,
    pub median: f32,
    pub sidewalk: f32,
    pub speed_kmh: u8,
    pub name: u32,
    pub length: f32,
}

impl RoadEdge {
    pub fn one_way(&self) -> bool {
        self.lanes_bwd == 0 && self.lanes_fwd > 0
    }
    pub fn carriage_half(&self) -> f32 {
        let lanes = f32::from(self.lanes_fwd + self.lanes_bwd).max(1.0);
        (lanes * self.lane_width + self.median) * 0.5 + self.class.shoulder()
    }
    pub fn half_width(&self) -> f32 {
        self.carriage_half() + self.sidewalk
    }
    pub fn pts2(&self) -> impl Iterator<Item = Vec2> + '_ {
        self.pts.iter().map(|p| p.xz())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LaneId {
    pub edge: u32,
    pub forward: bool,
    pub index: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Straight,
    Left,
    Right,
    UTurn,
}

#[derive(Clone, Copy, Debug)]
pub struct Connection {
    pub from: LaneId,
    pub to: LaneId,
    pub turn: Turn,
    pub path: [Vec3; 4],
}

#[derive(Clone, Copy, Debug)]
pub struct RoadHit {
    pub edge: u32,
    pub seg: u32,
    pub t: f32,
    pub dist: f32,
    pub point: Vec3,
}

#[derive(Clone, Debug)]
pub struct Rail {
    pub pts: Vec<Vec3>,
}

pub struct RoadNetwork {
    pub nodes: Vec<RoadNode>,
    pub edges: Vec<RoadEdge>,
    pub rails: Vec<Rail>,
    pub junction_r: Vec<f32>,
    seg_off: Vec<u32>,
    seg_idx: Vec<(u32, u32)>,
}

const BK: f32 = 100.0;
const NB: usize = 301;

struct E2 {
    a: u32,
    b: u32,
    pts: Vec<Vec2>,
    spec: Spec,
}

pub struct Builder {
    pub nodes: Vec<(Vec2, Vec<u32>)>,
    edges: Vec<E2>,
    buckets: Vec<Vec<u32>>,
    node_buckets: Vec<Vec<u32>>,
    pub grade: Vec<Vec2>,
}

fn bk(p: Vec2) -> (usize, usize) {
    ((p.x / BK).floor().clamp(0.0, (NB - 1) as f32) as usize, (p.y / BK).floor().clamp(0.0, (NB - 1) as f32) as usize)
}

enum Snap {
    Node(u32),
    Edge(u32, Vec2),
    New(Vec2),
}

impl Builder {
    pub fn new() -> Builder {
        Builder { nodes: Vec::new(), edges: Vec::new(), buckets: vec![Vec::new(); NB * NB], node_buckets: vec![Vec::new(); NB * NB], grade: Vec::new() }
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    pub fn edge_class(&self, e: u32) -> Option<RoadClass> {
        self.edges.get(e as usize).map(|x| x.spec.class)
    }

    pub fn edge_pts(&self, e: u32) -> &[Vec2] {
        self.edges.get(e as usize).map_or(&[], |x| x.pts.as_slice())
    }

    pub fn node_degree(&self, n: u32) -> usize {
        self.nodes.get(n as usize).map_or(0, |x| x.1.len())
    }

    fn index_edge(&mut self, e: u32) {
        let Some(ed) = self.edges.get(e as usize) else { return };
        let mut cells = Vec::new();
        for w in ed.pts.windows(2) {
            if let [a, b] = w {
                let (x0, z0) = bk(vec2(a.x.min(b.x) - 2.0, a.y.min(b.y) - 2.0));
                let (x1, z1) = bk(vec2(a.x.max(b.x) + 2.0, a.y.max(b.y) + 2.0));
                for z in z0..=z1 {
                    for x in x0..=x1 {
                        cells.push(z * NB + x);
                    }
                }
            }
        }
        cells.sort_unstable();
        cells.dedup();
        for c in cells {
            if let Some(b) = self.buckets.get_mut(c) {
                b.push(e);
            }
        }
    }

    fn new_node(&mut self, p: Vec2) -> u32 {
        let id = self.nodes.len() as u32;
        self.nodes.push((p, Vec::new()));
        let (x, z) = bk(p);
        if let Some(b) = self.node_buckets.get_mut(z * NB + x) {
            b.push(id);
        }
        id
    }

    pub fn nearest_node(&self, p: Vec2, r: f32) -> Option<u32> {
        let (x0, z0) = bk(p - vec2(r, r));
        let (x1, z1) = bk(p + vec2(r, r));
        let mut best = (r, None);
        for z in z0..=z1 {
            for x in x0..=x1 {
                for &n in self.node_buckets.get(z * NB + x).map_or(&[][..], |v| v.as_slice()) {
                    if let Some((q, _)) = self.nodes.get(n as usize) {
                        let d = q.distance(p);
                        if d < best.0 {
                            best = (d, Some(n));
                        }
                    }
                }
            }
        }
        best.1
    }

    pub fn nodes_near(&self, p: Vec2, r: f32) -> Vec<u32> {
        let (x0, z0) = bk(p - vec2(r, r));
        let (x1, z1) = bk(p + vec2(r, r));
        let mut out = Vec::new();
        for z in z0..=z1 {
            for x in x0..=x1 {
                out.extend(self.node_buckets.get(z * NB + x).into_iter().flatten().copied());
            }
        }
        out
    }

    fn cands(&self, a: Vec2, b: Vec2, pad: f32) -> Vec<u32> {
        let (x0, z0) = bk(vec2(a.x.min(b.x) - pad, a.y.min(b.y) - pad));
        let (x1, z1) = bk(vec2(a.x.max(b.x) + pad, a.y.max(b.y) + pad));
        let mut out = Vec::new();
        for z in z0..=z1 {
            for x in x0..=x1 {
                if let Some(v) = self.buckets.get(z * NB + x) {
                    out.extend_from_slice(v);
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    pub fn nearest_edge(&self, p: Vec2, r: f32) -> Option<(u32, f32)> {
        let mut best = (r, None);
        for e in self.cands(p, p, r) {
            let Some(ed) = self.edges.get(e as usize) else { continue };
            for w in ed.pts.windows(2) {
                if let [a, b] = w {
                    let d = seg_closest(p, *a, *b).1.sqrt();
                    if d < best.0 {
                        best = (d, Some(e));
                    }
                }
            }
        }
        best.1.map(|e| (e, best.0))
    }

    fn split_at(&mut self, p: Vec2) -> Option<u32> {
        if let Some(n) = self.nearest_node(p, 0.5) {
            return Some(n);
        }
        let mut best: (f32, Option<(u32, usize, f32)>) = (0.6, None);
        for e in self.cands(p, p, 1.0) {
            let Some(ed) = self.edges.get(e as usize) else { continue };
            for (j, w) in ed.pts.windows(2).enumerate() {
                if let [a, b] = w {
                    let (t, d2) = seg_closest(p, *a, *b);
                    if d2.sqrt() < best.0 {
                        best = (d2.sqrt(), Some((e, j, t)));
                    }
                }
            }
        }
        let (e, j, _) = best.1?;
        let node = self.new_node(p);
        let ed = self.edges.get_mut(e as usize)?;
        let mut first: Vec<Vec2> = ed.pts.iter().take(j + 1).copied().collect();
        let mut second: Vec<Vec2> = ed.pts.iter().skip(j + 1).copied().collect();
        if first.last().is_some_and(|q| q.distance(p) < 0.05) {
            first.pop();
        }
        if second.first().is_some_and(|q| q.distance(p) < 0.05) {
            second.remove(0);
        }
        first.push(p);
        second.insert(0, p);
        let old_b = ed.b;
        let spec = ed.spec;
        ed.pts = first;
        ed.b = node;
        let ne = self.edges.len() as u32;
        self.edges.push(E2 { a: node, b: old_b, pts: second, spec });
        if let Some(nb) = self.nodes.get_mut(old_b as usize) {
            for x in nb.1.iter_mut() {
                if *x == e {
                    *x = ne;
                    break;
                }
            }
        }
        if let Some(nn) = self.nodes.get_mut(node as usize) {
            nn.1.push(e);
            nn.1.push(ne);
        }
        self.index_edge(ne);
        Some(node)
    }

    fn snap(&self, p: Vec2, dir: Vec2, class: RoadClass) -> Option<Snap> {
        let r = if class == RoadClass::Motorway { 25.0 } else { 12.0 };
        if let Some(n) = self.nearest_node(p, r) {
            if self.node_degree(n) >= 5 {
                return None;
            }
            let on_motorway = self.nodes.get(n as usize).is_some_and(|x| x.1.iter().any(|e| self.edges.get(*e as usize).is_some_and(|y| y.spec.class == RoadClass::Motorway)));
            if on_motorway && !matches!(class, RoadClass::Motorway | RoadClass::Arterial) {
                return None;
            }
            return Some(Snap::Node(n));
        }
        if let Some((e, _)) = self.nearest_edge(p, r) {
            let ed = self.edges.get(e as usize)?;
            if ed.spec.class == RoadClass::Motorway && class != RoadClass::Motorway {
                return None;
            }
            let mut best = (f32::MAX, p, Vec2::ZERO);
            for w in ed.pts.windows(2) {
                if let [a, b] = w {
                    let (t, d2) = seg_closest(p, *a, *b);
                    if d2 < best.0 {
                        best = (d2, a.lerp(*b, t), (*b - *a).normalize_or_zero());
                    }
                }
            }
            if best.2.dot(dir).abs() > 0.82 {
                return None;
            }
            return Some(Snap::Edge(e, best.1));
        }
        Some(Snap::New(p))
    }

    pub fn add(&mut self, pts: &[Vec2], spec: Spec) -> bool {
        self.add_ex(pts, spec).is_some()
    }

    pub fn add_ex(&mut self, pts: &[Vec2], spec: Spec) -> Option<(u32, u32)> {
        let (&p0, &p1) = (pts.first()?, pts.last()?);
        if pts.len() < 2 {
            return None;
        }
        let total = polyline_length(pts);
        if total < 15.0 {
            return None;
        }
        let d0 = pts.get(1).map_or(Vec2::ZERO, |q| (*q - p0).normalize_or_zero());
        let d1 = pts.get(pts.len().wrapping_sub(2)).map_or(Vec2::ZERO, |q| (p1 - *q).normalize_or_zero());
        let s0 = self.snap(p0, d0, spec.class)?;
        let s1 = self.snap(p1, d1, spec.class)?;
        let near_edges = |s: &Snap| -> Vec<u32> {
            match s {
                Snap::Node(n) => self.nodes.get(*n as usize).map_or(Vec::new(), |x| x.1.clone()),
                Snap::Edge(e, _) => vec![*e],
                Snap::New(_) => Vec::new(),
            }
        };
        let ne0 = near_edges(&s0);
        let ne1 = near_edges(&s1);
        if let (Snap::Node(a), Snap::Node(b)) = (&s0, &s1) {
            if a == b {
                return None;
            }
            let linked = self.nodes.get(*a as usize).is_some_and(|n| n.1.iter().any(|e| self.edges.get(*e as usize).is_some_and(|x| x.a == *b || x.b == *b)));
            if linked && total < 400.0 {
                return None;
            }
        }
        let mut xs: Vec<(f32, Vec2)> = Vec::new();
        let mut grade = Vec::new();
        let mut cum = 0.0;
        for w in pts.windows(2) {
            let [a, b] = w else { continue };
            let len = a.distance(*b);
            for e in self.cands(*a, *b, 1.0) {
                let Some(ed) = self.edges.get(e as usize) else { continue };
                for cw in ed.pts.windows(2) {
                    let [c, d] = cw else { continue };
                    let Some((t, _)) = seg_intersect(*a, *b, *c, *d) else { continue };
                    let s = cum + t * len;
                    let p = a.lerp(*b, t);
                    let other = ed.spec.class;
                    if s < 14.0 || s > total - 14.0 {
                        if ne0.contains(&e) || ne1.contains(&e) {
                            continue;
                        }
                        return None;
                    }
                    let cosang = (*b - *a).normalize_or_zero().dot((*d - *c).normalize_or_zero()).abs();
                    if other == RoadClass::Motorway || spec.class == RoadClass::Motorway {
                        let minor = if other == RoadClass::Motorway { spec.class } else { other };
                        if minor.grade_separable() && cosang < 0.85 {
                            grade.push(p);
                            continue;
                        }
                        return None;
                    }
                    if cosang > 0.87 {
                        return None;
                    }
                    xs.push((s, p));
                }
            }
            cum += len;
        }
        xs.sort_by(|a, b| a.0.total_cmp(&b.0));
        xs.dedup_by(|a, b| (a.0 - b.0).abs() < 0.5);
        let mut last = 0.0;
        for (s, _) in &xs {
            if s - last < 14.0 {
                return None;
            }
            last = *s;
        }
        if total - last < 14.0 {
            return None;
        }
        let n0 = match s0 {
            Snap::Node(n) => n,
            Snap::Edge(_, p) => self.split_at(p)?,
            Snap::New(p) => self.new_node(p),
        };
        let mut cut_nodes = vec![(0.0f32, n0)];
        for (s, p) in &xs {
            if let Some(n) = self.split_at(*p) {
                cut_nodes.push((*s, n));
            }
        }
        let n1 = match s1 {
            Snap::Node(n) => n,
            Snap::Edge(_, p) => self.split_at(p)?,
            Snap::New(p) => self.new_node(p),
        };
        cut_nodes.push((total, n1));
        self.grade.extend(grade);
        for w in cut_nodes.windows(2) {
            let [(sa, na), (sb, nb)] = w else { continue };
            if na == nb {
                continue;
            }
            let pa = self.nodes.get(*na as usize).map_or(p0, |n| n.0);
            let pb = self.nodes.get(*nb as usize).map_or(p1, |n| n.0);
            let mut piece = vec![pa];
            let mut c = 0.0;
            for ww in pts.windows(2) {
                if let [a, b] = ww {
                    let l = a.distance(*b);
                    c += l;
                    if c > sa + 0.5 && c < sb - 0.5 {
                        piece.push(*b);
                    }
                }
            }
            piece.push(pb);
            let id = self.edges.len() as u32;
            self.edges.push(E2 { a: *na, b: *nb, pts: piece, spec });
            if let Some(n) = self.nodes.get_mut(*na as usize) {
                n.1.push(id);
            }
            if let Some(n) = self.nodes.get_mut(*nb as usize) {
                n.1.push(id);
            }
            self.index_edge(id);
        }
        Some((n0, n1))
    }

    pub fn finish(self, ter: &Terrain, rails2: &[Vec<Vec2>]) -> RoadNetwork {
        let mut nodes: Vec<RoadNode> = self.nodes.iter().map(|(p, e)| RoadNode { pos: *p, y: ter.base_height(p.x, p.y), edges: e.clone(), control: Control::None }).collect();
        let mut edges: Vec<RoadEdge> = Vec::with_capacity(self.edges.len());
        for e in &self.edges {
            let c = e.spec.class;
            let step = if c == RoadClass::Motorway { 25.0 } else { 18.0 };
            let p2 = resample(&e.pts, step);
            let pts = p2.iter().map(|p| vec3(p.x, 0.0, p.y)).collect();
            let (lf, lb) = c.lanes();
            edges.push(RoadEdge {
                a: e.a,
                b: e.b,
                class: c,
                pts,
                lanes_fwd: lf,
                lanes_bwd: lb,
                lane_width: c.lane_width(),
                median: c.median(),
                sidewalk: c.sidewalk(),
                speed_kmh: c.speed_kmh(),
                name: e.spec.name,
                length: polyline_length(&p2),
            });
        }
        let mut fixed: Vec<Vec<(Vec2, Vec2, f32, f32)>> = Vec::new();
        let river_segs: Vec<(Vec2, Vec2, f32, f32)> = ter
            .rivers
            .iter()
            .flat_map(|r| {
                (0..r.pts.len().saturating_sub(1)).filter_map(move |i| {
                    let (a, b) = (r.pts.get(i)?, r.pts.get(i + 1)?);
                    Some((*a, *b, r.surface(i) + 4.5, r.surface(i + 1) + 4.5))
                })
            })
            .collect();
        let order: [&[RoadClass]; 3] = [
            &[RoadClass::Motorway],
            &[RoadClass::Arterial, RoadClass::Country, RoadClass::Collector],
            &[RoadClass::Local, RoadClass::Lane, RoadClass::Track, RoadClass::Stairs, RoadClass::Promenade],
        ];
        let mut rails: Vec<Rail> = Vec::new();
        for (stage, classes) in order.iter().enumerate() {
            let mut pins_src: Vec<(Vec2, Vec2, f32, f32, f32)> = river_segs.iter().map(|&(a, b, ya, yb)| (a, b, ya, yb, 1.0)).collect();
            for f in &fixed {
                for &(a, b, ya, yb) in f {
                    pins_src.push((a, b, ya, yb, 0.0));
                }
            }
            let idx = PinIndex::new(&pins_src);
            for e in edges.iter_mut().filter(|e| classes.contains(&e.class)) {
                let ya = nodes.get(e.a as usize).map_or(0.0, |n| n.y);
                let yb = nodes.get(e.b as usize).map_or(0.0, |n| n.y);
                let p2: Vec<Vec2> = e.pts2().collect();
                let ys = profile(ter, &p2, ya, yb, e.class == RoadClass::Motorway, &idx);
                for (p, y) in e.pts.iter_mut().zip(ys) {
                    p.y = y;
                }
            }
            if stage == 1 {
                for r in rails2 {
                    let ya = ter.base_height(r.first().map_or(0.0, |p| p.x), r.first().map_or(0.0, |p| p.y));
                    let yb = ter.base_height(r.last().map_or(0.0, |p| p.x), r.last().map_or(0.0, |p| p.y));
                    let p2 = resample(r, 20.0);
                    let mut src = pins_src.clone();
                    for e in edges.iter().filter(|e| e.class != RoadClass::Motorway && order[1].contains(&e.class)) {
                        for w in e.pts.windows(2) {
                            if let [a, b] = w {
                                src.push((a.xz(), b.xz(), a.y, b.y, -100.0));
                            }
                        }
                    }
                    let ridx = PinIndex::new(&src);
                    let ys = profile(ter, &p2, ya, yb, true, &ridx);
                    rails.push(Rail { pts: p2.iter().zip(ys).map(|(p, y)| vec3(p.x, y, p.y)).collect() });
                }
            }
            let mut f = Vec::new();
            for e in edges.iter().filter(|e| classes.contains(&e.class)) {
                for w in e.pts.windows(2) {
                    if let [a, b] = w {
                        let up = if e.class == RoadClass::Motorway { 7.5 } else { -100.0 };
                        f.push((a.xz(), b.xz(), a.y + up, b.y + up));
                    }
                }
            }
            if stage == 1 {
                for r in &rails {
                    for w in r.pts.windows(2) {
                        if let [a, b] = w {
                            f.push((a.xz(), b.xz(), a.y - 100.0, b.y - 100.0));
                        }
                    }
                }
            }
            fixed.push(f);
        }
        for n in nodes.iter_mut() {
            let classes: Vec<RoadClass> = n.edges.iter().filter_map(|e| edges.get(*e as usize).map(|x| x.class)).collect();
            let deg = classes.len();
            let major = classes.iter().filter(|c| matches!(c, RoadClass::Arterial | RoadClass::Collector | RoadClass::Country)).count();
            n.control = if classes.contains(&RoadClass::Motorway) {
                if deg > 2 { Control::Merge } else { Control::None }
            } else if deg >= 3 && classes.contains(&RoadClass::Arterial) {
                Control::Signals
            } else if deg >= 3 && major >= 1 && major < deg {
                Control::Stop
            } else if deg >= 3 {
                Control::Yield
            } else {
                Control::None
            };
        }
        let junction_r = nodes
            .iter()
            .map(|n| {
                if n.edges.len() < 3 {
                    return 0.0;
                }
                n.edges.iter().filter_map(|e| edges.get(*e as usize)).map(|e| e.carriage_half()).fold(0.0, f32::max) + 2.0
            })
            .collect();
        let mut net = RoadNetwork { nodes, edges, rails, junction_r, seg_off: Vec::new(), seg_idx: Vec::new() };
        net.build_index();
        net
    }
}

impl Default for Builder {
    fn default() -> Self {
        Builder::new()
    }
}

struct PinIndex<'a> {
    src: &'a [(Vec2, Vec2, f32, f32, f32)],
    buckets: Vec<Vec<u32>>,
}

const PB: f32 = 200.0;
const PN: usize = 151;

impl<'a> PinIndex<'a> {
    fn new(src: &'a [(Vec2, Vec2, f32, f32, f32)]) -> PinIndex<'a> {
        let mut buckets = vec![Vec::new(); PN * PN];
        let cell = |v: f32| (v / PB).floor().clamp(0.0, (PN - 1) as f32) as usize;
        for (k, (a, b, ..)) in src.iter().enumerate() {
            for z in cell(a.y.min(b.y))..=cell(a.y.max(b.y)) {
                for x in cell(a.x.min(b.x))..=cell(a.x.max(b.x)) {
                    if let Some(v) = buckets.get_mut(z * PN + x) {
                        v.push(k as u32);
                    }
                }
            }
        }
        PinIndex { src, buckets }
    }
    fn crossings(&self, a: Vec2, b: Vec2, out: &mut Vec<(f32, f32, f32)>) {
        let cell = |v: f32| (v / PB).floor().clamp(0.0, (PN - 1) as f32) as usize;
        let mut seen = Vec::new();
        for z in cell(a.y.min(b.y))..=cell(a.y.max(b.y)) {
            for x in cell(a.x.min(b.x))..=cell(a.x.max(b.x)) {
                for &k in self.buckets.get(z * PN + x).map_or(&[][..], |v| v.as_slice()) {
                    if seen.contains(&k) {
                        continue;
                    }
                    seen.push(k);
                    if let Some(&(c, d, yc, yd, kind)) = self.src.get(k as usize) {
                        if let Some((t, u)) = seg_intersect(a, b, c, d) {
                            out.push((t, lerp(yc, yd, u), kind));
                        }
                    }
                }
            }
        }
    }
}

fn profile(ter: &Terrain, p2: &[Vec2], ya: f32, yb: f32, strong: bool, pins: &PinIndex) -> Vec<f32> {
    let n = p2.len();
    let mut cum = Vec::with_capacity(n);
    let mut acc = 0.0;
    for (i, p) in p2.iter().enumerate() {
        if i > 0 {
            acc += p2.get(i - 1).map_or(0.0, |q| q.distance(*p));
        }
        cum.push(acc);
    }
    let total = acc.max(1e-3);
    let raw: Vec<f32> = p2.iter().map(|p| ter.base_height(p.x, p.y)).collect();
    let mut y: Vec<f32> = raw.iter().zip(&cum).map(|(r, s)| r - lerp(raw.first().copied().unwrap_or(0.0) - ya, raw.last().copied().unwrap_or(0.0) - yb, s / total)).collect();
    let radius = if strong { 4 } else { 3 };
    let dev = if strong { 9.0 } else { 4.0 };
    for _ in 0..3 {
        let src = y.clone();
        for (i, v) in y.iter_mut().enumerate() {
            if i == 0 || i + 1 == n {
                continue;
            }
            let lo = i.saturating_sub(radius);
            let hi = (i + radius).min(n - 1);
            let s: f32 = src.get(lo..=hi).map_or(*v, |w| w.iter().sum::<f32>() / w.len() as f32);
            *v = s;
        }
    }
    for (v, r) in y.iter_mut().zip(&raw) {
        *v = v.clamp(r - dev, r + dev);
    }
    let src = y.clone();
    for (i, v) in y.iter_mut().enumerate().skip(1) {
        if i + 1 < n {
            let s: f32 = src.get(i - 1..=i + 1).map_or(*v, |w| w.iter().sum::<f32>() / 3.0);
            *v = s;
        }
    }
    let mut pin_list: Vec<(f32, f32, f32)> = Vec::new();
    let mut tmp = Vec::new();
    for i in 0..n.saturating_sub(1) {
        let (Some(a), Some(b)) = (p2.get(i), p2.get(i + 1)) else { continue };
        tmp.clear();
        pins.crossings(*a, *b, &mut tmp);
        let s0 = cum.get(i).copied().unwrap_or(0.0);
        let l = a.distance(*b);
        for &(t, yy, kind) in &tmp {
            let s = s0 + t * l;
            if s < 2.0 || s > total - 2.0 {
                continue;
            }
            if kind > 0.5 {
                pin_list.push((s, yy, 1.0));
            } else if yy > -50.0 {
                pin_list.push((s, yy, 0.0));
            } else {
                pin_list.push((s, yy + 100.0, 2.0));
            }
        }
    }
    for &(s, yy, kind) in &pin_list {
        let len = if kind > 1.5 { 60.0 } else { 170.0 };
        for (v, c) in y.iter_mut().zip(&cum) {
            let w = smoothstep(len, 0.0, (c - s).abs());
            if w <= 0.0 {
                continue;
            }
            *v = if kind > 0.5 && kind < 1.5 { lerp(*v, v.max(yy), w) } else { lerp(*v, yy, w) };
        }
    }
    if let Some(f) = y.first_mut() {
        *f = ya;
    }
    if let Some(l) = y.last_mut() {
        *l = yb;
    }
    y
}

impl RoadNetwork {
    fn build_index(&mut self) {
        let n = CELLS;
        let mut lists: Vec<Vec<(u32, u32)>> = vec![Vec::new(); n * n];
        for (ei, e) in self.edges.iter().enumerate() {
            let pad = e.half_width() + 2.0;
            for (si, w) in e.pts.windows(2).enumerate() {
                let [a, b] = w else { continue };
                let c = |v: f32| (v / CELL).floor().clamp(0.0, (n - 1) as f32) as usize;
                for z in c(a.z.min(b.z) - pad)..=c(a.z.max(b.z) + pad) {
                    for x in c(a.x.min(b.x) - pad)..=c(a.x.max(b.x) + pad) {
                        if let Some(l) = lists.get_mut(z * n + x) {
                            l.push((ei as u32, si as u32));
                        }
                    }
                }
            }
        }
        let mut off = Vec::with_capacity(n * n + 1);
        let mut idx = Vec::new();
        off.push(0u32);
        for l in lists {
            idx.extend(l);
            off.push(idx.len() as u32);
        }
        self.seg_off = off;
        self.seg_idx = idx;
    }

    pub fn segs_in_cell(&self, cx: usize, cz: usize) -> &[(u32, u32)] {
        if cx >= CELLS || cz >= CELLS {
            return &[];
        }
        let c = cz * CELLS + cx;
        match (self.seg_off.get(c), self.seg_off.get(c + 1)) {
            (Some(&a), Some(&b)) => self.seg_idx.get(a as usize..b as usize).unwrap_or(&[]),
            _ => &[],
        }
    }

    pub fn seg(&self, edge: u32, seg: u32) -> Option<(Vec3, Vec3)> {
        let e = self.edges.get(edge as usize)?;
        Some((*e.pts.get(seg as usize)?, *e.pts.get(seg as usize + 1)?))
    }

    pub fn nearest(&self, p: Vec2, max: f32, filter: &dyn Fn(&RoadEdge) -> bool) -> Option<RoadHit> {
        let r = (max / CELL).ceil() as i32;
        let cx = (p.x / CELL).floor() as i32;
        let cz = (p.y / CELL).floor() as i32;
        let mut best: Option<RoadHit> = None;
        for z in cz - r..=cz + r {
            for x in cx - r..=cx + r {
                if x < 0 || z < 0 {
                    continue;
                }
                for &(e, s) in self.segs_in_cell(x as usize, z as usize) {
                    let Some(ed) = self.edges.get(e as usize) else { continue };
                    if !filter(ed) {
                        continue;
                    }
                    let Some((a, b)) = self.seg(e, s) else { continue };
                    let (t, d2) = seg_closest(p, a.xz(), b.xz());
                    let d = d2.sqrt();
                    if d <= max && best.is_none_or(|h| d < h.dist) {
                        best = Some(RoadHit { edge: e, seg: s, t, dist: d, point: a.lerp(b, t) });
                    }
                }
            }
        }
        best
    }

    pub fn lane_count(&self, edge: u32, forward: bool) -> u8 {
        self.edges.get(edge as usize).map_or(0, |e| if forward { e.lanes_fwd } else { e.lanes_bwd })
    }

    /// Signed distance of a lane centre to the right of the edge's travel direction.
    pub fn lane_offset(e: &RoadEdge, index: u8) -> f32 {
        let i = f32::from(index) + 0.5;
        if e.one_way() {
            return -f32::from(e.lanes_fwd) * e.lane_width * 0.5 + i * e.lane_width;
        }
        e.median * 0.5 + i * e.lane_width
    }

    pub fn trim(&self, edge: u32) -> (f32, f32) {
        let Some(e) = self.edges.get(edge as usize) else { return (0.0, 0.0) };
        let ta = self.junction_r.get(e.a as usize).copied().unwrap_or(0.0);
        let tb = self.junction_r.get(e.b as usize).copied().unwrap_or(0.0);
        let lim = e.length * 0.45;
        (ta.min(lim), tb.min(lim))
    }

    /// Lane centreline in travel direction, trimmed to the junction areas at both ends.
    pub fn lane_polyline(&self, lane: LaneId, out: &mut Vec<Vec3>) {
        out.clear();
        let Some(e) = self.edges.get(lane.edge as usize) else { return };
        let (ta, tb) = self.trim(lane.edge);
        let off = Self::lane_offset(e, lane.index);
        let n = e.pts.len();
        let mut cum = 0.0;
        let mut tmp = Vec::with_capacity(n);
        for i in 0..n {
            let (Some(p), prev, next) = (e.pts.get(i), e.pts.get(i.wrapping_sub(1)), e.pts.get(i + 1)) else { continue };
            if let Some(q) = prev {
                cum += q.xz().distance(p.xz());
            }
            let d = (next.unwrap_or(p).xz() - prev.unwrap_or(p).xz()).normalize_or(vec2(1.0, 0.0));
            let right = d.perp();
            let side = if lane.forward { off } else { -off };
            if cum < ta - 0.01 || cum > e.length - tb + 0.01 {
                if i != 0 && i + 1 != n {
                    continue;
                }
            }
            tmp.push((cum, *p + vec3(right.x, 0.0, right.y) * side));
        }
        let clip = |s: f32| -> Option<Vec3> {
            let mut c = 0.0;
            for w in e.pts.windows(2) {
                if let [a, b] = w {
                    let l = a.xz().distance(b.xz());
                    if c + l >= s && l > 1e-4 {
                        let t = (s - c) / l;
                        let d = (b.xz() - a.xz()) * (1.0 / l);
                        let r = d.perp() * if lane.forward { off } else { -off };
                        return Some(a.lerp(*b, t) + vec3(r.x, 0.0, r.y));
                    }
                    c += l;
                }
            }
            None
        };
        let mut pts: Vec<Vec3> = Vec::new();
        if let Some(p) = clip(ta) {
            pts.push(p);
        }
        pts.extend(tmp.iter().filter(|(c, _)| *c > ta + 0.5 && *c < e.length - tb - 0.5).map(|(_, p)| *p));
        if let Some(p) = clip(e.length - tb) {
            pts.push(p);
        }
        if !lane.forward {
            pts.reverse();
        }
        out.extend(pts);
    }

    /// Lane-to-lane links through a junction, each with a cubic Bezier path.
    pub fn connections(&self, node: u32, out: &mut Vec<Connection>) {
        out.clear();
        let Some(n) = self.nodes.get(node as usize) else { return };
        let mut a = Vec::new();
        let mut b = Vec::new();
        for &ein in &n.edges {
            let Some(ei) = self.edges.get(ein as usize) else { continue };
            if !ei.class.drivable() {
                continue;
            }
            let in_fwd = ei.b == node;
            let in_count = if in_fwd { ei.lanes_fwd } else { ei.lanes_bwd };
            for &eout in &n.edges {
                let Some(eo) = self.edges.get(eout as usize) else { continue };
                if !eo.class.drivable() {
                    continue;
                }
                let out_fwd = eo.a == node;
                let out_count = if out_fwd { eo.lanes_fwd } else { eo.lanes_bwd };
                if in_count == 0 || out_count == 0 {
                    continue;
                }
                if ein == eout && n.edges.len() > 1 {
                    continue;
                }
                let li = LaneId { edge: ein, forward: in_fwd, index: 0 };
                self.lane_polyline(li, &mut a);
                let lo = LaneId { edge: eout, forward: out_fwd, index: 0 };
                self.lane_polyline(lo, &mut b);
                let (Some(&ia), Some(&ib)) = (a.get(a.len().wrapping_sub(2)), a.last()) else { continue };
                let (Some(&oa), Some(&ob)) = (b.first(), b.get(1)) else { continue };
                let din = (ib.xz() - ia.xz()).normalize_or_zero();
                let dout = (ob.xz() - oa.xz()).normalize_or_zero();
                let cross = din.perp_dot(dout);
                let dot = din.dot(dout);
                let turn = if ein == eout {
                    Turn::UTurn
                } else if dot > 0.82 {
                    Turn::Straight
                } else if cross > 0.0 {
                    Turn::Right
                } else {
                    Turn::Left
                };
                let pairs: Vec<(u8, u8)> = match turn {
                    Turn::Right => vec![(in_count - 1, out_count - 1)],
                    Turn::Left | Turn::UTurn => vec![(0, 0)],
                    Turn::Straight => (0..in_count).map(|i| (i, i.min(out_count - 1))).collect(),
                };
                for (fi, ti) in pairs {
                    let from = LaneId { edge: ein, forward: in_fwd, index: fi };
                    let to = LaneId { edge: eout, forward: out_fwd, index: ti };
                    self.lane_polyline(from, &mut a);
                    self.lane_polyline(to, &mut b);
                    let (Some(&p0), Some(&p3)) = (a.last(), b.first()) else { continue };
                    let l = p0.distance(p3) * 0.4;
                    let p1 = p0 + vec3(din.x, 0.0, din.y) * l;
                    let p2 = p3 - vec3(dout.x, 0.0, dout.y) * l;
                    out.push(Connection { from, to, turn, path: [p0, p1, p2, p3] });
                }
            }
        }
    }

    pub fn total_length(&self) -> f32 {
        self.edges.iter().map(|e| e.length).sum()
    }

    pub fn corridors(&self, out: &mut Vec<CorrSeg>, ter: &Terrain) {
        for e in &self.edges {
            let flat = e.half_width() + 2.5;
            let layer = e.class.layer();
            let gap: Vec<f32> = e.pts.iter().map(|p| p.y - ter.base_height(p.x, p.z)).collect();
            for (i, w) in e.pts.windows(2).enumerate() {
                let [a, b] = w else { continue };
                let ga = gap.get(i).copied().unwrap_or(0.0);
                let gb = gap.get(i + 1).copied().unwrap_or(0.0);
                let wt = |g: f32| 1.0 - smoothstep(8.0, 13.0, g);
                let bank = |g: f32| (7.0 + 1.8 * g.abs()).clamp(8.0, 50.0);
                out.push(CorrSeg { a: a.xz(), b: b.xz(), ya: a.y, yb: b.y, flat, bank_a: bank(ga), bank_b: bank(gb), wa: wt(ga), wb: wt(gb), layer });
            }
        }
        for (i, n) in self.nodes.iter().enumerate() {
            let r = self.junction_r.get(i).copied().unwrap_or(0.0);
            if r <= 0.0 {
                continue;
            }
            let layer = n.edges.iter().filter_map(|e| self.edges.get(*e as usize)).map(|e| e.class.layer()).max().unwrap_or(LAYER_MINOR);
            let flat = n.edges.iter().filter_map(|e| self.edges.get(*e as usize)).map(|e| e.half_width()).fold(r, f32::max) + 2.5;
            out.push(CorrSeg { a: n.pos, b: n.pos, ya: n.y, yb: n.y, flat, bank_a: 8.0, bank_b: 8.0, wa: 1.0, wb: 1.0, layer });
        }
        for r in &self.rails {
            for w in r.pts.windows(2) {
                if let [a, b] = w {
                    out.push(CorrSeg { a: a.xz(), b: b.xz(), ya: a.y - 0.4, yb: b.y - 0.4, flat: 5.0, bank_a: 10.0, bank_b: 10.0, wa: 1.0, wb: 1.0, layer: LAYER_RAIL });
                }
            }
        }
    }

    pub fn in_bounds(p: Vec2) -> bool {
        p.x > 0.0 && p.y > 0.0 && p.x < MAP && p.y < MAP
    }
}
