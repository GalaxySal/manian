use crate::math::{Vec2, Vec3, vec2, vec3};

/// Footprint of a static collider: a convex quad (any winding) or a circle, extruded vertically.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Quad([Vec2; 4]),
    Circle { center: Vec2, radius: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Collider {
    pub shape: Shape,
    pub y0: f32,
    pub y1: f32,
    pub building: Option<u32>,
    pub vehicle: Option<u32>,
}

impl Collider {
    pub fn bounds2(&self) -> (Vec2, Vec2) {
        match self.shape {
            Shape::Quad(p) => {
                let mut lo = vec2(f32::MAX, f32::MAX);
                let mut hi = vec2(f32::MIN, f32::MIN);
                for q in p {
                    lo = vec2(lo.x.min(q.x), lo.y.min(q.y));
                    hi = vec2(hi.x.max(q.x), hi.y.max(q.y));
                }
                (lo, hi)
            }
            Shape::Circle { center, radius } => (center - vec2(radius, radius), center + vec2(radius, radius)),
        }
    }

    /// Signed 2D distance from `p` to the footprint edge (negative inside) and the outward normal.
    pub fn dist2(&self, p: Vec2) -> (f32, Vec2) {
        match self.shape {
            Shape::Quad(q) => quad_dist(&q, p),
            Shape::Circle { center, radius } => {
                let d = p - center;
                let l = d.length();
                (l - radius, if l > 1e-6 { d * (1.0 / l) } else { vec2(1.0, 0.0) })
            }
        }
    }

    /// Signed 3D distance to the solid and the outward gradient.
    pub fn sdf(&self, p: Vec3) -> (f32, Vec3) {
        let (d2, n2) = self.dist2(p.xz());
        let below = self.y0 - p.y;
        let above = p.y - self.y1;
        let (dy, ny) = if below > above { (below, -1.0) } else { (above, 1.0) };
        if d2 <= 0.0 && dy <= 0.0 {
            return if d2 > dy { (d2, vec3(n2.x, 0.0, n2.y)) } else { (dy, vec3(0.0, ny, 0.0)) };
        }
        let h = d2.max(0.0);
        let v = dy.max(0.0);
        let len = h.hypot(v).max(1e-6);
        (len, vec3(n2.x * h / len, ny * v / len, n2.y * h / len))
    }

    /// Ray entry against the collider grown by `r` (sharp-cornered offset, a slight overestimate
    /// at corners). Returns distance and surface normal; a start inside reports t = 0.
    pub fn ray(&self, o: Vec3, d: Vec3, max_t: f32, r: f32) -> Option<(f32, Vec3)> {
        let mut t0 = 0.0f32;
        let mut t1 = max_t;
        let mut n0 = Vec3::ZERO;
        let mut clip = |num: f32, den: f32, n: Vec3| -> bool {
            if den.abs() < 1e-12 {
                return num >= 0.0;
            }
            let t = num / den;
            if den < 0.0 {
                if t > t0 {
                    t0 = t;
                    n0 = n;
                }
            } else if t < t1 {
                t1 = t;
            }
            t0 <= t1
        };
        if !clip(o.y - (self.y0 - r), -d.y, vec3(0.0, -1.0, 0.0)) || !clip((self.y1 + r) - o.y, d.y, Vec3::Y) {
            return None;
        }
        match self.shape {
            Shape::Quad(q) => {
                let c = centroid(&q);
                for (a, b) in edges(&q) {
                    let n = outward(a, b, c);
                    let plane = n.dot(a) + r;
                    let o2 = o.xz();
                    let d2 = d.xz();
                    if !clip(plane - n.dot(o2), n.dot(d2), vec3(n.x, 0.0, n.y)) {
                        return None;
                    }
                }
            }
            Shape::Circle { center, radius } => {
                let rr = radius + r;
                let oc = o.xz() - center;
                let d2 = d.xz();
                let a = d2.length_sq();
                let c = oc.length_sq() - rr * rr;
                if a < 1e-12 {
                    if c > 0.0 {
                        return None;
                    }
                } else {
                    let b = oc.dot(d2);
                    let disc = b * b - a * c;
                    if disc < 0.0 {
                        return None;
                    }
                    let s = disc.sqrt();
                    let (ta, tb) = ((-b - s) / a, (-b + s) / a);
                    if ta > t0 {
                        t0 = ta;
                        let p = oc + d2 * ta;
                        n0 = vec3(p.x, 0.0, p.y).normalize_or(Vec3::X);
                    }
                    t1 = t1.min(tb);
                    if t0 > t1 {
                        return None;
                    }
                }
            }
        }
        if n0 == Vec3::ZERO {
            n0 = (-d).normalize_or(Vec3::Y);
        }
        (t0 <= t1 && t0 <= max_t).then_some((t0, n0))
    }
}

pub fn centroid(p: &[Vec2]) -> Vec2 {
    let n = p.len().max(1) as f32;
    p.iter().fold(Vec2::ZERO, |a, b| a + *b) * (1.0 / n)
}

pub fn edges(p: &[Vec2]) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
    p.iter().zip(p.iter().cycle().skip(1)).map(|(a, b)| (*a, *b))
}

/// Unit normal of edge a→b pointing away from `inside`.
pub fn outward(a: Vec2, b: Vec2, inside: Vec2) -> Vec2 {
    let n = (b - a).perp().normalize_or(vec2(1.0, 0.0));
    if n.dot(inside - a) > 0.0 { -n } else { n }
}

fn seg_closest(a: Vec2, b: Vec2, p: Vec2) -> Vec2 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_sq().max(1e-12)).clamp(0.0, 1.0);
    a + ab * t
}

pub fn quad_dist(q: &[Vec2], p: Vec2) -> (f32, Vec2) {
    let c = centroid(q);
    let mut inside = true;
    let mut best_in = (f32::MIN, vec2(1.0, 0.0));
    let mut best_out = (f32::MAX, vec2(1.0, 0.0));
    for (a, b) in edges(q) {
        let n = outward(a, b, c);
        let s = n.dot(p - a);
        if s > 0.0 {
            inside = false;
        }
        if s > best_in.0 {
            best_in = (s, n);
        }
        let cp = seg_closest(a, b, p);
        let d = p.distance(cp);
        if d < best_out.0 {
            best_out = (d, if d > 1e-6 { (p - cp) * (1.0 / d) } else { n });
        }
    }
    if inside { best_in } else { best_out }
}

fn project(p: &[Vec2], axis: Vec2) -> (f32, f32) {
    p.iter().fold((f32::MAX, f32::MIN), |(lo, hi), q| {
        let d = q.dot(axis);
        (lo.min(d), hi.max(d))
    })
}

pub fn point_in_convex(p: Vec2, poly: &[Vec2]) -> bool {
    let c = centroid(poly);
    edges(poly).all(|(a, b)| outward(a, b, c).dot(p - a) <= 0.0)
}

/// Separating-axis test between two convex polygons. Returns the normal pushing `a` out of `b`,
/// the depth, and a contact point.
pub fn sat(a: &[Vec2], b: &[Vec2]) -> Option<(Vec2, f32, Vec2)> {
    let (ca, cb) = (centroid(a), centroid(b));
    let mut best = (f32::MAX, vec2(1.0, 0.0));
    for (poly, c) in [(a, ca), (b, cb)] {
        for (p, q) in edges(poly) {
            let n = outward(p, q, c);
            let (amin, amax) = project(a, n);
            let (bmin, bmax) = project(b, n);
            let overlap = (amax - bmin).min(bmax - amin);
            if overlap <= 0.0 {
                return None;
            }
            if overlap < best.0 {
                best = (overlap, n);
            }
        }
    }
    let (depth, mut n) = best;
    if n.dot(ca - cb) < 0.0 {
        n = -n;
    }
    let mut sum = Vec2::ZERO;
    let mut k = 0.0;
    for p in a.iter().filter(|p| point_in_convex(**p, b)).chain(b.iter().filter(|p| point_in_convex(**p, a))) {
        sum += *p;
        k += 1.0;
    }
    let contact = if k > 0.0 { sum * (1.0 / k) } else { b.iter().copied().max_by(|x, y| x.dot(n).total_cmp(&y.dot(n))).unwrap_or(cb) };
    Some((n, depth, contact))
}

/// Convex polygon against a circle: normal pushing the polygon away from the circle, depth, contact.
pub fn poly_circle(a: &[Vec2], center: Vec2, radius: f32) -> Option<(Vec2, f32, Vec2)> {
    let (d, n) = quad_dist(a, center);
    if d >= radius {
        return None;
    }
    let depth = radius - d;
    Some((-n, depth, center - n * d))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(c: Vec2, h: f32) -> [Vec2; 4] {
        [c + vec2(-h, -h), c + vec2(h, -h), c + vec2(h, h), c + vec2(-h, h)]
    }

    #[test]
    fn distances_and_rays() {
        let col = Collider { shape: Shape::Quad(square(Vec2::ZERO, 1.0)), y0: 0.0, y1: 2.0, building: None, vehicle: None };
        let (d, n) = col.dist2(vec2(3.0, 0.0));
        assert!((d - 2.0).abs() < 1e-4 && (n.x - 1.0).abs() < 1e-4);
        let (d, _) = col.dist2(vec2(0.5, 0.0));
        assert!((d + 0.5).abs() < 1e-4);
        let hit = col.ray(vec3(-5.0, 1.0, 0.0), Vec3::X, 10.0, 0.0);
        assert!(hit.is_some_and(|(t, n)| (t - 4.0).abs() < 1e-4 && n.x < -0.9));
        assert!(col.ray(vec3(-5.0, 3.0, 0.0), Vec3::X, 10.0, 0.0).is_none());
        let grown = col.ray(vec3(-5.0, 1.0, 0.0), Vec3::X, 10.0, 0.5);
        assert!(grown.is_some_and(|(t, _)| (t - 3.5).abs() < 1e-4));
        let cyl = Collider { shape: Shape::Circle { center: Vec2::ZERO, radius: 1.0 }, y0: 0.0, y1: 2.0, building: None, vehicle: None };
        assert!(cyl.ray(vec3(0.0, 1.0, -5.0), Vec3::Z, 10.0, 0.0).is_some_and(|(t, _)| (t - 4.0).abs() < 1e-3));
    }

    #[test]
    fn sat_finds_min_axis() {
        let a = square(vec2(1.8, 0.0), 1.0);
        let b = square(Vec2::ZERO, 1.0);
        let (n, depth, _) = sat(&a, &b).unwrap_or((Vec2::ZERO, 0.0, Vec2::ZERO));
        assert!((depth - 0.2).abs() < 1e-4 && n.x > 0.9);
        assert!(sat(&square(vec2(3.0, 0.0), 1.0), &b).is_none());
        assert!(poly_circle(&b, vec2(1.5, 0.0), 0.7).is_some_and(|(n, d, _)| n.x < -0.9 && (d - 0.2).abs() < 1e-4));
    }
}
