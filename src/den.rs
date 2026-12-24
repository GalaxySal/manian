//! Selim's games room: the desk with the gaming computer and everything that glows around it.
use crate::cars::{CLASSIC, COUPE, HATCH, PICKUP, SUV};
use crate::game::Game;
use crate::interior::{Fit, soft};
use crate::math::*;
use crate::mesh::{Mesh, Shared, WHITE, rgb};
use crate::render::{Lamp, Object, Scene};
use crate::rig::{CELLS, KEYBOARD, MAT, MOUSE, RING, SCREEN, SHOWS_LIGHT, SHOWS_SCREEN, STRIP, TARGET};
use crate::tex;
use std::rc::Rc;

/// Height of the desk's top and its distance from the wall to the middle.
pub const TOP: f32 = 0.75;
pub const BACK: f32 = 0.32;
/// Half the size of the monitor's picture.
pub const HALF: V2 = v2(0.336, 0.21);
const X: V3 = V3 { x: 1.0, y: 0.0, z: 0.0 };
/// Die-cast cars on the wall shelf, with their paint.
const TOYS: [(usize, [f32; 3]); 5] = [(CLASSIC, [0.62, 0.1, 0.08]), (HATCH, [0.9, 0.62, 0.1]), (COUPE, [0.08, 0.16, 0.42]), (PICKUP, [0.16, 0.36, 0.26]), (SUV, [0.8, 0.8, 0.78])];

/// Everything in the desk's own frame: x to the right, y up, z towards the sitter, origin on its top.
pub struct Den {
    solid: Shared,
    screen: Shared,
    light: Shared,
}
/// The monitor's picture.
pub fn glass() -> Xf {
    Xf { t: v3(0.0, 0.345, -0.13), ..Xf::axis(X, -0.03) }
}
/// Light cell shown by something at `u` across the room.
fn cell(u: f32, row: usize) -> [f32; 2] {
    [u.clamp(0.01, 0.99), (SCREEN[1] as f32 + 2.0 + row.min(CELLS[1] - 1) as f32 * 4.0) / TARGET[1] as f32]
}
/// Glowing ring facing along `f`'s z.
fn ring(m: &mut Mesh, f: Xf, r: f32, thick: f32, u: f32, row: usize) {
    const N: usize = 28;
    let p = |k: usize, r: f32| {
        let (s, c) = (k as f32 / N as f32 * TAU).sin_cos();
        f.point(v3(c * r, s * r, 0.0))
    };
    for k in 0..N {
        let uv = [cell(u + 0.05 * (k as f32 / N as f32 * TAU).cos(), row); 4];
        m.quad(tex::FLAT, [p(k, r - thick), p(k, r), p(k + 1, r), p(k + 1, r - thick)], uv, WHITE);
    }
}
/// The ring on the monitor's back, each part with a cell of its own.
fn halo(m: &mut Mesh, f: Xf) {
    let n = CELLS[0];
    let p = |k: usize, r: f32| {
        let (s, c) = (k as f32 / n as f32 * TAU).sin_cos();
        // Counted as seen from the front, where left and right change places.
        f.point(v3(-c * r, s * r, 0.0))
    };
    for k in 0..n {
        m.quad(tex::FLAT, [p(k + 1, 0.128), p(k + 1, 0.143), p(k, 0.143), p(k, 0.128)], [cell((k as f32 + 0.5) / n as f32, RING); 4], WHITE);
    }
}
fn bar(m: &mut Mesh, f: Xf, from: f32, to: f32, half: f32, row: usize) {
    const N: usize = 40;
    let x = |k: usize| lerp(from, to, k as f32 / N as f32);
    for k in 0..N {
        let u = |k: usize| cell(k as f32 / N as f32, row);
        m.quad(tex::FLAT, [v3(x(k), -half, 0.0), v3(x(k + 1), -half, 0.0), v3(x(k + 1), half, 0.0), v3(x(k), half, 0.0)].map(|p| f.point(p)), [u(k), u(k + 1), u(k + 1), u(k)], WHITE);
    }
}

impl Den {
    pub fn new() -> Self {
        let (mut s, mut l) = (Mesh::default(), Mesh::default());
        let black = rgb(0.05, 0.053, 0.06, 0.4);
        let coal = rgb(0.09, 0.095, 0.105, 0.25);
        let steel = rgb(0.4, 0.42, 0.45, 0.75);
        let red = rgb(0.62, 0.06, 0.05, 0.4);
        // Desk: a thick top on two slanted steel frames.
        soft(&mut s, tex::WOOD, Xf::at(v3(0.0, -0.017, 0.06)), v3(0.92, 0.016, 0.38), 0.012, [66, 60, 58, 90]);
        for x in [-0.78f32, 0.78] {
            let foot = |z: f32, y: f32| v3(x, y, z);
            s.tube(tex::FLAT, &[(foot(-0.22, -0.735), 0.024), (foot(0.38, -0.735), 0.024)], 8, black, true);
            s.tube(tex::FLAT, &[(foot(0.32, -0.73), 0.024), (foot(-0.12, -0.05), 0.024)], 8, black, true);
            s.tube(tex::FLAT, &[(foot(-0.2, -0.045), 0.02), (foot(0.36, -0.045), 0.02)], 8, black, true);
        }
        s.tube(tex::FLAT, &[(v3(-0.78, -0.3, 0.05), 0.018), (v3(0.78, -0.3, 0.05), 0.018)], 8, black, true);
        bar(&mut l, Xf::at(v3(0.0, -0.017, 0.4415)), -0.88, 0.88, 0.0045, 3);
        monitor(&mut s, &mut l, black, steel);
        tower(&mut s, &mut l, black, steel);
        for x in [-0.5f32, 0.42] {
            let f = Xf::at(v3(x, 0.0, -0.13)).then(Xf::yaw(x * 0.9, V3::default()));
            soft(&mut s, tex::FLAT, Xf { t: f.point(v3(0.0, 0.105, 0.0)), ..f }, v3(0.055, 0.103, 0.075), 0.014, black);
            for (y, r) in [(0.075, 0.042), (0.163, 0.02)] {
                let o = |z: f32| f.point(v3(0.0, y, z));
                s.tube(tex::FLAT, &[(o(0.074), r), (o(0.079), r), (o(0.078), r * 0.8), (o(0.068), r * 0.3), (o(0.073), 0.0)], 22, rgb(0.2, 0.21, 0.23, 0.3), false);
            }
            ring(&mut l, Xf { t: f.point(v3(0.0, 0.075, 0.0768)), ..f }, 0.0475, 0.004, x * 0.5 + 0.5, 1);
        }
        // Microphone on an arm clamped to the edge.
        let arm = [v3(-0.8, 0.0, -0.2), v3(-0.8, 0.12, -0.2), v3(-0.72, 0.5, -0.08), v3(-0.4, 0.4, 0.16)];
        s.tube(tex::FLAT, &arm.map(|p| (p, 0.009)), 7, black, true);
        soft(&mut s, tex::METAL, Xf::at(v3(-0.8, 0.0, -0.2)), v3(0.03, 0.025, 0.035), 0.01, black);
        s.tube(tex::FLAT, &[(v3(-0.4, 0.31, 0.17), 0.0), (v3(-0.4, 0.315, 0.17), 0.026), (v3(-0.4, 0.43, 0.17), 0.026), (v3(-0.4, 0.47, 0.17), 0.021), (v3(-0.4, 0.485, 0.17), 0.0)], 18, coal, false);
        ring(&mut l, Xf { x: X, y: v3(0.0, 0.0, -1.0), z: UP, t: v3(-0.4, 0.4305, 0.17) }, 0.028, 0.006, 0.28, 2);
        // A mug of cold tea, a controller and a stack of game boxes.
        let mug = v3(-0.6, 0.0, 0.2);
        s.tube(tex::FLAT, &[(mug, 0.036), (mug + UP * 0.09, 0.04), (mug + UP * 0.088, 0.036), (mug + UP * 0.07, 0.036), (mug + UP * 0.07, 0.0)], 20, red, false);
        for x in [-0.045f32, 0.045] {
            soft(&mut s, tex::FLAT, Xf::at(v3(0.62 + x, 0.02, 0.28)).then(Xf::yaw(x * -8.0, V3::default())), v3(0.024, 0.018, 0.045), 0.0175, coal);
            s.tube(tex::FLAT, &[(v3(0.62 + x * 0.55, 0.036, 0.285), 0.005), (v3(0.62 + x * 0.55, 0.047, 0.285), 0.009), (v3(0.62 + x * 0.55, 0.049, 0.285), 0.0)], 10, black, false);
        }
        soft(&mut s, tex::FLAT, Xf::at(v3(0.62, 0.023, 0.262)), v3(0.05, 0.014, 0.026), 0.0135, coal);
        // Wall shelf for the model cars.
        soft(&mut s, tex::WOOD, Xf::at(v3(0.0, 0.88, -0.235)), v3(0.86, 0.012, 0.08), 0.006, [66, 60, 58, 90]);
        for x in [-0.6, 0.6] {
            s.tube(tex::FLAT, &[(v3(x, 0.8, -0.31), 0.007), (v3(x, 0.866, -0.31), 0.007), (v3(x, 0.866, -0.17), 0.006)], 6, black, true);
        }
        bar(&mut l, Xf { x: X, y: v3(0.0, 0.0, 1.0), z: -UP, t: v3(0.0, 0.8672, -0.3) }, -0.8, 0.8, 0.005, 0);
        // Light along the top of the wall and six-sided panels beside the shelf.
        soft(&mut s, tex::METAL, Xf::at(v3(0.0, 1.548, -0.306)), v3(1.7, 0.012, 0.014), 0.004, black);
        bar(&mut l, Xf::at(v3(0.0, 1.548, -0.291)), -1.69, 1.69, 0.008, 0);
        for (i, (a, b)) in [(0, 0), (1, 0), (0, 1), (1, 1), (2, 1), (1, 2), (0, -1)].into_iter().enumerate() {
            let c = v3(-1.66 + a as f32 * 0.232 + if b & 1 == 0 { 0.0 } else { 0.116 }, 0.72 + b as f32 * 0.201, -0.316);
            hexagon(&mut s, &mut l, c, 0.128, 0.08 + i as f32 * 0.13, i % 4, coal);
        }
        let mut screen = Mesh::default();
        let g = glass();
        let low = (SCREEN[1] as f32 - 0.6) / TARGET[1] as f32;
        screen.quad(
            tex::FLAT,
            [v3(-HALF.x, -HALF.y, 0.0), v3(HALF.x, -HALF.y, 0.0), v3(HALF.x, HALF.y, 0.0), v3(-HALF.x, HALF.y, 0.0)].map(|p| g.point(p)),
            [[0.0, low], [1.0, low], [1.0, 0.0], [0.0, 0.0]],
            WHITE,
        );
        let up = |m: &Mesh| Rc::new(m.upload());
        Self { solid: up(&s), screen: up(&screen), light: up(&l) }
    }
}
/// The maker's name in straight strokes: three gusts, then the letters, standing on `f`'s x axis and centred.
fn badge(m: &mut Mesh, f: Xf, h: f32, col: [u8; 4]) {
    const P: &[[f32; 2]] = &[[0.0, 0.0], [0.0, 1.0], [0.42, 1.0], [0.56, 0.86], [0.56, 0.6], [0.42, 0.46], [0.0, 0.46]];
    const O: &[[f32; 2]] = &[[0.16, 0.0], [0.0, 0.18], [0.0, 0.82], [0.16, 1.0], [0.46, 1.0], [0.62, 0.82], [0.62, 0.18], [0.46, 0.0], [0.16, 0.0]];
    const NAME: [&[&[[f32; 2]]]; 6] = [
        &[P],
        &[O],
        &[&[[0.0, 1.0], [0.3, 0.48], [0.6, 1.0]], &[[0.3, 0.48], [0.3, 0.0]]],
        &[P, &[[0.28, 0.46], [0.58, 0.0]]],
        &[&[[0.0, 0.0], [0.3, 1.0], [0.6, 0.0]], &[[0.11, 0.34], [0.49, 0.34]]],
        &[&[[0.0, 1.0], [0.58, 1.0], [0.0, 0.0], [0.58, 0.0]]],
    ];
    const STEP: f32 = 0.95;
    let wide = (NAME.len() as f32 + 1.3) * STEP;
    let mut stroke = |a: V2, b: V2, thick: f32, col: [u8; 4]| {
        let d = (b - a).norm();
        let n = v2(-d.y, d.x) * thick;
        let e = d * (thick * 0.6);
        let p = [a - n - e, b - n + e, b + n + e, a + n - e].map(|p| f.point(v3((p.x - wide * 0.5) * h, (p.y - 0.5) * h, 0.0)));
        m.quad(tex::FLAT, p, [[0.0; 2]; 4], col);
    };
    for k in 0..3 {
        let (y, long) = (0.88 - k as f32 * 0.38, 1.0 - k as f32 * 0.22);
        stroke(v2(0.0, y), v2(long, y), 0.1, if k == 0 { rgb(0.72, 0.16, 0.08, 0.4) } else { col });
    }
    for (i, letter) in NAME.into_iter().enumerate() {
        let x = (i as f32 + 1.5) * STEP;
        for s in letter.iter().flat_map(|l| l.windows(2)) {
            let [a, b] = [s.at(0), s.at(1)].map(|q| v2(x + q[0], q[1]));
            stroke(a, b, 0.065, col);
        }
    }
}
fn monitor(s: &mut Mesh, l: &mut Mesh, black: [u8; 4], steel: [u8; 4]) {
    let g = glass();
    soft(s, tex::FLAT, Xf { t: g.point(v3(0.0, -0.004, -0.0115)), ..g }, v3(HALF.x + 0.008, HALF.y + 0.012, 0.0105), 0.004, black);
    // A round housing on the back carries the ring of light and the maker's name.
    let back = |z: f32| g.point(v3(0.0, 0.0, z));
    s.tube(tex::FLAT, &[(back(-0.02), 0.158), (back(-0.046), 0.152), (back(-0.051), 0.146), (back(-0.052), 0.0)], 40, black, false);
    let behind = Xf { x: -g.x, z: -g.z, ..g };
    halo(l, Xf { t: back(-0.0525), ..behind });
    let pale = rgb(0.62, 0.64, 0.66, 0.5);
    badge(s, Xf { t: g.point(v3(0.0, 0.07, -0.0528)), ..behind }, 0.014, pale);
    badge(s, Xf { t: g.point(v3(0.0, -HALF.y - 0.0085, -0.0006)), ..g }, 0.0062, pale);
    s.boxed(tex::FLAT, Xf { t: g.point(v3(0.0, 0.0, -0.0009)), ..g }, v3(HALF.x + 0.001, HALF.y + 0.001, 0.0003), 1.0, rgb(0.015, 0.015, 0.02, 0.85));
    s.tube(tex::FLAT, &[(v3(0.0, 0.01, -0.2), 0.024), (v3(0.0, 0.34, -0.19), 0.022)], 14, steel, true);
    s.tube(tex::FLAT, &[(v3(0.0, 0.34, -0.19), 0.02), (v3(0.0, 0.34, -0.155), 0.02)], 12, steel, true);
    for x in [-1.0f32, 1.0] {
        s.tube(tex::FLAT, &[(v3(0.0, 0.01, -0.21), 0.012), (v3(x * 0.2, 0.007, -0.03), 0.007)], 8, steel, true);
    }
}
/// The computer itself: open at the side that faces the sitter, so its parts show.
fn tower(s: &mut Mesh, l: &mut Mesh, black: [u8; 4], steel: [u8; 4]) {
    let (c, h) = (v3(0.735, 0.232, -0.06), v3(0.107, 0.222, 0.215));
    let mut plate = |p: V3, half: V3, col: [u8; 4]| soft(s, tex::FLAT, Xf::at(c + p), half, 0.003, col);
    plate(v3(h.x, 0.0, 0.0), v3(0.004, h.y, h.z), black);
    plate(v3(0.0, h.y, 0.0), v3(h.x, 0.005, h.z), black);
    plate(v3(0.0, -h.y, 0.0), v3(h.x, 0.007, h.z), black);
    plate(v3(0.0, 0.0, -h.z), v3(h.x, h.y, 0.004), black);
    plate(v3(0.0, 0.0, h.z), v3(h.x, h.y, 0.005), black);
    for y in [-h.y, h.y] {
        plate(v3(-h.x, y, 0.0), v3(0.005, 0.007, h.z), black);
    }
    for z in [-h.z, h.z] {
        plate(v3(-h.x, 0.0, z), v3(0.005, h.y, 0.007), black);
    }
    // Power supply under its cover, mainboard, heat sink, memory and the graphics card.
    plate(v3(0.0, -0.165, 0.0), v3(0.1, 0.05, 0.205), rgb(0.07, 0.072, 0.08, 0.35));
    plate(v3(0.098, 0.05, -0.05), v3(0.003, 0.148, 0.125), rgb(0.05, 0.075, 0.07, 0.4));
    plate(v3(0.052, 0.1, -0.06), v3(0.04, 0.052, 0.048), steel);
    plate(v3(0.02, -0.03, -0.045), v3(0.066, 0.02, 0.135), rgb(0.12, 0.125, 0.135, 0.5));
    plate(v3(0.02, -0.052, -0.045), v3(0.06, 0.003, 0.13), steel);
    for k in 0..4 {
        let z = 0.004 + k as f32 * 0.013;
        plate(v3(0.075, 0.1, z), v3(0.02, 0.06, 0.003), rgb(0.1, 0.1, 0.11, 0.4));
        let f = Xf { x: UP, y: v3(0.0, 0.0, 1.0), z: -X, t: c + v3(0.0535, 0.1, z) }.then(Xf::at(V3::default()));
        bar(l, Xf { x: UP, y: v3(0.0, 0.0, -1.0), ..f }, -0.058, 0.058, 0.003, k);
    }
    for (a, b) in [((0.09, 0.02, 0.09), (0.02, -0.12, 0.13)), ((0.09, 0.0, 0.08), (0.0, -0.12, 0.1))] {
        let (a, b) = (c + v3(a.0, a.1, a.2), c + v3(b.0, b.1, b.2));
        s.tube(tex::FLAT, &[(a, 0.006), (a - X * 0.05, 0.006), (b + UP * 0.05, 0.006), (b, 0.006)], 6, black, true);
    }
    // Cooler and card fans face the open side, the intake fans the room.
    let side = |p: V3| Xf { x: v3(0.0, 0.0, 1.0), y: UP, z: -X, t: c + p };
    let ahead = |p: V3| Xf::at(c + p);
    let mut fan = |f: Xf, r: f32, u: f32, row: usize| {
        for k in 0..9 {
            let a = k as f32 / 9.0 * TAU;
            let e = |a: f32, r: f32, z: f32| f.point(v3(a.cos() * r, a.sin() * r, z));
            s.quad(tex::FLAT, [e(a, r * 0.28, 0.001), e(a + 0.2, r * 0.84, 0.003), e(a + 0.62, r * 0.84, 0.001), e(a + 0.5, r * 0.28, 0.001)], [[0.0; 2]; 4], rgb(0.2, 0.21, 0.23, 0.5));
        }
        s.tube(tex::FLAT, &[(f.point(v3(0.0, 0.0, 0.0)), r * 0.3), (f.point(v3(0.0, 0.0, 0.005)), r * 0.28), (f.point(v3(0.0, 0.0, 0.006)), 0.0)], 14, rgb(0.08, 0.08, 0.09, 0.5), false);
        ring(l, f, r, r * 0.12, u, row);
    };
    fan(side(v3(0.011, 0.1, -0.06)), 0.046, 0.7, 1);
    for k in 0..3 {
        fan(ahead(v3(0.0, -0.14 + k as f32 * 0.14, h.z + 0.0062)), 0.064, 0.62 + k as f32 * 0.12, k);
    }
    bar(l, Xf { t: c + v3(-0.0465, -0.03, -0.045), ..side(V3::default()) }, -0.12, 0.12, 0.004, 2);
}
fn hexagon(s: &mut Mesh, l: &mut Mesh, c: V3, r: f32, u: f32, row: usize, col: [u8; 4]) {
    let p = |k: usize, r: f32, z: f32| {
        let (sn, cs) = ((k as f32 + 0.5) / 6.0 * TAU).sin_cos();
        c + v3(cs * r, sn * r, z)
    };
    for k in 0..6 {
        s.quad(tex::FLAT, [p(k, r, 0.0), p(k + 1, r, 0.0), p(k + 1, r, 0.022), p(k, r, 0.022)], [[0.0; 2]; 4], col);
        l.quad(tex::FLAT, [c + v3(0.0, 0.0, 0.022), p(k, r, 0.022), p(k + 1, r, 0.022), c + v3(0.0, 0.0, 0.022)], [cell(u, row); 4], WHITE);
    }
}

impl Game {
    /// Whether the player is at the gaming computer rather than the laptop.
    pub fn at_tower(&self) -> bool {
        self.rig.tower && self.fixture_frame(Fit::Tower).is_some()
    }
    /// Lit gear within reach: what was bought for the laptop, or what stands on the big desk.
    pub fn has_gear(&self, k: usize) -> bool {
        self.rig.owned.at(k) || self.at_tower() && k != crate::rig::HEADSET
    }
    pub fn draw_den(&self, s: &mut Scene) {
        let Some(f) = self.fixture_frame(Fit::Tower) else { return };
        let mut push = |mesh: &Shared, xf: Xf, tint: [f32; 4], emissive: f32| s.indoor.push(Object { mesh: mesh.clone(), xf, tint, shadow: false, emissive });
        let plain = [1.0; 4];
        push(&self.den.solid, f, plain, 0.0);
        if self.rig.tower {
            push(&self.den.screen, f, plain, SHOWS_SCREEN);
        }
        push(&self.den.light, f, plain, SHOWS_LIGHT);
        for k in [KEYBOARD, MOUSE, MAT, STRIP] {
            if let (Some(m), Some(l)) = (self.kit.solid.get(k), self.kit.light.get(k)) {
                if m.count > 0 {
                    push(m, f, plain, 0.0);
                }
                push(l, f, plain, SHOWS_LIGHT);
            }
        }
        for (i, (kind, c)) in TOYS.into_iter().enumerate() {
            let Some(m) = self.models.get(kind) else { continue };
            let k = 1.0 / 18.0;
            let at = f.then(Xf::yaw(PI * 0.5 + 0.28, v3((i as f32 - 2.0) * 0.33, 0.892, -0.235))).scaled(v3(k, k, k));
            let tint = [c[0], c[1], c[2], 0.9];
            push(&m.body[1], at, tint, 0.0);
            let still = crate::phys::Car { kind, ..Default::default() };
            m.wheels(&still, at, true, &mut |mesh, xf| push(mesh, xf, tint, 0.0));
        }
        if self.rig.lit {
            let c = self.rig.wash();
            s.lamps.insert(0, Lamp { pos: f.point(v3(0.0, 0.62, 0.3)), color: c * 1.1, range: 4.2, spot: None });
            // Two lights behind the monitor, so a rainbow keeps its two ends apart on the wall.
            for (x, c) in [-0.17f32, 0.17].into_iter().zip(self.rig.back()) {
                s.lamps.insert(0, Lamp { pos: f.point(v3(x, 0.35, -0.22)), color: c * 3.4, range: 0.95, spot: None });
            }
            s.lamps.insert(1, Lamp { pos: f.point(v3(0.0, 1.45, 0.9)), color: c * 0.95, range: 6.0, spot: None });
        }
    }
}
