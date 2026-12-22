//! The flag of Manian: a teal band by the pole, a cream field and an oxide star with eight points.
use crate::city::Building;
use crate::game::Game;
use crate::math::*;
use crate::mesh::{Mesh, Shared, rgb};
use crate::render::{Object, Scene};
use crate::tex;
use crate::world::{Kind, World, ni};
use std::rc::Rc;

const FRAMES: usize = 16;
const HEIGHT: f32 = 8.4;
const TEAL: [u8; 4] = [38, 104, 108, 20];
const CREAM: [u8; 4] = [236, 226, 200, 20];
const OXIDE: [u8; 4] = [178, 70, 42, 20];

/// Cloth hung by its edge at the origin of `f`, flying along x; `sag` lets the free end drop.
pub fn cloth(m: &mut Mesh, f: Xf, size: V2, phase: f32, sag: f32) {
    let spot = |u: f32, v: f32| {
        let wave = 0.13 * size.x.min(1.6) * u.powf(0.8) * (1.0 - sag * 0.6);
        let x = u * size.x * (1.0 - 0.55 * sag);
        v3(x, -v * size.y - sag * u * size.x * 0.75, wave * (u * 7.4 - phase + v * 0.7).sin())
    };
    let out = |u: f32, v: f32| (spot(u + 0.01, v) - spot(u - 0.01, v)).cross(spot(u, v - 0.01) - spot(u, v + 0.01)).norm();
    let mut fan = |list: &[(f32, f32)], faces: &[[u32; 3]], col: [u8; 4], lift: f32| {
        for side in [1.0, -1.0] {
            let ids: Vec<u32> = list
                .iter()
                .map(|(u, v)| {
                    let n = out(*u, *v) * side;
                    m.vert(f.point(spot(*u, *v) + n * lift), f.dir(n), [*u * 2.0, *v * 2.0], col, 1.0)
                })
                .collect();
            for t in faces {
                let [a, b, c] = t.map(|i| ids.get(i as usize).copied().unwrap_or(0));
                m.tri(tex::FABRIC, if side > 0.0 { [a, b, c] } else { [a, c, b] });
            }
        }
    };
    const NY: usize = 4;
    for (from, to, col) in [(0, 4, TEAL), (4, 12, CREAM)] {
        let list: Vec<(f32, f32)> = (from..=to).flat_map(|i| (0..=NY).map(move |k| (i as f32 / 12.0, k as f32 / NY as f32))).collect();
        let row = NY as u32 + 1;
        let faces: Vec<[u32; 3]> = (0..(to - from) as u32)
            .flat_map(|i| {
                (0..NY as u32).flat_map(move |k| {
                    let a = i * row + k;
                    [[a, a + 1, a + row + 1], [a, a + row + 1, a + row]]
                })
            })
            .collect();
        fan(&list, &faces, col, 0.0);
    }
    let r = 0.31;
    let star: Vec<(f32, f32)> = [(2.0 / 3.0, 0.5)]
        .into_iter()
        .chain((0..16).map(|i| {
            let (s, c) = (i as f32 / 16.0 * TAU).sin_cos();
            let d = if i % 2 == 0 { r } else { r * 0.48 };
            (2.0 / 3.0 + c * d * size.y / size.x, 0.5 - s * d)
        }))
        .collect();
    let faces: Vec<[u32; 3]> = (0..16).map(|i| [0, 1 + i, 1 + (i + 1) % 16]).collect();
    fan(&star, &faces, OXIDE, 0.007);
}
/// A short pole slanting out over a door, the cloth hanging from it.
pub fn over_door(m: &mut Mesh, f: Xf) {
    let steel = rgb(0.86, 0.84, 0.78, 0.6);
    let tip = v3(0.0, 1.0, 0.85);
    m.tube(tex::FLAT, &[(f.t, 0.022), (f.point(tip), 0.018), (f.point(tip * 1.03), 0.0)], 8, steel, false);
    // The hoist runs down the slanting pole and the cloth falls away from it.
    let y = f.dir(tip.norm());
    let x = (y * y.y - UP).norm();
    cloth(m, Xf { x, y, z: x.cross(y), t: f.point(tip * 0.96) }, v2(1.15, 0.78), 0.8, 0.0);
}
/// A pole on a foot for indoors, its flag at rest.
pub fn stand(m: &mut Mesh, at: V3, away: f32) {
    let brass = [196, 158, 78, 220];
    m.tube(tex::FLAT, &[(at, 0.16), (at + UP * 0.04, 0.15), (at + UP * 0.06, 0.02), (at + UP * 2.05, 0.016), (at + UP * 2.1, 0.03), (at + UP * 2.16, 0.0)], 14, brass, false);
    cloth(m, Xf::yaw(away, at + UP * 2.0), v2(1.05, 0.72), 0.4, 0.82);
}

/// Feet of the tall poles: before every headman's office, in the castles and by the prison gate.
pub fn poles(w: &World, offices: &[Building]) -> Vec<V3> {
    let ground = |p: V2| p.at(w.height(p));
    let mut out: Vec<V3> = offices.iter().map(|b| ground(b.frame().point(v3(b.door() + 2.1, 0.0, 1.7)).xz())).collect();
    for p in &w.places {
        let c = w.node(ni(p.node.0, p.node.1));
        match p.kind {
            Kind::Castle => out.push(ground(c + w.away(ni(p.node.0, p.node.1)) * 40.0)),
            Kind::Prison => out.push(ground(c + v2(14.0, -crate::world::CELL * 0.25 - 7.0))),
            _ => {}
        }
    }
    out
}

pub struct Flags {
    pole: Shared,
    frames: Vec<Shared>,
}
impl Flags {
    pub fn new() -> Self {
        let frames = (0..FRAMES)
            .map(|k| {
                let mut m = Mesh::default();
                cloth(&mut m, Xf::ID, v2(2.4, 1.6), k as f32 / FRAMES as f32 * TAU, 0.0);
                Rc::new(m.upload())
            })
            .collect();
        let mut m = Mesh::default();
        let at = |y: f32, r: f32| (UP * y, r);
        m.tube(tex::STONE, &[at(-0.6, 0.34), at(0.22, 0.32), at(0.26, 0.28), at(0.26, 0.0)], 12, rgb(0.8, 0.78, 0.72, 0.1), false);
        m.tube(tex::FLAT, &[at(0.2, 0.055), at(HEIGHT, 0.034), at(HEIGHT, 0.07), at(HEIGHT + 0.07, 0.08), at(HEIGHT + 0.15, 0.0)], 12, rgb(0.86, 0.87, 0.88, 0.7), false);
        Self { pole: Rc::new(m.upload()), frames }
    }
}
impl Game {
    pub fn draw_flags(&self, s: &mut Scene) {
        let eye = self.cam.t;
        for (i, p) in self.world.flags.iter().enumerate().filter(|(_, p)| (**p - eye).xz().len() < 320.0) {
            let mut put = |mesh: &Shared, xf: Xf| s.objects.push(Object { mesh: mesh.clone(), xf, tint: [1.0; 4], shadow: true, emissive: 0.0 });
            put(&self.flags.pole, Xf::at(*p));
            let t = self.age + i as f32 * 0.37;
            // One wind for the whole country, wandering a little.
            let yaw = 0.6 + (self.age * 0.07).sin() * 0.5 + (t * 0.9).sin() * 0.08;
            if let Some(mesh) = self.flags.frames.get((t * 15.0) as usize % FRAMES) {
                put(mesh, Xf::yaw(yaw, *p + UP * (HEIGHT - 0.12)));
            }
        }
    }
}
