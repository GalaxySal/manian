use crate::math::{Vec2, vec2};
use crate::noise::{hash2, hash32, unit};

pub fn rnd(seed: u32, a: i32, b: i32) -> f32 {
    unit(hash2(a, b, seed))
}

pub fn rnd_u(seed: u32, a: u32) -> u32 {
    hash32(seed ^ a.wrapping_mul(0x9e37_79b9))
}

pub fn seg_closest(p: Vec2, a: Vec2, b: Vec2) -> (f32, f32) {
    let ab = b - a;
    let l2 = ab.length_sq();
    let t = if l2 > 1e-12 { ((p - a).dot(ab) / l2).clamp(0.0, 1.0) } else { 0.0 };
    let q = a + ab * t;
    (t, (p - q).length_sq())
}

pub fn seg_dist(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    seg_closest(p, a, b).1.sqrt()
}

pub fn seg_intersect(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> Option<(f32, f32)> {
    let r = b - a;
    let s = d - c;
    let den = r.perp_dot(s);
    if den.abs() < 1e-9 {
        return None;
    }
    let ac = c - a;
    let t = ac.perp_dot(s) / den;
    let u = ac.perp_dot(r) / den;
    if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) { Some((t, u)) } else { None }
}

pub fn seg_seg_dist(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> f32 {
    if seg_intersect(a, b, c, d).is_some() {
        return 0.0;
    }
    seg_dist(a, c, d).min(seg_dist(b, c, d)).min(seg_dist(c, a, b)).min(seg_dist(d, a, b))
}

pub fn polyline_length(pts: &[Vec2]) -> f32 {
    pts.windows(2).map(|w| match w {
        [a, b] => a.distance(*b),
        _ => 0.0,
    })
    .sum()
}

pub fn resample(pts: &[Vec2], step: f32) -> Vec<Vec2> {
    let mut out = Vec::new();
    let Some(&first) = pts.first() else {
        return out;
    };
    out.push(first);
    for w in pts.windows(2) {
        if let [a, b] = w {
            let l = a.distance(*b);
            let n = (l / step.max(0.5)).ceil().max(1.0) as usize;
            for i in 1..=n {
                out.push(a.lerp(*b, i as f32 / n as f32));
            }
        }
    }
    out
}

pub fn chaikin(pts: &[Vec2], iters: u32) -> Vec<Vec2> {
    let mut cur = pts.to_vec();
    for _ in 0..iters {
        if cur.len() < 3 {
            return cur;
        }
        let mut next = Vec::with_capacity(cur.len() * 2);
        if let Some(&f) = cur.first() {
            next.push(f);
        }
        for w in cur.windows(2) {
            if let [a, b] = w {
                next.push(a.lerp(*b, 0.25));
                next.push(a.lerp(*b, 0.75));
            }
        }
        if let Some(&l) = cur.last() {
            next.push(l);
        }
        cur = next;
    }
    cur
}

pub fn signed_area(poly: &[Vec2]) -> f32 {
    let n = poly.len();
    let mut a = 0.0;
    for (i, p) in poly.iter().enumerate() {
        if let Some(q) = poly.get((i + 1) % n.max(1)) {
            a += p.x * q.y - q.x * p.y;
        }
    }
    a * 0.5
}

pub fn outward(a: Vec2, b: Vec2) -> Vec2 {
    vec2(b.y - a.y, a.x - b.x).normalize_or_zero()
}

fn project(poly: &[Vec2; 4], axis: Vec2) -> (f32, f32) {
    let mut lo = f32::MAX;
    let mut hi = f32::MIN;
    for p in poly {
        let d = p.dot(axis);
        lo = lo.min(d);
        hi = hi.max(d);
    }
    (lo, hi)
}

pub fn quad_overlap(a: &[Vec2; 4], b: &[Vec2; 4], margin: f32) -> bool {
    for poly in [a, b] {
        for i in 0..4 {
            let (Some(p), Some(q)) = (poly.get(i), poly.get((i + 1) % 4)) else {
                continue;
            };
            let axis = (*q - *p).perp().normalize_or_zero();
            let (a0, a1) = project(a, axis);
            let (b0, b1) = project(b, axis);
            if a1 + margin <= b0 || b1 + margin <= a0 {
                return false;
            }
        }
    }
    true
}

pub fn point_in_poly(p: Vec2, poly: &[Vec2]) -> bool {
    let n = poly.len();
    let mut inside = false;
    for (i, a) in poly.iter().enumerate() {
        let Some(b) = poly.get((i + n - 1) % n.max(1)) else {
            continue;
        };
        if (a.y > p.y) != (b.y > p.y) {
            let x = a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x);
            if p.x < x {
                inside = !inside;
            }
        }
    }
    inside
}

pub fn quad_seg_dist(q: &[Vec2; 4], a: Vec2, b: Vec2) -> f32 {
    if point_in_poly(a, q) || point_in_poly(b, q) {
        return 0.0;
    }
    let mut d = f32::MAX;
    for i in 0..4 {
        if let (Some(p), Some(r)) = (q.get(i), q.get((i + 1) % 4)) {
            d = d.min(seg_seg_dist(*p, *r, a, b));
        }
    }
    d
}

pub fn polyline_point(pts: &[Vec2], s: f32) -> (Vec2, Vec2) {
    let mut acc = 0.0;
    for w in pts.windows(2) {
        if let [a, b] = w {
            let l = a.distance(*b);
            if acc + l >= s && l > 1e-6 {
                let t = (s - acc) / l;
                return (a.lerp(*b, t), (*b - *a) * (1.0 / l));
            }
            acc += l;
        }
    }
    match pts {
        [.., a, b] => (*b, (*b - *a).normalize_or_zero()),
        [a] => (*a, vec2(1.0, 0.0)),
        [] => (Vec2::ZERO, vec2(1.0, 0.0)),
    }
}
