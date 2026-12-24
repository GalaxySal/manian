use crate::math::*;
use crate::mesh::{Mesh, PAINT, Shared, rgb};
use crate::phys::Car;
use crate::tex;
use std::collections::HashMap;
use std::rc::Rc;

/// Lengths in metres measured from the front bumper; heights from the ground.
#[derive(Clone, Copy)]
pub struct Spec {
    pub name: &'static str,
    pub l: f32,
    pub w: f32,
    pub h: f32,
    pub base: f32,
    pub over: f32,
    pub ride: f32,
    pub wheel: f32,
    pub nose: f32,
    pub belt: f32,
    pub tail: f32,
    cowl: f32,
    roof_a: f32,
    roof_b: f32,
    deck: f32,
    square: f32,
    tumble: f32,
    pub panes: &'static [f32],
    shell: f32,
    style: u8,
    pub mass: f32,
    pub power: f32,
    pub top: f32,
    pub grip: f32,
    pub price: u32,
    pub seat: V3,
}
const BASE: Spec = Spec {
    name: "",
    l: 4.0,
    w: 1.75,
    h: 1.45,
    base: 2.5,
    over: 0.8,
    ride: 0.2,
    wheel: 0.31,
    nose: 0.7,
    belt: 0.93,
    tail: 1.0,
    cowl: 1.0,
    roof_a: 1.75,
    roof_b: 3.3,
    deck: 3.8,
    square: 6.0,
    tumble: 0.76,
    panes: &[0.0, 0.47, 0.88],
    shell: 0.0,
    style: 0,
    mass: 1150.0,
    power: 75.0,
    top: 46.0,
    grip: 1.0,
    price: 9000,
    seat: v3(-0.37, 0.52, 0.1),
};

pub const HATCH: usize = 0;
pub const SEDAN: usize = 1;
pub const CLASSIC: usize = 2;
pub const SUV: usize = 3;
pub const COUPE: usize = 4;
pub const VAN: usize = 5;
pub const PICKUP: usize = 6;
pub const BUS: usize = 7;
/// A bus door along the body, how far in its steps reach, and the line its leaves hang from.
pub const DOOR: [f32; 2] = [-5.36, -4.14];
pub const HINGE: f32 = 1.2;
const WELL: f32 = 0.5;
pub const TRUCK: usize = 8;
pub const POLICE: usize = 9;
pub const GENDARME: usize = 10;
pub const TAXI: usize = 11;
pub const BIKE: usize = 12;
pub const MOTO: usize = 13;
pub const TRACTOR: usize = 14;
pub const LIGHT: usize = 15;
pub const HEAVY: usize = 16;
/// A tractor unit, and the trailers of src/semi.rs.
pub const RIG: usize = 17;
pub const CURTAIN: usize = 18;
pub const REEFER: usize = 19;
pub const TANKER: usize = 20;
pub const LOWBED: usize = 21;
pub const COUNT: usize = 22;
const BED: u8 = 1;
const CARGO: u8 = 2;
const BARS: u8 = 4;
const ROUND: u8 = 8;
const BEACON: u8 = 16;
const SIGN: u8 = 32;
const TWO: u8 = 64;
/// A cab on an open frame, for the bodies of src/lorry.rs.
const FRAME: u8 = 128;
const SEDAN_SPEC: Spec = Spec {
    name: "Doruk Ege",
    l: 4.62,
    w: 1.81,
    h: 1.45,
    base: 2.68,
    over: 0.9,
    wheel: 0.325,
    nose: 0.72,
    belt: 0.95,
    tail: 1.03,
    cowl: 1.25,
    roof_a: 2.02,
    roof_b: 3.2,
    deck: 3.98,
    panes: &[0.0, 0.46, 0.86],
    mass: 1380.0,
    power: 110.0,
    top: 55.0,
    price: 18000,
    seat: v3(-0.38, 0.5, -0.06),
    ..BASE
};
const SUV_SPEC: Spec = Spec {
    name: "Alazan Yayla",
    l: 4.65,
    w: 1.92,
    h: 1.76,
    base: 2.72,
    over: 0.9,
    ride: 0.27,
    wheel: 0.375,
    nose: 0.96,
    belt: 1.13,
    tail: 1.2,
    cowl: 1.22,
    roof_a: 1.92,
    roof_b: 4.05,
    deck: 4.48,
    square: 7.0,
    tumble: 0.8,
    panes: &[0.0, 0.38, 0.72, 0.94],
    mass: 1820.0,
    power: 135.0,
    top: 52.0,
    grip: 0.95,
    price: 32000,
    seat: v3(-0.41, 0.74, -0.1),
    ..BASE
};
pub const SPECS: [Spec; COUNT] = [
    Spec { name: "Meltem Pera", l: 3.96, w: 1.73, h: 1.48, ..BASE },
    SEDAN_SPEC,
    Spec {
        name: "Karaca 1300",
        l: 4.16,
        w: 1.64,
        h: 1.43,
        base: 2.43,
        over: 0.74,
        wheel: 0.295,
        nose: 0.82,
        belt: 0.9,
        tail: 0.9,
        cowl: 1.22,
        roof_a: 1.72,
        roof_b: 2.92,
        deck: 3.28,
        square: 13.0,
        tumble: 0.8,
        panes: &[0.0, 0.5, 0.93],
        style: ROUND | BARS,
        mass: 980.0,
        power: 52.0,
        top: 40.0,
        grip: 0.86,
        price: 3500,
        seat: v3(-0.35, 0.5, 0.0),
        ..BASE
    },
    SUV_SPEC,
    Spec {
        name: "Vardar Lodos",
        l: 4.42,
        w: 1.88,
        h: 1.27,
        base: 2.56,
        over: 0.94,
        ride: 0.15,
        wheel: 0.34,
        nose: 0.62,
        belt: 0.86,
        tail: 0.95,
        cowl: 1.42,
        roof_a: 2.2,
        roof_b: 2.75,
        deck: 3.95,
        square: 5.0,
        tumble: 0.68,
        panes: &[0.0, 0.72],
        mass: 1420.0,
        power: 270.0,
        top: 74.0,
        grip: 1.2,
        price: 68000,
        seat: v3(-0.38, 0.36, 0.22),
        ..BASE
    },
    Spec {
        name: "Meltem Kervan",
        l: 5.9,
        w: 2.02,
        h: 2.55,
        base: 3.55,
        over: 0.98,
        ride: 0.25,
        wheel: 0.36,
        nose: 1.06,
        belt: 1.32,
        tail: 1.32,
        cowl: 0.72,
        roof_a: 1.42,
        roof_b: 5.72,
        deck: 5.84,
        square: 9.0,
        tumble: 0.86,
        panes: &[0.0, 0.22, 0.42, 0.62, 0.82, 0.98],
        mass: 2300.0,
        power: 115.0,
        top: 42.0,
        grip: 0.86,
        price: 27000,
        seat: v3(-0.5, 1.0, -1.35),
        ..BASE
    },
    Spec {
        name: "Alazan Tırpan",
        l: 5.24,
        w: 1.88,
        h: 1.78,
        base: 3.1,
        over: 0.92,
        ride: 0.28,
        wheel: 0.375,
        nose: 0.98,
        belt: 1.12,
        tail: 1.12,
        cowl: 1.32,
        roof_a: 1.98,
        roof_b: 3.15,
        deck: 3.42,
        square: 9.0,
        tumble: 0.8,
        panes: &[0.0, 0.56, 0.96],
        style: BED,
        mass: 1900.0,
        power: 125.0,
        top: 48.0,
        grip: 0.92,
        price: 24000,
        seat: v3(-0.4, 0.74, -0.3),
        ..BASE
    },
    Spec {
        name: "Belediye Otobüsü",
        l: 11.8,
        w: 2.5,
        h: 3.05,
        base: 5.9,
        over: 2.65,
        ride: 0.3,
        wheel: 0.48,
        nose: 1.16,
        belt: 1.2,
        tail: 1.3,
        cowl: 0.06,
        roof_a: 0.36,
        roof_b: 11.66,
        deck: 11.74,
        square: 14.0,
        tumble: 0.95,
        panes: &[0.0, 0.1, 0.22, 0.34, 0.46, 0.58, 0.7, 0.82, 0.94],
        mass: 10500.0,
        power: 210.0,
        top: 28.0,
        grip: 0.8,
        price: 90000,
        seat: v3(-0.75, 1.15, -5.1),
        ..BASE
    },
    Spec {
        name: "Alazan Kantar",
        l: 7.4,
        w: 2.24,
        h: 2.62,
        base: 4.25,
        over: 1.15,
        ride: 0.42,
        wheel: 0.46,
        nose: 1.3,
        belt: 1.42,
        tail: 1.42,
        cowl: 0.16,
        roof_a: 0.62,
        roof_b: 1.88,
        deck: 1.98,
        square: 11.0,
        tumble: 0.9,
        panes: &[0.0, 0.62],
        shell: 2.1,
        style: CARGO,
        mass: 6200.0,
        power: 175.0,
        top: 31.0,
        grip: 0.82,
        price: 45000,
        seat: v3(-0.6, 1.12, -2.65),
    },
    Spec { name: "Doruk Ege Polis", style: BEACON, power: 160.0, top: 63.0, grip: 1.1, ..SEDAN_SPEC },
    Spec { name: "Alazan Yayla Jandarma", style: BEACON, power: 165.0, top: 57.0, ..SUV_SPEC },
    Spec { name: "Doruk Ege Taksi", style: SIGN, ..SEDAN_SPEC },
    Spec {
        name: "Martı Sahil",
        l: 1.75,
        w: 0.62,
        h: 1.1,
        base: 1.05,
        over: 0.35,
        wheel: 0.34,
        style: TWO,
        mass: 92.0,
        power: 0.26,
        top: 9.0,
        grip: 0.95,
        price: 450,
        seat: v3(0.0, 0.965, 0.27),
        ..BASE
    },
    Spec {
        name: "Kartal Bora 650",
        l: 2.1,
        w: 0.78,
        h: 1.15,
        base: 1.42,
        over: 0.34,
        wheel: 0.31,
        style: TWO,
        mass: 270.0,
        power: 52.0,
        top: 56.0,
        grip: 1.12,
        price: 7200,
        seat: v3(0.0, 0.89, 0.24),
        ..BASE
    },
    Spec { name: "Yıldız Bozkır 60", l: 5.4, w: 1.96, h: 2.5, base: 2.15, over: 1.5, wheel: 0.78, mass: 2900.0, power: 48.0, top: 9.5, grip: 1.05, price: 16500, seat: v3(0.0, 1.2, 0.74), ..BASE },
    Spec {
        name: "Yıldız Çınar 35",
        l: 5.9,
        w: 2.0,
        h: 2.2,
        base: 3.35,
        over: 1.02,
        ride: 0.4,
        wheel: 0.37,
        nose: 1.22,
        belt: 1.3,
        tail: 1.3,
        cowl: 0.1,
        roof_a: 0.4,
        roof_b: 1.64,
        deck: 1.72,
        square: 12.0,
        tumble: 0.9,
        panes: &[0.0, 0.66],
        shell: 1.82,
        style: FRAME,
        mass: 2300.0,
        power: 96.0,
        top: 36.0,
        grip: 0.84,
        price: 38000,
        seat: v3(-0.52, 1.02, -1.86),
    },
    Spec {
        name: "Yıldız Çınar 75",
        l: 7.6,
        w: 2.3,
        h: 2.62,
        base: 4.35,
        over: 1.2,
        ride: 0.48,
        wheel: 0.46,
        nose: 1.42,
        belt: 1.52,
        tail: 1.52,
        cowl: 0.1,
        roof_a: 0.38,
        roof_b: 1.86,
        deck: 1.94,
        square: 13.0,
        tumble: 0.92,
        panes: &[0.0, 0.64],
        shell: 2.05,
        style: FRAME,
        mass: 4300.0,
        power: 158.0,
        top: 31.0,
        grip: 0.82,
        price: 62000,
        seat: v3(-0.62, 1.22, -2.68),
    },
    Spec {
        name: "Yıldız Atlas 480",
        l: 6.0,
        w: 2.5,
        h: 3.06,
        base: 3.6,
        over: 1.38,
        ride: 0.46,
        wheel: 0.52,
        nose: 1.86,
        belt: 1.96,
        tail: 1.96,
        cowl: 0.1,
        roof_a: 0.32,
        roof_b: 2.27,
        deck: 2.31,
        square: 13.0,
        tumble: 0.93,
        panes: &[0.0, 0.52],
        shell: 2.35,
        style: FRAME,
        mass: 8200.0,
        power: 353.0,
        top: 25.5,
        grip: 0.86,
        price: 118000,
        seat: v3(-0.7, 1.78, -1.84),
    },
    // Trailers: `over` ends at the kingpin and `base` reaches from there to the middle axle.
    Spec { name: "Tenteli dorse", l: 13.6, base: 7.9, h: 4.0, mass: 6900.0, ..TRAILER },
    Spec { name: "Soğutuculu dorse", l: 13.6, base: 7.9, h: 4.0, mass: 8400.0, ..TRAILER },
    Spec { name: "Tanker dorse", l: 12.0, base: 7.0, h: 3.6, mass: 6200.0, ..TRAILER },
    Spec { name: "Alçak dorse", l: 13.0, base: 8.1, h: 1.35, wheel: 0.4, mass: 7600.0, ..TRAILER },
];
const TRAILER: Spec = Spec { w: 2.5, over: 1.3, wheel: 0.5, top: 25.0, power: 0.0, grip: 0.9, ..BASE };

pub const DARK: [u8; 4] = [26, 26, 28, 90];
const TRIM: [u8; 4] = [40, 41, 44, 130];
pub const CHROME: [u8; 4] = [196, 198, 202, 236];
pub const TYRE: [u8; 4] = [34, 34, 35, 60];
pub const LENS: [u8; 4] = [176, 186, 196, 250];
pub const WORN: [u8; 4] = [128, 130, 134, 210];
pub const RED: [u8; 4] = [168, 22, 20, 236];
const INNER: [u8; 4] = [58, 56, 54, 40];

impl Spec {
    pub fn two(&self) -> bool {
        self.style & TWO != 0
    }
    /// A cab with nothing of its own behind it.
    pub fn framed(&self) -> bool {
        self.style & FRAME != 0
    }
    fn laden(&self) -> bool {
        self.style & (CARGO | FRAME) != 0
    }
    /// The back wall of the cab.
    pub fn cab_end(&self) -> f32 {
        self.z(self.shell())
    }
    /// Height of the lower edge of the front plate and how far it stands off the body.
    pub fn plate_seat(&self) -> (f32, f32) {
        if self.framed() { (self.ride + 0.05, 0.062) } else { (self.ride + (self.nose - self.ride) * 0.42, if self.barred() { 0.066 } else { 0.022 }) }
    }
    pub fn axles(&self) -> [f32; 2] {
        [self.over - self.l * 0.5, self.over + self.base - self.l * 0.5]
    }
    pub fn track(&self) -> f32 {
        self.w * 0.5 - 0.14
    }
    fn shell(&self) -> f32 {
        if self.shell > 0.0 { self.shell } else { self.l }
    }
    pub fn z(&self, from_front: f32) -> f32 {
        from_front - self.l * 0.5
    }
    fn shoulder(&self, z: f32) -> f32 {
        let f = z + self.l * 0.5;
        let hood = smooth(0.0, 1.0, (f / self.cowl).min(1.0));
        let nose = lerp(self.nose, self.belt, hood);
        let back = smooth(self.cowl, self.deck, f);
        lerp(nose, self.tail, back) - smooth(self.deck, self.shell(), f) * 0.035
    }
    /// Where a bus is open on the pavement side: from here to there along its length.
    pub fn door(&self) -> Option<[f32; 2]> {
        (self.l > 11.0).then_some(DOOR)
    }
    fn arch(&self, z: f32) -> f32 {
        let r = self.wheel + 0.055;
        self.axles()
            .iter()
            .map(|a| {
                let d = r * r - (z - a) * (z - a);
                if d > 0.0 { self.wheel + d.sqrt() } else { 0.0 }
            })
            .fold(self.ride, f32::max)
    }
    fn corner(&self) -> f32 {
        0.5f32.powf(1.0 / self.square)
    }
    pub fn station(&self, z: f32) -> f32 {
        let half = self.shell() * 0.5;
        let q = (z + self.l * 0.5 - half) / half;
        1.0 + (q / self.corner() + 1.0) * 0.5
    }
    /// Body surface at station `s` (0 nose centre, 1..2 flank, 3 tail centre) and height `y`.
    pub fn barred(&self) -> bool {
        self.style & BARS != 0
    }
    pub fn skin(&self, s: f32, y: f32, off: f32) -> V3 {
        let half = self.shell() * 0.5;
        let c = self.corner();
        let k = self.square;
        let t = ((y - self.ride) / (self.belt - self.ride)).clamp(0.0, 1.25);
        let belly = 0.93 + 0.07 * smooth(0.0, 0.32, t) - 0.03 * smooth(0.5, 1.0, t) - 0.012 * smooth(0.42, 0.5, t);
        let hw = self.w * 0.5 * belly + off;
        let slope = if s < 1.5 { lerp(0.02, 0.13, ((6.5 - k) * 0.4).clamp(0.0, 1.0)) } else { 0.05 };
        let hl = half - 0.05 * (1.0 - smooth(0.0, 0.2, t)) - slope * smooth(0.45, 1.05, t) - 0.022 * smooth(0.36, 0.42, t) + off;
        let curve = |a: f32| (1.0 - a.abs().min(1.0).powf(k)).max(0.0).powf(1.0 / k);
        let (x, z) = if s < 1.0 {
            (s * c * hw, -hl * curve(s * c))
        } else if s > 2.0 {
            ((3.0 - s) * c * hw, hl * curve((3.0 - s) * c))
        } else {
            let q = (s * 2.0 - 3.0) * c;
            (hw * curve(q), q * hl)
        };
        v3(x, y, z + half - self.l * 0.5)
    }
    /// Where the gap in front of or behind a side window runs down the flank.
    pub fn seam(&self, pane: f32) -> f32 {
        lerp(self.z(self.cowl), self.z(self.deck), 0.03 + pane * 0.94)
    }
    /// Along the body from the front edge of the roof to its rear edge.
    pub fn along_roof(&self, k: f32) -> f32 {
        self.z(lerp(self.roof_a, self.roof_b, k))
    }
    /// The same for the glasshouse; `t` runs from the belt line to the roof.
    pub fn greenhouse(&self, u: f32, t: f32) -> V3 {
        let k = 9.0f32;
        let c = 0.5f32.powf(1.0 / k);
        let curve = |a: f32| (1.0 - a.abs().min(1.0).powf(k)).max(0.0).powf(1.0 / k);
        let hw = self.w * 0.5 * lerp(0.925, self.tumble, t) + (t * PI).sin() * 0.02;
        let (z0, z1) = (lerp(self.z(self.cowl), self.z(self.roof_a), t), lerp(self.z(self.deck), self.z(self.roof_b), t));
        let (mid, half) = ((z0 + z1) * 0.5, (z1 - z0) * 0.5);
        let bow = 1.0 + 0.06 / half;
        let (x, q) = if u < 1.0 {
            (u * c * hw, -curve(u * c) * (1.0 + (bow - 1.0) * (1.0 - u * u)))
        } else if u > 2.0 {
            let v = 3.0 - u;
            (v * c * hw, curve(v * c) * (1.0 + (bow - 1.0) * 0.5 * (1.0 - v * v)))
        } else {
            let q = (u * 2.0 - 3.0) * c;
            (hw * curve(q), q)
        };
        let z = mid + q * half;
        v3(x, lerp(self.shoulder(z) - 0.012, self.h - 0.035, t), z)
    }
}

struct Maker<'a> {
    s: &'a Spec,
    m: Mesh,
    glass: Mesh,
    fine: bool,
}

impl Maker<'_> {
    fn quad(&mut self, p: [V3; 4], col: [u8; 4], ao: [f32; 4]) {
        self.sided(p, col, ao, &[1.0, -1.0]);
    }
    fn sided(&mut self, p: [V3; 4], col: [u8; 4], ao: [f32; 4], sides: &[f32]) {
        for &side in sides {
            let q = p.map(|v| v3(v.x * side, v.y, v.z));
            let q = if side > 0.0 { q } else { [q[1], q[0], q[3], q[2]] };
            let a = if side > 0.0 { ao } else { [ao[1], ao[0], ao[3], ao[2]] };
            self.m.quad_ao(tex::FLAT, q, [[0.0; 2]; 4], col, a);
        }
    }
    /// Raised panel following the body between two stations and two heights.
    fn patch(&mut self, s: [f32; 2], y: [f32; 2], n: [u32; 2], off: f32, col: [u8; 4]) {
        for i in 0..n[0] {
            for j in 0..n[1] {
                let f = |a: u32, b: u32| self.s.skin(lerp(s[0], s[1], a as f32 / n[0] as f32), lerp(y[0], y[1], b as f32 / n[1] as f32), off);
                let p = [f(i, j), f(i, j + 1), f(i + 1, j + 1), f(i + 1, j)];
                self.quad([p[3], p[0], p[1], p[2]], col, [1.0; 4]);
            }
        }
    }
    fn ribbon(&mut self, pts: &[V3], half: V3, col: [u8; 4]) {
        for w in pts.windows(2) {
            let (a, b) = (w.at(0), w.at(1));
            self.quad([a - half, b - half, b + half, a + half], col, [1.0; 4]);
            self.quad([b - half, a - half, a + half, b + half], col, [1.0; 4]);
        }
    }
    fn cap(&mut self, edge: &[V3], crown: f32, n: usize, col: [u8; 4], flip: bool) {
        let row = |e: V3, j: usize| {
            let k = j as f32 / n as f32;
            v3(e.x * k, e.y + crown * (1.0 - k * k) * (e.x * 2.5).min(1.0), e.z)
        };
        for w in edge.windows(2) {
            let (a, b) = (w.at(0), w.at(1));
            for j in 0..n {
                let p = [row(b, j), row(b, j + 1), row(a, j + 1), row(a, j)];
                self.quad(if flip { [p[3], p[2], p[1], p[0]] } else { p }, col, [1.0; 4]);
            }
        }
    }
    fn stations(&self) -> Vec<f32> {
        let mut v: Vec<f32> = if self.fine { vec![0.0, 0.3, 0.6, 0.82, 0.94, 1.0, 1.015, 1.04, 1.08] } else { vec![0.0, 0.7, 1.0, 1.04] };
        let mirror: Vec<f32> = v.iter().map(|s| 3.0 - s).collect();
        v.extend(mirror);
        let r = self.s.wheel + 0.055;
        let n = if self.fine { 8 } else { 4 };
        for a in self.s.axles() {
            for i in 0..=n {
                let x = (i as f32 / n as f32 * PI).cos();
                v.push(self.s.station(a + x * r * 0.999));
            }
            v.push(self.s.station(a - r * 1.02));
            v.push(self.s.station(a + r * 1.02));
        }
        let steps = if self.fine { 14 } else { 4 };
        v.extend((1..steps).map(|i| 1.0 + i as f32 / steps as f32));
        v.retain(|s| (0.0..=3.0).contains(s));
        v.sort_by(f32::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < 0.006);
        if let Some(d) = self.s.door().filter(|_| self.fine) {
            let edges = d.map(|z| self.s.station(z));
            v.retain(|s| edges.iter().all(|e| (e - s).abs() > 0.006));
            v.extend(edges);
            v.sort_by(f32::total_cmp);
        }
        v
    }

    fn shell(&mut self) {
        let s = *self.s;
        let st = self.stations();
        let rows: &[f32] = if self.fine { &[0.0, 0.1, 0.24, 0.4, 0.47, 0.55, 0.72, 0.86, 0.94, 1.0] } else { &[0.0, 0.3, 0.55, 0.9, 1.0] };
        let bed = s.style & BED != 0;
        let ring = |u: f32, v: f32| -> V3 {
            let flat = s.skin(u, s.ride, 0.0);
            let low = if (1.0..=2.0).contains(&u) { s.arch(flat.z) } else { s.ride };
            let top = s.shoulder(s.skin(u, s.belt, 0.0).z);
            let y = lerp(low, top - 0.012, v);
            let p = s.skin(u, y, 0.0);
            let round = smooth(0.9, 1.0, v);
            let flare = if low > s.ride { 0.014 * (1.0 - v).powi(3) } else { 0.0 };
            v3(p.x * (1.0 - round * 0.035) + flare, p.y + round * 0.012, p.z * (1.0 - round * 0.008))
        };
        for w in st.windows(2) {
            for r in rows.windows(2) {
                let (a, b, lo, hi) = (w.at(0), w.at(1), r.at(0), r.at(1));
                let ao = |v: f32| 0.62 + 0.38 * smooth(0.0, 0.35, v);
                let col = if hi <= 0.11 && s.square < 12.0 { TRIM } else { PAINT };
                self.quad([ring(b, lo), ring(a, lo), ring(a, hi), ring(b, hi)], col, [ao(lo), ao(lo), ao(hi), ao(hi)]);
            }
        }
        let edge: Vec<V3> = st.iter().map(|u| ring(*u, 1.0)).collect();
        let n = if self.fine { 5 } else { 2 };
        let cowl = s.z(s.cowl);
        let deck = s.z(s.deck);
        let hood: Vec<V3> = edge.iter().copied().filter(|e| e.z <= cowl + 0.35).collect();
        let boot: Vec<V3> = edge.iter().copied().filter(|e| e.z >= deck - 0.35).collect();
        self.cap(&hood, 0.045, n, PAINT, false);
        if bed {
            let back = s.z(s.l) - 0.09;
            let (x, floor, top) = (s.w * 0.5 - 0.12, s.wheel * 2.0 + 0.02, s.tail - 0.02);
            let a = v3(x, floor, deck + 0.03);
            let b = v3(x, floor, back);
            let up = UP * (top - floor);
            self.quad([a, b, b + up, a + up], TRIM, [0.6, 0.6, 1.0, 1.0]);
            self.quad([v3(0.0, floor, back), v3(0.0, top, back), b + up, b], TRIM, [0.6, 1.0, 1.0, 0.6]);
            self.quad([v3(0.0, floor, a.z), a, a + up, v3(0.0, top, a.z)], TRIM, [0.6, 0.6, 1.0, 1.0]);
            self.quad([v3(0.0, floor, back), b, a, v3(0.0, floor, a.z)], TRIM, [0.7; 4]);
            let rail: Vec<V3> = boot.iter().map(|e| v3(e.x, top + 0.01, e.z)).collect();
            for w in rail.windows(2) {
                let (p, q) = (w.at(0), w.at(1));
                let i = |e: V3| v3(e.x.min(x), top + 0.01, e.z.clamp(a.z, back));
                self.quad([i(q), q, p, i(p)], PAINT, [1.0; 4]);
            }
        } else {
            self.cap(&boot, 0.03, n, PAINT, false);
        }
        let under: Vec<V3> = st.iter().map(|u| s.skin(*u, s.ride, -0.02)).collect();
        self.cap(&under, 0.0, 1, DARK, true);
        let r = s.wheel + 0.055;
        let steps = if self.fine { 8 } else { 4 };
        for a in s.axles() {
            for i in 0..steps {
                let p = |k: u32, x: f32| {
                    let (sn, cs) = (k as f32 / steps as f32 * PI).sin_cos();
                    v3(x, (s.wheel + sn * r).max(s.ride), a + cs * r)
                };
                let (x0, x1) = (s.w * 0.5 - 0.42, s.w * 0.5 - 0.02);
                let arch = [p(i, x1), p(i, x0), p(i + 1, x0), p(i + 1, x1)];
                self.quad(arch, DARK, [0.5; 4]);
                self.quad([arch[3], arch[2], arch[1], arch[0]], DARK, [0.5; 4]);
                self.quad([p(i, x0), p(i + 1, x0), v3(x0, s.ride, a), v3(x0, s.ride, a)], DARK, [0.4; 4]);
                self.quad([p(i + 1, x0), p(i, x0), v3(x0, s.ride, a), v3(x0, s.ride, a)], DARK, [0.4; 4]);
            }
        }
    }

    fn cabin(&mut self) {
        let s = *self.s;
        let (cowl, deck) = (s.z(s.cowl), s.z(s.deck));
        let point = move |u: f32, t: f32| s.greenhouse(u, t);
        let mut cells: Vec<(f32, bool)> =
            if self.fine { vec![(0.0, true), (0.3, true), (0.6, true), (0.86, true), (0.955, false), (1.0, false)] } else { vec![(0.0, true), (0.93, false), (1.0, false)] };
        for (i, w) in s.panes.windows(2).enumerate() {
            let map = |f: f32| 1.03 + f * 0.95;
            let pillar = if s.l > 8.0 { 0.006 } else { 0.016 };
            let (a, b) = (map(w.at(0)) + if i == 0 { 0.0 } else { pillar }, map(w.at(1)) - pillar);
            cells.push((a, true));
            if self.fine {
                cells.push(((a + b) * 0.5, true));
            }
            cells.push((b, false));
        }
        let rear = !s.laden();
        cells.extend([(2.0, false), (2.08, rear), (2.4, rear), (2.75, rear), (3.0, false)]);
        cells.dedup_by(|a, b| (a.0 - b.0).abs() < 0.002);
        if let Some(d) = s.door().filter(|_| self.fine) {
            for z in d {
                // The flank runs straight, so a few halvings find the place.
                let (mut a, mut b) = (1.0f32, 2.0f32);
                for _ in 0..24 {
                    let m = (a + b) * 0.5;
                    if s.greenhouse(m, 0.5).z < z { a = m } else { b = m }
                }
                cells.retain(|c| (c.0 - a).abs() > 0.004);
                cells.push((a, true));
            }
            cells.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        let rows: &[f32] = if self.fine { &[0.0, 0.07, 0.36, 0.66, 0.93, 1.0] } else { &[0.0, 0.07, 0.93, 1.0] };
        for w in cells.windows(2) {
            let ((a, pane), (b, _)) = (w.at(0), w.at(1));
            for r in rows.windows(2) {
                let (lo, hi) = (r.at(0), r.at(1));
                let p = [point(b, lo), point(a, lo), point(a, hi), point(b, hi)];
                if pane && lo > 0.01 && hi < 0.99 {
                    if self.fine {
                        for side in [1.0f32, -1.0] {
                            let q = p.map(|v| v3(v.x * side, v.y, v.z));
                            let q = if side > 0.0 { q } else { [q[1], q[0], q[3], q[2]] };
                            self.glass.quad(tex::FLAT, q, [[0.0; 2]; 4], [30, 36, 38, 250]);
                        }
                    } else {
                        self.quad(p, [22, 27, 30, 240], [1.0; 4]);
                    }
                } else {
                    // The corners of a lorry cab are plain sheet metal.
                    let post = pane || !s.framed() && (1.03..1.96).contains(&a);
                    self.quad(p, if post { DARK } else { PAINT }, [1.0; 4]);
                    if self.fine {
                        self.quad([p[1], p[0], p[3], p[2]].map(|v| v - v3(v.x * 0.012, 0.0, 0.0)), INNER, [0.8; 4]);
                    }
                }
            }
        }
        let lid: Vec<V3> = cells.iter().map(|c| point(c.0, 1.0)).collect();
        self.cap(&lid, 0.035, if self.fine { 5 } else { 2 }, PAINT, false);
        if self.fine {
            let lining: Vec<V3> = lid.iter().map(|p| *p - UP * 0.03).collect();
            self.cap(&lining, 0.03, 2, INNER, true);
            self.interior(cowl, deck);
        }
    }

    fn interior(&mut self, cowl: f32, deck: f32) {
        let s = *self.s;
        let floor = s.seat.y - 0.24;
        let x = s.w * 0.5 - 0.1;
        let a = cowl + 0.05;
        let b = deck.max(a + 1.2) - 0.05;
        let mut lining = |sides: &[f32], a: f32, b: f32, x: f32| {
            self.sided([v3(0.0, floor, b), v3(x, floor, b), v3(x, floor, a), v3(0.0, floor, a)], INNER, [0.4; 4], sides);
            if x > WELL {
                self.sided([v3(x, floor, b), v3(x, floor, a), v3(x, s.belt - 0.01, a), v3(x, s.belt - 0.01, b)], INNER, [0.4, 0.4, 0.9, 0.9], sides);
                self.sided([v3(x, floor, a), v3(x, floor, b), v3(x + 0.02, s.belt, b), v3(x + 0.02, s.belt, a)], INNER, [0.4, 0.4, 0.9, 0.9], sides);
            }
        };
        match s.door() {
            Some([p, q]) => {
                lining(&[-1.0], a, b, x);
                lining(&[1.0], a, p, x);
                lining(&[1.0], p, q, WELL);
                lining(&[1.0], q, b, x);
                self.steps([p, q], floor);
            }
            None => lining(&[1.0, -1.0], a, b, x),
        }
        let dash = s.seat.z - 0.62;
        let top = s.belt + 0.0;
        let front = a.min(dash - 0.1);
        let shape = [v3(0.0, floor + 0.1, dash + 0.02), v3(0.0, top - 0.12, dash), v3(0.0, top - 0.01, dash - 0.07), v3(0.0, top, front)];
        for w in shape.windows(2) {
            let (p, q) = (w.at(0), w.at(1));
            self.quad([p, p + v3(x, 0.0, 0.0), q + v3(x, 0.0, 0.0), q], DARK, [0.8; 4]);
        }
        let seat = |m: &mut Mesh, at: V3, col: [u8; 4]| {
            let n = 6;
            let back = [(0.0, 0.05, 0.2), (0.12, 0.06, 0.24), (0.34, 0.055, 0.25), (0.52, 0.045, 0.2), (0.56, 0.03, 0.12), (0.72, 0.035, 0.12), (0.76, 0.01, 0.08)];
            for w in back.windows(2) {
                let ((y0, d0, w0), (y1, d1, w1)) = (w.at(0), w.at(1));
                for i in 0..n * 2 {
                    let f = |i: i32, y: f32, d: f32, w: f32| {
                        let (sn, cs) = (i as f32 / n as f32 * PI).sin_cos();
                        at + v3(cs * w, y + 0.02, 0.24 + y * 0.28 + sn * d)
                    };
                    m.quad(tex::FLAT, [f(i + 1, y0, d0, w0), f(i, y0, d0, w0), f(i, y1, d1, w1), f(i + 1, y1, d1, w1)], [[0.0; 2]; 4], col);
                }
            }
            m.boxed(tex::FLAT, Xf { t: at + v3(0.0, -0.02, 0.02), ..Xf::axis(v3(1.0, 0.0, 0.0), 0.12) }, v3(0.24, 0.06, 0.25), 1.0, col);
        };
        let cloth = [74, 72, 70, 30];
        for side in [-1.0f32, 1.0] {
            let mut z = s.seat.z;
            if s.door().is_none() || side < 0.0 {
                seat(&mut self.m, v3(s.seat.x.abs() * side, s.seat.y - 0.06, z), cloth);
            }
            while s.roof_b - s.l * 0.5 - z > 1.0 && !s.laden() {
                z += 0.86;
                if side > 0.0 && s.door().is_some_and(|d| z < d[1] + 0.3) {
                    continue;
                }
                seat(&mut self.m, v3(s.seat.x.abs() * side, s.seat.y - 0.04, z), cloth);
            }
        }
        let hub = v3(s.seat.x, s.seat.y + 0.33, s.seat.z - 0.45);
        self.m.tube(tex::FLAT, &[(hub + v3(0.0, -0.08, -0.22), 0.03), (hub, 0.035)], 6, DARK, true);
        let tilt = Xf { t: hub, ..Xf::axis(v3(1.0, 0.0, 0.0), -0.38) };
        let n = 18;
        let rim: Vec<(V3, f32)> = (0..=n)
            .map(|i| {
                let (sn, cs) = (i as f32 / n as f32 * TAU).sin_cos();
                (tilt.point(v3(cs * 0.18, sn * 0.18, 0.0)), 0.014)
            })
            .collect();
        self.m.tube(tex::FLAT, &rim, 5, DARK, false);
        for a in [0.0f32, PI, -PI * 0.5] {
            self.m.tube(tex::FLAT, &[(tilt.point(v3(0.0, 0.0, 0.0)), 0.02), (tilt.point(v3(a.cos() * 0.18, a.sin() * 0.18, 0.0)), 0.012)], 4, DARK, false);
        }
        self.m.boxed(tex::FLAT, Xf { t: hub + v3(0.0, 0.03, -0.17), ..tilt }, v3(0.16, 0.07, 0.03), 1.0, [18, 20, 22, 200]);
        self.m.boxed(tex::FLAT, Xf::at(v3(0.0, s.belt - 0.1, dash + 0.01)), v3(0.12, 0.06, 0.012), 1.0, [14, 18, 24, 240]);
    }

    /// Two steps up from the door, between walls, with a rail to hold on to.
    fn steps(&mut self, [p, q]: [f32; 2], floor: f32) {
        let (mid, half) = ((p + q) * 0.5, (q - p) * 0.5);
        for (x, top) in [(0.98, 0.42), (0.66, 0.67)] {
            self.m.boxed(tex::FLAT, Xf::at(v3(x, (top + 0.26) * 0.5, mid)), v3(0.16, (top - 0.26) * 0.5, half), 1.0, INNER);
            self.m.boxed(tex::FLAT, Xf::at(v3(x + 0.145, top + 0.002, mid)), v3(0.02, 0.006, half), 1.0, rgb(0.9, 0.7, 0.2, 0.2));
        }
        self.m.boxed(tex::FLAT, Xf::at(v3(WELL - 0.01, (floor + 0.26) * 0.5, mid)), v3(0.012, (floor - 0.26) * 0.5, half), 1.0, INNER);
        for z in [p - 0.02, q + 0.02] {
            self.m.boxed(tex::FLAT, Xf::at(v3((WELL + 1.17) * 0.5, (floor + 0.26) * 0.5, z)), v3((1.17 - WELL) * 0.5, (floor - 0.26) * 0.5, 0.02), 1.0, INNER);
        }
        let post = v3(WELL + 0.02, floor, q + 0.03);
        self.m.tube(tex::FLAT, &[(post, 0.018), (post + UP * 1.95, 0.018)], 6, rgb(0.9, 0.7, 0.2, 0.5), false);
    }
    /// Takes the skin off where the door is.
    fn open(&mut self) {
        let Some([p, q]) = self.s.door().filter(|_| self.fine) else { return };
        let top = self.s.greenhouse(1.2, 0.93).y;
        for m in [&mut self.m, &mut self.glass] {
            let verts = &m.verts;
            let at = |i: u32| verts.get(i as usize).map_or(V3::default(), |v| v3(v.pos[0], v.pos[1], v.pos[2]));
            for (_, l) in &mut m.tris {
                *l = l
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .filter(|t| {
                        let [a, b, c] = t.map(at);
                        let c = (a + b + c) * (1.0 / 3.0);
                        !(c.x > 1.13 && c.y < top && c.y > 0.29 && (p..q).contains(&c.z))
                    })
                    .flatten()
                    .copied()
                    .collect();
            }
        }
    }

    fn details(&mut self, plate: [u8; 4]) {
        let s = *self.s;
        let bh = s.nose - s.ride;
        let y = |k: f32| s.ride + bh * k;
        let fine = self.fine;
        let _n = if fine { 5 } else { 2 };
        let old = s.style & ROUND != 0;
        if s.style & BARS != 0 {
            self.patch([0.0, 0.97], [y(0.62), y(0.95)], [4, 1], 0.006, DARK);
            for i in 0..3 {
                let h = y(0.68 + i as f32 * 0.1);
                self.patch([0.0, 0.62], [h, h + 0.012], [3, 1], 0.014, CHROME);
            }
            self.patch([0.0, 1.03], [y(0.34), y(0.52)], [6, 1], 0.05, CHROME);
            self.patch([1.97, 3.0], [y(0.34), y(0.52)], [6, 1], 0.05, CHROME);
        } else if s.framed() {
            // One dark band from lamp to lamp under the windscreen, upright bars in its middle, and a steel bumper.
            self.patch([0.0, 0.66], [y(0.5), y(0.74)], [4, 1], 0.004, DARK);
            for i in 0..5 {
                let u = 0.05 + i as f32 * 0.1;
                self.patch([u, u + 0.035], [y(0.52), y(0.72)], [1, 1], 0.016, CHROME);
            }
            self.patch([0.0, 0.9], [y(0.8), y(0.815)], [5, 1], 0.008, CHROME);
            self.patch([0.0, 1.12], [y(0.0), y(0.3)], [7, 2], 0.05, [74, 77, 82, 120]);
            self.patch([0.55, 0.82], [y(0.1), y(0.2)], [2, 1], 0.056, LENS);
            if fine {
                let (x, top) = (s.w * 0.42, s.greenhouse(0.2, 0.96));
                self.m.boxed(tex::FLAT, Xf { t: v3(0.0, top.y + 0.01, top.z - 0.06), ..Xf::axis(v3(1.0, 0.0, 0.0), -0.3) }, v3(x, 0.01, 0.085), 1.0, DARK);
                for side in [-1.0f32, 1.0] {
                    // A step under each door and a tall mirror on its arm.
                    self.m.boxed(tex::FLAT, Xf::at(v3(side * (s.w * 0.5 - 0.1), s.ride - 0.03, s.z(s.over - s.wheel - 0.24))), v3(0.1, 0.02, 0.16), 1.0, CHROME);
                    let a = s.greenhouse(1.06, 0.75);
                    let m = v3(side * (s.w * 0.5 + 0.17), a.y - 0.18, a.z - 0.05);
                    self.m.tube(tex::FLAT, &[(v3(side * a.x, a.y, a.z), 0.012), (m + UP * 0.2, 0.012), (m - UP * 0.2, 0.012), (v3(side * a.x * 1.04, a.y - 0.42, a.z), 0.012)], 6, DARK, false);
                    self.m.boxed(tex::FLAT, Xf::at(m), v3(0.085, 0.16, 0.025), 1.0, DARK);
                    self.m.boxed(tex::FLAT, Xf::at(m + v3(0.0, 0.0, 0.027)), v3(0.072, 0.145, 0.002), 1.0, [58, 66, 74, 235]);
                }
            }
        } else {
            self.patch([0.0, 0.5], [y(0.7), y(0.86)], [3, 1], 0.004, DARK);
            self.patch([0.0, 0.5], [y(0.86), y(0.885)], [3, 1], 0.01, CHROME);
            self.patch([0.0, 0.78], [y(0.1), y(0.38)], [4, 2], 0.004, DARK);
            if fine {
                for i in 0..4 {
                    let h = y(0.14 + i as f32 * 0.06);
                    self.patch([0.3, 0.76], [h, h + 0.008], [3, 1], 0.012, TRIM);
                }
            }
        }
        let (low, off) = s.plate_seat();
        self.patch([0.0, 0.3], [low, low + 0.11], [1, 1], off - if old { 0.006 } else { 0.01 }, plate);
        let rear = !s.laden();
        if rear {
            let t = s.tail - s.ride;
            self.patch([2.7, 3.0], [s.ride + t * 0.5, s.ride + t * 0.5 + 0.11], [1, 1], 0.012, plate);
        }
        self.lamps_into(0.004, LENS, RED);
        if !fine {
            return;
        }
        let door = |p: f32| s.station(s.seam(p));
        let gap = 0.0045 / s.shell();
        for p in s.panes {
            let u = door(*p);
            let low = s.arch(s.skin(u, s.ride, 0.0).z).max(s.ride + 0.1);
            let high = s.shoulder(s.skin(u, s.belt, 0.0).z) - 0.03;
            if low < high {
                self.patch([u - gap, u + gap], [low, high], [1, 8], 0.0025, DARK);
            }
        }
        for w in s.panes.windows(2).take(2) {
            let u = door(lerp(w.at(0), w.at(1), 0.84));
            let h = s.belt - 0.12;
            self.patch([u - 0.075 / s.l, u + 0.075 / s.l], [h, h + 0.024], [2, 1], 0.03, if old { CHROME } else { PAINT });
            self.patch([u - 0.07 / s.l, u + 0.07 / s.l], [h - 0.012, h], [2, 1], 0.004, DARK);
        }
        let hinge = s.skin(s.station(s.z(s.cowl) + 0.32), s.belt, 0.0);
        let eye = hinge + v3(0.1, 0.075, 0.0);
        for side in if s.framed() { &[][..] } else { &[-1.0f32, 1.0][..] } {
            let e = v3(eye.x * side, eye.y, eye.z);
            let ring = [(-0.07, 0.03), (-0.055, 0.075), (-0.01, 0.09), (0.045, 0.085)];
            let path: Vec<(V3, f32)> = ring.iter().map(|(z, r)| (e + v3(0.0, 0.0, *z), *r)).collect();
            let start = self.m.verts.len();
            self.m.tube(tex::FLAT, &path, 10, PAINT, true);
            for v in self.m.verts.iter_mut().skip(start) {
                let [_, y, _] = &mut v.pos;
                *y = e.y + (*y - e.y) * 0.72;
            }
            self.m.boxed(tex::FLAT, Xf::at(e + v3(0.0, 0.0, 0.048)), v3(0.066, 0.042, 0.002), 1.0, [58, 66, 74, 235]);
            self.m.tube(tex::FLAT, &[(e - v3(0.03 * side, 0.03, 0.0), 0.02), (v3((hinge.x - 0.05) * side, hinge.y - 0.02, hinge.z), 0.025)], 5, DARK, false);
        }
        let line: Vec<V3> = (0..=8)
            .map(|i| {
                let z = lerp(s.z(0.1), s.z(s.cowl), i as f32 / 8.0);
                let e = s.skin(s.station(z), s.shoulder(z), 0.0);
                v3(e.x * 0.86, s.shoulder(z) + 0.0145, z)
            })
            .collect();
        if s.cowl > 0.5 {
            self.ribbon(&line, v3(0.003, 0.0, 0.0), DARK);
        }
        if s.framed() {
            return;
        }
        self.m.tube(tex::FLAT, &[(v3(s.w * 0.28, s.ride + 0.03, s.z(s.shell()) - 0.3), 0.03), (v3(s.w * 0.28, s.ride + 0.03, s.z(s.shell()) + 0.0), 0.032)], 8, CHROME, false);
    }

    fn lamps_into(&mut self, off: f32, front: [u8; 4], back: [u8; 4]) {
        let s = *self.s;
        let bh = s.nose - s.ride;
        let n = if self.fine { 6 } else { 2 };
        let old = s.style & ROUND != 0;
        let heavy = s.square > 8.5 && !old;
        let (a, b, lo, hi) = if old {
            (0.68, 0.96, 0.64, 0.93)
        } else if heavy {
            (0.66, 1.01, 0.5, 0.74)
        } else {
            (0.56, 1.075, 0.7, 0.9)
        };
        self.patch([a, b], [s.ride + bh * lo, s.ride + bh * hi], [n, 2], off, front);
        let t = s.tail - s.ride;
        if !s.laden() {
            let (a, b) = if old {
                (2.04, 2.36)
            } else if heavy {
                (1.995, 2.13)
            } else {
                (1.95, 2.42)
            };
            let (lo, hi) = if heavy { (0.42, 0.8) } else { (0.66, 0.84) };
            self.patch([a, b], [s.ride + t * lo, s.ride + t * hi], [n, 2], off, back);
        }
    }

    fn extras(&mut self, livery: usize) {
        let s = *self.s;
        if s.style & CARGO != 0 {
            let (a, b) = (s.z(2.3), s.z(s.l));
            let mid = v3(0.0, 0.0, (a + b) * 0.5);
            self.m.boxed(tex::FLAT, Xf::at(mid + UP * 0.78 - v3(0.0, 0.0, 0.3)), v3(0.42, 0.11, (b - a) * 0.5 + 0.35), 1.0, DARK);
            self.m.boxed(tex::FLAT, Xf::at(mid + UP * 2.2), v3(s.w * 0.5 + 0.04, 1.2, (b - a) * 0.5), 1.0, [214, 212, 204, 70]);
            if self.fine {
                for i in 0..=9 {
                    let z = lerp(a, b, i as f32 / 9.0);
                    self.quad(
                        [v3(s.w * 0.5 + 0.05, 1.0, z + 0.03), v3(s.w * 0.5 + 0.05, 1.0, z - 0.03), v3(s.w * 0.5 + 0.05, 3.4, z - 0.03), v3(s.w * 0.5 + 0.05, 3.4, z + 0.03)],
                        [186, 184, 178, 90],
                        [1.0; 4],
                    );
                }
                self.quad([v3(0.0, 1.05, b + 0.01), v3(0.006, 1.05, b + 0.01), v3(0.006, 3.35, b + 0.01), v3(0.0, 3.35, b + 0.01)], DARK, [1.0; 4]);
                self.quad([v3(0.7, 0.62, b + 0.02), v3(1.0, 0.62, b + 0.02), v3(1.0, 0.76, b + 0.02), v3(0.7, 0.76, b + 0.02)], RED, [1.0; 4]);
            }
        }
        let mid = s.z((s.roof_a + s.roof_b) * 0.5 - 0.1);
        if s.style & BEACON != 0 {
            self.m.boxed(tex::FLAT, Xf::at(v3(0.0, s.h + 0.03, mid)), v3(0.56, 0.03, 0.12), 1.0, DARK);
            for (x, c) in [(-0.32, [30, 60, 190, 240]), (0.32, [190, 26, 22, 240])] {
                self.m.boxed(tex::FLAT, Xf::at(v3(x, s.h + 0.075, mid)), v3(0.22, 0.03, 0.1), 1.0, c);
            }
            let band = if livery == GENDARME { [178, 34, 30, 200] } else { [24, 52, 128, 200] };
            self.patch([1.08, 1.92], [s.belt - 0.27, s.belt - 0.17], [14, 1], 0.003, band);
        }
        if s.style & SIGN != 0 {
            self.m.boxed(tex::FLAT, Xf::at(v3(0.0, s.h + 0.07, mid)), v3(0.24, 0.065, 0.08), 1.0, [236, 226, 180, 120]);
            for i in 0..18 {
                let u = 1.12 + i as f32 * 0.042;
                self.patch([u, u + 0.021], [s.belt - 0.2 + (i % 2) as f32 * 0.045, s.belt - 0.155 + (i % 2) as f32 * 0.045], [1, 1], 0.003, DARK);
            }
        }
    }
}

/// Recomputes normals, averaging faces that meet at less than the crease angle.
pub fn smooth_normals(m: &Mesh, crease: f32) -> Mesh {
    let mut out = Mesh::default();
    let mut near: HashMap<[i32; 3], Vec<V3>> = HashMap::new();
    let key = |p: [f32; 3]| p.map(|v| (v * 2500.0).round() as i32);
    let vert = |i: u32| m.verts.get(i as usize).copied().unwrap_or_default();
    let pos = |i: u32| {
        let [x, y, z] = vert(i).pos;
        v3(x, y, z)
    };
    let face = |t: &[u32]| {
        let (a, b, c) = (pos(t.at(0)), pos(t.at(1)), pos(t.at(2)));
        (b - a).cross(c - a)
    };
    for (_, l) in &m.tris {
        for t in l.as_chunks::<3>().0 {
            let n = face(t);
            if n.len2() > 1e-14 {
                for i in t {
                    near.entry(key(vert(*i).pos)).or_default().push(n);
                }
            }
        }
    }
    type Corner = ([i32; 3], [u8; 4], [u8; 4]);
    let mut seen: HashMap<Corner, u32> = HashMap::new();
    for (mat, l) in &m.tris {
        for t in l.as_chunks::<3>().0 {
            let n = face(t);
            if n.len2() <= 1e-14 {
                continue;
            }
            let u = n.norm();
            let mut id = [0u32; 3];
            for (d, i) in id.iter_mut().zip(t) {
                let v = vert(*i);
                let sum = near.get(&key(v.pos)).into_iter().flatten().filter(|o| o.norm().dot(u) > crease).fold(V3::default(), |a, o| a + *o);
                let packed = crate::mesh::pack_n(sum.norm(), f32::from(v.nrm[3]) / 255.0);
                *d = *seen.entry((key(v.pos), packed, v.col)).or_insert_with(|| {
                    out.verts.push(crate::ffi::Vertex { nrm: packed, ..v });
                    out.verts.len() as u32 - 1
                });
            }
            out.tri(*mat as usize, id);
        }
    }
    out
}

fn wheel(r: f32, fine: bool, style: usize) -> Mesh {
    let mut m = Mesh::default();
    let n = if fine { 22 } else { 10 };
    let hw = 0.1 + (r - 0.3) * 0.3;
    // Lorries and buses roll on dished steel discs, not on alloy spokes.
    let steel = matches!(style, TRUCK | BUS | LIGHT | HEAVY | RIG..=LOWBED);
    let profile: &[(f32, f32, [u8; 4])] = if fine && steel {
        &[
            (0.66, -0.8, TYRE),
            (0.9, -1.0, TYRE),
            (0.985, -0.82, TYRE),
            (1.0, -0.4, TYRE),
            (1.0, 0.4, TYRE),
            (0.985, 0.82, TYRE),
            (0.9, 1.0, TYRE),
            (0.67, 0.88, TYRE),
            (0.65, 0.92, WORN),
            (0.62, 0.86, WORN),
            (0.59, 0.35, WORN),
            (0.42, 0.05, WORN),
            (0.27, 0.12, WORN),
            (0.24, 0.14, WORN),
            (0.21, 0.62, DARK),
            (0.17, 0.72, DARK),
            (0.0, 0.74, DARK),
        ]
    } else if fine {
        &[
            (0.66, -0.8, TYRE),
            (0.9, -1.0, TYRE),
            (0.985, -0.82, TYRE),
            (1.0, -0.4, TYRE),
            (1.0, 0.4, TYRE),
            (0.985, 0.82, TYRE),
            (0.9, 1.0, TYRE),
            (0.68, 0.86, TYRE),
            (0.66, 0.8, WORN),
            (0.62, 0.5, WORN),
            (0.6, 0.0, DARK),
            (0.0, 0.0, DARK),
        ]
    } else {
        &[(0.7, -0.9, TYRE), (1.0, -0.8, TYRE), (1.0, 0.8, TYRE), (0.68, 0.9, TYRE), (0.6, 0.6, CHROME), (0.0, 0.7, CHROME)]
    };
    for w in profile.windows(2) {
        let ((r0, x0, _), (r1, x1, col)) = (w.at(0), w.at(1));
        for i in 0..n {
            let p = |k: u32, rr: f32, x: f32| {
                let (sn, cs) = (k as f32 / n as f32 * TAU).sin_cos();
                v3(x * hw, sn * rr * r, cs * rr * r)
            };
            m.quad(tex::FLAT, [p(i, r0, x0), p(i, r1, x1), p(i + 1, r1, x1), p(i + 1, r0, x0)], [[0.0; 2]; 4], col);
        }
    }
    if fine && steel {
        let ring = |n: usize, rr: f32| (0..n).map(move |i| (i as f32 / n as f32 * TAU, rr * r));
        for (a, d) in ring(10, 0.32) {
            let (sn, cs) = a.sin_cos();
            m.tube(tex::FLAT, &[(v3(hw * 0.06, sn * d, cs * d), r * 0.028), (v3(hw * 0.3, sn * d, cs * d), r * 0.024)], 6, CHROME, true);
        }
        // Hand holes near the rim.
        for (a, d) in ring(8, 0.5) {
            let (sn, cs) = a.sin_cos();
            m.tube(tex::FLAT, &[(v3(hw * 0.12, sn * d, cs * d), r * 0.055), (v3(hw * 0.225, sn * d, cs * d), r * 0.055)], 9, TYRE, true);
        }
    } else if fine {
        let spokes = [5, 10, 8, 6, 7].at(style % 5);
        for i in 0..spokes {
            let a = i as f32 / spokes as f32 * TAU;
            let xf = Xf::axis(v3(1.0, 0.0, 0.0), a);
            let wide = 0.5 / spokes as f32;
            let p = |rr: f32, w: f32, x: f32| xf.point(v3(x * hw, rr * r, w * r));
            let (a, b, c, d) = (p(0.12, wide * 0.55, 0.62), p(0.12, -wide * 0.55, 0.62), p(0.64, -wide, 0.6), p(0.64, wide, 0.6));
            let e = |v: V3| v - v3(0.03, 0.0, 0.0);
            for q in [[a, b, c, d], [b, e(b), e(c), c], [e(a), a, d, e(d)]] {
                m.quad(tex::FLAT, q, [[0.0; 2]; 4], WORN);
            }
        }
        m.tube(tex::FLAT, &[(v3(hw * 0.2, 0.0, 0.0), r * 0.17), (v3(hw * 0.66, 0.0, 0.0), r * 0.15)], 10, WORN, true);
    }
    smooth_normals(&m, 0.75)
}

pub struct Model {
    pub spec: Spec,
    pub cpu: Mesh,
    pub panes: Mesh,
    pub body: [Shared; 2],
    pub glass: Shared,
    pub lights: [Shared; 2],
    pub beacons: [Shared; 2],
    pub wheel: [Shared; 2],
    /// What turns with the bars of a two-wheeler, and a bicycle's cranks and pedal.
    pub fork: Shared,
    pub crank: [Shared; 2],
    /// The two leaves of a bus door, frame and pane, each hanging from its outer edge.
    pub leaves: Vec<[Shared; 2]>,
    /// Seats of the front and the rear number plate.
    pub mounts: [Option<Xf>; 2],
}

/// Near and far bodies with their glass, lamps, beacons and wheels.
type Parts = (Spec, (Mesh, Mesh), (Mesh, Mesh), [Mesh; 2], [Mesh; 2], [Mesh; 2], [Mesh; 3]);
pub fn shape(i: usize) -> Parts {
    let spec = SPECS.get(i).copied().unwrap_or(BASE);
    if spec.two() {
        let (body, fork, lamps) = crate::bikes::shape(i, true);
        let (mut far, nose, _) = crate::bikes::shape(i, false);
        far.append(&nose, Xf::ID, None);
        let wheels = [true, false].map(|f| crate::bikes::wheel(i, spec.wheel, f));
        for z in spec.axles() {
            far.append(&wheels[1], Xf::at(v3(0.0, spec.wheel, z)), None);
        }
        let [crank, pedal] = if i == BIKE { crate::bikes::extras() } else { Default::default() };
        return (spec, (body, Mesh::default()), (far, Mesh::default()), lamps, Default::default(), wheels, [fork, crank, pedal]);
    }
    if i == TRACTOR {
        let (near, far, lamps, wheels, extra) = crate::tractor::shape(&spec);
        return (spec, (near, Mesh::default()), (far, Mesh::default()), lamps, Default::default(), wheels, extra);
    }
    if crate::semi::is_trailer(i) {
        return crate::semi::shape(i, &spec);
    }
    let body = |fine: bool| {
        let mut k = Maker { s: &spec, m: Mesh::default(), glass: Mesh::default(), fine };
        k.shell();
        k.cabin();
        k.details(crate::plates::board(i));
        k.extras(i);
        if i == RIG {
            crate::semi::chassis(&mut k.m, &spec, fine);
        } else if spec.framed() {
            crate::lorry::frame(&mut k.m, &spec, fine);
        }
        k.open();
        if !fine {
            let w = wheel(spec.wheel, false, 0);
            for z in spec.axles() {
                k.m.append(&w, Xf::at(v3(spec.track(), spec.wheel, z)), None);
                k.m.append(&w, Xf::yaw(PI, v3(-spec.track(), spec.wheel, z)), None);
            }
        }
        (smooth_normals(&k.m, 0.8), smooth_normals(&k.glass, 0.8))
    };
    let light = |front: bool| {
        let mut k = Maker { s: &spec, m: Mesh::default(), glass: Mesh::default(), fine: true };
        let none = [0; 4];
        k.lamps_into(0.007, if front { rgb(1.0, 0.95, 0.85, 1.0) } else { none }, if front { none } else { rgb(1.0, 0.08, 0.05, 1.0) });
        if spec.framed() && !front {
            crate::lorry::tail_lamps(&mut k.m, &spec);
        }
        let keep = |v: u32| k.m.verts.get(v as usize).is_some_and(|v| v.col[3] > 0);
        for (_, l) in &mut k.m.tris {
            *l = l.as_chunks::<3>().0.iter().filter(|t| t.iter().all(|i| keep(*i))).flatten().copied().collect();
        }
        k.m
    };
    let beacon = |side: f32, col: [u8; 4]| {
        let mut m = Mesh::default();
        let mid = spec.z((spec.roof_a + spec.roof_b) * 0.5 - 0.1);
        m.boxed(tex::FLAT, Xf::at(v3(0.32 * side, spec.h + 0.076, mid)), v3(0.225, 0.034, 0.105), 1.0, col);
        m
    };
    (
        spec,
        body(true),
        body(false),
        [light(true), light(false)],
        [beacon(-1.0, [60, 110, 255, 255]), beacon(1.0, [255, 50, 40, 255])],
        [wheel(spec.wheel, true, i), wheel(spec.wheel, false, i)],
        Default::default(),
    )
}
pub fn load() -> Vec<Model> {
    let made: Vec<_> = std::thread::scope(|s| {
        let jobs: Vec<_> = (0..COUNT).map(|i| s.spawn(move || shape(i))).collect();
        jobs.into_iter().filter_map(|j| j.join().ok()).collect()
    });
    let up = |m: &Mesh| Rc::new(m.upload());
    made.into_iter()
        .enumerate()
        .map(|(i, (spec, near, far, lights, beacons, wheels, [fork, crank, pedal]))| Model {
            spec,
            mounts: crate::plates::mounts(i, &spec),
            body: [up(&near.0), up(&far.0)],
            glass: up(&near.1),
            lights: lights.each_ref().map(up),
            beacons: beacons.each_ref().map(up),
            wheel: wheels.each_ref().map(up),
            fork: up(&fork),
            crank: [up(&crank), up(&pedal)],
            leaves: if spec.door().is_some() { [1.0, -1.0].map(|s| leaf(&spec, s).each_ref().map(up)).to_vec() } else { Vec::new() },
            cpu: near.0,
            panes: near.1,
        })
        .collect()
}

/// One leaf of a bus door, following the curve of the flank; it reaches along `way` from its hinge.
fn leaf(s: &Spec, way: f32) -> [Mesh; 2] {
    let (mut frame, mut pane) = (Mesh::default(), Mesh::default());
    let [p, q] = DOOR;
    let mid = (p + q) * 0.5;
    let wide = (q - p) * 0.5 - 0.012;
    let point = |y: f32| {
        let x = if y < s.belt { s.skin(s.station(mid), y, 0.0).x } else { s.greenhouse(1.1, (y - s.belt) / (s.h - 0.035 - s.belt)).x };
        v3(x - HINGE, y, 0.0)
    };
    let top = s.greenhouse(1.2, 0.93).y - 0.01;
    let rows = [0.31, 0.42, 0.8, 1.2, 1.6, 2.1, 2.5, top - 0.09, top];
    let cols = [0.012, 0.07, wide - 0.05, wide];
    for (i, r) in rows.windows(2).enumerate() {
        for (j, c) in cols.windows(2).enumerate() {
            let glass = j == 1 && i > 0 && i + 2 < rows.len();
            let z = |v: f32| v3(0.0, 0.0, v * way);
            let a = [point(r.at(0)) + z(c.at(0)), point(r.at(0)) + z(c.at(1)), point(r.at(1)) + z(c.at(1)), point(r.at(1)) + z(c.at(0))];
            for (back, k) in [(way > 0.0, 0.0), (way < 0.0, -0.035)] {
                let f = a.map(|v| v + v3(if glass { -0.017 } else { k }, 0.0, 0.0));
                let f = if back { [f[1], f[0], f[3], f[2]] } else { f };
                let m = if glass { &mut pane } else { &mut frame };
                m.quad(tex::FLAT, f, [[0.0; 2]; 4], if glass { [30, 36, 38, 250] } else { DARK });
            }
        }
    }
    // Rubber edges and a handle along the inside.
    let rail = |y: f32| point(y) + v3(-0.07, 0.0, wide * 0.8 * way);
    frame.tube(tex::FLAT, &[(rail(0.9), 0.012), (rail(1.7), 0.012)], 6, rgb(0.9, 0.7, 0.2, 0.5), false);
    [frame, pane]
}

/// What a firm adds to a van or lorry: its lettering, and panels in place of a van's rear side windows.
pub fn board(kind: usize, firm: usize) -> Mesh {
    let s = SPECS.get(kind).copied().unwrap_or(BASE);
    let (sheet, [[_, low], _, [_, high], _]) = crate::cargo::strip(firm);
    let mut m = Mesh::default();
    let n = 8;
    let paint = crate::cargo::body_paint(firm).map(|v| (v * 255.0) as u8);
    for i in 0..if s.style & CARGO == 0 { n } else { 0 } {
        for t in 0..3 {
            let p = |i: i32, t: i32| s.greenhouse(1.425 + i as f32 / n as f32 * 0.545, 0.03 + t as f32 * 0.315) + v3(0.014, 0.0, 0.0);
            let q = [p(i + 1, t), p(i, t), p(i, t + 1), p(i + 1, t + 1)];
            m.quad(tex::FLAT, q, [[0.0; 2]; 4], paint);
            m.quad(tex::FLAT, [q[1], q[0], q[3], q[2]].map(|v| v3(-v.x, v.y, v.z)), [[0.0; 2]; 4], paint);
        }
    }
    for i in 0..n {
        let k = |i: i32| i as f32 / n as f32;
        for side in [1.0f32, -1.0] {
            // From rear to front on the right-hand side, so that the words read forwards.
            let p = |i: i32, v: f32| {
                let q = if s.style & CARGO != 0 {
                    let mid = s.z((2.3 + s.l) * 0.5);
                    v3(s.w * 0.5 + 0.062, 1.65 + v * 1.1, mid + 2.2 - k(i) * 4.4)
                } else {
                    s.skin(1.66 - k(i) * 0.38, 0.6 + v * 0.58, 0.012)
                };
                v3(q.x * side, q.y, q.z)
            };
            let u = |i: i32| if side > 0.0 { k(i) } else { 1.0 - k(i) };
            let (a, b) = if side > 0.0 { (i, i + 1) } else { (i + 1, i) };
            m.quad(sheet, [p(a, 0.0), p(b, 0.0), p(b, 1.0), p(a, 1.0)], [[u(a), low], [u(b), low], [u(b), high], [u(a), high]], [255, 255, 255, 150]);
        }
    }
    m
}

/// Pushes vertices near a local impact point inwards along `dir`.
pub fn dent(m: &mut Mesh, at: V3, dir: V3, depth: f32) {
    let reach = 0.45 + depth * 1.6;
    for v in &mut m.verts {
        let p = v3(v.pos[0], v.pos[1], v.pos[2]);
        let k = 1.0 - (p - at).len() / reach;
        if k > 0.0 {
            let crumple = 0.55 + 0.9 * noise(p.x * 7.0 + p.y * 9.0, p.z * 7.0 - p.y * 5.0, 5, 0);
            v.pos = (p + dir * (depth * k * k * crumple)).arr();
            v.nrm = v.nrm.map(|n| n.saturating_add((k * 24.0 * (crumple - 1.0)) as u8));
        }
    }
}

pub const COLORS: [u32; 14] = [0xd9d9d6, 0x1c1d20, 0x8d9195, 0x5b6067, 0x7a1f1c, 0x24375a, 0xc8c2b2, 0x31503f, 0xa88a5c, 0x3e2c25, 0xb5532a, 0x6f8fa3, 0xe3d9bd, 0x42454a];
/// Kinds a private seller may offer.
pub fn on_sale() -> Vec<usize> {
    (0..COUNT).filter(|k| !matches!(*k, BUS | POLICE | GENDARME | TAXI | CURTAIN..=LOWBED)).collect()
}
impl Model {
    /// Whether its driver gets in by a door of its own.
    pub fn hinged(&self) -> bool {
        !self.spec.two() && !self.panes.is_empty() && self.leaves.is_empty()
    }
    /// Hands over the wheels in place, with everything that turns along with them.
    pub fn wheels(&self, c: &Car, xf: Xf, far: bool, add: &mut dyn FnMut(&Shared, Xf)) {
        if self.spec.two() {
            return self.stand_two(c.kind, xf, (c.bars(&self.spec), c.roll_angle, c.crank), far, add);
        }
        if c.kind == TRACTOR {
            return self.stand_tractor(c, xf, far, add);
        }
        let [near, distant] = &self.wheel;
        let wheel = if far { distant } else { near };
        if crate::semi::is_trailer(c.kind) {
            return crate::semi::wheels(&self.spec, c, xf, wheel, add);
        }
        for (k, z) in self.spec.axles().iter().enumerate() {
            for side in [1.0f32, -1.0] {
                let turn = if side > 0.0 { 0.0 } else { PI } + if k == 0 { c.steer } else { 0.0 };
                let base = Xf::yaw(turn, v3(self.spec.track() * side, self.spec.wheel - c.tilt.x * z - c.tilt.y * side * 0.5, *z));
                // Lorries stand on pairs of wheels at the back.
                let pair = self.spec.framed() && k == 1;
                for d in if pair && !far { &[0.0f32, 0.62][..] } else { &[0.0][..] } {
                    let at = Xf { t: v3(-d * self.spec.wheel, 0.0, 0.0), ..Xf::axis(v3(1.0, 0.0, 0.0), -c.roll_angle * side) };
                    add(wheel, xf.then(base).then(at));
                }
            }
        }
    }
}
pub const COLOR_NAMES: [[&str; 2]; 14] = [
    ["beyaz", "white"],
    ["siyah", "black"],
    ["gümüş", "silver"],
    ["füme", "slate grey"],
    ["bordo", "maroon"],
    ["lacivert", "navy"],
    ["bej", "beige"],
    ["çam yeşili", "pine green"],
    ["hardal", "tan"],
    ["kahverengi", "brown"],
    ["kiremit", "brick red"],
    ["buz mavisi", "ice blue"],
    ["krem", "cream"],
    ["gri", "grey"],
];
/// The nearest colour that has a name.
pub fn colour_name(tint: [f32; 4]) -> [&'static str; 2] {
    let far = |c: &u32| [16, 8, 0].iter().zip(tint).map(|(s, t)| ((c >> s & 255) as f32 / 255.0 - t).powi(2)).sum::<f32>();
    COLORS.iter().zip(COLOR_NAMES).min_by(|a, b| far(a.0).total_cmp(&far(b.0))).map_or(["", ""], |x| x.1)
}
pub fn paint(kind: usize, seed: u32) -> [f32; 4] {
    let c = match kind {
        POLICE => 0xe2e4e6,
        GENDARME => 0x3e5a86,
        TAXI => 0xe0a21a,
        BUS => 0x2f6d73,
        TRACTOR => [0x9c2f22, 0x2c6a43, 0x24507e].at(seed as usize % 3),
        _ => COLORS.at(hash(seed ^ 0x51) as usize % COLORS.len()),
    };
    [(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0, 0.86]
}
