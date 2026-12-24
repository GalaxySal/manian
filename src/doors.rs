//! The driver's door of a car, cut out of its body for the moment somebody climbs in or out.
use crate::audio::{self, Snd};
use crate::cars::{self, Spec};
use crate::ffi::Vertex;
use crate::game::Game;
use crate::math::*;
use crate::mesh::{Mesh, PAINT, Shared, shade};
use crate::tex;
use std::rc::Rc;

/// Seconds from the latch until the door is shut again, and how far it swings.
const LONG: f32 = 1.15;
const WIDE: f32 = 1.08;
/// How deep the door reaches in from the skin.
const DEEP: f32 = 0.13;

/// The opening seen from the side, as corners (z, y) of the panel and of the window over it.
struct Outline {
    panel: [V2; 4],
    window: [V2; 4],
}
fn outline(s: &Spec) -> Option<Outline> {
    let [a, b, ..] = *s.panes else { return None };
    let line = |p: f32| s.seam(p);
    let glass = |p: f32| s.greenhouse(1.03 + p * 0.95, 0.955);
    let (front, rear, low, belt) = (line(a), line(b), s.ride + 0.1, s.belt);
    let (c, d) = (glass(a), glass(b));
    Some(Outline { panel: [v2(front, low), v2(rear, low), v2(rear, belt), v2(front, belt)], window: [v2(front, belt), v2(rear, belt), v2(d.z, d.y), v2(c.z, c.y)] })
}
/// Half the width of the body at a point on its side.
fn flank(s: &Spec, z: f32, y: f32) -> f32 {
    if y <= s.belt {
        return s.skin(s.station(z), y, 0.0).x;
    }
    let t = ((y - s.belt) / (s.h - 0.035 - s.belt)).clamp(0.0, 1.0);
    let (mut a, mut b) = (1.0f32, 2.0f32);
    for _ in 0..12 {
        let m = (a + b) * 0.5;
        if s.greenhouse(m, t).z < z { a = m } else { b = m }
    }
    s.greenhouse(a, t).x
}
fn inside(q: &[V2; 4], p: V2) -> bool {
    (0..4).all(|i| (q.at((i + 1) % 4) - q.at(i)).cross(p - q.at(i)) >= 0.0)
}
fn place(v: &Vertex) -> V3 {
    v3(v.pos[0], v.pos[1], v.pos[2])
}
fn mix(a: &Vertex, b: &Vertex, k: f32) -> Vertex {
    let byte = |x: u8, y: u8| lerp(f32::from(x), f32::from(y), k).round() as u8;
    Vertex {
        pos: std::array::from_fn(|i| lerp(a.pos.at(i), b.pos.at(i), k)),
        nrm: std::array::from_fn(|i| byte(a.nrm.at(i), b.nrm.at(i))),
        uv: std::array::from_fn(|i| lerp(a.uv.at(i), b.uv.at(i), k)),
        col: std::array::from_fn(|i| byte(a.col.at(i), b.col.at(i))),
    }
}
/// Parts a polygon along a line through `a` and `b`: what lies on its left, and the rest.
fn part(p: &[Vertex], a: V2, b: V2) -> [Vec<Vertex>; 2] {
    let far = |v: &Vertex| (b - a).cross(v2(v.pos[2], v.pos[1]) - a);
    let mut out = [Vec::new(), Vec::new()];
    for (i, v) in p.iter().enumerate() {
        let w = p.get((i + 1) % p.len()).unwrap_or(v);
        let (x, y) = (far(v), far(w));
        let [l, r] = &mut out;
        if x >= 0.0 {
            l.push(*v)
        } else {
            r.push(*v)
        }
        if (x >= 0.0) != (y >= 0.0) {
            let m = mix(v, w, x / (x - y));
            l.push(m);
            r.push(m);
        }
    }
    out
}
fn add(m: &mut Mesh, mat: u8, p: &[Vertex]) {
    if p.len() < 3 {
        return;
    }
    let base = m.verts.len() as u32;
    m.verts.extend_from_slice(p);
    for i in 1..p.len() as u32 - 1 {
        m.tri(mat as usize, [base, base + i, base + i + 1]);
    }
}
/// Takes the door out of a mesh; what is left comes first.
fn cut(s: &Spec, o: &Outline, m: &Mesh) -> [Mesh; 2] {
    let (mut body, mut door) = (Mesh::default(), Mesh::default());
    let quads = [&o.panel, &o.window];
    let mid = (o.panel[0] + o.window[2]) * 0.5;
    let wide = |q: &[V2; 4]| q.map(|p| p + (p - mid).norm() * 0.16);
    let roomy = quads.map(wide);
    for (mat, l) in &m.tris {
        for t in l.as_chunks::<3>().0 {
            let p = t.map(|i| m.verts.get(i as usize).copied().unwrap_or_default());
            let c = p.iter().fold(V3::default(), |a, v| a + place(v)) * (1.0 / 3.0);
            let (z0, z1) = p.iter().fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v.pos[2]), a.1.max(v.pos[2])));
            if c.x > -s.w * 0.25 || z1 < o.panel[0].x - 0.2 || z0 > o.panel[1].x.max(o.window[2].x) + 0.2 {
                add(&mut body, *mat, &p);
                continue;
            }
            // Mirrors and handles stand off the skin and go with the door whole.
            if -c.x > flank(s, c.z, c.y) + 0.035 {
                let with = roomy.iter().any(|q| inside(q, v2(c.z, c.y)));
                add(if with { &mut door } else { &mut body }, *mat, &p);
                continue;
            }
            let mut rest = vec![p.to_vec()];
            let mut taken = false;
            for q in quads {
                let mut next = Vec::new();
                for piece in rest {
                    let mut kept = piece.clone();
                    let mut off = Vec::new();
                    for i in 0..4 {
                        let [l, r] = part(&kept, q.at(i), q.at((i + 1) % 4));
                        if r.len() > 2 {
                            off.push(r);
                        }
                        kept = l;
                    }
                    let c = kept.iter().fold(V3::default(), |a, v| a + place(v)) * (1.0 / kept.len().max(1) as f32);
                    if kept.len() > 2 && -c.x > flank(s, c.z, c.y) - DEEP {
                        add(&mut door, *mat, &kept);
                        taken = true;
                        next.extend(off);
                    } else {
                        next.push(piece);
                    }
                }
                rest = next;
            }
            if taken {
                rest.iter().for_each(|r| add(&mut body, *mat, r));
            } else {
                add(&mut body, *mat, &p);
            }
        }
    }
    [body, door]
}
/// The edge of the door, or of the hole it leaves, from the skin inwards.
fn rim(s: &Spec, o: &Outline, m: &mut Mesh, col: [u8; 4]) {
    let round = [o.panel[0], o.panel[1], o.panel[2], o.window[2], o.window[3], o.panel[3], o.panel[0]];
    for w in round.windows(2) {
        let n = 5;
        let at = |i: usize| w.at(0).lerp(w.at(1), i as f32 / n as f32);
        for i in 0..n {
            let q = [at(i), at(i + 1)].map(|p| {
                let x = flank(s, p.x, p.y);
                [v3(-x + 0.004, p.y, p.x), v3(-x + if p.y > s.belt + 0.02 { 0.05 } else { DEEP - 0.02 }, p.y, p.x)]
            });
            let [[a, b], [c, d]] = q;
            m.quad(tex::FLAT, [a, b, d, c], [[0.0; 2]; 4], col);
            m.quad(tex::FLAT, [c, d, b, a], [[0.0; 2]; 4], col);
        }
    }
}

/// A door on the move, with the body it was cut from.
pub struct Door {
    pub id: u32,
    time: f32,
    hinge: V3,
    pub body: Shared,
    pub glass: Shared,
    pub leaf: [Shared; 2],
}
impl Door {
    /// Where the open door hangs on its car.
    pub fn at(&self) -> Xf {
        let k = smooth(0.0, 0.3, self.time) * (1.0 - smooth(0.55, 1.0, self.time));
        Xf::yaw(WIDE * k, self.hinge).then(Xf::at(-self.hinge))
    }
}
fn made(s: &Spec, body: &Mesh, glass: &Mesh) -> Option<([Mesh; 2], [Mesh; 2], V3)> {
    let o = outline(s)?;
    let ([mut shell, mut leaf], panes) = (cut(s, &o, body), cut(s, &o, glass));
    rim(s, &o, &mut leaf, PAINT);
    rim(s, &o, &mut shell, shade(cars::DARK, 1.2));
    let z = o.panel[0].x;
    Some(([shell, leaf], panes, v3(-flank(s, z, s.belt - 0.2), 0.0, z)))
}

impl Game {
    /// Swings the driver's door of a car open and lets it fall shut; false where there is none to swing.
    pub fn swing_door(&mut self, id: u32) -> bool {
        let Some(car) = self.cars.iter().find(|u| u.car.id == id).map(|u| &u.car) else { return false };
        let Some(m) = self.models.get(car.kind).filter(|m| m.hinged()) else { return false };
        let body = car.damage.as_ref().map_or(&m.cpu, |d| &d.0);
        let Some(([shell, leaf], [glass, pane], hinge)) = made(&m.spec, body, &m.panes) else { return false };
        let up = |m: &Mesh| Rc::new(m.upload());
        self.door = Some(Door { id, time: 0.0, hinge, body: up(&shell), glass: up(&glass), leaf: [up(&leaf), up(&pane)] });
        audio::play(Snd::Switch, car.xf().point(hinge + UP), 0.6);
        true
    }
    pub fn run_door(&mut self, dt: f32) {
        let Some(d) = &mut self.door else { return };
        let was = d.time;
        d.time += dt;
        let (id, now) = (d.id, d.time);
        if was < 0.96
            && now >= 0.96
            && let Some(u) = self.cars.iter().find(|u| u.car.id == id)
        {
            audio::play(Snd::CarDoor, u.car.pos + UP, 0.9);
        }
        if now > LONG {
            self.door = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(m: &Mesh) -> f32 {
        let at = |i: u32| m.verts.get(i as usize).map_or(V3::default(), place);
        m.tris.iter().flat_map(|(_, l)| l.as_chunks::<3>().0).map(|t| (at(t[1]) - at(t[0])).cross(at(t[2]) - at(t[0])).len() * 0.5).sum()
    }
    #[test]
    fn a_door_comes_out_whole() {
        for kind in [cars::HATCH, cars::VAN, cars::LIGHT, cars::HEAVY] {
            let (s, near, ..) = cars::shape(kind);
            let o = outline(&s).unwrap_or(Outline { panel: [V2::default(); 4], window: [V2::default(); 4] });
            let [body, door] = cut(&s, &o, &near.0);
            // Nothing is lost by the cut, and the door is about as big as its opening.
            assert!((area(&body) + area(&door) - area(&near.0)).abs() < 0.03, "{}", s.name);
            assert!((0.9..6.0).contains(&area(&door)), "{} {}", s.name, area(&door));
            assert!(door.verts.iter().all(|v| v.pos[0] < 0.0));
        }
        assert!(cars::SPECS.iter().filter(|s| !s.two()).all(|s| outline(s).is_some()));
    }
}
