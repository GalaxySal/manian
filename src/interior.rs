use crate::city::{Building, Use};
use crate::drapes::{Drape, Kind};
use crate::flats::{self, Setup, Unit};
use crate::math::*;
use crate::mesh::{Mesh, Shared, WHITE, rgb, shade};
use crate::render::{Lamp, Object};
use crate::sleep::LINEN;
use crate::stairs::{self, HALL, Span, Storey, Way, Well};
use crate::tex;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fit {
    Exit,
    Up,
    Down,
    Lift,
    Light,
    Tv,
    Tap,
    Shower,
    Stove,
    Fridge,
    Bed,
    /// Wall socket with a phone lead.
    Charger,
    /// A socket away from home, for a charger out of the bag.
    Socket,
    Wardrobe,
    Toilet,
    Counter,
    Radio,
    Laptop,
    /// The gaming computer in Selim's games room.
    Tower,
    Barber,
    Modem,
    Tea,
    Coffee,
    Seat,
    Cooler,
    Fan,
    Washer,
    Dryer,
    Boiler,
    Fuse,
    Meter,
    /// Beside the door of a flat, and all the bells of a block by the street door.
    Doorbell,
    Names,
    /// Where one stands to shoot at the gun shop; `lamp` is the middle of the target.
    Lane,
}
#[derive(Clone)]
pub struct Fixture {
    pub kind: Fit,
    pub pos: V3,
    pub yaw: f32,
    pub on: bool,
    pub lamp: V3,
    amount: f32,
}
pub struct Door {
    hinge: V3,
    yaw: f32,
    width: f32,
    open: f32,
    /// Locked for whoever has no business there, and opened from within all the same.
    pub shut: bool,
    pub ajar: bool,
}
impl Door {
    /// Middle of the doorway, in the frame of the building.
    pub fn mid(&self) -> V3 {
        self.hinge + v3(self.yaw.cos(), 0.0, self.yaw.sin()) * (self.width * 0.5)
    }
    /// Where the leaf stands when it is so far open.
    pub fn at(&self, open: f32) -> Xf {
        Xf::yaw(self.yaw + open * 1.5, self.hinge).scaled(v3(self.width, 1.0, 1.0))
    }
}
impl Fixture {
    /// Direction out into the room, in the frame of the building.
    pub fn out(&self) -> V3 {
        let d = heading(self.yaw);
        if matches!(self.kind, Fit::Cooler | Fit::Fan | Fit::Washer | Fit::Dryer | Fit::Boiler) { -d } else { d }
    }
}
pub struct Interior {
    pub building: Building,
    pub floor: u32,
    pub frame: Xf,
    pub size: V3,
    pub lo: V2,
    pub fixtures: Vec<Fixture>,
    pub keeper: Option<(V3, f32)>,
    pub entry: V3,
    pub landing: V3,
    /// Tops of the low tables, for putting things down.
    pub tables: Vec<V3>,
    /// Places at desks with the way they face; true for somebody on their feet.
    pub desks: Vec<(V3, f32, bool)>,
    /// Where people stand in an office and the way they face: two places at the whiteboard, then one at the coffee machine.
    pub spots: Vec<(V3, f32)>,
    /// Where a hallway parts the floor in two, if one does.
    pub hall: Option<(f32, f32)>,
    /// Ring, mat and bags of a sports club.
    pub gym: Option<crate::club::Gym>,
    /// Stairs and lift to the other floors.
    pub way: Option<Way>,
    /// Dials on the walls, and the short and the long hand they share.
    pub clocks: Vec<Xf>,
    pub drapes: Vec<Drape>,
    /// Where he stood a moment ago, to tell passing a curtain from standing by it.
    pub stood: Option<V3>,
    hands: [Shared; 2],
    solid: Vec<[f32; 4]>,
    pub doors: Vec<Door>,
    /// Flats on this floor, the one he may walk into, and how many fixtures belong to the hall.
    pub units: Vec<Unit>,
    pub unit: Option<usize>,
    pub common: usize,
    /// The home he is in: the building itself for a house, or a flat of a block.
    pub home: u32,
    mesh: Shared,
    leaf: Shared,
    screen: Shared,
    bulb: Shared,
    fridge: Shared,
    flame: Shared,
    /// Fan blades, the clothes in a drum, and the louvre of an air conditioner.
    moving: [Shared; 3],
}

pub struct Plan {
    pub m: Mesh,
    pub solid: Vec<[f32; 4]>,
    /// Banisters: in the way of feet, not of the eye.
    pub rails: Vec<[f32; 4]>,
    pub fix: Vec<Fixture>,
    /// Fixtures that count after all others, so that saved switches keep their places.
    late: Vec<Fixture>,
    /// Added after those, for the same reason.
    last: Vec<Fixture>,
    pub doors: Vec<Door>,
    tables: Vec<V3>,
    desks: Vec<(V3, f32, bool)>,
    spots: Vec<(V3, f32)>,
    hall: Option<(f32, f32)>,
    gym: Option<crate::club::Gym>,
    clocks: Vec<Xf>,
    drapes: Vec<Drape>,
    pub h: f32,
    pub r: Rng,
}
pub type Hole = (f32, f32, f32, f32);
#[derive(Clone, Copy)]
pub struct Rect {
    pub x0: f32,
    pub z0: f32,
    pub x1: f32,
    pub z1: f32,
}
impl Rect {
    fn mid(self) -> V2 {
        v2((self.x0 + self.x1) * 0.5, (self.z0 + self.z1) * 0.5)
    }
    fn w(self) -> f32 {
        self.x1 - self.x0
    }
    pub fn d(self) -> f32 {
        self.z1 - self.z0
    }
}

/// Paint of the games room.
const DUSK: [u8; 4] = [72, 76, 92, 20];
const OAK: [u8; 4] = [168, 126, 84, 90];
pub const WALNUT: [u8; 4] = [98, 66, 44, 100];
pub const CREAM: [u8; 4] = [232, 226, 212, 30];
pub const STEEL: [u8; 4] = [178, 180, 184, 210];
pub const BLACK: [u8; 4] = [24, 24, 26, 160];
const PORCELAIN: [u8; 4] = [240, 240, 236, 220];

/// Box with rounded edges.
pub fn soft(m: &mut Mesh, mat: usize, xf: Xf, half: V3, r: f32, col: [u8; 4]) {
    let n = 4;
    let core = v3((half.x - r).max(0.0), (half.y - r).max(0.0), (half.z - r).max(0.0));
    for (a, b, c) in [(xf.x, xf.y, xf.z), (-xf.x, xf.y, -xf.z), (-xf.z, xf.y, xf.x), (xf.z, xf.y, -xf.x), (xf.x, -xf.z, xf.y), (xf.x, xf.z, -xf.y)] {
        let base = m.verts.len() as u32;
        for j in 0..=n {
            for i in 0..=n {
                let k = |i: i32| [-1.0, -0.72, 0.0, 0.72, 1.0].at(i as usize);
                let d = a * k(i) + b * k(j) + c;
                let l = xf.inv_dir(d);
                let p = v3(l.x * half.x, l.y * half.y, l.z * half.z);
                let q = v3(p.x.clamp(-core.x, core.x), p.y.clamp(-core.y, core.y), p.z.clamp(-core.z, core.z));
                let e = (p - q).norm();
                let e = if (p - q).len2() < 1e-9 { l.norm() } else { e };
                let s = q + e * r;
                let flat = xf.dir(s);
                m.vert(xf.t + flat, xf.dir(e), [flat.dot(a) + flat.dot(c) * 0.3, flat.dot(b)], col, 0.92);
            }
        }
        let w = n as u32 + 1;
        for j in 0..n as u32 {
            for i in 0..n as u32 {
                let o = base + j * w + i;
                m.tri(mat, [o, o + 1, o + w + 1]);
                m.tri(mat, [o, o + w + 1, o + w]);
            }
        }
    }
}

impl Plan {
    pub fn new(h: f32, seed: u32) -> Self {
        Self {
            m: Mesh::default(),
            solid: Vec::new(),
            rails: Vec::new(),
            fix: Vec::new(),
            late: Vec::new(),
            last: Vec::new(),
            doors: Vec::new(),
            tables: Vec::new(),
            desks: Vec::new(),
            spots: Vec::new(),
            hall: None,
            gym: None,
            clocks: Vec::new(),
            drapes: Vec::new(),
            h,
            r: Rng::new(seed),
        }
    }
    /// One-sided wall from a to b, visible from its left-hand front, with rectangular holes.
    pub fn wall(&mut self, a: V2, b: V2, mat: usize, col: [u8; 4], holes: &[Hole]) {
        let dir = (b - a).norm();
        let len = (b - a).len();
        let h = self.h;
        let mut cuts: Vec<f32> = vec![0.0, len];
        for q in holes {
            cuts.extend([q.0.clamp(0.0, len), q.1.clamp(0.0, len)]);
        }
        cuts.sort_by(f32::total_cmp);
        let mut put = |x0: f32, x1: f32, y0: f32, y1: f32| {
            if x1 - x0 > 0.005 && y1 - y0 > 0.005 {
                let p = |x: f32, y: f32| (a + dir * x).at(y);
                let ao = |y: f32| 0.72 + 0.28 * smooth(0.0, 0.5, y) - 0.12 * smooth(h - 0.4, h, y);
                self.m.quad_ao(
                    mat,
                    [p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1)],
                    [[x0 / 3.0, -y0 / 3.0], [x1 / 3.0, -y0 / 3.0], [x1 / 3.0, -y1 / 3.0], [x0 / 3.0, -y1 / 3.0]],
                    col,
                    [ao(y0), ao(y0), ao(y1), ao(y1)],
                );
            }
        };
        for w in cuts.windows(2) {
            let (x0, x1) = (w.at(0), w.at(1));
            let mid = (x0 + x1) * 0.5;
            match holes.iter().find(|q| mid > q.0 && mid < q.1) {
                Some(q) => {
                    put(x0, x1, 0.0, q.2);
                    put(x0, x1, q.3, h);
                }
                None => put(x0, x1, 0.0, h),
            }
        }
        let _n = dir.perp() * -1.0;
        for (x0, x1) in cuts.windows(2).map(|w| (w.at(0), w.at(1))) {
            let mid = (x0 + x1) * 0.5;
            if x1 - x0 > 0.05 && !holes.iter().any(|q| mid > q.0 && mid < q.1 && q.2 < 0.1) {
                let c = a + dir * mid;
                let xf = Xf { x: dir.at(0.0), y: UP, z: dir.at(0.0).cross(UP), t: c.at(0.05) };
                self.m.boxed(tex::FLAT, xf, v3((x1 - x0) * 0.5, 0.05, 0.012), 1.0, CREAM);
            }
        }
    }
    /// Interior partition with thickness; doorway spans are measured from `a`.
    pub fn partition(&mut self, a: V2, b: V2, cols: [[u8; 4]; 2], gaps: &[(f32, f32)], door: bool) {
        let dir = (b - a).norm();
        let len = (b - a).len();
        let n = dir.perp() * 0.06;
        let top = 2.12;
        let holes: Vec<Hole> = gaps.iter().map(|g| (g.0, g.1, 0.0, top)).collect();
        let back: Vec<Hole> = gaps.iter().map(|g| (len - g.1, len - g.0, 0.0, top)).collect();
        self.wall(a + n, b + n, tex::PLASTER, cols[0], &back.iter().map(|q| (len - q.1, len - q.0, q.2, q.3)).collect::<Vec<_>>());
        self.wall(b - n, a - n, tex::PLASTER, cols[1], &back);
        let mut x = 0.0;
        for g in &holes {
            self.block(a + dir * x, a + dir * g.0, 0.07);
            x = g.1;
            for s in [g.0, g.1] {
                let c = a + dir * s;
                self.m.boxed(tex::WOOD, Xf { x: dir.at(0.0), y: UP, z: dir.at(0.0).cross(UP), t: c.at(top * 0.5) }, v3(0.035, top * 0.5, 0.102), 1.5, CREAM);
            }
            self.m.boxed(tex::WOOD, Xf { x: dir.at(0.0), y: UP, z: dir.at(0.0).cross(UP), t: (a + dir * ((g.0 + g.1) * 0.5)).at(top + 0.02) }, v3((g.1 - g.0) * 0.5 + 0.035, 0.035, 0.102), 1.5, CREAM);
            if door {
                self.doors.push(Door { hinge: (a + dir * (g.0 + 0.04)).at(0.0), yaw: -(-dir.y).atan2(dir.x), width: g.1 - g.0 - 0.08, open: 0.0, shut: false, ajar: false });
            }
        }
        self.block(a + dir * x, b, 0.07);
    }
    pub fn block(&mut self, a: V2, b: V2, r: f32) {
        if (b - a).len() > 0.02 {
            self.solid.push([a.x.min(b.x) - r, a.y.min(b.y) - r, a.x.max(b.x) + r, a.y.max(b.y) + r]);
        }
    }
    pub fn pave(&mut self, q: Rect, mat: usize, scale: f32, col: [u8; 4]) {
        let p = |x: f32, z: f32| v3(x, 0.0, z);
        let uv = |x: f32, z: f32| [x / scale, z / scale];
        self.m.quad_ao(mat, [p(q.x0, q.z1), p(q.x1, q.z1), p(q.x1, q.z0), p(q.x0, q.z0)], [uv(q.x0, q.z1), uv(q.x1, q.z1), uv(q.x1, q.z0), uv(q.x0, q.z0)], col, [0.85; 4]);
    }
    pub fn roof(&mut self, q: Rect) {
        let p = |x: f32, z: f32| v3(x, self.h, z);
        let uv = |x: f32, z: f32| [x, z];
        self.m.quad_ao(tex::PLASTER, [p(q.x0, q.z0), p(q.x1, q.z0), p(q.x1, q.z1), p(q.x0, q.z1)], [uv(q.x0, q.z0), uv(q.x1, q.z0), uv(q.x1, q.z1), uv(q.x0, q.z1)], [240, 238, 232, 20], [0.8; 4]);
    }
    /// Ceiling lamp at `c` and its switch at `side`, on a wall along x or along z.
    pub fn lamp(&mut self, c: V2, side: V2, along: bool) {
        let h = self.h;
        self.fix.push(Fixture { kind: Fit::Light, pos: side.at(1.2), yaw: 0.0, on: true, lamp: c.at(h - 0.32), amount: 1.0 });
        self.m.tube(tex::FLAT, &[(c.at(h), 0.05), (c.at(h - 0.03), 0.05), (c.at(h - 0.035), 0.008), (c.at(h - 0.22), 0.008)], 8, STEEL, false);
        self.m.tube(tex::FABRIC, &[(c.at(h - 0.2), 0.05), (c.at(h - 0.24), 0.12), (c.at(h - 0.38), 0.19)], 14, [226, 206, 172, 20], false);
        self.m.tube(tex::FABRIC, &[(c.at(h - 0.38), 0.185), (c.at(h - 0.24), 0.115), (c.at(h - 0.2), 0.045)], 14, [250, 232, 200, 20], false);
        self.m.boxed(tex::FLAT, Xf::at(side.at(1.2)), if along { v3(0.045, 0.045, 0.008) } else { v3(0.008, 0.045, 0.045) }, 1.0, PORCELAIN);
    }
    pub fn floor(&mut self, q: Rect, mat: usize, scale: f32, col: [u8; 4]) {
        self.pave(q, mat, scale, col);
        self.roof(q);
        self.lamp(q.mid(), v2(q.x0 + 0.075, q.mid().y), false);
    }
    pub fn add(&mut self, kind: Fit, pos: V3, yaw: f32) {
        self.fix.push(Fixture { kind, pos, yaw, on: false, lamp: V3::default(), amount: 0.0 });
    }
    /// Local frame for a piece whose back touches a wall; z points into the room.
    pub fn piece(&mut self, at: V2, face: V2, half: V2) -> Xf {
        let z = face.norm();
        let x = v2(z.y, -z.x);
        let (hx, hz) = ((x.x * half.x).abs() + (z.x * half.y).abs(), (x.y * half.x).abs() + (z.y * half.y).abs());
        let c = at + z * half.y;
        self.solid.push([c.x - hx, c.y - hz, c.x + hx, c.y + hz]);
        Xf { x: x.at(0.0), y: UP, z: z.at(0.0), t: at.at(0.0) }
    }
    pub fn part(&mut self, f: Xf, mat: usize, c: V3, half: V3, r: f32, col: [u8; 4]) {
        soft(&mut self.m, mat, Xf { t: f.point(c), ..f }, half, r, col);
    }
    fn leg(&mut self, f: Xf, c: V3, h: f32, r: f32, col: [u8; 4]) {
        let p = f.point(c);
        self.m.tube(tex::WOOD, &[(p, r * 0.7), (p + UP * h, r)], 6, col, false);
    }

    fn sofa(&mut self, at: V2, face: V2, w: f32) {
        let col = self.r.pick(&[[96, 104, 92, 20], [128, 88, 66, 20], [92, 100, 118, 20], [150, 138, 118, 20], [104, 54, 48, 20]]);
        let f = self.piece(at, face, v2(w * 0.5, 0.45));
        let h = w * 0.5;
        self.part(f, tex::FABRIC, v3(0.0, 0.24, 0.46), v3(h, 0.12, 0.42), 0.05, shade(col, 0.85));
        self.part(f, tex::FABRIC, v3(0.0, 0.56, 0.14), v3(h, 0.3, 0.12), 0.09, col);
        for s in [-1.0, 1.0] {
            self.part(f, tex::FABRIC, v3(s * (h - 0.09), 0.42, 0.46), v3(0.1, 0.22, 0.43), 0.08, col);
            self.part(f, tex::FABRIC, v3(s * (h - 0.2) * 0.5, 0.42, 0.52), v3((h - 0.2) * 0.5 - 0.01, 0.09, 0.34), 0.07, shade(col, 1.1));
            self.part(Xf { t: f.point(v3(s * (h - 0.42), 0.62, 0.34)), ..f.then(Xf::axis(v3(1.0, 0.0, 0.0), -0.35)) }, tex::FABRIC, V3::default(), v3(0.2, 0.19, 0.07), 0.065, [196, 160, 96, 20]);
            for z in [0.12, 0.8] {
                self.leg(f, v3(s * (h - 0.12), 0.0, z), 0.13, 0.025, WALNUT);
            }
        }
        self.add(Fit::Seat, f.point(v3(h * 0.42, 0.5, 0.48)), yaw_of(face.at(0.0)));
    }
    fn table(&mut self, c: V2, r: V2, h: f32, chairs: bool) {
        if h < 0.6 {
            self.tables.push(c.at(h));
        }
        let f = self.piece(c - v2(0.0, r.y), v2(0.0, 1.0), r);
        let col = self.r.pick(&[OAK, WALNUT]);
        self.part(f, tex::WOOD, v3(0.0, h, r.y), v3(r.x, 0.022, r.y), 0.02, col);
        for (a, b) in [(-1.0, 0.0), (1.0, 0.0), (-1.0, 1.0), (1.0, 1.0)] {
            self.leg(f, v3(a * (r.x - 0.07), 0.0, 0.07 + b * (r.y * 2.0 - 0.14)), h, 0.028, col);
        }
        if chairs {
            for (x, s) in [(-0.4, -1.0), (0.4, -1.0), (-0.4, 1.0), (0.4, 1.0f32)] {
                self.chair(c + v2(x * r.x * 1.2, s * (r.y + 0.12)), v2(0.0, -s), col);
            }
            let o = c.at(h + 0.02);
            self.m.tube(tex::FLAT, &[(o, 0.07), (o + UP * 0.05, 0.13), (o + UP * 0.08, 0.15)], 12, [92, 122, 128, 200], false);
            self.m.tube(tex::FLAT, &[(o + UP * 0.08, 0.145), (o + UP * 0.03, 0.05), (o + UP * 0.02, 0.0)], 12, [150, 172, 170, 200], false);
            for k in 0..3 {
                let a = k as f32 * 2.1;
                soft(&mut self.m, tex::FLAT, Xf::at(o + v3(a.cos() * 0.06, 0.07, a.sin() * 0.06)), v3(0.04, 0.038, 0.04), 0.036, [196, 70, 40, 140]);
            }
        }
    }
    /// Writing desk against a wall, with a drawer unit, a chair and the laptop.
    fn desk(&mut self, at: V2, face: V2) {
        let f = self.piece(at, face, v2(0.72, 0.34));
        let col = self.r.pick(&[OAK, WALNUT]);
        self.part(f, tex::WOOD, v3(0.0, 0.74, 0.34), v3(0.72, 0.016, 0.34), 0.012, col);
        for z in [0.05, 0.62] {
            self.leg(f, v3(-0.67, 0.0, z), 0.73, 0.026, col);
        }
        self.part(f, tex::WOOD, v3(0.5, 0.37, 0.33), v3(0.2, 0.355, 0.3), 0.01, shade(col, 0.92));
        for y in [0.16, 0.38, 0.6] {
            self.part(f, tex::WOOD, v3(0.5, y, 0.635), v3(0.185, 0.095, 0.008), 0.006, shade(col, 1.08));
            self.part(f, tex::FLAT, v3(0.5, y + 0.03, 0.65), v3(0.05, 0.006, 0.008), 0.005, STEEL);
        }
        self.charger(f, v2(-0.46, 0.92), v3(-0.5, 0.7565, 0.3));
        self.add(Fit::Laptop, f.point(v3(0.0, 0.757, 0.22)), yaw_of(face.at(0.0)));
        self.chair(at + face * 0.98 + v2(face.y, -face.x) * -0.14, face * -1.0, col);
    }
    pub fn chair(&mut self, c: V2, face: V2, col: [u8; 4]) {
        let f = self.piece(c - face * 0.2, face, v2(0.2, 0.2));
        self.part(f, tex::WOOD, v3(0.0, 0.45, 0.2), v3(0.21, 0.02, 0.2), 0.018, col);
        for (x, z) in [(-0.17, 0.03), (0.17, 0.03), (-0.17, 0.37), (0.17, 0.37)] {
            self.leg(f, v3(x, 0.0, z), 0.44, 0.02, col);
        }
        for x in [-0.17, 0.17] {
            self.m.tube(tex::WOOD, &[(f.point(v3(x, 0.45, 0.02)), 0.018), (f.point(v3(x, 0.92, -0.05)), 0.014)], 6, col, true);
        }
        for y in [0.62, 0.76, 0.88] {
            self.part(f, tex::WOOD, v3(0.0, y, -0.01 - (y - 0.6) * 0.14), v3(0.17, 0.035, 0.009), 0.008, col);
        }
    }
    /// Wing chair with a loose cushion, facing `face`; the angle is free.
    fn armchair(&mut self, c: V2, face: V2, col: [u8; 4]) {
        let f = self.piece(c - face * 0.4, face, v2(0.36, 0.38));
        self.part(f, tex::FABRIC, v3(0.0, 0.26, 0.42), v3(0.36, 0.1, 0.36), 0.05, shade(col, 0.84));
        self.part(f, tex::FABRIC, v3(0.0, 0.39, 0.45), v3(0.25, 0.075, 0.33), 0.06, shade(col, 1.1));
        let back = f.then(Xf { t: v3(0.0, 0.72, 0.09), ..Xf::axis(v3(1.0, 0.0, 0.0), -0.16) });
        self.part(back, tex::FABRIC, V3::default(), v3(0.31, 0.42, 0.085), 0.08, col);
        for s in [-1.0, 1.0] {
            self.part(f, tex::FABRIC, v3(s * 0.31, 0.42, 0.44), v3(0.065, 0.19, 0.33), 0.06, col);
            let wing = back.then(Xf::yaw(s * 0.35, v3(s * 0.31, 0.16, 0.1)));
            self.part(wing, tex::FABRIC, V3::default(), v3(0.04, 0.24, 0.12), 0.038, col);
            for z in [0.12, 0.74] {
                self.leg(f, v3(s * 0.29, 0.0, z), 0.17, 0.024, WALNUT);
            }
        }
        for (x, y) in [(-0.13, 0.12), (0.0, 0.2), (0.13, 0.12), (-0.07, -0.02), (0.07, -0.02)] {
            self.part(back, tex::FABRIC, v3(x, y, 0.084), v3(0.012, 0.012, 0.006), 0.006, shade(col, 0.6));
        }
        self.add(Fit::Seat, f.point(v3(0.0, 0.5, 0.42)), yaw_of(face.at(0.0)));
    }
    /// The tea corner's sideboard with a shelf of cups above it.
    fn brewer(&mut self, at: V2, face: V2) {
        let f = self.piece(at, face, v2(0.85, 0.23));
        let col = [82, 104, 96, 60];
        self.part(f, tex::WOOD, v3(0.0, 0.47, 0.22), v3(0.84, 0.39, 0.21), 0.012, col);
        self.part(f, tex::WOOD, v3(0.0, 0.882, 0.225), v3(0.86, 0.018, 0.235), 0.014, OAK);
        for i in 0..4 {
            let x = (i as f32 - 1.5) * 0.415;
            self.part(f, tex::WOOD, v3(x, 0.38, 0.437), v3(0.195, 0.27, 0.008), 0.007, shade(col, 1.12));
            self.part(f, tex::WOOD, v3(x, 0.76, 0.437), v3(0.195, 0.085, 0.008), 0.007, shade(col, 1.12));
            for y in [0.6, 0.76] {
                self.m.tube(tex::FLAT, &[(f.point(v3(x, y, 0.445)), 0.009), (f.point(v3(x, y, 0.462)), 0.013), (f.point(v3(x, y, 0.466)), 0.0)], 12, [186, 150, 82, 220], false);
            }
        }
        for x in [-0.78, 0.78] {
            for z in [0.05, 0.38] {
                self.leg(f, v3(x, 0.0, z), 0.1, 0.024, WALNUT);
            }
        }
        for y in [1.42, 1.74] {
            self.part(f, tex::WOOD, v3(0.0, y, 0.1), v3(0.66, 0.012, 0.095), 0.01, OAK);
            for x in [-0.5, 0.5] {
                self.m.tube(tex::FLAT, &[(f.point(v3(x, y - 0.012, 0.17)), 0.006), (f.point(v3(x, y - 0.012, 0.012)), 0.006), (f.point(v3(x, y - 0.14, 0.008)), 0.006)], 6, BLACK, false);
            }
        }
        for i in 0..11 {
            let p = f.point(v3(-0.58 + i as f32 * 0.115, 1.433, 0.1));
            let c = self.r.pick(&[PORCELAIN, [176, 74, 52, 190], [58, 92, 112, 190], [204, 170, 96, 190]]);
            if i % 3 == 2 {
                self.m.tube(tex::FLAT, &[(p, 0.036), (p + UP * 0.12, 0.036), (p + UP * 0.12, 0.039), (p + UP * 0.138, 0.039), (p + UP * 0.14, 0.0)], 16, c, false);
            } else {
                self.m.tube(tex::FLAT, &[(p, 0.022), (p + UP * 0.02, 0.034), (p + UP * 0.066, 0.038), (p + UP * 0.066, 0.034), (p + UP * 0.02, 0.028), (p + UP * 0.02, 0.0)], 16, c, false);
            }
        }
        for (i, h) in [0.1, 0.075, 0.12, 0.09].into_iter().enumerate() {
            let p = f.point(v3(-0.45 + i as f32 * 0.29, 1.753, 0.1));
            let c = [[150, 92, 48, 200], [92, 58, 38, 120], [196, 182, 150, 180], [112, 128, 84, 180]].at(i);
            self.m.tube(tex::FLAT, &[(p, 0.045), (p + UP * h, 0.045), (p + UP * (h + 0.008), 0.032), (p + UP * (h + 0.024), 0.036), (p + UP * (h + 0.026), 0.0)], 18, c, false);
        }
        crate::brew::spread(&mut self.m, f);
        let yaw = yaw_of(face.at(0.0));
        self.add(Fit::Tea, f.point(v3(0.6, 1.13, 0.2)), yaw);
        if let Some(t) = self.fix.last_mut() {
            t.on = true;
        }
        self.add(Fit::Coffee, f.point(v3(-0.15, 0.98, 0.2)), yaw);
    }
    /// Standing lamp, switched at its pole.
    fn floor_lamp(&mut self, c: V2) {
        let y = |h: f32, r: f32| (c.at(h), r);
        self.m.tube(tex::FLAT, &[y(0.0, 0.14), y(0.015, 0.14), y(0.03, 0.02), y(1.38, 0.011)], 18, [58, 50, 44, 160], false);
        self.m.tube(tex::FABRIC, &[y(1.3, 0.19), y(1.58, 0.12)], 20, [240, 214, 166, 20], false);
        self.m.tube(tex::FABRIC, &[y(1.58, 0.118), y(1.3, 0.186)], 20, [255, 238, 204, 20], false);
        self.solid.push([c.x - 0.1, c.y - 0.1, c.x + 0.1, c.y + 0.1]);
        self.fix.push(Fixture { kind: Fit::Light, pos: c.at(1.2), yaw: 0.0, on: true, lamp: c.at(1.4), amount: 1.0 });
    }
    /// The large flat: living room with a tea corner, eat-in kitchen, two bedrooms and a bathroom between them.
    fn flat(&mut self, q: Rect, axis: f32, stairs: bool, paint: [u8; 4], den: bool) {
        let wood = [198, 176, 146, 70];
        let sx = q.x1 - (q.w() * 0.3).clamp(3.9, 4.8);
        let sz = q.z0 + q.d() * 0.455;
        let b1 = q.z1 - (q.d() - 2.3) * 0.5;
        let b2 = b1 - 2.3;
        let (right, left) = (v2(1.0, 0.0), v2(-1.0, 0.0));
        let (inward, front) = (v2(0.0, -1.0), v2(0.0, 1.0));
        let living = Rect { x1: sx, z0: sz, ..q };
        let kitchen = Rect { x1: sx, z1: sz, ..q };
        let mine = Rect { x0: sx, z0: b1, ..q };
        let bath = Rect { x0: sx, z0: b2, z1: b1, ..q };
        let guest = Rect { x0: sx, z1: b2, ..q };
        self.floor(living, tex::WOOD, 1.8, wood);
        self.floor(kitchen, tex::TILE, 1.4, [222, 214, 200, 130]);
        self.floor(mine, tex::WOOD, 1.8, wood);
        self.floor(bath, tex::TILE, 0.9, [186, 204, 206, 150]);
        self.floor(guest, tex::WOOD, 1.8, if den { [96, 84, 76, 80] } else { wood });
        let calm = [206, 214, 210, 20];
        let mood = if den { DUSK } else { [222, 206, 184, 20] };
        self.partition(v2(q.x0, sz), v2(sx, sz), [paint, paint], &[(axis - 1.1 - q.x0, axis + 1.1 - q.x0)], false);
        self.partition(v2(sx, b1), v2(q.x1, b1), [calm, [206, 222, 222, 60]], &[], false);
        self.partition(v2(sx, b2), v2(q.x1, b2), [[206, 222, 222, 60], mood], &[], false);
        // Drawn from the window inwards, so the doors swing into the rooms.
        self.partition(v2(sx, b2), v2(sx, q.z0), [mood, paint], &[(0.35, 1.2)], true);
        self.partition(v2(sx, b1), v2(sx, b2), [[206, 222, 222, 60], paint], &[(0.16, 1.01)], true);
        self.partition(v2(sx, q.z1), v2(sx, b1), [calm, paint], &[(q.z1 - b1 - 1.2, q.z1 - b1 - 0.35)], true);
        // Television on the outer wall, the sofa across from it with its back to the way through.
        let lz = living.mid().y + 0.1;
        self.tv(v2(q.x0 + 0.05, lz), right);
        self.sofa(v2(q.x0 + 4.1, lz), left, 2.3);
        self.rug(v2(q.x0 + 2.2, lz), v2(1.3, 1.1));
        self.table(v2(q.x0 + 2.15, lz), v2(0.3, 0.55), 0.38, false);
        self.plant(v2(q.x0 + 0.45, q.z1 - 0.45));
        self.shelf(v2(q.x0 + 1.7, sz + 0.07), front, 1.6, 1.9, 0);
        self.picture(v2(q.x0 + 3.6, sz + 0.07), front, 0.9, 0.62);
        // Tea corner: sideboard on the inner wall, two chairs by the window.
        self.brewer(v2(((axis + 1.15 + sx) * 0.5).max(axis + 2.02), sz + 0.07), front);
        let c = v2(sx - 1.45, q.z1 - 1.35);
        let col = self.r.pick(&[[176, 96, 58, 20], [74, 96, 104, 20], [120, 126, 84, 20]]);
        self.rug(c + v2(0.0, -0.1), v2(1.25, 0.95));
        self.armchair(c + v2(-0.82, 0.3), v2(0.62, -0.78).norm(), col);
        self.armchair(c + v2(0.82, 0.3), v2(-0.62, -0.78).norm(), col);
        let t = c + v2(0.0, 0.12);
        let y = |h: f32, r: f32| (t.at(h), r);
        self.m.tube(tex::WOOD, &[y(0.0, 0.16), y(0.025, 0.15), y(0.04, 0.025), y(0.46, 0.022), y(0.48, 0.1), y(0.49, 0.3), y(0.515, 0.31), y(0.52, 0.3), y(0.52, 0.0)], 30, WALNUT, false);
        self.solid.push([t.x - 0.24, t.y - 0.24, t.x + 0.24, t.y + 0.24]);
        self.tables.push(t.at(0.52));
        self.floor_lamp(v2(sx - 0.28, q.z1 - 0.32));
        // Kitchen along the back wall up to the stair door, dining table in the light of the hatch.
        let back = q.z0 + if stairs { 0.07 } else { 0.0 };
        self.kitchen(Rect { x1: axis - 0.6, ..kitchen }, back);
        self.table(v2(q.x0 + 2.5, sz - 1.45), v2(0.8, 0.42), 0.74, true);
        self.picture(v2(q.x0 + 0.03, sz - 1.45), right, 0.8, 0.6);
        self.shelf(v2((axis + 0.6 + sx) * 0.5, back), front, 1.5, 1.9, 1);
        self.plant(v2(sx - 0.45, sz - 0.45));
        self.bath(bath, b2 + 0.08, right);
        self.machine(v2(q.x1 - 1.08, b1 - 0.08), inward, Fit::Washer);
        self.machine(v2(q.x1 - 0.42, b1 - 0.08), inward, Fit::Dryer);
        self.cooler(v2(q.x0 + 3.6, sz + 0.07), front);
        self.cooler(v2(sx + 0.75, b1 + 0.08), front);
        self.fan(v2(q.x0 + 0.5, sz + 0.55), v2(0.7, 0.7).norm());
        self.boiler(v2(q.x0 + 0.02, back + 1.3), right, true);
        self.fuse_box(v2(sx - 0.07, q.z0 + 1.9), left);
        self.clock(v2(q.x0 + 2.5, sz - 0.07), inward, 1.95);
        self.clock(v2(sx - 0.07, b1 + (q.z1 - b1 + 1.2) * 0.5), left, 1.8);
        let z = mine.mid().y - 0.05;
        self.bed(v2(q.x1, z), left, 1.6);
        self.wardrobe(v2(q.x1 - 0.95, b1 + 0.08), front, 1.5);
        if den {
            self.wedding(v2(q.x1 - 0.005, z), left);
        } else {
            self.picture(v2(q.x1 - 0.03, z), left, 0.7, 0.5);
        }
        self.desk(v2(sx, q.z1 - 0.95) + right * 0.05, right);
        if den {
            self.den(Rect { z0: back, z1: b2 - 0.07, x0: sx + 0.07, ..guest });
            return;
        }
        let z = guest.mid().y;
        self.bed(v2(q.x1, z), left, 0.95);
        self.wardrobe(v2(q.x1 - 1.6, back), front, 1.0);
        self.shelf(v2(sx + 0.07, q.z0 + 1.05), right, 1.0, 1.4, 0);
        self.picture(v2(q.x1 - 0.03, z), left, 0.6, 0.45);
        self.rug(guest.mid() + inward * 0.1, v2(0.9, 0.7));
    }
    /// What shows of a flat past its open door: a coat rack, a lamp-lit wall and a rug.
    fn vestibule(&mut self, x: f32, z: f32, seed: u32) {
        let col = [[232, 222, 200, 20], [206, 214, 208, 20], [226, 208, 190, 20]].at(seed as usize % 3);
        let (h, deep, half) = (self.h, 1.5, 0.75);
        let z = z + 0.06;
        for (c, s) in [
            (v3(x - half - 0.03, h * 0.5, z + deep * 0.5), v3(0.03, h * 0.5, deep * 0.5)),
            (v3(x + half + 0.03, h * 0.5, z + deep * 0.5), v3(0.03, h * 0.5, deep * 0.5)),
            (v3(x, h * 0.5, z + deep + 0.03), v3(half + 0.06, h * 0.5, 0.03)),
            (v3(x, h + 0.02, z + deep * 0.5), v3(half, 0.02, deep * 0.5)),
        ] {
            self.m.boxed(tex::PLASTER, Xf::at(c), s, 3.0, col);
        }
        self.pave(Rect { x0: x - half, x1: x + half, z0: z, z1: z + deep }, tex::WOOD, 1.8, [198, 176, 146, 70]);
        let f = Xf::at(v3(x + 0.3, 1.62, z + deep)).then(Xf::yaw(PI, V3::default()));
        self.part(f, tex::WOOD, v3(0.0, 0.0, 0.015), v3(0.34, 0.05, 0.015), 0.01, OAK);
        for k in 0..3 {
            let c = [[92, 70, 58, 10], [58, 72, 96, 10], [150, 132, 98, 10]].at((seed as usize / 3 + k) % 3);
            self.part(f, tex::FABRIC, v3(k as f32 * 0.22 - 0.22, -0.42, 0.07), v3(0.09, 0.4, 0.045), 0.04, c);
        }
    }
    /// The hall side of a flat's door: number, bell, mat, and shoes where people leave them.
    pub fn doorstep(&mut self, u: &Unit, z: f32, bell: bool, room: (f32, f32), seed: u32) {
        let back = Xf { x: v3(-1.0, 0.0, 0.0), y: UP, z: v3(0.0, 0.0, -1.0), t: V3::default() };
        let at = |x: f32, y: f32| Xf { t: v3(x, y, z - 0.066), ..back };
        self.part(at(u.door, 2.3), tex::FLAT, V3::default(), v3(0.1, 0.065, 0.006), 0.005, [186, 158, 98, 200]);
        self.m.append(&crate::wear::sign(&u.no.to_string(), 0.085, BLACK), at(u.door, 2.3).then(Xf::at(v3(0.0, 0.0, 0.008))), None);
        let b = at(u.door - 0.58, 1.28);
        self.part(b, tex::FLAT, V3::default(), v3(0.032, 0.05, 0.007), 0.006, CREAM);
        self.m.tube(tex::FLAT, &[(b.point(v3(0.0, 0.0, 0.006)), 0.015), (b.point(v3(0.0, 0.0, 0.013)), 0.013)], 12, STEEL, true);
        if bell {
            self.add(Fit::Doorbell, b.t, PI);
        }
        let mat = [[112, 84, 58, 10], [74, 82, 78, 10], [128, 58, 48, 10]].at(seed as usize % 3);
        self.part(Xf::at(v3(u.door, 0.008, z - 0.4)), tex::FABRIC, V3::default(), v3(0.34, 0.008, 0.21), 0.006, mat);
        let x = u.door + 0.9;
        if seed % 4 < 3 && x + 0.35 < room.0 && !(x + 0.35 > room.1 && x - 0.35 < room.1 + 1.7) {
            let f = self.piece(v2(x, z - 0.07), v2(0.0, -1.0), v2(0.32, 0.13));
            for y in [0.06, 0.26, 0.46] {
                self.part(f, tex::WOOD, v3(0.0, y, 0.13), v3(0.32, 0.012, 0.13), 0.006, OAK);
            }
            for s in [-0.31, 0.31] {
                self.part(f, tex::WOOD, v3(s, 0.24, 0.13), v3(0.012, 0.24, 0.13), 0.006, OAK);
            }
            for k in 0..5u32 {
                let h = hash(seed ^ (k * 31));
                let c = [[38, 34, 32, 90], [116, 74, 46, 80], [206, 204, 198, 40], [64, 78, 104, 40]].at(h as usize % 4);
                let o = v3(-0.2 + (k % 3) as f32 * 0.2, if k < 3 { 0.1 } else { 0.3 }, 0.14);
                for s in [-0.045, 0.045] {
                    self.part(f, tex::FABRIC, o + v3(s, 0.0, 0.0), v3(0.036, 0.032, 0.105), 0.03, c);
                    self.part(f, tex::FABRIC, o + v3(s, 0.035, -0.055), v3(0.034, 0.03, 0.045), 0.026, c);
                }
            }
        }
    }
    /// A flat of one to three bays: a passage from the door between bath and kitchen, the rooms by the windows.
    fn unit(&mut self, q: Rect, u: &Unit, bw: f32, paint: [u8; 4]) {
        let wood = self.r.pick(&[[198, 176, 146, 70], [170, 138, 104, 80], [150, 124, 100, 70]]);
        let (tiles, damp) = ([222, 214, 200, 130], [186, 204, 206, 150]);
        let (right, left, front, inward) = (v2(1.0, 0.0), v2(-1.0, 0.0), v2(0.0, 1.0), v2(0.0, -1.0));
        let cool = [206, 222, 222, 60];
        let back = q.z0 + 0.07;
        if u.bays == 1 {
            let (bx, zb) = (u.door + 0.52, q.z0 + 2.3);
            let bath = Rect { x0: bx, z1: zb, ..q };
            self.pave(Rect { x1: bx, z1: zb, ..q }, tex::WOOD, 1.8, wood);
            self.roof(Rect { x1: bx, z1: zb, ..q });
            self.floor(bath, tex::TILE, 0.9, damp);
            self.floor(Rect { z0: zb, ..q }, tex::WOOD, 1.8, wood);
            self.partition(v2(bx, zb), v2(bx, q.z0), [cool, paint], &[(0.3, 1.05)], true);
            self.partition(v2(bx, zb), v2(q.x1, zb), [paint, cool], &[], false);
            self.bath(Rect { x0: bx + 0.03, ..bath }, back, right);
            self.kitchen(Rect { x0: bx - 0.05, z0: zb, ..q }, zb + 0.07);
            let z = q.z1;
            self.bed(v2(q.x1, z - 1.0), left, 0.95);
            self.wardrobe(v2(q.x1 - 0.02, z - 2.7), left, 1.0);
            self.desk(v2(q.x0 + 0.02, z - 1.3), right);
            self.tv(v2(q.x0 + 0.02, zb + 2.7), right);
            self.sofa(v2(q.x1 - 0.02, zb + 2.7), left, 1.5);
            self.clock(v2(q.x0 + 0.02, zb + 0.9), right, 1.95);
            self.picture(v2(q.x1 - 0.03, zb + 2.7), left, 0.8, 0.55);
            self.boiler(v2(q.x0 + 0.02, q.z0 + 1.7), right, false);
            return;
        }
        let zb = q.z0 + (q.d() * 0.4).clamp(2.7, 4.2);
        let (c0, c1) = (u.door - 0.62, u.door + 0.62);
        // The bath takes the narrower side.
        let west = u.door - q.x0 < q.x1 - u.door;
        let (a, b) = (Rect { x1: c0, z1: zb, ..q }, Rect { x0: c1, z1: zb, ..q });
        let (bath, kit) = if west { (a, b) } else { (b, a) };
        let passage = Rect { x0: c0, x1: c1, z1: zb, ..q };
        self.pave(passage, tex::WOOD, 1.8, wood);
        self.roof(passage);
        self.lamp(passage.mid(), v2(c0 + 0.075, q.z0 + 0.7), false);
        self.floor(bath, tex::TILE, 0.9, damp);
        self.floor(kit, tex::TILE, 1.4, tiles);
        // Drawn towards the hall, so the doors swing into the rooms on both sides.
        let gap = [(0.3, 1.1)];
        let side = |w: bool| if w { cool } else { paint };
        self.partition(v2(c0, q.z0), v2(c0, zb), [side(west), paint], &gap.map(|g| (zb - q.z0 - g.1, zb - q.z0 - g.0)), true);
        self.partition(v2(c1, zb), v2(c1, q.z0), [side(!west), paint], &gap, true);
        let len = q.x1 - q.x0;
        self.partition(v2(q.x0, zb), v2(q.x0 + len, zb), [paint, paint], &[(c0 - q.x0 + 0.04, c1 - q.x0 - 0.04)], false);
        self.bath(Rect { x0: bath.x0 + 0.06, x1: bath.x1 - 0.06, ..bath }, back, right);
        if bath.w() > 2.6 {
            self.machine(v2(bath.x0 + 0.6, zb - 0.08), inward, Fit::Washer);
        }
        self.kitchen(Rect { x0: kit.x0 + 0.05, ..kit }, back);
        let outer = if west { q.x1 } else { q.x0 };
        let inwards = if west { left } else { right };
        self.boiler(v2(outer, back + 1.3) + inwards * 0.02, inwards, false);
        if kit.w() > 2.4 {
            self.table(v2(outer + inwards.x * 1.0, zb - 0.95), v2(0.5, 0.34), 0.74, true);
            self.clock(v2(outer, zb - 0.95) + inwards * 0.02, inwards, 1.95);
        }
        let edge = |k: u32| ((u.first + k) as f32 * bw).clamp(q.x0, q.x1);
        let k = (0..u.bays).find(|k| u.door < edge(k + 1)).unwrap_or(0);
        for i in 0..u.bays {
            let r = Rect { x0: edge(i), x1: edge(i + 1), z0: zb, z1: q.z1 };
            self.floor(Rect { x0: r.x0 + if i > 0 { 0.06 } else { 0.0 }, ..r }, tex::WOOD, 1.8, wood);
            if i == k {
                continue;
            }
            // Bedrooms on either side of the living room, their doors by the passage.
            let lined = i < k;
            let x = if lined { r.x1 } else { r.x0 };
            let calm = self.r.pick(&[[206, 214, 210, 20], [222, 206, 184, 20], [214, 206, 218, 20]]);
            let d = r.d();
            if lined {
                self.partition(v2(x, r.z0), v2(x, r.z1), [calm, paint], &[(0.25, 1.08)], true);
            } else {
                self.partition(v2(x, r.z1), v2(x, r.z0), [calm, paint], &[(d - 1.08, d - 0.25)], true);
            }
            let (far, face) = if lined { (r.x0 + if i > 0 { 0.06 } else { 0.0 }, right) } else { (r.x1 - if i + 1 < u.bays { 0.06 } else { 0.0 }, left) };
            let wide = if i.abs_diff(k) == 1 && (i < k || u.bays == 2) { 1.45 } else { 0.95 };
            let z = r.z1 - 0.75 - wide * 0.5;
            self.bed(v2(far, z), face, wide);
            self.picture(v2(far, z) + face * 0.03, face, 0.6, 0.45);
            self.wardrobe(v2(far + face.x * 0.75, r.z0 + 0.08), front, 1.1);
            if self.r.chance(0.5) {
                self.desk(v2(far, r.z0 + 2.5) + face * 0.02, face);
            } else {
                self.shelf(v2(far, r.z0 + 2.4) + face * 0.02, face, 1.1, 1.7, 0);
            }
        }
        let r = Rect { x0: edge(k) + 0.07, x1: edge(k + 1) - 0.07, z0: zb, z1: q.z1 };
        let z = (r.z0 + 1.9).max(r.z1 - 2.6);
        let (sofa, tv) = if west { (r.x0, r.x1) } else { (r.x1, r.x0) };
        let face = v2((tv - sofa).signum(), 0.0);
        self.sofa(v2(sofa, z), face, 1.9);
        self.tv(v2(tv, z), -face);
        self.rug(v2((sofa + tv) * 0.5, z), v2(0.7, 0.95));
        self.picture(v2(sofa, z) + face * 0.03, face, 1.0, 0.62);
        let col = self.r.pick(&[[176, 96, 58, 20], [74, 96, 104, 20], [120, 126, 84, 20]]);
        self.armchair(v2(sofa + face.x * 0.55, r.z1 - 0.7), v2(face.x, -0.5).norm(), col);
        self.plant(v2(tv - face.x * 0.4, r.z1 - 0.4));
        if self.r.chance(0.6) {
            self.shelf(v2(if west { r.x0 + 0.02 } else { r.x1 - 0.02 }, r.z0 + 1.2), face, 0.8, 1.9, 0);
        }
    }
    /// Games room: dark walls, the big desk across from the door, a corner to sit in.
    fn den(&mut self, q: Rect) {
        // Lamps on the desk light the room; the ceiling one stays off until asked for.
        if let Some(l) = self.fix.iter_mut().rev().find(|f| f.kind == Fit::Light) {
            l.on = false;
        }
        let (dark, h) = (DUSK, self.h * 0.5);
        let mid = q.mid();
        self.m.boxed(tex::PLASTER, Xf::at(v3(q.x1 - 0.004, h, mid.y)), v3(0.006, h, q.d() * 0.5), 1.0, dark);
        self.m.boxed(tex::PLASTER, Xf::at(v3(mid.x, h, q.z0 + 0.004)), v3(q.w() * 0.5, h, 0.006), 1.0, dark);
        let left = v2(-1.0, 0.0);
        let at = v2(q.x1 - 0.012, mid.y);
        let f = self.piece(at, left, v2(0.92, 0.38));
        self.add(Fit::Tower, f.point(v3(0.0, crate::den::TOP, crate::den::BACK)), yaw_of(left.at(0.0)));
        self.racer(at + left * 1.22, v2(0.93, 0.37));
        for (grow, y, col) in [(0.04, 0.004, [150, 30, 26, 5]), (0.0, 0.007, [44, 46, 54, 5])] {
            soft(&mut self.m, tex::FABRIC, Xf::at(v3(mid.x + 0.25, y, mid.y)), v3(0.85 + grow, 0.004, 1.05 + grow), 0.003, col);
        }
        // Foam wedges soak up the sound behind the chair.
        for i in 0..5 {
            for j in 0..2 {
                let c = v3(q.x0 + 1.75 + i as f32 * 0.36, 1.35 + j as f32 * 0.36, q.z0 + 0.03);
                for k in 0..4 {
                    let across = (i + j) % 2 == 0;
                    let o = (k as f32 - 1.5) * 0.086;
                    let at = c + if across { v3(o, 0.0, 0.0) } else { v3(0.0, o, 0.0) };
                    let half = if across { v3(0.04, 0.17, 0.028) } else { v3(0.17, 0.04, 0.028) };
                    soft(&mut self.m, tex::FABRIC, Xf::at(at), half, 0.026, if (i + j) % 2 == 0 { [40, 42, 48, 5] } else { [96, 30, 28, 5] });
                }
            }
        }
        self.armchair(v2(q.x0 + 0.62, q.z0 + 0.62), v2(0.72, 0.7).norm(), [58, 62, 74, 15]);
        self.shelf(v2(q.x1 - 0.85, q.z0 + 0.01), v2(0.0, 1.0), 0.9, 1.9, 0);
    }
    /// Bucket seat on castors, turned a little away from the desk.
    fn racer(&mut self, c: V2, face: V2) {
        let (black, red) = ([34, 35, 39, 70], [150, 28, 24, 70]);
        let f = self.piece(c - face.norm() * 0.27, face, v2(0.27, 0.27));
        let o = v3(0.0, 0.0, 0.27);
        for k in 0..5 {
            let (s, cs) = (k as f32 / 5.0 * TAU + 0.3).sin_cos();
            let e = v3(cs * 0.31, 0.085, s * 0.31);
            self.m.tube(tex::FLAT, &[(f.point(o + UP * 0.12), 0.028), (f.point(o + e), 0.018)], 7, black, true);
            let axle = f.dir(v3(-s, 0.0, cs)) * 0.022;
            let w = f.point(o + v3(e.x, 0.033, e.z));
            self.m.tube(tex::FLAT, &[(w - axle, 0.026), (w - axle * 0.8, 0.033), (w + axle * 0.8, 0.033), (w + axle, 0.026)], 14, red, true);
        }
        self.m.tube(tex::METAL, &[(f.point(o + UP * 0.1), 0.03), (f.point(o + UP * 0.28), 0.03), (f.point(o + UP * 0.28), 0.018), (f.point(o + UP * 0.41), 0.018)], 12, STEEL, true);
        self.part(f, tex::FABRIC, o + v3(0.0, 0.465, 0.02), v3(0.2, 0.055, 0.25), 0.05, black);
        let back = f.then(Xf { t: o + v3(0.0, 0.52, -0.21), ..Xf::axis(v3(1.0, 0.0, 0.0), -0.17) });
        self.part(back, tex::FABRIC, v3(0.0, 0.4, 0.0), v3(0.17, 0.42, 0.055), 0.05, black);
        for s in [-1.0f32, 1.0] {
            self.part(f, tex::FABRIC, o + v3(s * 0.225, 0.49, 0.02), v3(0.045, 0.07, 0.24), 0.042, red);
            let wing = back.then(Xf::yaw(s * 0.45, v3(s * 0.2, 0.0, 0.03)));
            self.part(wing, tex::FABRIC, v3(0.0, 0.22, 0.0), v3(0.05, 0.19, 0.055), 0.045, red);
            self.part(wing, tex::FABRIC, v3(0.0, 0.58, 0.0), v3(0.055, 0.13, 0.05), 0.045, red);
            // Stripes down the back, arm rests on bent brackets.
            self.part(back, tex::FABRIC, v3(s * 0.085, 0.38, 0.053), v3(0.012, 0.32, 0.005), 0.005, red);
            let a = |y: f32, x: f32| f.point(o + v3(s * x, y, 0.0));
            self.m.tube(tex::FLAT, &[(a(0.42, 0.12), 0.016), (a(0.42, 0.33), 0.016), (a(0.66, 0.34), 0.016)], 7, black, true);
            self.part(f, tex::FABRIC, o + v3(s * 0.34, 0.675, 0.03), v3(0.045, 0.018, 0.14), 0.017, black);
        }
        self.part(back, tex::FABRIC, v3(0.0, 0.69, 0.075), v3(0.12, 0.06, 0.035), 0.034, black);
        self.part(back, tex::FABRIC, v3(0.0, 0.16, 0.075), v3(0.14, 0.075, 0.035), 0.034, black);
    }
    fn tv(&mut self, at: V2, face: V2) {
        let f = self.piece(at, face, v2(0.85, 0.22));
        let col = self.r.pick(&[OAK, WALNUT, CREAM]);
        self.part(f, tex::WOOD, v3(0.0, 0.3, 0.22), v3(0.85, 0.17, 0.2), 0.015, col);
        for x in [-0.42, 0.0, 0.42] {
            self.part(f, tex::WOOD, v3(x, 0.3, 0.42), v3(0.195, 0.14, 0.008), 0.006, shade(col, 1.12));
            self.m.tube(tex::FLAT, &[(f.point(v3(x, 0.34, 0.43)), 0.012), (f.point(v3(x, 0.34, 0.45)), 0.014)], 8, STEEL, true);
        }
        for x in [-0.75, 0.75] {
            self.leg(f, v3(x, 0.0, 0.12), 0.14, 0.02, WALNUT);
        }
        self.part(f, tex::FLAT, v3(0.0, 0.88, 0.16), v3(0.6, 0.35, 0.02), 0.012, BLACK);
        self.part(f, tex::FLAT, v3(0.0, 0.5, 0.15), v3(0.2, 0.03, 0.06), 0.01, BLACK);
        // Sound bar: cloth front, glossy ends and a row of small lights.
        self.part(f, tex::FABRIC, v3(0.0, 0.503, 0.31), v3(0.4, 0.03, 0.042), 0.02, [44, 45, 50, 20]);
        for s in [-1.0, 1.0] {
            self.part(f, tex::FLAT, v3(s * 0.405, 0.503, 0.31), v3(0.016, 0.031, 0.043), 0.012, [30, 31, 35, 220]);
        }
        for i in 0..5 {
            let c = f.point(v3(-0.03 + i as f32 * 0.015, 0.5335, 0.335));
            self.m.tube(tex::FLAT, &[(c, 0.0028), (c + UP * 0.0006, 0.0)], 8, [250, 226, 170, 255], false);
        }
        self.socket(f, v2(0.72, 0.62));
        let yaw = yaw_of(face.at(0.0));
        self.add(Fit::Tv, f.point(v3(0.0, 0.88, 0.185)), yaw);
        self.part(f, tex::FLAT, v3(0.62, 0.55, 0.25), v3(0.1, 0.07, 0.05), 0.02, [120, 46, 38, 160]);
        self.add(Fit::Radio, f.point(v3(0.62, 0.55, 0.25)), yaw);
        self.modem(Xf { t: f.point(v3(-0.6, 0.47, 0.25)), ..f }, yaw);
    }
    /// A flat box with two aerials; its lights are drawn by the game.
    fn modem(&mut self, f: Xf, yaw: f32) {
        self.part(f, tex::FLAT, v3(0.0, 0.017, 0.0), v3(0.085, 0.015, 0.055), 0.01, [36, 38, 42, 190]);
        self.part(f, tex::FLAT, v3(0.0, 0.012, 0.0556), v3(0.075, 0.006, 0.001), 0.001, BLACK);
        for i in 0..7 {
            self.part(f, tex::FLAT, v3(0.0, 0.0325, -0.03 + i as f32 * 0.009), v3(0.05, 0.0006, 0.0018), 0.0005, BLACK);
        }
        for s in [-1.0, 1.0] {
            let o = f.point(v3(s * 0.07, 0.02, -0.056));
            self.m.tube(tex::FLAT, &[(o, 0.0055), (o + UP * 0.02, 0.0055), (f.point(v3(s * 0.085, 0.16, -0.06)), 0.004)], 6, BLACK, true);
        }
        let o = f.point(v3(0.02, 0.012, -0.055));
        self.m.tube(tex::FLAT, &[(o, 0.0025), (f.point(v3(0.03, 0.003, -0.1)), 0.0025), (f.point(v3(0.05, 0.003, -0.24)), 0.0025)], 5, CREAM, false);
        self.add(Fit::Modem, f.t, yaw);
        if let Some(m) = self.fix.last_mut() {
            m.on = true;
        }
    }
    fn kitchen(&mut self, q: Rect, back: f32) {
        let len = (q.w() - 1.2).clamp(1.6, (q.w() * 0.62).clamp(3.4, 4.3));
        let x0 = q.x0 + 0.1;
        let at = v2(x0 + len * 0.5, back);
        let face = v2(0.0, if back > q.mid().y { -1.0 } else { 1.0 });
        let f = self.piece(at, face, v2(len * 0.5, 0.31));
        let col = self.r.pick(&[CREAM, [118, 134, 122, 60], [92, 104, 120, 60], OAK]);
        self.part(f, tex::WOOD, v3(0.0, 0.46, 0.29), v3(len * 0.5, 0.4, 0.28), 0.01, col);
        self.part(f, tex::STONE, v3(0.0, 0.89, 0.31), v3(len * 0.5 + 0.02, 0.022, 0.32), 0.015, [206, 202, 196, 150]);
        let n = (len / 0.55) as i32;
        for i in 0..n {
            let x = -len * 0.5 + (i as f32 + 0.5) * len / n as f32;
            self.part(f, tex::WOOD, v3(x, 0.44, 0.575), v3(len / n as f32 * 0.5 - 0.012, 0.35, 0.009), 0.007, shade(col, 1.06));
            self.part(f, tex::FLAT, v3(x, 0.74, 0.595), v3(0.07, 0.007, 0.007), 0.006, STEEL);
            self.part(f, tex::WOOD, v3(x, 1.74, 0.17), v3(len / n as f32 * 0.5 - 0.008, 0.34, 0.165), 0.008, col);
            self.part(f, tex::FLAT, v3(x, 1.45, 0.345), v3(0.06, 0.006, 0.006), 0.005, STEEL);
        }
        let sink = f.point(v3(-len * 0.24, 0.905, 0.31));
        self.basin(Xf { t: sink, ..f }, 0.2, STEEL);
        let yaw = yaw_of(face.at(0.0));
        self.add(Fit::Tap, sink + UP * 0.2, yaw);
        let s = f.point(v3(len * 0.26, 0.913, 0.31));
        soft(&mut self.m, tex::FLAT, Xf { t: s, ..f }, v3(0.28, 0.008, 0.24), 0.007, BLACK);
        for (a, b) in [(-0.13, -0.11), (0.13, -0.11), (-0.13, 0.11), (0.13, 0.11)] {
            let o = f.point(v3(len * 0.26 + a, 0.925, 0.31 + b));
            self.m.tube(tex::FLAT, &[(o, 0.07), (o + UP * 0.02, 0.065), (o + UP * 0.021, 0.03)], 12, [52, 52, 54, 120], true);
        }
        self.add(Fit::Stove, s + UP * 0.02, yaw);
        let pot = f.point(v3(len * 0.26 - 0.13, 0.95, 0.2));
        self.m.tube(tex::FLAT, &[(pot, 0.085), (pot + UP * 0.11, 0.09), (pot + UP * 0.115, 0.03), (pot + UP * 0.14, 0.02)], 14, [150, 48, 36, 190], true);
        let fx = x0 + len + 0.42;
        if fx + 0.35 < q.x1 {
            let g = self.piece(v2(fx, back), face, v2(0.31, 0.33));
            for (y, h) in [(0.62, 0.6), (1.52, 0.28)] {
                self.part(g, tex::FLAT, v3(0.0, y, 0.3), v3(0.3, h, 0.29), 0.03, [214, 216, 218, 190]);
            }
            self.add(Fit::Fridge, g.point(v3(0.0, 0.62, 0.6)), yaw);
        }
    }
    fn basin(&mut self, f: Xf, r: f32, col: [u8; 4]) {
        let o = f.t;
        self.m.tube(tex::FLAT, &[(o + UP * 0.012, r), (o - UP * 0.005, r * 0.93), (o - UP * 0.012, r * 0.5), (o - UP * 0.014, 0.0)].map(|(p, r)| (p, r)), 18, shade(col, 0.8), false);
        self.m.tube(tex::FLAT, &[(o, r + 0.02), (o + UP * 0.012, r + 0.018), (o + UP * 0.013, r - 0.004)], 18, col, false);
        let b = f.point(v3(0.0, 0.0, -r - 0.02));
        self.m.tube(tex::FLAT, &[(b, 0.02), (b + UP * 0.16, 0.014), (b + UP * 0.215 + f.z * 0.04, 0.013), (b + UP * 0.22 + f.z * 0.11, 0.012), (b + UP * 0.19 + f.z * 0.14, 0.011)], 8, STEEL, true);
        self.m.tube(tex::FLAT, &[(b + f.x * 0.05, 0.016), (b + f.x * 0.05 + UP * 0.05, 0.018)], 8, STEEL, true);
    }
    fn bath(&mut self, q: Rect, back: f32, wall: V2) {
        let face = v2(0.0, if back > q.mid().y { -1.0 } else { 1.0 });
        let yaw = yaw_of(face.at(0.0));
        let step = (q.w() / 3.0).clamp(0.62, 1.1);
        let f = self.piece(v2(q.x0 + step * 0.5 + 0.05, back), face, v2(0.21, 0.34));
        self.part(f, tex::FLAT, v3(0.0, 0.62, 0.09), v3(0.2, 0.19, 0.085), 0.04, PORCELAIN);
        let o = f.point(v3(0.0, 0.0, 0.42));
        self.m.tube(tex::FLAT, &[(o, 0.12), (o + UP * 0.18, 0.11), (o + UP * 0.36, 0.2), (o + UP * 0.41, 0.205), (o + UP * 0.43, 0.19), (o + UP * 0.435, 0.0)], 18, PORCELAIN, false);
        self.add(Fit::Toilet, o + UP * 0.6, yaw);
        let g = self.piece(v2(q.x0 + step * 1.5 + 0.05, back), face, v2(0.27, 0.23));
        self.part(g, tex::WOOD, v3(0.0, 0.42, 0.22), v3(0.27, 0.36, 0.2), 0.012, OAK);
        self.part(g, tex::FLAT, v3(0.0, 0.81, 0.23), v3(0.29, 0.035, 0.23), 0.025, PORCELAIN);
        self.basin(Xf { t: g.point(v3(0.0, 0.85, 0.26)), ..g }, 0.16, PORCELAIN);
        self.part(g, tex::FLAT, v3(0.0, 1.55, 0.015), v3(0.27, 0.36, 0.01), 0.008, [168, 186, 196, 252]);
        self.add(Fit::Tap, g.point(v3(0.0, 1.04, 0.2)), yaw);
        // Too narrow for a row of three: the shower goes across from the basin.
        let (back, face) = if q.w() < 1.95 { (q.z0 + q.z1 - back, -face) } else { (back, face) };
        let yaw = yaw_of(face.at(0.0));
        let s = v2(q.x1 - 0.42, back + face.y * 0.42);
        self.m.boxed(tex::TILE, Xf::at(s.at(0.03)), v3(0.42, 0.03, 0.42), 1.0, PORCELAIN);
        let head = v2(s.x, back + face.y * 0.04);
        self.m.tube(
            tex::FLAT,
            &[(head.at(1.0), 0.014), (head.at(2.05), 0.014), ((head + face * 0.22).at(2.12), 0.013), ((head + face * 0.24).at(2.08), 0.06), ((head + face * 0.24).at(2.06), 0.07)],
            8,
            STEEL,
            true,
        );
        self.m.quad(
            tex::FLAT,
            [v3(q.x1 - 0.84, 0.05, back), v3(q.x1 - 0.84, 0.05, back + face.y * 0.6), v3(q.x1 - 0.84, 1.95, back + face.y * 0.6), v3(q.x1 - 0.84, 1.95, back)],
            [[0.0; 2]; 4],
            [196, 216, 220, 252],
        );
        self.add(Fit::Shower, (head + face * 0.24).at(2.0), yaw);
        let _ = wall;
    }
    fn bed(&mut self, at: V2, face: V2, wide: f32) {
        let f = self.piece(at, face, v2(wide * 0.5, 1.03));
        let wood = self.r.pick(&[OAK, WALNUT]);
        let linen = self.r.below(LINEN.len());
        let cloth = LINEN.at(linen);
        self.part(f, tex::WOOD, v3(0.0, 0.55, 0.03), v3(wide * 0.5, 0.5, 0.03), 0.025, wood);
        self.part(f, tex::WOOD, v3(0.0, 0.2, 1.05), v3(wide * 0.5, 0.11, 1.0), 0.02, wood);
        self.part(f, tex::FABRIC, v3(0.0, 0.4, 1.05), v3(wide * 0.5 - 0.02, 0.12, 0.98), 0.07, [232, 230, 224, 10]);
        self.part(f, tex::FABRIC, v3(0.0, 0.45, 1.32), v3(wide * 0.5 + 0.01, 0.1, 0.73), 0.07, cloth);
        self.part(f, tex::FABRIC, v3(0.0, 0.53, 0.66), v3(wide * 0.5 - 0.02, 0.035, 0.11), 0.03, shade(cloth, 1.2));
        let n = if wide > 1.2 { 2 } else { 1 };
        for i in 0..n {
            let x = if n == 2 { (i as f32 - 0.5) * wide * 0.5 } else { 0.0 };
            self.part(f, tex::FABRIC, v3(x, 0.56, 0.32), v3(wide / n as f32 * 0.42, 0.075, 0.2), 0.07, [240, 238, 232, 10]);
        }
        self.add(Fit::Bed, f.point(v3(0.0, 0.6, 1.2)), yaw_of(face.at(0.0)));
        // Where one lies across the bed, how wide it is and its linen.
        if let Some(b) = self.fix.last_mut() {
            b.lamp = v3(if n == 2 { -wide * 0.25 } else { 0.0 }, wide, linen as f32);
        }
        let s = f.point(v3(wide * 0.5 + 0.3, 0.0, 0.2));
        soft(&mut self.m, tex::WOOD, Xf { t: s + UP * 0.28, ..f }, v3(0.21, 0.26, 0.19), 0.015, wood);
        self.solid.push([s.x - 0.21, s.z - 0.21, s.x + 0.21, s.z + 0.21]);
        self.m.tube(tex::FLAT, &[(s + UP * 0.55, 0.06), (s + UP * 0.57, 0.02), (s + UP * 0.72, 0.015)], 10, STEEL, false);
        self.m.tube(tex::FABRIC, &[(s + UP * 0.7, 0.12), (s + UP * 0.88, 0.075), (s + UP * 0.88, 0.0735), (s + UP * 0.7, 0.1185)], 20, [240, 214, 168, 10], false);
        self.charger(f, v2(wide * 0.5 + 0.44, 0.7), v3(wide * 0.5 + 0.42, 0.5405, 0.24));
    }
    /// Double socket on the wall behind a piece.
    fn socket(&mut self, f: Xf, at: V2) {
        let c = v3(at.x, at.y, 0.012);
        self.part(f, tex::FLAT, c, v3(0.075, 0.041, 0.006), 0.005, [238, 238, 234, 160]);
        for x in [-0.036f32, 0.036] {
            let p = |z: f32| f.point(c + v3(x, 0.0, z));
            self.m.tube(tex::FLAT, &[(p(0.006), 0.026), (p(0.0075), 0.026), (p(0.0065), 0.021), (p(0.0066), 0.0)], 18, [222, 222, 218, 160], false);
            for y in [-0.0095, 0.0095] {
                self.m.tube(tex::FLAT, &[(p(0.0064) + UP * y, 0.0026), (p(0.0072) + UP * y, 0.0026), (p(0.0073) + UP * y, 0.0)], 8, BLACK, false);
            }
        }
    }
    /// A socket with a charger in it, its lead ending where the phone is put down.
    fn charger(&mut self, f: Xf, wall: V2, phone: V3) {
        self.socket(f, wall);
        self.outlet(Fit::Charger, f, wall, phone);
    }
    /// Plug and lead can be taken away, so they are drawn apart; the lead leaves from under the plug.
    fn outlet(&mut self, kind: Fit, f: Xf, wall: V2, phone: V3) {
        let from = f.point(v3(wall.x + 0.036, wall.y - 0.02, 0.036));
        self.late.push(Fixture { kind, pos: f.point(phone), yaw: yaw_of(f.z), on: false, lamp: from, amount: 0.0 });
    }
    /// Frame at a wall for things that hang there and block nobody.
    pub fn hang(at: V2, face: V2) -> Xf {
        let z = face.norm();
        Xf { x: v2(z.y, -z.x).at(0.0), y: UP, z: z.at(0.0), t: at.at(0.0) }
    }
    /// A round clock on the wall, high enough to be read across the room.
    pub fn clock(&mut self, at: V2, face: V2, y: f32) {
        let f = Self::hang(at, face);
        let f = Xf { t: f.point(v3(0.0, y.min(self.h - 0.26), 0.0)), ..f };
        let rim = self.r.pick(&[WALNUT, BLACK, STEEL, OAK]);
        let at = |i: u32, (z, r): (f32, f32)| {
            let (s, c) = (i as f32 / 36.0 * TAU).sin_cos();
            f.point(v3(c * r, s * r, z))
        };
        let dial = [244, 241, 232, 60];
        let shape =
            [((0.0, 0.158), (0.03, 0.165), rim), ((0.03, 0.165), (0.04, 0.158), rim), ((0.04, 0.158), (0.04, 0.147), rim), ((0.04, 0.147), (0.02, 0.143), rim), ((0.02, 0.143), (0.02, 0.0), dial)];
        for (a, b, col) in shape {
            for i in 0..36 {
                self.m.quad(tex::FLAT, [at(i, a), at(i + 1, a), at(i + 1, b), at(i, b)], [[0.0; 2]; 4], col);
            }
        }
        for i in 0..60 {
            let (long, wide) = match i {
                _ if i % 15 == 0 => (0.013, 0.0042),
                _ if i % 5 == 0 => (0.01, 0.0026),
                _ => (0.003, 0.0011),
            };
            let turn = f.then(Xf::axis(v3(0.0, 0.0, 1.0), -(i as f32) / 60.0 * TAU));
            let p = |x: f32, y: f32| turn.point(v3(x, y, 0.0213));
            let (lo, hi) = (0.131 - long * 2.0, 0.131);
            self.m.quad(tex::FLAT, [p(-wide, lo), p(wide, lo), p(wide, hi), p(-wide, hi)], [[0.0; 2]; 4], [38, 38, 42, 40]);
        }
        self.clocks.push(f);
    }
    fn supply(&mut self, kind: Fit, pos: V3, face: V2, on: bool) {
        self.last.push(Fixture { kind, pos, yaw: yaw_of(face.at(0.0)) + if matches!(kind, Fit::Fuse | Fit::Meter) { 0.0 } else { PI }, on, lamp: V3::default(), amount: 0.0 });
    }
    /// Front loader: a drum behind a round glass door.
    fn machine(&mut self, at: V2, face: V2, kind: Fit) {
        let f = self.piece(at, face, v2(0.31, 0.29));
        let white = [232, 233, 232, 190];
        self.part(f, tex::FLAT, v3(0.0, 0.43, 0.28), v3(0.3, 0.415, 0.27), 0.02, white);
        self.part(f, tex::FLAT, v3(0.0, 0.775, 0.556), v3(0.285, 0.05, 0.006), 0.004, [206, 208, 210, 200]);
        self.part(f, tex::FLAT, v3(-0.17, 0.775, 0.563), v3(0.09, 0.03, 0.004), 0.003, shade(white, 0.88));
        let knob = f.point(v3(0.0, 0.775, 0.56));
        self.m.tube(tex::FLAT, &[(knob, 0.03), (knob + f.z * 0.022, 0.026), (knob + f.z * 0.023, 0.0)], 18, STEEL, false);
        self.part(f, tex::FLAT, v3(0.16, 0.775, 0.563), v3(0.06, 0.02, 0.002), 0.002, [18, 26, 30, 240]);
        let c = f.point(v3(0.0, 0.41, 0.55));
        let dark = if kind == Fit::Washer { [54, 60, 64, 210] } else { [92, 84, 78, 200] };
        let ring = |r: f32, z: f32| (c + f.z * z, r);
        self.m.tube(
            tex::FLAT,
            &[ring(0.2, 0.0), ring(0.2, 0.024), ring(0.185, 0.034), ring(0.152, 0.03), ring(0.146, 0.012), ring(0.0, 0.011)],
            30,
            if kind == Fit::Washer { STEEL } else { [60, 62, 66, 200] },
            false,
        );
        self.m.tube(tex::FLAT, &[ring(0.145, 0.0135), ring(0.0, 0.0132)], 30, dark, false);
        self.supply(kind, c + f.z * 0.02, face, false);
    }
    /// A board with a plan drawn on it: three boxes, what passes between them, and a list ticked off halfway.
    fn whiteboard(&mut self, at: V2, face: V2) {
        let f = Self::hang(at, face);
        self.part(f, tex::METAL, v3(0.0, 1.45, 0.01), v3(0.86, 0.5, 0.012), 0.01, [168, 172, 174, 120]);
        self.part(f, tex::FLAT, v3(0.0, 1.45, 0.022), v3(0.835, 0.475, 0.004), 0.003, [240, 242, 240, 190]);
        self.part(f, tex::METAL, v3(0.0, 0.94, 0.05), v3(0.5, 0.008, 0.035), 0.006, [168, 172, 174, 120]);
        let (blue, red, green) = ([36, 66, 132, 40], [176, 48, 40, 40], [38, 112, 66, 40]);
        for (x, c) in [(-0.3, blue), (-0.18, red), (-0.06, green)] {
            self.part(f, tex::FLAT, v3(x, 0.957, 0.05), v3(0.045, 0.008, 0.008), 0.006, c);
        }
        let on = |c: V2| move |q: V2| f.point(v3(c.x + q.x, c.y + q.y, 0.0275));
        for (word, x, y, h, ink) in [
            ("KUTU", -0.6, 1.62, 0.05, blue),
            ("MODEM", -0.13, 1.62, 0.05, blue),
            ("EV", 0.3, 1.62, 0.05, blue),
            ("HAT", 0.62, 1.78, 0.055, red),
            ("SINAMA", 0.6, 1.64, 0.04, green),
            ("ÖLÇÜM", 0.6, 1.53, 0.04, green),
            ("YAYIN", 0.6, 1.42, 0.04, blue),
            ("41-46", -0.36, 1.2, 0.07, red),
        ] {
            self.m.append(&crate::wear::script(word, h, ink, on(v2(x, y))), Xf::ID, None);
        }
        let mut line = |a: (f32, f32), b: (f32, f32), ink: [u8; 4]| {
            let (a, b) = (v2(a.0, a.1), v2(b.0, b.1));
            let n = (b - a).norm().perp() * 0.0035;
            self.m.quad(tex::FLAT, [a - n, b - n, b + n, a + n].map(|p| f.point(v3(p.x, p.y, 0.0275))), [[0.0; 2]; 4], ink);
        };
        for (x, w) in [(-0.6, 0.14), (-0.13, 0.17), (0.3, 0.1)] {
            let (l, r, t, b) = (x - w, x + w, 1.71, 1.58);
            for (p, q) in [((l, b), (r, b)), ((r, b), (r, t)), ((r, t), (l, t)), ((l, t), (l, b))] {
                line(p, q, blue);
            }
        }
        for (a, b) in [(-0.45, -0.31), (0.05, 0.19)] {
            line((a, 1.645), (b, 1.645), red);
            line((b, 1.645), (b - 0.03, 1.665), red);
            line((b, 1.645), (b - 0.03, 1.625), red);
        }
        // A curve of measurements over its two axes.
        line((-0.7, 1.07), (-0.05, 1.07), blue);
        line((-0.7, 1.07), (-0.7, 1.45), blue);
        for (a, b) in [((-0.68, 1.1), (-0.55, 1.14)), ((-0.55, 1.14), (-0.42, 1.31)), ((-0.42, 1.31), (-0.27, 1.38)), ((-0.27, 1.38), (-0.08, 1.4))] {
            line(a, b, green);
        }
        for y in [1.65, 1.54] {
            line((0.42, y + 0.01), (0.44, y - 0.01), green);
            line((0.44, y - 0.01), (0.475, y + 0.035), green);
        }
        for dx in [-0.38, 0.38] {
            let p = f.point(v3(dx, 0.0, 0.62));
            self.spots.push((p, yaw_of((-face).at(0.0))));
        }
    }
    /// A small cupboard with a coffee machine and clean glasses.
    fn coffee(&mut self, at: V2, face: V2) {
        let f = self.piece(at, face, v2(0.42, 0.17));
        self.part(f, tex::WOOD, v3(0.0, 0.42, 0.17), v3(0.42, 0.42, 0.16), 0.012, WALNUT);
        self.part(f, tex::STONE, v3(0.0, 0.855, 0.17), v3(0.44, 0.016, 0.175), 0.01, [214, 208, 198, 150]);
        for x in [-0.205, 0.205] {
            self.part(f, tex::WOOD, v3(x, 0.43, 0.332), v3(0.19, 0.36, 0.008), 0.006, OAK);
            self.part(f, tex::METAL, v3(x * 0.25, 0.5, 0.346), v3(0.006, 0.05, 0.006), 0.005, [180, 182, 184, 160]);
        }
        let (dark, steel) = ([46, 48, 52, 140], [176, 180, 184, 170]);
        self.part(f, tex::FLAT, v3(-0.16, 1.03, 0.1), v3(0.13, 0.16, 0.07), 0.02, dark);
        self.part(f, tex::FLAT, v3(-0.16, 1.15, 0.18), v3(0.13, 0.045, 0.1), 0.02, dark);
        self.part(f, tex::METAL, v3(-0.16, 0.884, 0.2), v3(0.12, 0.012, 0.09), 0.006, steel);
        self.part(f, tex::METAL, v3(-0.16, 1.095, 0.22), v3(0.022, 0.018, 0.022), 0.01, steel);
        self.part(f, tex::FLAT, v3(-0.08, 1.16, 0.281), v3(0.012, 0.012, 0.002), 0.002, [120, 196, 140, 255]);
        let glass = crate::brew::tea_glass(0.0);
        for (x, z) in [(0.1, 0.1), (0.2, 0.1), (0.3, 0.1), (0.15, 0.2), (0.25, 0.2)] {
            self.m.append(&glass, Xf { t: f.point(v3(x, 0.871, z)), ..f }, None);
        }
        self.spots.push((f.point(v3(0.0, 0.0, 0.72)), yaw_of((-face).at(0.0))));
    }
    pub fn cooler(&mut self, at: V2, face: V2) {
        let f = Self::hang(at, face);
        let y = (self.h - 0.36).min(2.42);
        let white = [238, 239, 238, 170];
        self.part(f, tex::FLAT, v3(0.0, y, 0.1), v3(0.42, 0.14, 0.1), 0.045, white);
        self.part(f, tex::FLAT, v3(0.0, y - 0.128, 0.12), v3(0.37, 0.012, 0.06), 0.006, [52, 56, 60, 120]);
        self.part(f, tex::FLAT, v3(0.33, y + 0.02, 0.2), v3(0.025, 0.006, 0.002), 0.002, [120, 196, 180, 255]);
        self.supply(Fit::Cooler, f.point(v3(0.0, y - 0.115, 0.185)), face, false);
    }
    fn fan(&mut self, c: V2, face: V2) {
        let f = Self::hang(c, face);
        self.solid.push([c.x - 0.16, c.y - 0.16, c.x + 0.16, c.y + 0.16]);
        let col = [66, 74, 78, 170];
        let y = |h: f32, r: f32| (c.at(h), r);
        self.m.tube(tex::FLAT, &[y(0.0, 0.19), y(0.025, 0.185), y(0.04, 0.05), y(0.06, 0.018), y(0.7, 0.016), y(0.72, 0.024), y(0.75, 0.024), y(0.76, 0.012), y(1.08, 0.012)], 22, col, true);
        let hub = f.point(v3(0.0, 1.16, 0.0));
        self.m.tube(tex::FLAT, &[(hub - f.z * 0.12, 0.03), (hub - f.z * 0.1, 0.06), (hub, 0.065), (hub + f.z * 0.01, 0.0)], 18, col, false);
        self.supply(Fit::Fan, hub + f.z * 0.07, face, false);
    }
    /// Boiler with its flue and pipes; the family flat's has the meters beside it.
    fn boiler(&mut self, at: V2, face: V2, meter: bool) {
        let f = Self::hang(at, face);
        let white = [236, 237, 235, 170];
        self.part(f, tex::FLAT, v3(0.0, 1.62, 0.15), v3(0.2, 0.35, 0.14), 0.02, white);
        self.part(f, tex::FLAT, v3(0.0, 1.33, 0.288), v3(0.19, 0.05, 0.006), 0.004, [70, 76, 82, 200]);
        self.part(f, tex::FLAT, v3(0.0, 1.335, 0.296), v3(0.05, 0.022, 0.002), 0.002, [120, 200, 170, 255]);
        self.part(f, tex::FLAT, v3(0.0, 1.43, 0.289), v3(0.06, 0.018, 0.004), 0.004, [30, 32, 36, 230]);
        let mut pipe = |pts: &[V3], r: f32, col: [u8; 4]| {
            let path: Vec<(V3, f32)> = pts.iter().map(|p| (f.point(*p), r)).collect();
            self.m.tube(tex::FLAT, &path, 10, col, true);
        };
        pipe(&[v3(0.0, 1.95, 0.14), v3(0.0, 2.2, 0.14), v3(0.0, 2.2, 0.0)], 0.05, white);
        let (copper, yellow) = ([176, 108, 70, 210], [214, 170, 40, 140]);
        for x in [-0.14, -0.07, 0.07] {
            pipe(&[v3(x, 1.3, 0.12), v3(x, 0.96, 0.12), v3(x, 0.96, 0.0)], 0.011, copper);
        }
        let end = if meter { -0.78 } else { 0.32 };
        pipe(&[v3(0.0, 1.3, 0.08), v3(0.0, 1.12, 0.08), v3(end, 1.12, 0.08), v3(end, if meter { 1.02 } else { 0.0 }, 0.08)], 0.013, yellow);
        self.supply(Fit::Boiler, f.point(v3(0.0, 1.62, 0.3)), face, false);
        if meter {
            // Gas in its yellow case, power and water beside it, each with its counter.
            for (x, w, col) in [(-0.78, 0.13, [206, 204, 196, 120]), (-1.08, 0.1, [226, 228, 228, 170]), (-1.3, 0.06, [48, 84, 128, 170])] {
                self.part(f, tex::FLAT, v3(x, 0.9, 0.08), v3(w, 0.12, 0.07), 0.02, col);
                self.part(f, tex::FLAT, v3(x, 0.93, 0.151), v3(w * 0.62, 0.02, 0.002), 0.002, BLACK);
                for k in 0..4 {
                    self.part(f, tex::FLAT, v3(x + (k as f32 - 1.5) * w * 0.27, 0.93, 0.1535), v3(w * 0.05, 0.01, 0.001), 0.001, [230, 230, 222, 160]);
                }
            }
            let valve = f.point(v3(-0.42, 1.12, 0.095));
            self.part(Xf { t: valve, ..f }, tex::FLAT, v3(0.0, 0.0, 0.02), v3(0.045, 0.009, 0.007), 0.005, [186, 46, 36, 180]);
            self.supply(Fit::Meter, f.point(v3(-1.0, 0.95, 0.16)), face, false);
        }
    }
    fn fuse_box(&mut self, at: V2, face: V2) {
        let f = Self::hang(at, face);
        self.part(f, tex::FLAT, v3(0.0, 1.65, 0.035), v3(0.19, 0.14, 0.035), 0.012, [226, 227, 225, 150]);
        self.part(f, tex::FLAT, v3(0.0, 1.65, 0.071), v3(0.165, 0.05, 0.002), 0.002, [70, 74, 78, 160]);
        for k in 0..7 {
            self.part(f, tex::FLAT, v3(-0.135 + k as f32 * 0.045, 1.65, 0.076), v3(0.018, 0.04, 0.004), 0.003, [236, 236, 232, 160]);
            self.part(f, tex::FLAT, v3(-0.135 + k as f32 * 0.045, 1.66, 0.083), v3(0.006, 0.012, 0.004), 0.003, if k == 0 { [178, 44, 36, 160] } else { [44, 48, 54, 160] });
        }
        self.supply(Fit::Fuse, f.point(v3(0.0, 1.65, 0.09)), face, true);
    }
    /// Panel radiator below a window.
    fn radiator(&mut self, x: f32, z: f32, half: f32) {
        let f = Self::hang(v2(x, z), v2(0.0, -1.0));
        let white = [234, 234, 230, 130];
        self.part(f, tex::FLAT, v3(0.0, 0.43, 0.06), v3(half, 0.28, 0.035), 0.012, white);
        let n = (half * 2.0 / 0.05) as i32;
        for k in 0..n {
            self.part(f, tex::FLAT, v3(-half + (k as f32 + 0.5) * half * 2.0 / n as f32, 0.43, 0.096), v3(0.014, 0.25, 0.006), 0.005, white);
        }
        let end = f.point(v3(half + 0.03, 0.2, 0.06));
        self.m.tube(tex::FLAT, &[(end - f.x * 0.04, 0.012), (end, 0.012), (end - UP * 0.2, 0.012)], 8, STEEL, true);
        self.m.tube(tex::FLAT, &[(end, 0.02), (end + f.x * 0.05, 0.022)], 12, white, true);
    }
    fn wardrobe(&mut self, at: V2, face: V2, w: f32) {
        let f = self.piece(at, face, v2(w * 0.5, 0.29));
        let col = self.r.pick(&[OAK, WALNUT, CREAM]);
        self.part(f, tex::WOOD, v3(0.0, 1.04, 0.28), v3(w * 0.5, 1.02, 0.27), 0.012, col);
        let n = (w / 0.5).round().max(1.0);
        for i in 0..n as i32 {
            let x = -w * 0.5 + (i as f32 + 0.5) * w / n;
            self.part(f, tex::WOOD, v3(x, 1.06, 0.555), v3(w / n * 0.5 - 0.008, 0.96, 0.01), 0.008, shade(col, 1.08));
            self.part(f, tex::FLAT, v3(x + if i % 2 == 0 { 0.18 } else { -0.18 }, 1.05, 0.58), v3(0.007, 0.08, 0.01), 0.006, STEEL);
        }
        self.add(Fit::Wardrobe, f.point(v3(0.0, 1.1, 0.6)), yaw_of(face.at(0.0)));
    }
    /// A barber's place at the left wall: mirror, ledge with bottles, basin and the chair facing it.
    fn station(&mut self, at: V2) {
        let f = self.piece(at, v2(1.0, 0.0), v2(0.7, 0.2));
        self.part(f, tex::WOOD, v3(0.0, 0.82, 0.17), v3(0.72, 0.03, 0.17), 0.012, WALNUT);
        self.part(f, tex::WOOD, v3(0.0, 0.42, 0.13), v3(0.68, 0.37, 0.12), 0.012, WALNUT);
        self.part(f, tex::WOOD, v3(0.0, 1.52, 0.02), v3(0.56, 0.6, 0.018), 0.012, OAK);
        // Dark, glossy glass picks up the lights of the shop.
        self.part(f, tex::FLAT, v3(0.0, 1.52, 0.036), v3(0.52, 0.56, 0.006), 0.004, [66, 78, 84, 236]);
        for (i, c) in [[52, 104, 146, 200], [186, 142, 62, 200], [230, 230, 224, 150], [142, 46, 40, 200], [66, 110, 82, 200]].into_iter().enumerate() {
            let b = f.point(v3(-0.56 + i as f32 * 0.085, 0.85, 0.14 + (i % 2) as f32 * 0.07));
            self.m.tube(tex::FLAT, &[(b, 0.026), (b + UP * 0.12, 0.026), (b + UP * 0.145, 0.01), (b + UP * 0.18, 0.01)], 10, c, true);
        }
        for (x, l) in [(0.36, 0.09), (0.41, 0.075), (0.46, 0.085)] {
            self.part(f, tex::FLAT, v3(x, 0.857, 0.2), v3(0.012, 0.004, l), 0.004, if l > 0.08 { STEEL } else { BLACK });
        }
        let c = self.piece(at + v2(1.12, 0.0), v2(-1.0, 0.0), v2(0.32, 0.1));
        let o = c.point(v3(0.0, 0.0, -0.2));
        self.m.tube(tex::FLAT, &[(o, 0.27), (o + UP * 0.03, 0.26), (o + UP * 0.05, 0.06), (o + UP * 0.42, 0.05), (o + UP * 0.43, 0.13)], 20, STEEL, true);
        let hide = [112, 34, 30, 170];
        self.part(c, tex::FABRIC, v3(0.0, 0.5, -0.2), v3(0.255, 0.07, 0.25), 0.045, hide);
        let back = Xf { t: c.point(v3(0.0, 0.85, -0.47)), ..c.then(Xf::axis(v3(1.0, 0.0, 0.0), -0.2)) };
        self.part(back, tex::FABRIC, V3::default(), v3(0.235, 0.3, 0.055), 0.045, hide);
        self.part(back, tex::FABRIC, v3(0.0, 0.39, 0.0), v3(0.12, 0.06, 0.04), 0.035, hide);
        for s in [-1.0, 1.0] {
            self.part(c, tex::FABRIC, v3(s * 0.3, 0.76, -0.2), v3(0.045, 0.028, 0.22), 0.025, hide);
            self.m.tube(tex::FLAT, &[(c.point(v3(s * 0.3, 0.45, -0.24)), 0.02), (c.point(v3(s * 0.3, 0.74, -0.2)), 0.02)], 8, STEEL, true);
            self.m.tube(tex::FLAT, &[(c.point(v3(s * 0.16, 0.42, 0.04)), 0.014), (c.point(v3(s * 0.16, 0.2, 0.24)), 0.014)], 8, STEEL, true);
        }
        self.part(c, tex::FLAT, v3(0.0, 0.19, 0.27), v3(0.2, 0.012, 0.09), 0.01, STEEL);
        // The seat itself: whoever sits looks into the mirror.
        self.add(Fit::Barber, c.point(v3(0.0, 0.66, -0.24)), yaw_of(v3(-1.0, 0.0, 0.0)));
    }
    pub fn shelf(&mut self, at: V2, face: V2, w: f32, h: f32, goods: u32) {
        let f = self.piece(at, face, v2(w * 0.5, 0.2));
        let col = if goods == 1 { [206, 206, 202, 90] } else { WALNUT };
        for s in [-1.0, 1.0] {
            self.part(f, tex::WOOD, v3(s * (w * 0.5 - 0.015), h * 0.5, 0.18), v3(0.015, h * 0.5, 0.18), 0.006, col);
        }
        let rows = (h / 0.4) as i32;
        for j in 0..=rows {
            let y = 0.08 + j as f32 * (h - 0.1) / rows as f32;
            self.part(f, tex::WOOD, v3(0.0, y, 0.18), v3(w * 0.5, 0.012, 0.175), 0.008, col);
            if j == rows {
                break;
            }
            let mut x = -w * 0.5 + 0.06;
            while x < w * 0.5 - 0.1 {
                let c = [[176, 58, 44, 90], [54, 92, 118, 90], [206, 172, 92, 90], [92, 122, 82, 90], [222, 214, 196, 90], [84, 62, 88, 90]].at(self.r.below(6));
                match goods {
                    1 => {
                        let r = self.r.range(0.035, 0.055);
                        let t = self.r.range(0.12, 0.26);
                        let p = f.point(v3(x + r, y + 0.013, 0.24));
                        if self.r.chance(0.5) {
                            self.m.tube(tex::FLAT, &[(p, r), (p + UP * (t * 0.7), r), (p + UP * (t * 0.85), r * 0.45), (p + UP * t, r * 0.4)], 8, c, true);
                        } else {
                            self.part(f, tex::FLAT, v3(x + r, y + 0.013 + t * 0.5, 0.24), v3(r, t * 0.5, 0.07), 0.008, c);
                        }
                        x += r * 2.0 + 0.015;
                    }
                    // Boxed goods with a pale label.
                    2 => {
                        let (r, t) = (self.r.range(0.06, 0.13), self.r.range(0.07, 0.15));
                        let r = r.min((w * 0.5 - 0.03 - x) * 0.5);
                        self.part(f, tex::FLAT, v3(x + r, y + 0.013 + t, 0.19), v3(r, t, 0.13), 0.006, shade(c, 0.9));
                        self.part(f, tex::FLAT, v3(x + r, y + 0.013 + t, 0.321), v3(r * 0.7, t * 0.4, 0.0012), 0.001, [238, 236, 228, 60]);
                        x += r * 2.0 + 0.02;
                    }
                    _ => {
                        let t = self.r.range(0.015, 0.03);
                        let hh = self.r.range(0.11, 0.155);
                        if self.r.chance(0.85) {
                            self.part(f, tex::FLAT, v3(x + t, y + 0.013 + hh, 0.2), v3(t, hh, 0.09), 0.004, c);
                        }
                        x += t * 2.0 + 0.004;
                    }
                }
            }
        }
    }
    pub fn plant(&mut self, c: V2) {
        let o = c.at(0.0);
        self.solid.push([c.x - 0.18, c.y - 0.18, c.x + 0.18, c.y + 0.18]);
        self.m.tube(tex::PLASTER, &[(o, 0.12), (o + UP * 0.28, 0.17), (o + UP * 0.31, 0.18), (o + UP * 0.31, 0.15), (o + UP * 0.27, 0.0)], 12, [176, 104, 72, 40], false);
        for i in 0..11 {
            let a = i as f32 * 2.4 + self.r.f();
            let l = self.r.range(0.35, 0.75);
            let d = v3(a.cos(), 0.0, a.sin());
            let s = d.cross(UP) * self.r.range(0.035, 0.06);
            let p = [o + UP * 0.28, o + d * (l * 0.25) + UP * (0.28 + l * 0.7), o + d * (l * 0.6) + UP * (0.25 + l), o + d * l * 0.9 + UP * (0.15 + l * 0.8)];
            for w in 0..3usize {
                let (p0, p1) = (p.at(w), p.at(w + 1));
                let (k0, k1) = ([0.3, 1.0, 0.8, 0.05].at(w), [0.3, 1.0, 0.8, 0.05].at(w + 1));
                let g = [58, 98 + (i * 5) as u8, 52, 70];
                self.m.quad(tex::FLAT, [p0 - s * k0, p0 + s * k0, p1 + s * k1, p1 - s * k1], [[0.0; 2]; 4], g);
                self.m.quad(tex::FLAT, [p0 + s * k0, p0 - s * k0, p1 - s * k1, p1 + s * k1], [[0.0; 2]; 4], shade(g, 0.8));
            }
        }
    }
    fn rug(&mut self, c: V2, h: V2) {
        let base = self.r.pick(&[[126, 44, 38, 10], [52, 70, 92, 10], [150, 120, 80, 10]]);
        for (k, col) in [(1.0, base), (0.86, [204, 186, 150, 10]), (0.8, shade(base, 0.8)), (0.42, [188, 150, 92, 10]), (0.36, base)] {
            let y = 0.006 + (1.0 - k) * 0.008;
            let (x, z) = (h.x - (1.0 - k) * h.y.min(h.x), h.y - (1.0 - k) * h.y.min(h.x));
            self.m.quad(
                tex::FABRIC,
                [v3(c.x - x, y, c.y + z), v3(c.x + x, y, c.y + z), v3(c.x + x, y, c.y - z), v3(c.x - x, y, c.y - z)],
                [[0.0, 0.0], [x * 2.0, 0.0], [x * 2.0, z * 2.0], [0.0, z * 2.0]],
                col,
            );
        }
    }
    pub fn picture(&mut self, at: V2, face: V2, w: f32, h: f32) {
        let z = face.norm().at(0.0);
        let f = Xf { x: v2(z.z, -z.x).at(0.0), y: UP, z, t: at.at(1.6) + z * 0.02 };
        soft(&mut self.m, tex::WOOD, f, v3(w * 0.5, h * 0.5, 0.018), 0.012, WALNUT);
        let sky = self.r.pick(&[[206, 188, 150, 40], [150, 176, 190, 40], [212, 158, 120, 40]]);
        let o = f.t + z * 0.02;
        let (hw, hh) = (w * 0.5 - 0.04, h * 0.5 - 0.04);
        self.m.quad(tex::FLAT, [o - f.x * hw - UP * hh, o + f.x * hw - UP * hh, o + f.x * hw + UP * hh, o - f.x * hw + UP * hh], [[0.0; 2]; 4], sky);
        let at = |x: f32, y: f32, lift: f32| o + z * (0.0012 * lift) + f.x * (hw * x) + UP * (hh * y);
        let ratio = hh / hw;
        let flat = |m: &mut Mesh, pts: &[(f32, f32)], lift: f32, col: [u8; 4]| m.poly(tex::FLAT, &pts.iter().map(|p| at(p.0, p.1, lift)).collect::<Vec<_>>(), 1.0, col);
        let disc = |m: &mut Mesh, c: (f32, f32), r: f32, lift: f32, col: [u8; 4]| {
            let pts: Vec<V3> = (0..18).map(|i| i as f32 / 18.0 * TAU).map(|a| at(c.0 + a.cos() * r * ratio, c.1 + a.sin() * r, lift)).collect();
            m.poly(tex::FLAT, &pts, 1.0, col);
        };
        let m = &mut self.m;
        match hash((f.t.x * 53.0) as u32 ^ ((f.t.z * -37.0) as u32) << 9 ^ (w * 100.0) as u32) % 5 {
            0 => {
                // A sail off the coast.
                flat(m, &[(-1.0, -1.0), (1.0, -1.0), (1.0, -0.15), (-1.0, -0.15)], 1.0, [58, 104, 122, 60]);
                flat(m, &[(-1.0, -1.0), (1.0, -1.0), (1.0, -0.72), (0.2, -0.62), (-1.0, -0.78)], 2.0, [44, 82, 98, 60]);
                disc(m, (0.52, 0.42), 0.2, 1.0, [236, 206, 142, 40]);
                flat(m, &[(-0.38, -0.4), (0.12, -0.4), (0.22, -0.26), (-0.46, -0.26)], 3.0, [112, 58, 42, 60]);
                flat(m, &[(-0.13, -0.22), (0.16, -0.22), (-0.13, 0.52)], 3.0, [238, 232, 218, 40]);
                flat(m, &[(-0.17, -0.2), (-0.17, 0.4), (-0.4, -0.2)], 3.0, [206, 98, 66, 40]);
            }
            1 => {
                // Quinces and a jug on a table.
                flat(m, &[(-1.0, -1.0), (1.0, -1.0), (1.0, -0.3), (-1.0, -0.3)], 1.0, [132, 92, 62, 50]);
                flat(m, &[(-0.52, -0.48), (-0.12, -0.48), (-0.02, -0.12), (-0.16, 0.28), (-0.14, 0.5), (-0.5, 0.5), (-0.48, 0.28), (-0.62, -0.12)], 2.0, [66, 96, 112, 70]);
                for (i, c) in [(0.18, -0.4), (0.44, -0.46), (0.33, -0.2)].into_iter().enumerate() {
                    disc(m, c, 0.19, 3.0 + i as f32, shade([206, 158, 56, 60], 1.0 - i as f32 * 0.09));
                }
            }
            2 => {
                // Gabled houses along a quay.
                flat(m, &[(-1.0, -1.0), (1.0, -1.0), (1.0, -0.56), (-1.0, -0.56)], 1.0, [70, 98, 112, 60]);
                for (i, col) in [[198, 116, 78, 40], [222, 190, 132, 40], [120, 142, 136, 40], [178, 82, 66, 40], [214, 204, 184, 40]].into_iter().enumerate() {
                    let (x, top) = (-0.96 + i as f32 * 0.385, 0.1 + 0.22 * unit(hash(i as u32 * 7 + 3)));
                    flat(m, &[(x, -0.58), (x + 0.37, -0.58), (x + 0.37, top), (x + 0.185, top + 0.3), (x, top)], 2.0, col);
                    for (wx, wy) in [(0.07, -0.12), (0.22, -0.12), (0.07, -0.42), (0.22, -0.42)] {
                        flat(m, &[(x + wx, wy), (x + wx + 0.08, wy), (x + wx + 0.08, wy + 0.17), (x + wx, wy + 0.17)], 3.0, [54, 60, 70, 90]);
                    }
                }
            }
            3 => {
                // Kilim diamonds.
                flat(m, &[(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)], 1.0, [138, 52, 44, 30]);
                for i in 0..3 {
                    let x = (i as f32 - 1.0) * 0.62;
                    for (k, col) in [(0.78, [222, 206, 172, 30]), (0.58, [46, 70, 92, 30]), (0.34, [204, 150, 66, 30]), (0.14, [138, 52, 44, 30])].into_iter().enumerate() {
                        let (r, col) = col;
                        flat(m, &[(x, -r), (x + r * 0.38, 0.0), (x, r), (x - r * 0.38, 0.0)], 2.0 + k as f32, col);
                    }
                }
            }
            _ => self.hills(o, f, hw, hh, w),
        }
    }
    fn hills(&mut self, o: V3, f: Xf, hw: f32, hh: f32, w: f32) {
        let z = f.z;
        for k in 0..3 {
            let col = shade([96, 112, 104, 40], 1.2 - k as f32 * 0.3);
            let y = |t: f32, s: &Self| -hh + hh * (0.9 - k as f32 * 0.32) * (0.6 + 0.6 * noise(t * 3.0 + k as f32 * 9.0, w * 31.0, s.r.0 & 0xff, 0));
            for i in 0..8 {
                let (a, b) = (i as f32 / 8.0, (i + 1) as f32 / 8.0);
                let p = |t: f32, yy: f32| o + z * (0.001 * (k + 1) as f32) + f.x * (hw * (t * 2.0 - 1.0)) + UP * yy;
                let (ya, yb) = (y(a, self), y(b, self));
                self.m.quad(tex::FLAT, [p(a, -hh), p(b, -hh), p(b, yb), p(a, ya)], [[0.0; 2]; 4], col);
            }
        }
    }
    /// The wedding photo above the bed: the two of them, small in a wide frame.
    fn wedding(&mut self, at: V2, face: V2) {
        let f = Self::hang(at, face);
        let f = Xf { t: f.point(v3(0.0, 1.72, 0.018)), ..f };
        soft(&mut self.m, tex::WOOD, f, v3(0.32, 0.25, 0.016), 0.01, [196, 158, 92, 180]);
        // Takes the draw the plain picture would, so the rest of the room keeps its colours.
        self.r.u32();
        let m = &mut self.m;
        let mut shape = |pts: &[(f32, f32)], lift: f32, col: [u8; 4]| m.poly(tex::FLAT, &pts.iter().map(|p| f.point(v3(p.0, p.1, 0.0168 + lift * 0.0007))).collect::<Vec<_>>(), 1.0, col);
        shape(&[(-0.29, -0.22), (0.29, -0.22), (0.29, 0.22), (-0.29, 0.22)], 0.0, [240, 238, 230, 60]);
        shape(&[(-0.24, -0.17), (0.24, -0.17), (0.24, 0.17), (-0.24, 0.17)], 1.0, [150, 160, 154, 90]);
        shape(&[(-0.24, -0.17), (0.24, -0.17), (0.24, -0.09), (-0.24, -0.09)], 2.0, [112, 108, 96, 90]);
        let ring = |c: (f32, f32), rx: f32, ry: f32| -> Vec<(f32, f32)> { (0..18).map(|i| (i as f32 / 18.0 * TAU).sin_cos()).map(|(s, k)| (c.0 + k * rx, c.1 + s * ry)).collect() };
        let skin = [200, 160, 132, 80];
        // Selim in a dark suit, Defne in a plain white dress.
        shape(&[(-0.125, -0.17), (-0.02, -0.17), (-0.012, 0.03), (-0.045, 0.058), (-0.095, 0.058), (-0.132, 0.028)], 3.0, [36, 42, 54, 90]);
        shape(&[(-0.082, 0.0), (-0.07, -0.035), (-0.058, 0.0), (-0.056, 0.058), (-0.084, 0.058)], 4.0, [232, 230, 224, 90]);
        shape(&ring((-0.07, 0.094), 0.024, 0.032), 5.0, skin);
        shape(&[(-0.096, 0.098), (-0.044, 0.098), (-0.046, 0.122), (-0.07, 0.133), (-0.094, 0.12)], 6.0, [40, 34, 30, 90]);
        shape(&ring((0.052, 0.045), 0.034, 0.058), 3.0, [74, 52, 38, 90]);
        shape(&[(-0.002, -0.17), (0.12, -0.17), (0.082, -0.03), (0.088, 0.026), (0.066, 0.038), (0.038, 0.038), (0.018, 0.026), (0.026, -0.03)], 4.0, [244, 242, 236, 90]);
        shape(&ring((0.052, 0.07), 0.021, 0.029), 5.0, skin);
        shape(&[(0.028, 0.078), (0.076, 0.078), (0.072, 0.1), (0.052, 0.107), (0.032, 0.1)], 6.0, [74, 52, 38, 90]);
        shape(&ring((0.02, -0.035), 0.017, 0.015), 7.0, [196, 82, 74, 80]);
    }
}

/// Parts that move by themselves, around the local z axis or hinged along x.
fn moving() -> [Mesh; 3] {
    let mut blades = Mesh::default();
    let hub = v3(0.0, 0.0, -0.02);
    blades.tube(tex::FLAT, &[(hub + v3(0.0, 0.0, 0.03), 0.035), (hub - v3(0.0, 0.0, 0.02), 0.03), (hub - v3(0.0, 0.0, 0.028), 0.0)], 16, STEEL, false);
    for k in 0..4 {
        let turn = Xf::axis(v3(0.0, 0.0, 1.0), k as f32 * PI * 0.5);
        for i in 0..6 {
            let edge = |i: i32, s: f32| {
                let t = i as f32 / 6.0;
                let wide = 0.03 + 0.055 * (t * PI * 0.9).sin();
                turn.point(v3(s * wide + t * 0.03, 0.03 + t * 0.165, s * 0.022 - 0.01))
            };
            let p = [edge(i, -1.0), edge(i, 1.0), edge(i + 1, 1.0), edge(i + 1, -1.0)];
            let col = [126, 158, 164, 170];
            blades.quad(tex::FLAT, p, [[0.0; 2]; 4], col);
            blades.quad(tex::FLAT, [p[1], p[0], p[3], p[2]], [[0.0; 2]; 4], col);
        }
    }
    // The cage turns along with the blades; round as it is, nobody can tell.
    for (r, z) in [(0.225, 0.0), (0.2, -0.045), (0.14, -0.065), (0.07, -0.072), (0.2, 0.05), (0.12, 0.066)] {
        let ring: Vec<(V3, f32)> = (0..=28).map(|i| (v3((i as f32 / 28.0 * TAU).cos() * r, (i as f32 / 28.0 * TAU).sin() * r, z - 0.01), 0.0028)).collect();
        blades.tube(tex::FLAT, &ring, 4, STEEL, false);
    }
    for i in 0..24 {
        let (s, c) = (i as f32 / 24.0 * TAU).sin_cos();
        let p = |r: f32, z: f32| (v3(c * r, s * r, z - 0.01), 0.0018);
        blades.tube(tex::FLAT, &[p(0.03, -0.074), p(0.14, -0.066), p(0.2, -0.046), p(0.226, 0.0), p(0.2, 0.051), p(0.06, 0.07)], 3, STEEL, false);
    }
    let mut wash = Mesh::default();
    for (i, col) in [[176, 92, 70, 40], [92, 118, 142, 40], [222, 216, 200, 40], [74, 92, 78, 40], [200, 160, 84, 40]].into_iter().enumerate() {
        let a = i as f32 * 0.55 - 2.6;
        soft(&mut wash, tex::FABRIC, Xf::axis(v3(0.0, 0.0, 1.0), a).then(Xf::at(v3(0.085, 0.0, 0.0085))), v3(0.045, 0.05, 0.012), 0.011, col);
    }
    let mut louvre = Mesh::default();
    soft(&mut louvre, tex::FLAT, Xf::at(v3(0.0, -0.012, 0.045)), v3(0.37, 0.004, 0.045), 0.003, [238, 239, 238, 170]);
    [blades, wash, louvre]
}
/// Key of the saved switches of a flat; those of the hall go by the floor alone.
fn rooms(floor: u32, unit: Option<usize>) -> u32 {
    unit.map_or(floor, |k| floor + (k as u32 + 1) * 100)
}
pub fn floor_y(b: &Building, floor: u32) -> f32 {
    b.y + if floor == 0 { 0.0 } else { b.ground + (floor - 1) as f32 * b.floor }
}

impl Plan {
    /// The way in from the street of a block of flats, with its letter boxes.
    pub fn lobby(&mut self, q: Rect, door: f32, paint: [u8; 4]) {
        self.pave(q, tex::TILE, 1.2, [214, 206, 192, 140]);
        self.roof(q);
        let front = q.z1;
        let (a, c) = ((door - 1.9).max(q.x0 + 0.5), (door + 1.9).min(q.x1 - 0.5));
        for z in [front - 2.4, lerp(q.z0, front, 0.25)] {
            self.lamp(v2((a + c) * 0.5, z), v2(c - 0.075, z + 0.6), false);
        }
        for (a, b) in [(v2(a, q.z0), v2(a, front)), (v2(c, q.z0), v2(c, front)), (v2(q.x0, q.z0), v2(a, q.z0)), (v2(c, q.z0), v2(q.x1, q.z0))] {
            self.partition(a, b, [paint; 2], &[], false);
        }
        let f = Xf { x: v3(0.0, 0.0, -1.0), y: UP, z: v3(1.0, 0.0, 0.0), t: v3(a + 0.08, 1.3, front - 2.2) };
        for i in 0..4 {
            for j in 0..4 {
                soft(&mut self.m, tex::METAL, Xf { t: f.point(v3(i as f32 * 0.3 - 0.45, j as f32 * 0.2, 0.08)), ..f }, v3(0.145, 0.095, 0.08), 0.01, [226, 214, 188, 60]);
            }
        }
        // Bells and names of everybody upstairs.
        let n = f.point(v3(-0.05, 0.92, 0.0)) + v3(0.01, 0.0, 1.25);
        self.part(Xf { t: n, ..f }, tex::METAL, V3::default(), v3(0.16, 0.22, 0.012), 0.008, STEEL);
        for i in 0..10 {
            let o = Xf { t: n, ..f }.then(Xf::at(v3(if i % 2 == 0 { -0.075 } else { 0.075 }, 0.15 - (i / 2) as f32 * 0.075, 0.014)));
            self.part(o, tex::FLAT, v3(-0.01, 0.0, 0.0), v3(0.042, 0.014, 0.003), 0.002, CREAM);
            self.part(o, tex::FLAT, v3(0.05, 0.0, 0.0), v3(0.009, 0.009, 0.005), 0.004, BLACK);
        }
        self.last.push(Fixture { kind: Fit::Names, pos: n, yaw: 0.0, on: false, lamp: V3::default(), amount: 0.0 });
        self.plant(v2(c - 0.4, front - 0.6));
        self.rug(v2(door, front - 1.5), v2(0.7, 0.9));
        self.picture(v2(c - 0.07, front - 3.0), v2(-1.0, 0.0), 0.9, 0.6);
    }
    /// A narrow lane with a table at the near end and a paper target before a bank of sand at the far one.
    fn lane(&mut self, main: Rect, side: f32) {
        let (near, mid) = (main.z1 - 2.1, (main.x0 + side) * 0.5);
        self.partition(v2(side, main.z0), v2(side, near), [[222, 218, 208, 30]; 2], &[], false);
        let f = Xf::at(v3(mid, 0.0, near - 0.25));
        let half = (side - main.x0) * 0.5 - 0.08;
        self.part(f, tex::WOOD, v3(0.0, 0.94, 0.0), v3(half, 0.03, 0.24), 0.01, OAK);
        for x in [-half + 0.05, half - 0.05] {
            self.part(f, tex::WOOD, v3(x, 0.46, 0.0), v3(0.04, 0.46, 0.2), 0.01, WALNUT);
        }
        self.solid.push([main.x0, near - 0.5, side, near]);
        let end = main.z0 + 0.5;
        self.part(Xf::at(v3(mid, 0.0, main.z0 + 0.2)), tex::PLASTER, v3(0.0, 1.0, 0.0), v3(half + 0.04, 1.0, 0.16), 0.05, [176, 150, 106, 10]);
        let mark = v3(mid, 1.5, end);
        self.part(Xf::at(mark), tex::FLAT, v3(0.0, 0.0, -0.012), v3(0.27, 0.27, 0.008), 0.002, [150, 116, 78, 20]);
        self.part(Xf::at(mark), tex::FLAT, v3(0.0, 0.0, -0.002), v3(0.26, 0.26, 0.002), 0.001, CREAM);
        for k in (1..=10).rev() {
            let r = k as f32 * 0.025;
            let (line, fill) = if k <= 4 { (CREAM, BLACK) } else { (BLACK, CREAM) };
            for (from, to, col) in [(r - 0.025, r - 0.0025, fill), (r - 0.0025, r, line)] {
                for i in 0..28 {
                    let at = |i: u32, r: f32| {
                        let (s, c) = (i as f32 / 28.0 * TAU).sin_cos();
                        mark + v3(c * r, s * r, 0.004)
                    };
                    self.m.quad(tex::FLAT, [at(i, from), at(i, to), at(i + 1, to), at(i + 1, from)], [[0.0; 2]; 4], col);
                }
            }
        }
        for x in [-0.2, 0.2] {
            self.m.tube(tex::FLAT, &[(mark + v3(x, 0.27, -0.01), 0.006), (v3(mid + x, self.h, end - 0.01), 0.006)], 6, STEEL, false);
        }
        self.last.push(Fixture { kind: Fit::Lane, pos: v3(mid, 1.0, near + 0.35), yaw: 0.0, on: false, lamp: mark, amount: 0.0 });
    }
    pub fn street_door(&mut self, door: f32, front: f32) {
        self.m.boxed(tex::WOOD, Xf::at(v3(door, 1.15, front + 0.04)), v3(0.6, 1.15, 0.03), 1.6, [120, 78, 52, 90]);
        self.m.tube(tex::FLAT, &[(v3(door + 0.48, 1.05, front - 0.02), 0.02), (v3(door + 0.48, 1.05, front - 0.07), 0.028)], 8, STEEL, true);
    }
    /// A board on the inner wall, a desk for the teacher and rows of small tables facing them.
    fn classroom(&mut self, r: Rect, words: &str) {
        let mid = r.mid().x;
        let f = Xf::at(v3(mid, 1.55, r.z0 + 0.09));
        self.part(f, tex::WOOD, V3::default(), v3(1.5, 0.68, 0.02), 0.015, OAK);
        self.part(f, tex::FLAT, v3(0.0, 0.0, 0.012), v3(1.44, 0.62, 0.016), 0.01, [34, 66, 54, 30]);
        self.m.append(&crate::wear::sign(words, 0.2, crate::wear::CHALK), Xf { t: f.point(v3(0.0, 0.12, 0.031)), ..f }, None);
        self.table(v2(mid + 1.3, r.z0 + 1.35), v2(0.6, 0.32), 0.74, false);
        self.desks.push((v3(mid - 0.6, 0.0, r.z0 + 0.95), PI, true));
        let cols = (((r.w() - 1.2) / 1.45) as usize).clamp(1, 5);
        let mut z = r.z0 + 3.0;
        while z < r.z1 - 1.3 {
            for i in 0..cols {
                let x = mid + (i as f32 - (cols as f32 - 1.0) * 0.5) * 1.45;
                self.table(v2(x, z), v2(0.5, 0.23), 0.66, false);
                self.chair(v2(x, z + 0.48), v2(0.0, -1.0), OAK);
                self.desks.push((v3(x, 0.0, z + 0.48), 0.0, false));
                self.part(Xf::at(v3(x - 0.12, 0.685, z)), tex::FLAT, V3::default(), v3(0.1, 0.008, 0.075), 0.006, [222, 218, 204, 20]);
            }
            z += 1.45;
        }
        self.clock(v2(mid - 1.85, r.z0 + 0.08), v2(0.0, 1.0), 2.1);
        self.shelf(v2(r.x0 + if r.x0 < 1.0 { 0.02 } else { 0.08 }, r.z1 - 2.6), v2(1.0, 0.0), 1.4, 1.2, 0);
        self.picture(v2(r.x1 - 0.08, r.mid().y), v2(-1.0, 0.0), 1.2, 0.8);
    }
}
/// The short and the long hand, pointing up from the middle of the dial.
fn hands() -> [Mesh; 2] {
    [(0.078, 0.0052, 0.026), (0.116, 0.0034, 0.0295)].map(|(long, wide, z)| {
        let mut m = Mesh::default();
        let ink = [30, 30, 34, 70];
        let p = |x: f32, y: f32| v3(x, y, z);
        m.quad(tex::FLAT, [p(-wide, -0.018), p(wide, -0.018), p(wide * 0.55, long), p(-wide * 0.55, long)], [[0.0; 2]; 4], ink);
        m.tube(tex::FLAT, &[(p(0.0, 0.0), 0.0085), (v3(0.0, 0.0, z + 0.002), 0.008), (v3(0.0, 0.0, z + 0.0021), 0.0)], 14, ink, false);
        m
    })
}
impl Interior {
    /// Corners of the front wall, for somebody standing behind it.
    pub fn opening(&self, eye: V3) -> Option<[V3; 4]> {
        let (mut x0, mut x1, z, h) = (self.lo.x, self.lo.x + self.size.x, self.lo.y, self.size.y);
        let at = self.frame.inv_point(eye);
        match self.hall {
            Some((a, _)) if at.x < a => x1 = a,
            Some((_, b)) if at.x > b => x0 = b,
            _ => {}
        }
        let (mut y0, mut y1) = (0.0, h);
        // Upstairs there is no shop front or door, only what the curtains leave free.
        if self.floor > 0 {
            let mut all = self.drapes.iter().filter_map(Drape::outlook).filter(|g| g[1] > x0 && g[0] < x1);
            let first = all.next().unwrap_or([x0, x0, 0.0, 0.0]);
            [x0, x1, y0, y1] = all.fold(first, |a, g| [a[0].min(g[0]), a[1].max(g[1]), a[2].min(g[2]), a[3].max(g[3])]);
        }
        (at.z < z - 0.15).then(|| [v3(x0, y0, z), v3(x1, y0, z), v3(x1, y1, z), v3(x0, y1, z)].map(|p| self.frame.point(p)))
    }
    pub fn build(b: &Building, floor: u32, set: &Setup, on: &dyn Fn(u32, usize) -> Option<bool>) -> Self {
        let hall_like = matches!(b.usage, Use::Hall | Use::Mosque);
        let h = stairs::height(b, floor);
        let n = b.bays();
        let bw = b.width() / n as f32;
        let Span { first, keep, x0: left, x1: w, d } = Span::of(b, floor);
        let axis = (left + w) * 0.5;
        let front = if floor > 0 { b.over } else { 0.0 } - 0.2;
        let mut p = Plan::new(h, b.id ^ floor.wrapping_mul(0x91));
        let (shared, units) = (set.shared(b, floor), flats::units(b, floor, set.whole));
        let flat = set.unit.filter(|_| shared).and_then(|k| units.get(k)).copied();
        let all = Rect { x0: left, z0: -d, x1: w, z1: front };
        let all = flat.map_or(all, |u| Rect { x0: u.x0, x1: u.x1, ..all });
        let shell = !shared || flat.is_some();
        let paint = p.r.pick(&[[232, 222, 200, 20], [206, 214, 208, 20], [226, 208, 190, 20], [214, 216, 222, 20], [236, 232, 224, 20], [208, 196, 172, 20]]);
        let paint = if b.usage == Use::School { [238, 230, 206, 40] } else { paint };
        let door = b.door();
        let shop = floor == 0 && b.usage.is_shop();
        let mut holes: Vec<Hole> = Vec::new();
        let (first, keep) = flat.map_or((first, keep), |u| (u.first, u.bays));
        for i in (first..first + keep).filter(|_| shell) {
            let (a, c) = (i as f32 * bw, (i + 1) as f32 * bw);
            if floor == 0 && i == n / 2 {
                holes.push((door - 0.62, door + 0.62, 0.0, 2.3));
            } else if shop {
                holes.push(((a + 0.2).max(left + 0.1), (c - 0.2).min(w - 0.1), 0.5, 3.0f32.min(h - 0.2)));
            } else if !hall_like {
                holes.push((a + bw * 0.24, a + bw * 0.76, if floor == 0 { 1.05 } else { 0.85 }, 2.4f32.min(h - 0.2)));
            }
        }
        let front_holes: Vec<Hole> = holes.iter().map(|q| (all.x1 - q.1, all.x1 - q.0, q.2, q.3)).collect();
        for q in holes.iter().filter(|q| q.2 > 0.1) {
            let (cx, cy) = ((q.0 + q.1) * 0.5, (q.2 + q.3) * 0.5);
            let (hx, hy) = ((q.1 - q.0) * 0.5, (q.3 - q.2) * 0.5);
            for (c, s) in [
                (v3(q.0, cy, front), v3(0.03, hy, 0.05)),
                (v3(q.1, cy, front), v3(0.03, hy, 0.05)),
                (v3(cx, q.2, front), v3(hx + 0.03, 0.03, 0.09)),
                (v3(cx, q.3, front), v3(hx + 0.03, 0.03, 0.05)),
                (v3(cx, cy, front), v3(0.02, hy, 0.025)),
            ] {
                p.m.boxed(tex::FLAT, Xf::at(c), s, 1.0, CREAM);
            }
        }
        for (k, q) in holes.iter().enumerate().filter(|(_, q)| q.2 > 0.1) {
            let (kind, own) = match b.usage {
                Use::Home => (Kind::Heavy, p.r.pick(&[[214, 204, 184, 10], [150, 92, 74, 10], [120, 134, 128, 10]])),
                Use::Office | Use::Studio | Use::School | Use::Police | Use::Headman | Use::Post => (Kind::Slats, CREAM),
                _ if floor > 0 => (Kind::Slats, CREAM),
                _ => (Kind::Bare, CREAM),
            };
            p.drapes.push(Drape::new(first + k as u32, [q.0, q.1, q.2, q.3.min(h - 0.24)], front, own, kind));
        }
        let mat = if hall_like && b.usage == Use::Hall { tex::CONCRETE } else { tex::PLASTER };
        if shell {
            p.wall(v2(all.x1, front), v2(all.x0, front), mat, paint, &front_holes);
        }
        // The hall behind the rooms draws its own walls.
        let well = stairs::joined(b).then(|| Well::of(b, Span::of(b, 1)));
        let back = well.map_or(-d, |w| w.z1);
        if shell {
            p.wall(v2(all.x0, front), v2(all.x0, back), mat, paint, &[]);
            p.wall(v2(all.x1, back), v2(all.x1, front), mat, paint, &[]);
        }
        if flat.is_some() {
            for x in [all.x0 - 0.07, all.x1 + 0.07] {
                p.block(v2(x, back), v2(x, front), 0.07);
            }
        }
        if well.is_none() {
            p.wall(v2(all.x0, -d), v2(w, -d), mat, paint, &[]);
        }
        let mut keeper = None;
        let entry = v3(door, 0.0, front - 1.5);
        if floor == 0 {
            p.street_door(door, front);
            p.add(Fit::Exit, v3(door, 1.1, front - 0.05), 0.0);
        }
        let wood = [198, 176, 146, 70];
        let strip = -d + HALL;
        let stairs = well.is_some();
        let gap = well.map_or(axis, |w| w.gap);
        let mut landing = entry;
        let main = if stairs { Rect { z0: strip, ..all } } else { all };
        if let Some(x) = &well {
            p.hall(b, floor, x, w, set.paint.unwrap_or(paint), &units, shared);
            landing = v3(gap, 0.0, strip - 0.8);
        }
        let common = p.fix.len();
        if shared {
            for (k, u) in units.iter().enumerate().filter(|(k, _)| Some(*k) != set.unit) {
                p.vestibule(u.door, strip, hash(b.id ^ k as u32 ^ floor << 4));
                if let Some(d) = p.doors.get_mut(k) {
                    d.shut = true;
                }
            }
            // What stands in a flat follows from who lives there, not from the hall.
            p.r = Rng::new(set.taste);
        }
        let axis = (all.x0 + all.x1) * 0.5;
        let mid = main.mid();
        match (b.usage, floor) {
            (Use::Home, _) if !shell => {}
            (Use::Home, _) if units.len() > 1 && flat.is_some_and(|u| u.bays < 4) => {
                if let Some(u) = flat {
                    p.unit(main, &u, bw, paint);
                }
            }
            (Use::Mosque, _) => {
                p.floor(main, tex::FABRIC, 1.0, [126, 38, 34, 10]);
                let mut z = main.z0 + 1.6;
                while z < main.z1 - 1.0 {
                    p.m.boxed(tex::FABRIC, Xf::at(v3(mid.x, 0.004, z)), v3(main.w() * 0.5 - 0.3, 0.004, 0.05), 1.0, [206, 176, 104, 10]);
                    z += 1.25;
                }
                let o = v3(mid.x, 0.0, main.z0 + 0.05);
                for (r, c) in [(1.0f32, [46, 108, 112, 160]), (0.78, [226, 220, 200, 120]), (0.6, [38, 74, 98, 170])] {
                    let pts: Vec<V3> = (0..=16)
                        .map(|i| {
                            let a = i as f32 / 16.0 * PI;
                            o + v3(a.cos() * r, 2.0 + a.sin() * r * 1.4, 0.03 * (1.4 - r))
                        })
                        .chain([o + v3(-r, 0.0, 0.03 * (1.4 - r)), o + v3(r, 0.0, 0.03 * (1.4 - r))])
                        .collect();
                    p.m.poly(tex::TILE, &pts, 1.0, c);
                }
                p.clock(v2(mid.x + 1.9, main.z0 + 0.02), v2(0.0, 1.0), 2.05);
                let c = mid.at(3.0);
                let ring: Vec<(V3, f32)> = (0..=24).map(|i| (c + v3((i as f32 / 24.0 * TAU).cos() * 1.6, 0.0, (i as f32 / 24.0 * TAU).sin() * 1.6), 0.03)).collect();
                p.m.tube(tex::FLAT, &ring, 6, [186, 150, 82, 220], false);
                for i in 0..12 {
                    let a = i as f32 / 12.0 * TAU;
                    let e = c + v3(a.cos() * 1.6, 0.02, a.sin() * 1.6);
                    p.m.tube(tex::FLAT, &[(e, 0.03), (e + UP * 0.12, 0.05), (e + UP * 0.16, 0.02)], 8, [255, 240, 206, 255], true);
                    if i % 4 == 0 {
                        p.m.tube(tex::FLAT, &[(e, 0.006), (mid.at(h - 0.1), 0.006)], 4, STEEL, false);
                    }
                }
            }
            (Use::Hall, _) => {
                p.floor(main, tex::CONCRETE, 3.0, [176, 172, 164, 60]);
                let mut x = main.x0 + 2.0;
                while x < main.x1 - 2.0 {
                    let mut z = main.z0 + 1.6;
                    while z < main.z1 - 4.0 {
                        if p.r.chance(0.62) {
                            let hh = p.r.range(0.4, 0.75);
                            let c = p.r.pick(&[[150, 112, 74, 40], [104, 116, 124, 90], [160, 130, 92, 40]]);
                            for k in 0..1 + p.r.below(2) {
                                p.m.boxed(tex::WOOD, Xf::yaw(p.r.range(-0.1, 0.1), v3(x, hh * (k * 2 + 1) as f32, z)), v3(0.7, hh, 0.7), 1.4, c);
                            }
                            p.solid.push([x - 0.75, z - 0.75, x + 0.75, z + 0.75]);
                        } else if p.r.chance(0.4) {
                            for (a, c) in [(0.0, 0.0), (0.65, 0.1), (0.3, 0.6)] {
                                let o = v3(x + a - 0.3, 0.0, z + c - 0.3);
                                p.m.tube(
                                    tex::METAL,
                                    &[(o, 0.29), (o + UP * 0.28, 0.29), (o + UP * 0.3, 0.305), (o + UP * 0.32, 0.29), (o + UP * 0.6, 0.29), (o + UP * 0.88, 0.29)],
                                    14,
                                    [58, 92, 112, 130],
                                    true,
                                );
                            }
                            p.solid.push([x - 0.7, z - 0.7, x + 0.7, z + 0.7]);
                        }
                        z += 3.2;
                    }
                    x += 3.4;
                }
            }
            (Use::Home, 0) if b.floors > 2 => {
                p.lobby(main, door, paint);
            }
            (Use::Home, _) if main.w() > 12.6 && main.d() > 9.2 => p.flat(main, axis, stairs, paint, set.den),
            (Use::Home, _) => {
                let flip = floor == 0 && door > lerp(left, w, 0.55);
                let sx = if flip { main.x0 + main.w() * 0.38 } else { main.x0 + main.w() * 0.62 };
                let sz = (main.z0 + main.z1) * 0.5 - 0.2;
                let (la, lb) = if flip { (sx, main.x1) } else { (main.x0, sx) };
                let (ba, bb) = if flip { (main.x0, sx) } else { (sx, main.x1) };
                let living = Rect { x0: la, x1: lb, z0: sz, z1: main.z1 };
                let bed = Rect { x0: ba, x1: bb, ..living };
                let kit = Rect { x0: la, x1: lb, z0: main.z0, z1: sz };
                let bath = Rect { x0: ba, x1: bb, ..kit };
                p.floor(living, tex::WOOD, 1.8, wood);
                p.floor(bed, tex::WOOD, 1.8, wood);
                p.floor(kit, tex::TILE, 1.4, [222, 214, 200, 130]);
                p.floor(bath, tex::TILE, 0.9, [186, 204, 206, 150]);
                let gate = (axis - 0.95).clamp(la + 0.3, lb - 2.1);
                p.partition(v2(la, sz), v2(lb, sz), [paint, paint], &[(gate - la, gate - la + 1.8)], false);
                p.partition(v2(ba, sz), v2(bb, sz), [paint, [206, 222, 222, 60]], &[], false);
                p.partition(v2(sx, main.z0), v2(sx, sz), [paint, paint], &[(sz - main.z0 - 1.15, sz - main.z0 - 0.3)], true);
                p.partition(v2(sx, sz), v2(sx, main.z1), [paint, paint], &[(0.3, 1.15)], true);
                let outer = if flip { main.x1 } else { main.x0 };
                let inwards = if flip { v2(-1.0, 0.0) } else { v2(1.0, 0.0) };
                let lz = living.mid().y - 0.2;
                p.sofa(v2(outer, lz) + inwards * 0.06, inwards, 2.0f32.min(living.d() - 0.6));
                let tz = (lz + 0.2).max(sz + 2.1).min(main.z1 - 0.9);
                p.tv(v2(sx, tz) - inwards * 0.1, inwards * -1.0);
                p.rug(living.mid(), v2(0.95, 0.75));
                if living.w() > 3.6 {
                    p.table(v2(outer + inwards.x * 1.65, lz), v2(0.27, 0.5), 0.38, false);
                }
                p.picture(v2(outer, lz) + inwards * 0.03, inwards, 1.1, 0.62);
                p.plant(v2(outer + inwards.x * 0.35, main.z1 - 0.4));
                // Clear of the door to the stairs.
                let (x0, x1) = match (stairs, flip) {
                    (true, true) => ((sx + 1.0).max(gap + 0.55), lb),
                    (true, false) => (la, lb.min(gap - 0.55)),
                    (_, flip) => (if flip { sx + 1.0 } else { la }, lb),
                };
                p.kitchen(Rect { x0, x1, ..kit }, main.z0 + if stairs { 0.07 } else { 0.0 });
                if kit.d() > 2.6 {
                    p.clock(v2(outer, sz - 0.95) + inwards * 0.02, inwards, 1.95);
                }
                if kit.d() > 3.4 && kit.w() > 3.0 {
                    p.table(v2(outer + inwards.x * 1.0, sz - 0.95), v2(0.55, 0.36), 0.74, true);
                }
                p.bath(bath, main.z0 + 0.08, inwards);
                if bath.d() > 2.4 && bath.w() > 2.4 {
                    p.machine(v2(if flip { main.x0 + 0.4 } else { main.x1 - 0.4 }, sz - 0.08), v2(0.0, -1.0), Fit::Washer);
                }
                if living.d() > 2.6 {
                    p.cooler(v2(outer, main.z1 - 0.62) + inwards * 0.02, inwards);
                }
                if !flip && kit.d() > 3.0 {
                    p.boiler(v2(outer + 0.02, main.z0 + 1.35), inwards, false);
                }
                let bz = bed.mid().y + 0.35;
                let far = if flip { main.x0 } else { main.x1 };
                let wide = if bed.d() > 3.0 { 1.45 } else { 0.95 };
                p.bed(v2(far, bz), inwards * -1.0, wide);
                p.wardrobe(v2(far - inwards.x * -0.75, sz + 0.08), v2(0.0, 1.0), 1.0);
                p.picture(v2(far, bz) - inwards * 0.03, inwards * -1.0, 0.7, 0.5);
                p.desk(v2(sx, main.z1 - 0.95) + inwards * 0.05, inwards);
            }
            (Use::School, _) => {
                p.floor(main, tex::TILE, 1.2, [206, 198, 180, 130]);
                let (a, c) = ((door - 1.85).max(all.x0 + 0.5), (door + 1.85).min(w - 0.5));
                p.hall = Some((a, c));
                p.partition(v2(a, strip.max(main.z0)), v2(a, front), [paint; 2], &[(0.35, 1.25)], true);
                p.partition(v2(c, strip.max(main.z0)), v2(c, front), [paint; 2], &[(0.35, 1.25)], true);
                p.classroom(Rect { x1: a, ..main }, "ALİ LALE AL");
                p.classroom(Rect { x0: c, ..main }, "OKUL");
                p.picture(v2(c - 0.07, front - 3.0), v2(-1.0, 0.0), 1.1, 0.8);
                p.clock(v2(c - 0.07, front - 4.4), v2(-1.0, 0.0), 2.15);
                p.plant(v2(c - 0.4, front - 0.6));
                if floor == 0 {
                    let z = front - 4.0;
                    let f = p.piece(v2(a + 0.72, z), v2(1.0, 0.0), v2(0.62, 0.2));
                    p.part(f, tex::WOOD, v3(0.0, 0.5, 0.2), v3(0.62, 0.5, 0.18), 0.02, WALNUT);
                    p.part(f, tex::WOOD, v3(0.0, 1.02, 0.2), v3(0.66, 0.02, 0.23), 0.015, OAK);
                    p.add(Fit::Counter, f.point(v3(0.0, 1.1, 0.45)), 0.0);
                    keeper = Some((v3(a + 0.38, 0.0, z), PI * 0.5));
                    crate::flag::stand(&mut p.m, v3(a + 0.35, 0.0, z - 1.0), 0.4);
                }
            }
            (Use::Club, 0) => {
                let (gym, desk) = crate::club::fit(&mut p, main, door, paint);
                (p.gym, keeper) = (Some(gym), Some(desk));
            }
            (Use::Office | Use::Studio, _) | (_, 1..) => {
                let studio = b.usage == Use::Studio;
                p.floor(main, tex::FABRIC, 1.0, [112, 118, 126, 15]);
                let host = v2(main.x1 - 1.35, main.z1 - 2.2);
                if studio && floor == 0 {
                    let f = p.piece(host, v2(-1.0, 0.0), v2(0.8, 0.28));
                    p.part(f, tex::WOOD, v3(0.0, 0.5, 0.28), v3(0.8, 0.5, 0.26), 0.02, WALNUT);
                    p.part(f, tex::STONE, v3(0.0, 1.03, 0.28), v3(0.84, 0.03, 0.31), 0.02, [214, 208, 198, 160]);
                    p.add(Fit::Counter, f.point(v3(0.0, 1.1, 0.6)), 0.0);
                    keeper = Some((v3(host.x + 0.5, 0.0, host.y), -PI * 0.5));
                    let g = Xf { x: v3(0.0, 0.0, 1.0), y: UP, z: v3(-1.0, 0.0, 0.0), t: v3(main.x1 - 0.03, 2.1, host.y) };
                    p.part(g, tex::FLAT, V3::default(), v3(0.95, 0.26, 0.015), 0.012, [22, 62, 70, 90]);
                    p.m.append(&crate::wear::sign("LODOS", 0.26, crate::wear::CHALK), Xf { t: g.point(v3(0.0, -0.13, 0.02)), ..g }, None);
                }
                let mut z = main.z0 + 1.4;
                while z < main.z1 - 1.2 {
                    let mut x = main.x0 + 1.4;
                    while x < main.x1 - 1.2 {
                        let kept = studio && floor == 0 && (v2(x, z) - host).len() < 2.3;
                        if (v2(x, z) - v2(axis, main.z0)).len() > 1.6 && !kept {
                            p.desks.push((v3(x, 0.0, z + 0.62), 0.0, false));
                            p.table(v2(x, z), v2(0.7, 0.36), 0.73, false);
                            let o = v3(x, 0.75, z - 0.12);
                            p.part(Xf::at(o), tex::FLAT, v3(0.0, 0.26, 0.0), v3(0.27, 0.16, 0.012), 0.01, BLACK);
                            p.part(Xf::at(o), tex::FLAT, v3(0.0, 0.05, 0.0), v3(0.02, 0.06, 0.02), 0.01, BLACK);
                            p.chair(v2(x, z + 0.62), v2(0.0, -1.0), BLACK);
                            // A block of sockets at the back of the desk.
                            let f = Xf::at(v3(x, 0.0, z - 0.33));
                            p.part(f, tex::FLAT, v3(0.46, 0.8, -0.006), v3(0.085, 0.048, 0.012), 0.006, [70, 74, 80, 120]);
                            p.socket(f, v2(0.46, 0.8));
                            p.outlet(Fit::Socket, f, v2(0.46, 0.8), v3(0.46, 0.7565, 0.3));
                        }
                        x += 2.5;
                    }
                    z += 2.4;
                }
                p.shelf(v2(main.x1 - 0.02, main.mid().y), v2(-1.0, 0.0), 1.6, 1.9, 0);
                // Boards and coffee stand at the ends of the strips between the rows of desks.
                let strip = |k: usize| Some(main.z0 + 2.87 + 2.4 * k as f32).filter(|z| *z < main.z1 - 0.9);
                if studio && let Some(z) = strip(0) {
                    p.whiteboard(v2(main.x0 + 0.02, z), v2(1.0, 0.0));
                } else {
                    p.picture(v2(main.x0 + 0.02, main.mid().y), v2(1.0, 0.0), 1.1, 0.7);
                }
                if matches!(b.usage, Use::Studio | Use::Office)
                    && let Some(z) = strip(1)
                {
                    p.coffee(v2(main.x0 + 0.02, z), v2(1.0, 0.0));
                }
                p.clock(v2(main.x0 + 0.02, main.mid().y + 1.3), v2(1.0, 0.0), 2.15);
                p.cooler(v2(main.x1 - 0.02, main.mid().y - 1.8), v2(-1.0, 0.0));
                p.plant(v2(main.x0 + 0.4, main.z1 - 0.5));
            }
            (kind, 0) => {
                let mat = if matches!(kind, Use::Garage) {
                    (tex::CONCRETE, [150, 148, 144, 80])
                } else if matches!(kind, Use::Cafe | Use::Clothes | Use::Arms | Use::Headman | Use::Post | Use::Mandal | Use::Rihtim) {
                    (tex::WOOD, wood)
                } else {
                    (tex::TILE, [218, 216, 210, 150])
                };
                p.floor(main, mat.0, 1.5, mat.1);
                let cz = main.z0 + 1.55;
                let len = (main.w() * 0.42).clamp(1.6, 3.2);
                let cx = main.x1 - len * 0.5 - 0.3;
                let f = p.piece(v2(cx, cz), v2(0.0, 1.0), v2(len * 0.5, 0.3));
                p.part(f, tex::WOOD, v3(0.0, 0.5, 0.3), v3(len * 0.5, 0.5, 0.28), 0.02, WALNUT);
                p.part(f, tex::STONE, v3(0.0, 1.03, 0.3), v3(len * 0.5 + 0.05, 0.03, 0.34), 0.02, [214, 208, 198, 160]);
                p.part(f, tex::FLAT, v3(-len * 0.3, 1.18, 0.25), v3(0.17, 0.11, 0.14), 0.03, BLACK);
                p.add(Fit::Counter, f.point(v3(0.0, 1.1, 0.6)), 0.0);
                keeper = Some((v3(cx, 0.0, cz - 0.45), PI));
                let xs = main.x0 + 0.02;
                // Above the shelf behind the counter; a kitchen's hood takes that wall, so there it hangs at the side.
                if kind == Use::Grill {
                    p.clock(v2(main.x1 - 0.02, cz + 1.3), v2(-1.0, 0.0), 2.05);
                } else {
                    p.clock(v2(cx, main.z0 + if stairs { 0.08 } else { 0.02 }), v2(0.0, 1.0), 2.34);
                }
                match kind {
                    Use::Cafe => {
                        let mut z = main.z0 + 1.6;
                        while z < main.z1 - 1.3 {
                            p.table(v2(main.x0 + 1.3, z), v2(0.42, 0.42), 0.74, true);
                            let f = Plan::hang(v2(main.x0, z), v2(1.0, 0.0));
                            p.socket(f, v2(0.0, 0.94));
                            p.outlet(Fit::Socket, f, v2(0.0, 0.94), v3(0.0, 0.7665, 1.03));
                            if main.w() > 7.5 && z > cz + 1.8 {
                                p.table(v2(main.x1 - 1.4, z), v2(0.42, 0.42), 0.74, true);
                            }
                            z += 2.3;
                        }
                        p.tv(v2(xs + 0.1, main.z1 - 1.5), v2(1.0, 0.0));
                        for z in [main.z0 + 2.6, main.z0 + 4.4] {
                            if z < main.z1 - 2.6 {
                                p.picture(v2(xs, z), v2(1.0, 0.0), 0.8, 0.55);
                            }
                        }
                        p.fan(v2(main.x1 - 0.4, main.z1 - 0.5), v2(-0.6, -0.8));
                        p.shelf(v2(cx, main.z0 + 0.08), v2(0.0, 1.0), len, 1.9, 1);
                    }
                    Use::Market | Use::Clinic => {
                        let mut z = main.z0 + 1.6;
                        while z < main.z1 - 1.4 {
                            p.shelf(v2(xs, z), v2(1.0, 0.0), 1.7, 1.9, 1);
                            if main.w() > 6.0 && z > cz + 1.4 {
                                p.shelf(v2(mid.x - 0.02, z), v2(1.0, 0.0), 1.7, 1.5, 1);
                                p.shelf(v2(mid.x + 0.02, z), v2(-1.0, 0.0), 1.7, 1.5, 1);
                            }
                            z += 1.8;
                        }
                        p.shelf(v2(cx, main.z0 + 0.08), v2(0.0, 1.0), len, 2.0, 1);
                    }
                    Use::Arms => {
                        for i in 0..4 {
                            let g = crate::weapons::model([3, 4, 5, 2].at(i));
                            let y = 1.3 + (i % 2) as f32 * 0.4;
                            let at = v3(cx - 0.6 + (i / 2) as f32 * 1.1, y, main.z0 + 0.14);
                            p.m.append(&g, Xf { x: v3(0.0, 0.0, 1.0), y: UP, z: v3(-1.0, 0.0, 0.0), t: at }, None);
                        }
                        p.part(Xf::at(v3(cx, 0.0, main.z0 + 0.09)), tex::WOOD, v3(0.0, 1.5, 0.0), v3(len * 0.55, 0.6, 0.02), 0.01, OAK);
                        // A shooting lane along the side, behind a wall, where there is room for one.
                        let side = if main.w() > 6.4 && main.d() > 6.0 { main.x0 + 1.75 } else { main.x0 };
                        if side > main.x0 {
                            p.lane(main, side);
                        }
                        p.shelf(v2(side + 0.08, mid.y), v2(1.0, 0.0), 2.0, 1.9, 1);
                        p.wardrobe(v2(side + 0.95, main.z0 + 0.08), v2(0.0, 1.0), 1.2);
                    }
                    Use::Clothes => {
                        let mut z = main.z0 + 1.6;
                        while z < main.z1 - 1.2 {
                            let a = v3(main.x0 + 0.7, 1.5, z);
                            p.m.tube(tex::FLAT, &[(a, 0.015), (a + v3(0.0, 0.0, 1.4), 0.015)], 6, STEEL, true);
                            for s in [0.0, 1.4] {
                                p.m.tube(tex::FLAT, &[(v3(a.x, 0.0, z + s), 0.02), (v3(a.x, 1.5, z + s), 0.015)], 6, STEEL, false);
                            }
                            for i in 0..10 {
                                let c = p.r.pick(&[[96, 60, 50, 10], [70, 84, 104, 10], [150, 138, 110, 10], [54, 66, 56, 10], [184, 176, 162, 10]]);
                                p.part(Xf::at(v3(a.x, 1.08, z + 0.1 + i as f32 * 0.13)), tex::FABRIC, V3::default(), v3(0.23, 0.36, 0.03), 0.028, c);
                            }
                            p.solid.push([a.x - 0.25, z - 0.05, a.x + 0.25, z + 1.45]);
                            z += 2.2;
                        }
                        p.wardrobe(v2(xs + 0.9, main.z0 + 0.08), v2(0.0, 1.0), 1.2);
                    }
                    Use::Kervan | Use::Mandal | Use::Rihtim => {
                        let counter = Rect { x0: cx - len * 0.5, x1: cx + len * 0.5, z0: main.z0, z1: cz };
                        match kind {
                            Use::Kervan => p.parcel_shop(main, counter),
                            Use::Mandal => p.fashion_shop(main, counter),
                            _ => p.listing_office(main, counter),
                        }
                    }
                    Use::Phones | Use::Computers => {
                        let counter = Rect { x0: cx - len * 0.5, x1: cx + len * 0.5, z0: main.z0, z1: cz };
                        if kind == Use::Phones { p.phone_shop(main, counter) } else { p.computer_shop(main, counter) }
                    }
                    Use::Barber => {
                        // Chairs in front of a long mirror, the barber between them.
                        let n = (((main.d() - 3.2) / 1.7) as i32).clamp(1, 3);
                        for k in 0..n {
                            p.station(v2(xs, main.z0 + 2.1 + k as f32 * 1.7));
                        }
                        keeper = Some((v3(main.x0 + 1.7, 0.0, main.z0 + 1.2), PI * 0.5));
                        for k in 0..2 {
                            p.chair(v2(main.x1 - 0.4, main.z1 - 1.3 - k as f32 * 0.62), v2(-1.0, 0.0), BLACK);
                        }
                        p.shelf(v2(cx, main.z0 + 0.08), v2(0.0, 1.0), len, 1.9, 1);
                        p.plant(v2(main.x1 - 0.45, main.z1 - 0.5));
                    }
                    Use::Garage => {
                        for k in 0..3 {
                            let o = v3(main.x0 + 0.5, 0.0, main.z1 - 1.2 - k as f32 * 0.75);
                            for j in 0..3 {
                                let c = o + UP * (0.11 + j as f32 * 0.2);
                                p.m.tube(tex::FLAT, &[(c - UP * 0.1, 0.2), (c - UP * 0.09, 0.3), (c + UP * 0.09, 0.3), (c + UP * 0.1, 0.2)], 16, [36, 36, 38, 40], true);
                            }
                            p.solid.push([o.x - 0.3, o.z - 0.3, o.x + 0.3, o.z + 0.3]);
                        }
                        p.shelf(v2(xs, main.z0 + 1.8), v2(1.0, 0.0), 1.8, 1.9, 1);
                    }
                    Use::Grill => {
                        // Hood, hot plate and spit behind the counter; a lit board of dishes above.
                        let f = p.piece(v2(cx - len * 0.16, main.z0 + 0.06), v2(0.0, 1.0), v2(len * 0.3, 0.28));
                        p.part(f, tex::METAL, v3(0.0, 0.45, 0.28), v3(len * 0.3, 0.45, 0.27), 0.01, STEEL);
                        p.part(f, tex::FLAT, v3(0.0, 0.915, 0.28), v3(len * 0.28, 0.015, 0.24), 0.01, [44, 42, 42, 150]);
                        for k in 0..6 {
                            let at = f.point(v3((k % 3) as f32 * 0.17 - 0.17, 0.93, 0.2 + (k / 3) as f32 * 0.17));
                            p.m.tube(tex::FLAT, &[(at, 0.05), (at + UP * 0.014, 0.055), (at + UP * 0.024, 0.045), (at + UP * 0.026, 0.0)], 12, [96, 56, 38, 90], false);
                        }
                        p.part(f, tex::METAL, v3(0.0, 1.95, 0.3), v3(len * 0.3, 0.1, 0.3), 0.02, STEEL);
                        p.part(f, tex::METAL, v3(0.0, 2.45, 0.2), v3(0.16, 0.42, 0.16), 0.01, STEEL);
                        crate::city::spit(&mut p.m, Xf::at(v3(cx + len * 0.36, 1.45, main.z0 + 0.42)), 0.9);
                        p.part(Xf::at(v3(cx + len * 0.36, 0.0, main.z0 + 0.36)), tex::METAL, v3(0.0, 0.47, 0.0), v3(0.26, 0.47, 0.28), 0.01, STEEL);
                        for k in 0..3 {
                            let b = Xf::at(v3(cx + (k as f32 - 1.0) * len * 0.34, 2.72, main.z0 + 0.62));
                            p.part(b, tex::FLAT, V3::default(), v3(len * 0.16, 0.24, 0.02), 0.012, BLACK);
                            p.part(b, tex::FLAT, v3(0.0, 0.0, 0.018), v3(len * 0.15, 0.22, 0.006), 0.004, [246, 222, 176, 252]);
                            let plate = b.point(v3(0.0, 0.0, 0.026));
                            let ring = |r: f32, z: f32| (plate + v3(0.0, 0.0, z), r);
                            p.m.tube(tex::FLAT, &[ring(0.17, 0.0), ring(0.17, 0.002), ring(0.0, 0.0025)], 24, [250, 248, 240, 252], false);
                            let food = [[158, 92, 46, 250], [206, 150, 70, 250], [176, 70, 44, 250]].at(k);
                            p.part(Xf::at(plate), tex::FLAT, v3(0.0, 0.015, 0.006), v3(0.1, 0.045, 0.006), 0.005, food);
                            p.part(Xf::at(plate), tex::FLAT, v3(0.0, -0.045, 0.006), v3(0.085, 0.014, 0.006), 0.005, [104, 142, 62, 250]);
                        }
                        let mut z = main.z0 + 2.6;
                        while z < main.z1 - 1.2 {
                            p.table(v2(main.x0 + 1.2, z), v2(0.42, 0.42), 0.74, true);
                            if main.w() > 7.0 && z > cz + 1.8 {
                                p.table(v2(main.x1 - 1.4, z), v2(0.42, 0.42), 0.74, true);
                            }
                            z += 2.2;
                        }
                        p.cooler(v2(xs, main.z0 + 1.3), v2(1.0, 0.0));
                    }
                    Use::Sweets => {
                        // Trays of pastry on lit steps, cakes on stands, boxes along the wall.
                        let f = p.piece(v2(main.x0 + 1.15 + main.w() * 0.12, cz - 0.05), v2(0.0, 1.0), v2(main.w() * 0.17, 0.34));
                        let half = main.w() * 0.17;
                        p.part(f, tex::WOOD, v3(0.0, 0.24, 0.32), v3(half, 0.24, 0.31), 0.02, [226, 218, 202, 90]);
                        for (y, z) in [(0.62, 0.42), (0.92, 0.28), (1.2, 0.16)] {
                            p.part(f, tex::FLAT, v3(0.0, y - 0.03, z), v3(half, 0.01, 0.17), 0.006, [236, 234, 226, 210]);
                            let n = ((half * 2.0 / 0.36) as i32).max(2);
                            for k in 0..n {
                                let t = f.point(v3(-half + (k as f32 + 0.5) * half * 2.0 / n as f32, y, z));
                                p.part(Xf::at(t), tex::FLAT, v3(0.0, -0.008, 0.0), v3(0.15, 0.012, 0.13), 0.008, [206, 176, 104, 220]);
                                let col = [[204, 146, 62, 130], [122, 142, 62, 90], [188, 104, 46, 130], [238, 226, 204, 90]].at(k as usize % 4);
                                for i in 0..12 {
                                    let q = Xf::yaw(PI * 0.25, t + v3((i % 4) as f32 * 0.068 - 0.102, 0.016, (i / 4) as f32 * 0.076 - 0.076));
                                    p.part(q, tex::FLAT, V3::default(), v3(0.022, 0.014, 0.022), 0.005, shade(col, 0.92 + 0.05 * (i % 3) as f32));
                                }
                            }
                        }
                        for s in [-1.0, 1.0] {
                            p.part(f, tex::WOOD, v3(s * half, 0.7, 0.3), v3(0.015, 0.7, 0.31), 0.01, [226, 218, 202, 90]);
                        }
                        p.part(f, tex::WOOD, v3(0.0, 1.41, 0.3), v3(half + 0.015, 0.015, 0.31), 0.01, [226, 218, 202, 90]);
                        for k in 0..2 {
                            let c = f.point(v3((k as f32 - 0.5) * half, 1.425, 0.3));
                            let at = |y: f32, r: f32| (c + UP * y, r);
                            p.m.tube(tex::FLAT, &[at(0.0, 0.08), at(0.02, 0.02), at(0.12, 0.02), at(0.13, 0.17), at(0.142, 0.17), at(0.143, 0.0)], 22, PORCELAIN, false);
                            let cake = [[96, 58, 42, 110], [236, 214, 190, 80]].at(k);
                            p.m.tube(tex::FLAT, &[at(0.143, 0.14), at(0.24, 0.14), at(0.25, 0.13), at(0.251, 0.0)], 24, cake, false);
                            for i in 0..8 {
                                let (s, o) = (i as f32 / 8.0 * TAU).sin_cos();
                                let b = c + v3(o * 0.1, 0.252, s * 0.1);
                                p.m.tube(tex::FLAT, &[(b, 0.016), (b + UP * 0.014, 0.017), (b + UP * 0.024, 0.0)], 8, [170, 44, 48, 160], false);
                            }
                        }
                        p.shelf(v2(cx, main.z0 + 0.08), v2(0.0, 1.0), len, 1.9, 1);
                        let mut z = cz + 2.2;
                        while z < main.z1 - 1.1 {
                            p.table(v2(main.x0 + 1.2, z), v2(0.4, 0.4), 0.74, true);
                            z += 2.2;
                        }
                        p.picture(v2(main.x1 - 0.02, main.z1 - 1.8), v2(-1.0, 0.0), 1.0, 0.7);
                        p.plant(v2(main.x1 - 0.45, main.z1 - 0.5));
                        p.cooler(v2(xs, main.z0 + 1.3), v2(1.0, 0.0));
                    }
                    Use::Post => {
                        // Glass over the counter with a hatch, scales, parcels behind, and a writing ledge along the wall.
                        let brass = [196, 158, 78, 200];
                        let f = Xf::at(v3(cx, 0.0, cz + 0.02));
                        for s in [-1.0, 1.0] {
                            for x in [0.26, len * 0.5] {
                                p.part(f, tex::METAL, v3(s * x, 1.5, 0.12), v3(0.014, 0.45, 0.014), 0.008, brass);
                            }
                            let mid = (0.26 + len * 0.5) * 0.5;
                            let half = (len * 0.5 - 0.26) * 0.5;
                            for y in [1.08, 1.93] {
                                p.part(f, tex::METAL, v3(s * mid, y, 0.12), v3(half, 0.014, 0.014), 0.008, brass);
                            }
                            for k in 1..4 {
                                p.part(f, tex::METAL, v3(s * (0.26 + half * 0.5 * k as f32), 1.5, 0.12), v3(0.005, 0.42, 0.005), 0.003, brass);
                            }
                        }
                        let scale = f.point(v3(len * 0.3, 1.06, 0.42));
                        p.part(Xf::at(scale), tex::METAL, v3(0.0, 0.035, 0.0), v3(0.13, 0.035, 0.11), 0.02, STEEL);
                        p.m.tube(
                            tex::METAL,
                            &[(scale + UP * 0.07, 0.03), (scale + UP * 0.1, 0.03), (scale + UP * 0.102, 0.13), (scale + UP * 0.112, 0.13), (scale + UP * 0.114, 0.0)],
                            18,
                            STEEL,
                            false,
                        );
                        p.shelf(v2(cx, main.z0 + 0.08), v2(0.0, 1.0), len, 1.9, 2);
                        // Standing desk with forms and pens in the middle, ropes that lead to the hatch.
                        if main.w() > 6.0 && main.d() > 6.0 {
                            let c = v2(main.x0 + main.w() * 0.36, lerp(cz, main.z1, 0.5));
                            let d = p.piece(c - v2(0.0, 0.42), v2(0.0, 1.0), v2(0.9, 0.42));
                            for s in [-1.0, 1.0] {
                                p.part(d, tex::WOOD, v3(s * 0.8, 0.5, 0.42), v3(0.035, 0.5, 0.34), 0.012, WALNUT);
                                let lid = Xf { t: d.point(v3(0.0, 1.06, 0.42 + s * 0.2)), ..d }.then(Xf::axis(v3(1.0, 0.0, 0.0), s * 0.22));
                                p.part(lid, tex::WOOD, V3::default(), v3(0.9, 0.014, 0.215), 0.01, OAK);
                                for k in 0..3 {
                                    let x = (k as f32 - 1.0) * 0.52;
                                    p.part(lid, tex::FLAT, v3(x, 0.017, 0.0), v3(0.075, 0.003, 0.105), 0.002, [238, 234, 220, 30]);
                                    p.part(lid, tex::FLAT, v3(x, 0.0205, -s * 0.07), v3(0.055, 0.001, 0.012), 0.001, [52, 92, 132, 30]);
                                    p.m.tube(tex::FLAT, &[(lid.point(v3(x + 0.13, 0.022, -0.06)), 0.004), (lid.point(v3(x + 0.14, 0.022, 0.07)), 0.005)], 6, BLACK, true);
                                }
                            }
                            p.part(d, tex::WOOD, v3(0.0, 0.3, 0.42), v3(0.78, 0.014, 0.3), 0.01, WALNUT);
                            let posts: [V3; 3] = std::array::from_fn(|k| v3(cx - 0.75, 0.0, cz + 1.0 + k as f32 * 1.05));
                            for o in posts {
                                p.m.tube(
                                    tex::METAL,
                                    &[(o, 0.16), (o + UP * 0.02, 0.155), (o + UP * 0.035, 0.022), (o + UP * 0.93, 0.02), (o + UP * 0.94, 0.036), (o + UP * 0.98, 0.0)],
                                    16,
                                    brass,
                                    false,
                                );
                                p.solid.push([o.x - 0.1, o.z - 0.1, o.x + 0.1, o.z + 0.1]);
                            }
                            for w in posts.windows(2) {
                                let rope: Vec<(V3, f32)> = (0..=8).map(|k| k as f32 / 8.0).map(|t| (w.at(0).lerp(w.at(1), t) + UP * (0.86 - 0.2 * (t * PI).sin()), 0.017)).collect();
                                p.m.tube(tex::FABRIC, &rope, 8, [52, 82, 120, 20], true);
                            }
                        }
                        // Pigeonholes with a brass number plate each.
                        let rows = (((main.z1 - cz) / 0.42) as i32 - 3).clamp(3, 8);
                        let g = p.piece(v2(xs, main.z0 + 1.0 + rows as f32 * 0.21), v2(1.0, 0.0), v2(rows as f32 * 0.21, 0.16));
                        p.part(g, tex::WOOD, v3(0.0, 0.95, 0.15), v3(rows as f32 * 0.21, 0.95, 0.14), 0.01, WALNUT);
                        for i in 0..rows {
                            for j in 0..6 {
                                let o = v3((i as f32 + 0.5 - rows as f32 * 0.5) * 0.41, 0.3 + j as f32 * 0.28, 0.294);
                                p.part(g, tex::METAL, o, v3(0.185, 0.122, 0.008), 0.006, [70, 104, 134, 130]);
                                p.part(g, tex::METAL, o + v3(0.0, 0.05, 0.01), v3(0.04, 0.018, 0.003), 0.002, brass);
                                p.part(g, tex::METAL, o + v3(0.13, -0.02, 0.012), v3(0.012, 0.012, 0.006), 0.005, brass);
                            }
                        }
                        for k in 0..3 {
                            p.chair(v2(main.x1 - 0.4, main.z1 - 1.2 - k as f32 * 0.62), v2(-1.0, 0.0), WALNUT);
                        }
                        p.plant(v2(main.x0 + 0.5, main.z1 - 0.5));
                        p.fan(v2(main.x1 - 0.45, cz + 1.3), v2(-0.8, 0.5));
                    }
                    Use::Headman => {
                        crate::flag::stand(&mut p.m, v3(cx - len * 0.5 - 0.35, 0.0, main.z0 + 0.4), 0.35);
                        p.shelf(v2(cx, main.z0 + 0.08), v2(0.0, 1.0), len, 1.9, 0);
                        p.picture(v2(xs, main.z0 + 1.5), v2(1.0, 0.0), 1.3, 0.9);
                        p.desk(v2(xs, main.mid().y), v2(1.0, 0.0));
                        for k in 0..3 {
                            p.chair(v2(main.x1 - 0.4, main.z1 - 1.2 - k as f32 * 0.62), v2(-1.0, 0.0), WALNUT);
                        }
                        p.plant(v2(main.x0 + 0.5, main.z1 - 0.5));
                        p.fan(v2(main.x1 - 0.45, cz + 1.3), v2(-0.8, 0.5));
                    }
                    _ => {
                        for k in 0..3 {
                            p.chair(v2(main.x0 + 0.4, main.z1 - 1.2 - k as f32 * 0.6), v2(1.0, 0.0), BLACK);
                        }
                        p.shelf(v2(cx, main.z0 + 0.08), v2(0.0, 1.0), len, 1.9, 0);
                        p.tv(v2(xs + 0.1, main.z0 + 1.2), v2(1.0, 0.0));
                    }
                }
                if stairs {
                    p.solid.retain(|s| !(s.at(0) < gap + 0.5 && s.at(2) > gap - 0.5 && s.at(1) < strip + 0.9 && s.at(3) > strip + 0.12));
                }
            }
        }
        if b.usage == Use::Home && shell && (floor > 0 || b.floors <= 2) {
            for q in holes.iter().filter(|q| q.2 > 0.1) {
                p.radiator((q.0 + q.1) * 0.5, front - 0.02, ((q.1 - q.0) * 0.5 - 0.08).min(0.6));
            }
        }
        let late = std::mem::take(&mut p.late);
        p.fix.extend(late);
        p.fix.append(&mut p.last);
        for (i, f) in p.fix.iter_mut().enumerate() {
            if let Some(v) = on(if i < common { floor } else { rooms(floor, set.unit.filter(|_| shared)) }, i) {
                f.on = v;
            }
            f.amount = f32::from(f.on);
        }
        let mut leaf = Mesh::default();
        soft(&mut leaf, tex::WOOD, Xf::at(v3(0.5, 1.04, 0.0)), v3(0.5, 1.03, 0.02), 0.008, [206, 190, 164, 70]);
        for y in [0.55, 1.5] {
            soft(&mut leaf, tex::WOOD, Xf::at(v3(0.5, y, 0.0)), v3(0.36, 0.38, 0.026), 0.012, [218, 203, 178, 70]);
        }
        for z in [-0.05, 0.05] {
            leaf.tube(tex::FLAT, &[(v3(0.92, 1.02, z * 0.4), 0.012), (v3(0.92, 1.02, z), 0.012), (v3(0.8, 1.02, z * 1.05), 0.01)], 6, STEEL, true);
        }
        let mut screen = Mesh::default();
        screen.quad(tex::FLAT, [v3(0.585, -0.33, 0.0), v3(-0.585, -0.33, 0.0), v3(-0.585, 0.33, 0.0), v3(0.585, 0.33, 0.0)], [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]], WHITE);
        let mut bulb = Mesh::default();
        soft(&mut bulb, tex::FLAT, Xf::ID, v3(0.05, 0.06, 0.05), 0.049, [255, 236, 200, 255]);
        let mut fridge = Mesh::default();
        soft(&mut fridge, tex::FLAT, Xf::at(v3(0.3, 0.0, 0.0)), v3(0.3, 0.59, 0.03), 0.02, [222, 224, 226, 190]);
        soft(&mut fridge, tex::FLAT, Xf::at(v3(0.53, 0.3, -0.045)), v3(0.012, 0.18, 0.012), 0.01, STEEL);
        let mut flame = Mesh::default();
        for i in 0..14 {
            let a = i as f32 / 14.0 * TAU;
            let o = v3(a.cos() * 0.055, 0.0, a.sin() * 0.055);
            flame.tube(tex::FLAT, &[(o, 0.008), (o * 1.2 + UP * 0.02, 0.006), (o * 1.25 + UP * 0.04, 0.0)], 4, rgb(0.25, 0.45, 1.0, 1.0), false);
        }
        let way = well.map(|x| {
            let near = [floor.checked_sub(1), Some(floor + 1).filter(|f| *f < b.floors)].into_iter().flatten();
            // Behind the street door the hall lamp is the second fixture.
            let near = near.map(|f| Storey::new(b, f, floor_y(b, f) - floor_y(b, floor), set.paint.unwrap_or(paint), set, on(f, usize::from(f == 0)).unwrap_or(true))).collect();
            Way::new(b, floor, x, near, std::mem::take(&mut p.rails))
        });
        let up = |m: &Mesh| Rc::new(m.upload());
        let mut frame = b.frame();
        frame.t.y = floor_y(b, floor) + 0.02;
        Self {
            building: *b,
            floor,
            frame,
            size: v3(w, h, d),
            lo: v2(all.x0, front),
            fixtures: p.fix,
            keeper,
            entry,
            landing,
            way,
            solid: p.solid,
            doors: p.doors,
            units,
            unit: set.unit,
            common,
            home: 0,
            tables: p.tables,
            desks: p.desks,
            spots: p.spots,
            hall: p.hall,
            gym: p.gym,
            mesh: up(&p.m),
            leaf: up(&leaf),
            screen: up(&screen),
            bulb: up(&bulb),
            fridge: up(&fridge),
            flame: up(&flame),
            moving: moving().map(|m| up(&m)),
            clocks: p.clocks,
            drapes: p.drapes,
            stood: None,
            hands: hands().map(|m| up(&m)),
        }
    }

    /// Sides and depth of the room behind a window, up to the nearest walls.
    pub fn behind(&self, x: f32, front: f32) -> [f32; 3] {
        let (mut a, mut b, mut c) = (self.lo.x, self.size.x, -self.size.z);
        let z = front - 0.35;
        for [x0, z0, x1, z1] in &self.solid {
            let (dx, dz) = (x1 - x0, z1 - z0);
            if dx < 0.22 && dz > 0.3 && *z0 < z && *z1 > z {
                let m = (x0 + x1) * 0.5;
                if m < x { a = a.max(m) } else { b = b.min(m) }
            }
        }
        for [x0, z0, x1, z1] in &self.solid {
            if z1 - z0 < 0.22 && x1 - x0 > 0.5 && *x1 > a + 0.1 && *x0 < b - 0.1 && *z1 < z - 0.8 {
                c = c.max((z0 + z1) * 0.5);
            }
        }
        [a, b, c]
    }
    pub fn within(&self, p: V3, r: f32) -> bool {
        let l = self.frame.inv_point(p);
        l.x > self.lo.x + r && l.x < self.size.x - r && l.z > r - self.size.z && l.z < self.lo.y - r
    }
    /// A free spot near `p` with room to look at somebody from the front.
    pub fn open(&self, p: V3) -> V3 {
        let l = self.frame.inv_point(p);
        let mid = (self.lo.x + self.size.x) * 0.5;
        self.slide(self.frame.point(v3(lerp(l.x, mid, 0.55), l.y, l.z)), 0.35)
    }

    /// Keeps a circle inside the rooms; takes and returns a world position.
    pub fn slide(&self, p: V3, r: f32) -> V3 {
        let mut l = self.frame.inv_point(p);
        if let Some(q) = self.way.as_ref().and_then(|w| w.confine(l, r)) {
            return self.frame.point(v3(q.x, 0.0, q.z));
        }
        let door = self.way.as_ref().and_then(Way::barrier);
        let rails = self.way.iter().flat_map(|w| &w.rails);
        let locked: Vec<[f32; 4]> = self.locked().collect();
        let solid: Vec<&[f32; 4]> = self.solid.iter().chain(rails).chain(&door).chain(&locked).collect();
        l.x = l.x.clamp(self.lo.x + r, self.size.x - r);
        l.z = l.z.clamp(-self.size.z + r, self.lo.y - r);
        for _ in 0..2 {
            for [x0, z0, x1, z1] in &solid {
                let q = v2(l.x.clamp(*x0, *x1), l.z.clamp(*z0, *z1));
                let d = l.xz() - q;
                let n = d.len();
                if n >= r {
                    continue;
                }
                if n > 1e-4 {
                    let k = d * ((r - n) / n);
                    l.x += k.x;
                    l.z += k.y;
                } else {
                    let e = [l.x - x0, x1 - l.x, l.z - z0, z1 - l.z];
                    let m = e.iter().copied().fold(f32::MAX, f32::min);
                    if m == e[0] {
                        l.x = x0 - r;
                    } else if m == e[1] {
                        l.x = x1 + r;
                    } else if m == e[2] {
                        l.z = z0 - r;
                    } else {
                        l.z = z1 + r;
                    }
                }
            }
        }
        l.y = 0.0;
        self.frame.point(l)
    }

    /// Closed doors as obstacles.
    fn locked(&self) -> impl Iterator<Item = [f32; 4]> {
        self.doors.iter().filter(|d| d.shut).map(|d| {
            let c = d.mid();
            [c.x - 0.45, c.z - 0.07, c.x + 0.45, c.z + 0.07]
        })
    }
    /// The flat on whose side of the hall somebody stands.
    pub fn inside_unit(&self, p: V3) -> Option<usize> {
        let l = self.frame.inv_point(p);
        let z = self.way.as_ref()?.well.z1;
        self.unit.filter(|_| l.z > z + 0.1)
    }
    /// Key of the switches of a fixture, by the part of the floor it belongs to.
    pub fn switches(&self, i: usize) -> u32 {
        if i < self.common || self.home == self.building.id { self.floor } else { rooms(self.floor, self.unit) }
    }
    /// Height of the floor, the stairs or the lift under somebody standing about there.
    pub fn ground(&self, p: V3) -> f32 {
        self.frame.t.y + self.way.as_ref().map_or(0.0, |w| w.ground(self.frame.inv_point(p)))
    }
    pub fn on_stairs(&self, p: V3) -> bool {
        self.way.as_ref().is_some_and(|w| w.on_stairs(self.frame.inv_point(p).xz()))
    }
    pub fn aboard(&self, p: V3) -> bool {
        self.way.as_ref().is_some_and(|w| w.aboard(self.frame.inv_point(p)))
    }
    /// The neighbouring floor somebody on the stairs has come to.
    pub fn passed(&self, p: V3) -> Option<u32> {
        self.way.as_ref()?.passed(self.frame.inv_point(p), self.floor)
    }
    /// Steps over the free floor from one place to another, both in the world.
    pub fn route(&self, from: V3, to: V3) -> Vec<V3> {
        const STEP: f32 = 0.2;
        let (nx, nz) = (((self.size.x - self.lo.x) / STEP) as i32, ((self.lo.y + self.size.z) / STEP) as i32);
        let spot = |c: (i32, i32)| v2(self.lo.x + (c.0 as f32 + 0.5) * STEP, -self.size.z + (c.1 as f32 + 0.5) * STEP);
        let cell = |p: V3| {
            let l = self.frame.inv_point(p);
            ((((l.x - self.lo.x) / STEP) as i32).clamp(0, nx - 1), (((l.z + self.size.z) / STEP) as i32).clamp(0, nz - 1))
        };
        let free: Vec<bool> = (0..nx * nz)
            .map(|k| {
                let p = spot((k % nx, k / nx));
                !self.way.as_ref().is_some_and(|w| w.on_stairs(p)) && !self.solid.iter().any(|[x0, z0, x1, z1]| (p - v2(p.x.clamp(*x0, *x1), p.y.clamp(*z0, *z1))).len() < 0.21)
            })
            .collect();
        let id = |c: (i32, i32)| (c.1 * nx + c.0) as usize;
        let (a, b) = (cell(from), cell(to));
        // Tight places at either end are allowed only as far as needed, or the way would cut through a thin wall.
        for slack in 1..=4 {
            // Flooding from the goal, so every cell knows its way there.
            let mut next: Vec<Option<(i32, i32)>> = vec![None; free.len()];
            put(&mut next, id(b), Some(b));
            let mut open = std::collections::VecDeque::from([b]);
            while let Some(c) = open.pop_front() {
                if c == a {
                    break;
                }
                for (x, z) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                    let n = (c.0 + x, c.1 + z);
                    let inside = (0..nx).contains(&n.0) && (0..nz).contains(&n.1);
                    let near = |q: (i32, i32)| (n.0 - q.0).abs().max((n.1 - q.1).abs()) < slack;
                    let corner = x != 0 && z != 0 && !(free.at(id((c.0 + x, c.1).min((nx - 1, nz - 1)))) && free.at(id((c.0, (c.1 + z).max(0)))));
                    if inside && next.at(id(n)).is_none() && (free.at(id(n)) && !corner || near(a) || near(b)) {
                        put(&mut next, id(n), Some(c));
                        open.push_back(n);
                    }
                }
            }
            let mut path = Vec::new();
            let mut c = a;
            while let Some(n) = next.at(id(c)).filter(|n| *n != c && path.len() < 400) {
                path.push(self.frame.point(spot(n).at(0.0)));
                c = n;
            }
            if c == b {
                path.push(to);
                return path;
            }
        }
        Vec::new()
    }

    /// Camera or bullet distance inside the shell and past partitions.
    pub fn ray(&self, o: V3, d: V3, max: f32) -> f32 {
        let (o, d) = (self.frame.inv_point(o), self.frame.inv_dir(d));
        let mut t = self.way.as_ref().map_or(max, |w| w.ray(o, d, self.size.y, max));
        let tall = if self.way.is_some() { [f32::MIN, f32::MAX] } else { [0.0, self.size.y] };
        for (p, v, lo, hi) in [(o.x, d.x, self.lo.x, self.size.x), (o.y, d.y, tall[0], tall[1]), (o.z, d.z, -self.size.z, self.lo.y)] {
            if v > 1e-6 {
                t = t.min((hi - p) / v);
            } else if v < -1e-6 {
                t = t.min((lo - p) / v);
            }
        }
        let locked: Vec<[f32; 4]> = self.locked().collect();
        for [x0, z0, x1, z1] in self.solid.iter().filter(|s| (s.at(2) - s.at(0)).min(s.at(3) - s.at(1)) < 0.2).chain(&locked) {
            let (mut a, mut b) = (0.0f32, t);
            for (p, v, lo, hi) in [(o.x, d.x, *x0, *x1), (o.z, d.z, *z0, *z1)] {
                if v.abs() < 1e-6 {
                    if p < lo || p > hi {
                        b = -1.0;
                    }
                } else {
                    let (m, n) = ((lo - p) / v, (hi - p) / v);
                    a = a.max(m.min(n));
                    b = b.min(m.max(n));
                }
            }
            if a < b {
                t = a;
            }
        }
        t.max(0.0)
    }

    pub fn beside(&self, p: V3) -> Option<V3> {
        Some(self.frame.point(self.way.as_ref()?.beside(self.frame.inv_point(p))?))
    }

    /// `follows`: the second of the people keeps the first company.
    pub fn update(&mut self, people: &[V3], follows: bool, dt: f32) -> bool {
        let mut creak = false;
        if let Some(w) = &mut self.way {
            let all: Vec<V3> = people.iter().map(|p| self.frame.inv_point(*p)).collect();
            let company = matches!(all[..], [a, b, ..] if follows && w.aboard(a) && !w.aboard(b) && (a - b).len() < 3.5);
            w.step(&all, company, dt);
        }
        for d in &mut self.doors {
            let c = self.frame.point(d.mid());
            let near = if d.shut { d.ajar } else { people.iter().any(|p| (*p - c).xz().len() < 1.25) };
            let before = d.open;
            d.open = approach(d.open, f32::from(near), dt * 2.4);
            creak |= before == 0.0 && d.open > 0.0;
        }
        for f in &mut self.fixtures {
            let turn = match f.kind {
                Fit::Fan => 17.0,
                Fit::Washer => 5.7,
                Fit::Dryer => 6.6,
                _ => 0.0,
            };
            if turn > 0.0 {
                f.lamp.x = (f.lamp.x + f.amount * turn * dt) % TAU;
            }
            f.amount = approach(f.amount, f32::from(f.on), dt * if f.kind == Fit::Light { 12.0 } else { 2.5 });
        }
        creak
    }

    pub fn draw(&self, out: &mut Vec<Object>, lamps: &mut Vec<Lamp>, eye: V3, (time, hour): (f32, f32)) {
        let mut push = |mesh: &Shared, xf: Xf, emissive: f32| out.push(Object { mesh: mesh.clone(), xf, tint: [1.0; 4], shadow: false, emissive });
        push(&self.mesh, self.frame, 0.0);
        for d in &self.doors {
            push(&self.leaf, self.frame.then(d.at(d.open)), 0.0);
        }
        for f in &self.fixtures {
            let at = self.frame.then(Xf::yaw(f.yaw, f.pos));
            match f.kind {
                Fit::Light if f.amount > 0.0 => {
                    push(&self.bulb, Xf { t: self.frame.point(f.lamp), ..Xf::ID }, 0.2 + f.amount);
                    let big = self.size.y > 4.0 || self.building.usage.is_shop() || matches!(self.building.usage, Use::Office | Use::Studio | Use::School);
                    lamps.push(Lamp {
                        pos: self.frame.point(f.lamp - UP * 0.15),
                        color: v3(1.25, 1.0, 0.7) * (f.amount * if big { 1.7 } else { 1.05 }),
                        range: if big { 15.0 } else { 8.5 },
                        spot: None,
                    });
                }
                Fit::Tv => {
                    if f.on {
                        push(&self.screen, at, 10.0);
                        let k = 0.8 + 0.2 * (time * 7.0).sin() * (time * 3.1).sin();
                        lamps.push(Lamp { pos: at.point(v3(0.0, 0.0, -0.4)), color: v3(0.35, 0.45, 0.6) * k, range: 3.5, spot: None });
                    }
                }
                Fit::Fridge => {
                    let open = f.amount * 1.7;
                    push(&self.fridge, at.then(Xf::yaw(-open, v3(-0.3, 0.0, -0.02))), 0.0);
                    if f.amount > 0.05 {
                        lamps.push(Lamp { pos: at.point(v3(0.0, 0.2, -0.3)), color: v3(0.7, 0.8, 0.9) * f.amount, range: 2.0, spot: None });
                    }
                }
                Fit::Fan => {
                    let sway = f.amount * (time * 0.55).sin() * 0.6;
                    push(&self.moving[0], at.then(Xf::yaw(sway, V3::default())).then(Xf::axis(v3(0.0, 0.0, 1.0), f.lamp.x)), 0.0);
                }
                Fit::Washer | Fit::Dryer if f.on => push(&self.moving[1], at.then(Xf::axis(v3(0.0, 0.0, 1.0), f.lamp.x)), 0.0),
                Fit::Cooler => push(&self.moving[2], at.then(Xf::axis(v3(1.0, 0.0, 0.0), -f.amount * (0.75 + 0.25 * (time * 0.4).sin()))), 0.0),
                Fit::Boiler if f.on => {
                    push(&self.flame, Xf { t: at.point(v3(0.0, -0.27, -0.03)), ..at }.scaled(v3(0.7, 0.5 + 0.1 * (time * 23.0).sin(), 0.4)), 1.0);
                }
                Fit::Stove if f.on => {
                    push(&self.flame, Xf { t: at.point(v3(0.13, 0.03, 0.11)), ..at }.scaled(v3(1.0, 0.8 + 0.3 * (time * 31.0).sin().abs(), 1.0)), 1.1);
                }
                _ => {}
            }
        }
        for c in &self.clocks {
            for (m, turn) in self.hands.iter().zip([hour / 12.0, hour]) {
                push(m, self.frame.then(*c).then(Xf::axis(v3(0.0, 0.0, 1.0), -turn.fract() * TAU)), 0.0);
            }
        }
        if let Some(w) = &self.way {
            w.draw(self.frame, out, lamps, &self.leaf);
        }
        lamps.sort_by(|a, b| (a.pos - eye).len2().total_cmp(&(b.pos - eye).len2()));
    }

    pub fn nearest(&self, p: V3, look: V3) -> Option<usize> {
        if (p.y - self.frame.t.y).abs() > 0.5 {
            return None;
        }
        self.fixtures
            .iter()
            .enumerate()
            .filter(|(_, f)| !matches!(f.kind, Fit::Up | Fit::Down))
            .filter_map(|(i, f)| {
                let c = self.frame.point(f.pos);
                let d = (c - p).xz();
                let l = d.len();
                let ahead = d.norm().dot(look.xz().norm());
                let reach = match f.kind {
                    Fit::Light => 0.9,
                    Fit::Tv => 2.2,
                    Fit::Bed | Fit::Laptop | Fit::Tower => 1.5,
                    _ => 1.35,
                };
                (l < reach && (ahead > 0.2 || l < 0.5)).then_some((i, l - ahead * 0.7))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|x| x.0)
    }
}
