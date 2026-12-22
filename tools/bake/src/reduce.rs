//! Quadric edge collapse onto existing vertices, so skin weights stay exact.
use crate::body::{V, add, cross, dot, norm, scale, sub};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

type Q = [f64; 10];
fn plane(n: V, p: V, w: f64) -> Q {
    let (a, b, c, d) = (n[0] as f64, n[1] as f64, n[2] as f64, -dot(n, p) as f64);
    [a * a, a * b, a * c, a * d, b * b, b * c, b * d, c * c, c * d, d * d].map(|v| v * w)
}
fn cost(q: &Q, p: V) -> f64 {
    let [x, y, z] = p.map(f64::from);
    q[0] * x * x + 2.0 * q[1] * x * y + 2.0 * q[2] * x * z + 2.0 * q[3] * x + q[4] * y * y + 2.0 * q[5] * y * z + 2.0 * q[6] * y + q[7] * z * z + 2.0 * q[8] * z + q[9]
}

/// Faces carry a region id; region borders and open borders are preserved. Returns the surviving faces.
pub fn reduce(pos: &[V], weight: &[f32], faces: &[([u32; 3], u8)], target: usize) -> Vec<([u32; 3], u8)> {
    let mut faces: Vec<Option<([u32; 3], u8)>> = faces.iter().copied().map(Some).collect();
    let mut q = vec![[0.0; 10]; pos.len()];
    let mut near: Vec<HashSet<u32>> = vec![HashSet::new(); pos.len()];
    let mut edges: HashMap<(u32, u32), Vec<(u8, V)>> = HashMap::new();
    for (fi, f) in faces.iter().enumerate() {
        let Some((t, r)) = f else { continue };
        let [a, b, c] = t.map(|i| pos[i as usize]);
        let n = cross(sub(b, a), sub(c, a));
        let area = dot(n, n).sqrt();
        let n = norm(n);
        for k in 0..3 {
            let i = t[k] as usize;
            let p = plane(n, a, (area * weight[i]) as f64);
            q[i].iter_mut().zip(p).for_each(|(x, y)| *x += y);
            near[i].insert(fi as u32);
            let (u, v) = (t[k], t[(k + 1) % 3]);
            edges.entry((u.min(v), u.max(v))).or_default().push((*r, n));
        }
    }
    for ((a, b), l) in &edges {
        let border = l.len() != 2 || l[0].0 != l[1].0;
        if border {
            let (p, r) = (pos[*a as usize], pos[*b as usize]);
            let d = sub(r, p);
            for (_, n) in l {
                let m = norm(cross(d, *n));
                let e = plane(m, p, dot(d, d) as f64 * 3.0 * weight[*a as usize] as f64);
                for i in [*a, *b] {
                    q[i as usize].iter_mut().zip(e).for_each(|(x, y)| *x += y);
                }
            }
        }
    }
    let mut stamp = vec![0u32; pos.len()];
    let mut heap = BinaryHeap::new();
    let push = |heap: &mut BinaryHeap<_>, q: &[Q], stamp: &[u32], a: u32, b: u32| {
        let mut s = q[a as usize];
        s.iter_mut().zip(q[b as usize]).for_each(|(x, y)| *x += y);
        let l = sub(pos[a as usize], pos[b as usize]);
        for (from, to) in [(a, b), (b, a)] {
            let c = cost(&s, pos[to as usize]).max(0.0) + dot(l, l) as f64 * 1e-9;
            heap.push(Reverse(((c * 1e18) as u128, from, to, stamp[from as usize], stamp[to as usize])));
        }
    };
    for (a, b) in edges.keys() {
        push(&mut heap, &q, &stamp, *a, *b);
    }
    let mut count = faces.iter().flatten().count();
    while count > target {
        let Some(Reverse((_, from, to, s0, s1))) = heap.pop() else { break };
        if stamp[from as usize] != s0 || stamp[to as usize] != s1 || near[from as usize].is_empty() {
            continue;
        }
        let ring = |n: &HashSet<u32>, faces: &[Option<([u32; 3], u8)>]| -> HashSet<u32> { n.iter().filter_map(|f| faces[*f as usize]).flat_map(|f| f.0).collect() };
        let (ra, rb) = (ring(&near[from as usize], &faces), ring(&near[to as usize], &faces));
        if ra.intersection(&rb).count() > 4 {
            continue;
        }
        let flips = near[from as usize].iter().filter_map(|f| faces[*f as usize]).any(|(t, _)| {
            if t.contains(&to) {
                return false;
            }
            let old = t.map(|i| pos[i as usize]);
            let new = t.map(|i| pos[if i == from { to } else { i } as usize]);
            let n = |p: [V; 3]| cross(sub(p[1], p[0]), sub(p[2], p[0]));
            dot(norm(n(old)), norm(n(new))) < 0.25
        });
        if flips {
            continue;
        }
        let mine: Vec<u32> = near[from as usize].drain().collect();
        for f in mine {
            let Some((t, r)) = faces[f as usize] else { continue };
            if t.contains(&to) {
                faces[f as usize] = None;
                count -= 1;
                for i in t {
                    near[i as usize].remove(&f);
                }
            } else {
                faces[f as usize] = Some((t.map(|i| if i == from { to } else { i }), r));
                near[to as usize].insert(f);
            }
        }
        let add_q = q[from as usize];
        q[to as usize].iter_mut().zip(add_q).for_each(|(x, y)| *x += y);
        stamp[from as usize] += 1;
        stamp[to as usize] += 1;
        let around = ring(&near[to as usize], &faces);
        for n in around {
            if n != to {
                push(&mut heap, &q, &stamp, to, n);
            }
        }
    }
    faces.into_iter().flatten().collect()
}

pub fn normals(pos: &[V], faces: &[([u32; 3], u8)]) -> Vec<V> {
    let mut n = vec![[0.0; 3]; pos.len()];
    for (t, _) in faces {
        let [a, b, c] = t.map(|i| pos[i as usize]);
        let f = cross(sub(b, a), sub(c, a));
        for i in t {
            n[*i as usize] = add(n[*i as usize], f);
        }
    }
    n.into_iter().map(|v| if dot(v, v) > 0.0 { norm(v) } else { scale(v, 0.0) }).collect()
}
