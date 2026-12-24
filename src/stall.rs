//! How the shops look: product photographs, their pages on the laptop and the fittings of their branches.
use crate::cars::{self, SPECS};
use crate::desk::{Pen, RED, Tap, WHITE};
use crate::ffi;
use crate::gadgets::{CASES, HANDSETS};
use crate::game::Game;
use crate::interior::{BLACK, Plan, Rect, STEEL, soft};
use crate::mall::{
    AISLES, Deal, EXPRESS, Fate, KERVAN, LEVELS, Leaf, Lot, MANDAL, POSTAGE, RIHTIM, Stage, Talk, VEHICLES, WARES, Ware, about, aisle, cut, finds, front, list_price, middle, name, person, price, ware,
};
use crate::math::*;
use crate::mesh::{Mesh, Shared};
use crate::opinions::{self, badge, known, stars};
use crate::people::{self, Anim, Dress};
use crate::render::{Lamp, Object, Renderer, Scene, Skin};
use crate::suite::{GOOD, money, offers};
use crate::tex;
use crate::ui::{Col, Font, Ui, fade, icon, tr};
use crate::wear::{GOODS, SLOTS, Slot};
use std::rc::Rc;

const SHOT: [u32; 2] = [224, 224];

/// The carton of one marketplace and the soft bag of the other, standing on the ground.
pub fn parcels() -> [Shared; 2] {
    let mut carton = Mesh::default();
    soft(&mut carton, tex::PLASTER, Xf::at(v3(0.0, 0.1, 0.0)), v3(0.17, 0.1, 0.13), 0.006, [176, 134, 88, 20]);
    let tape = [16, 88, 82, 110];
    carton.boxed(tex::FLAT, Xf::at(v3(0.0, 0.1, 0.0)), v3(0.024, 0.1008, 0.1308), 1.0, tape);
    label(&mut carton, v3(0.095, 0.2008, 0.045));
    let mut bag = Mesh::default();
    soft(&mut bag, tex::FLAT, Xf::at(v3(0.0, 0.045, 0.0)), v3(0.18, 0.045, 0.135), 0.043, [126, 40, 74, 130]);
    bag.boxed(tex::FLAT, Xf::at(v3(0.0, 0.0455, 0.128)), v3(0.16, 0.004, 0.02), 1.0, [104, 32, 60, 130]);
    label(&mut bag, v3(0.06, 0.0905, 0.02));
    [Rc::new(carton.upload()), Rc::new(bag.upload())]
}
fn label(m: &mut Mesh, at: V3) {
    m.boxed(tex::FLAT, Xf::at(at), v3(0.052, 0.0008, 0.038), 1.0, [236, 234, 226, 60]);
    for k in 0..9 {
        let w = 0.0012 + (hash(k) % 3) as f32 * 0.0011;
        m.boxed(tex::FLAT, Xf::at(at + v3(-0.036 + k as f32 * 0.009, 0.001, 0.014)), v3(w, 0.0004, 0.014), 1.0, [28, 28, 30, 40]);
    }
    for k in 0..3 {
        m.boxed(tex::FLAT, Xf::at(at + v3(-0.012 - 0.004 * k as f32, 0.001, -0.008 - 0.009 * k as f32)), v3(0.026 - 0.004 * k as f32, 0.0004, 0.0016), 1.0, [70, 72, 78, 40]);
    }
}
/// Small goods as they are photographed: phones, covers, the charger, the pocket battery and the three parts.
pub fn models() -> Vec<Shared> {
    let up = |f: &dyn Fn(&mut Mesh)| {
        let mut m = Mesh::default();
        f(&mut m);
        Rc::new(m.upload())
    };
    let at = |x: f32, y: f32, z: f32| Xf::at(v3(x, y, z));
    // Two of a kind, one showing its face and one its back.
    let two = |m: &mut Mesh, one: &dyn Fn(&mut Mesh, Xf)| {
        let lean = |x: f32, z: f32, turn: f32| Xf::yaw(turn, v3(x, 0.0, z)).then(Xf::axis(v3(1.0, 0.0, 0.0), -0.16)).then(at(0.0, 0.0785, 0.0));
        one(m, lean(0.03, 0.012, 0.16));
        one(m, lean(-0.034, -0.02, PI + 0.22));
    };
    let lens = |m: &mut Mesh, f: Xf, y: f32| {
        let glass = [16, 18, 22, 250];
        let c = f.then(at(0.0172, y, -0.0046));
        soft(m, tex::FLAT, c, v3(0.0125, 0.0185, 0.0013), 0.0012, [38, 42, 48, 200]);
        for s in [-1.0, 1.0] {
            let p = c.point(v3(0.0, s * 0.0085, -0.001));
            m.tube(tex::FLAT, &[(p, 0.0062), (p - c.z * 0.0014, 0.0062), (p - c.z * 0.0014, 0.0)], 18, glass, false);
        }
    };
    let phones = HANDSETS.iter().enumerate().map(|(k, h)| {
        let best = k == crate::gadgets::FLAGSHIP;
        up(&|m| {
            two(m, &|m, f| {
                if best {
                    crate::props::flagship(m, f, h.shell);
                } else {
                    soft(m, tex::FLAT, f, v3(0.0365, 0.0775, 0.0039), 0.0036, h.shell);
                }
                soft(m, tex::FLAT, f.then(at(0.0, 0.0, 0.0034)), v3(0.0345, 0.0755, 0.0009), 0.0008, [10, 12, 15, 250]);
                m.boxed(tex::FLAT, f.then(at(0.0, 0.0, 0.0042)), v3(0.0328, 0.0735, 0.0003), 1.0, [40, 104, 118, 240]);
                m.boxed(tex::FLAT, f.then(at(0.0, 0.036, 0.0046)), v3(0.015, 0.0045, 0.0001), 1.0, [232, 240, 240, 90]);
                for i in 0..4 {
                    m.boxed(tex::FLAT, f.then(at(-0.021 + i as f32 * 0.014, -0.06, 0.0046)), v3(0.0044, 0.0044, 0.0001), 1.0, [226, 172 - i * 22, 84 + i * 30, 90]);
                }
                if !best {
                    lens(m, f, 0.055);
                }
            });
        })
    });
    let covers = CASES.iter().enumerate().map(|(k, c)| {
        up(&|m| {
            two(m, &|m, f| {
                // A shallow tray: the back and four raised edges round it.
                soft(m, tex::FLAT, f.then(at(0.0, 0.0, -0.0042)), v3(0.0382, 0.0792, 0.0013), 0.0012, c.1);
                for s in [-1.0, 1.0] {
                    soft(m, tex::FLAT, f.then(at(s * 0.0374, 0.0, 0.0)), v3(0.0012, 0.0792, 0.0052), 0.0011, c.1);
                    soft(m, tex::FLAT, f.then(at(0.0, s * 0.0784, 0.0)), v3(0.0382, 0.0012, 0.0052), 0.0011, c.1);
                }
                if crate::gadgets::magnetic(k) {
                    soft(m, tex::FLAT, f.then(at(0.0, 0.0555, -0.0048)), v3(0.033, 0.0102, 0.0008), 0.0007, [26, 28, 32, 60]);
                    let ring: Vec<(V3, f32)> = (0..=40).map(|k| k as f32 / 40.0 * TAU).map(|a| (f.point(v3(a.cos() * 0.0235, a.sin() * 0.0235 - 0.008, -0.0055)), 0.0007)).collect();
                    m.tube(tex::METAL, &ring, 5, STEEL, false);
                } else {
                    soft(m, tex::FLAT, f.then(at(0.0172, 0.055, -0.0048)), v3(0.0135, 0.0195, 0.0008), 0.0007, [26, 28, 32, 60]);
                }
            });
        })
    });
    let white = [232, 232, 228, 110];
    let quick = up(&|m| {
        soft(m, tex::FLAT, at(0.0, 0.026, 0.0), v3(0.026, 0.026, 0.026), 0.006, white);
        for s in [-1.0, 1.0] {
            let p = v3(s * 0.0095, 0.026, -0.026);
            m.tube(tex::METAL, &[(p, 0.0024), (p - v3(0.0, 0.0, 0.018), 0.0024), (p - v3(0.0, 0.0, 0.019), 0.0)], 10, STEEL, false);
        }
        m.boxed(tex::FLAT, at(0.0, 0.026, 0.0262), v3(0.0046, 0.0016, 0.0003), 1.0, BLACK);
        // The cable, coiled beside it.
        let coil: Vec<(V3, f32)> =
            (0..=70).map(|k| k as f32 / 70.0).map(|t| (v3(0.062 + (t * TAU * 2.6).cos() * (0.03 - 0.006 * t), 0.002 + t * 0.006, (t * TAU * 2.6).sin() * (0.03 - 0.006 * t)), 0.0019)).collect();
        m.tube(tex::FLAT, &coil, 7, white, true);
        for (t, a) in [(0.0, 0.0f32), (1.0, 3.7)] {
            soft(m, tex::FLAT, Xf::yaw(a, v3(0.062 + 0.03 * a.cos(), 0.004 + t * 0.004, 0.012)), v3(0.0045, 0.0032, 0.011), 0.003, white);
        }
    });
    let bank = up(&|m| {
        let f = Xf::yaw(0.5, v3(0.0, 0.011, 0.0));
        soft(m, tex::FLAT, f, v3(0.036, 0.011, 0.07), 0.009, [44, 48, 54, 120]);
        for k in 0..4 {
            m.boxed(tex::FLAT, f.then(at(-0.012 + k as f32 * 0.008, 0.0111, 0.055)), v3(0.002, 0.0002, 0.002), 1.0, [130, 236, 190, 254]);
        }
        m.boxed(tex::FLAT, f.then(at(0.0, 0.0, 0.0702)), v3(0.007, 0.0028, 0.0003), 1.0, BLACK);
    });
    let gold = [206, 170, 92, 220];
    let board = |m: &mut Mesh, f: Xf, half: V2, chips: &[[f32; 4]], col: [u8; 4]| {
        m.boxed(tex::FLAT, f, v3(half.x, 0.0008, half.y), 1.0, col);
        for c in chips {
            soft(m, tex::FLAT, f.then(at(c[0], 0.0016, c[1])), v3(c[2], 0.0011, c[3]), 0.0004, [22, 24, 28, 90]);
        }
        for k in 0..10 {
            m.boxed(tex::METAL, f.then(at(-half.x * 0.82 + half.x * 0.18 * k as f32, 0.0009, half.y - 0.002)), v3(half.x * 0.06, 0.0002, 0.0018), 1.0, gold);
        }
    };
    let disk = up(&|m| {
        let f = Xf::yaw(0.6, v3(0.0, 0.012, 0.0)).then(Xf::axis(v3(0.0, 0.0, 1.0), 0.12));
        board(m, f, v2(0.011, 0.04), &[[0.0, -0.024, 0.0085, 0.009], [0.0, -0.002, 0.0085, 0.009], [0.0, 0.02, 0.006, 0.006]], [20, 54, 60, 90]);
        m.boxed(tex::FLAT, f.then(at(0.0, 0.0029, -0.013)), v3(0.0088, 0.0001, 0.019), 1.0, [222, 118, 46, 80]);
        m.boxed(tex::FLAT, f.then(at(0.0, 0.0031, -0.02)), v3(0.006, 0.0001, 0.0014), 1.0, [246, 242, 232, 60]);
    });
    let card = up(&|m| {
        let f = Xf::yaw(0.45, v3(0.0, 0.03, 0.0)).then(Xf::axis(v3(0.0, 0.0, 1.0), PI * 0.5));
        board(m, f, v2(0.028, 0.045), &[[0.008, -0.012, 0.009, 0.009], [-0.01, 0.016, 0.006, 0.006]], [26, 34, 58, 90]);
        soft(m, tex::METAL, f.then(at(0.004, 0.005, -0.01)), v3(0.016, 0.004, 0.02), 0.001, [70, 74, 82, 200]);
        m.boxed(tex::METAL, f.then(at(0.0, 0.004, -0.0465)), v3(0.032, 0.009, 0.0008), 1.0, STEEL);
        for s in [-1.0, 1.0] {
            let p = f.point(v3(s * 0.012, 0.004, -0.047));
            let q = p - f.z * 0.012;
            m.tube(tex::FLAT, &[(p, 0.0035), (q, 0.0035), (q + UP * 0.02, 0.0042), (q + UP * 0.085, 0.0036), (q + UP * 0.086, 0.0)], 12, [30, 32, 36, 120], true);
        }
    });
    let repeater = up(&|m| {
        soft(m, tex::FLAT, at(0.0, 0.045, 0.0), v3(0.031, 0.042, 0.017), 0.012, white);
        for s in [-1.0, 1.0] {
            let p = v3(s * 0.037, 0.03, 0.0);
            m.tube(tex::FLAT, &[(p - UP * 0.012, 0.0), (p - UP * 0.011, 0.0048), (p + UP * 0.012, 0.0048), (p + UP * 0.075, 0.004), (p + UP * 0.077, 0.0)], 14, white, false);
        }
        for k in 0..3 {
            m.boxed(tex::FLAT, at(0.0, 0.052 - k as f32 * 0.009, 0.0171), v3(0.0016, 0.0016, 0.0003), 1.0, [120, 230, 190, 254]);
        }
    });
    let plate = up(&|m| m.append(&crate::power::disc(), Xf::yaw(0.7, V3::default()), None));
    let held = |m: Mesh, y: f32| up(&|to| to.append(&m, Xf::yaw(0.6, UP * y), None));
    let clips = [held(crate::clips::stand(), 0.0), held(crate::clips::holder(), 0.0), held(crate::clips::wallet(), 0.066)];
    phones.chain(covers).chain([quick, bank, disk, card, repeater, plate]).chain(clips).collect()
}

/// Where a product stands among the models.
fn stand(w: Ware) -> usize {
    let covers = HANDSETS.len();
    let rest = covers + CASES.len();
    match w {
        Ware::Phone(k) => k,
        Ware::Cover(k) => covers + k,
        Ware::Quick => rest,
        Ware::Bank => rest + 1,
        Ware::Part(k) => rest + 2 + k,
        Ware::Clip(k) => rest + 3 + crate::gadgets::PARTS.len() + k,
        _ => rest + 2 + crate::gadgets::PARTS.len(),
    }
}

impl Game {
    /// Photographs one product each frame until all of them have a picture.
    pub fn shoot_mall(&mut self, r: &mut Renderer) {
        if self.mall.taken >= WARES {
            return;
        }
        while self.mall.shots.len() < WARES {
            self.mall.shots.push(0);
        }
        self.mall.taken = self.mall.taken.max(1);
        let code = self.mall.taken;
        self.mall.taken += 1;
        let s = match ware(code) {
            Ware::Wear(k) => self.try_on(k),
            Ware::Cloth(k) => self.swatch(k),
            Ware::Gear(k) => {
                let mut s = self.still_life(k);
                let back = s.cam.z * [0.42, 0.06, 0.75, 0.05, 0.55, 1.3].at(k);
                s.cam.t += back;
                s
            }
            _ => self.close_up(code),
        };
        let t = ffi::target(SHOT[0], SHOT[1], 0);
        r.view(&s, t, SHOT, 0.0);
        put(&mut self.mall.shots, code, t);
    }
    fn swatch(&self, k: usize) -> Scene {
        let mut s = self.studio();
        let m = std::rc::Rc::new(crate::drapes::sample(k).upload());
        s.objects.push(Object { mesh: self.kit.stage.clone(), xf: Xf::at(v3(0.0, -0.002, 0.0)).scaled(v3(3.0, 3.0, 3.0)), tint: [0.86, 0.87, 0.88, 0.1], shadow: false, emissive: 0.0 });
        s.objects.push(Object { mesh: m, xf: Xf::yaw(PI, V3::default()), tint: [1.0; 4], shadow: false, emissive: 0.0 });
        s.cam = Xf::at(v3(0.0, 0.35, 1.75));
        s
    }
    fn close_up(&self, code: usize) -> Scene {
        let mut s = self.studio();
        let Some(m) = self.mall.models.get(stand(ware(code))) else { return s };
        let mut add = |mesh: &Shared, xf: Xf| s.objects.push(Object { mesh: mesh.clone(), xf, tint: [0.86, 0.87, 0.88, 0.1], shadow: false, emissive: 0.0 });
        add(&self.kit.stage, Xf::at(v3(0.0, -0.001, 0.0)));
        add(m, Xf::ID);
        let (y, far, pitch) = match ware(code) {
            Ware::Phone(_) | Ware::Cover(_) => (0.074, 0.42, -0.1),
            Ware::Quick => (0.02, 0.34, -0.42),
            Ware::Bank => (0.01, 0.38, -0.62),
            Ware::Disc => (0.0, 0.3, -0.75),
            Ware::Clip(k) => ([0.05, 0.036, 0.05].at(k), [0.34, 0.26, 0.3].at(k), -0.3),
            Ware::Part(0) => (0.01, 0.22, -0.8),
            Ware::Part(1) => (0.052, 0.36, -0.3),
            _ => (0.05, 0.3, -0.16),
        };
        let x = if ware(code) == Ware::Quick { 0.034 } else { 0.0 };
        let c = Xf::from_yp(0.0, pitch, V3::default());
        s.cam = Xf { t: v3(x, y, 0.0) + c.z * far, ..c };
        s.lamps.push(Lamp { pos: v3(0.4, 0.7, 0.6), color: v3(0.8, 0.78, 0.74), range: 3.0, spot: None });
        s
    }
    /// Selim himself in the garment, with whatever else he has on now.
    fn try_on(&self, k: usize) -> Scene {
        let mut s = self.studio();
        let (Some(g), Some(b)) = (GOODS.get(k), GOODS.get(k).and_then(|g| self.bodies.get(if g.slot == Slot::Top { g.make } else { self.me.closet.body() }))) else { return s };
        let mut closet = self.me.closet.clone();
        for (slot, _) in SLOTS.iter().filter(|x| matches!(x.0, Slot::Hat | Slot::Eyes)) {
            put(&mut closet.on, *slot as usize, None);
        }
        closet.put_on(k);
        let mut pal = people::palette(Dress::Hero, 1);
        closet.dress(&mut pal);
        let h = self.me.groom.color();
        people::tint_hair(&mut pal, [(h >> 16 & 255) as f32 / 255.0, (h >> 8 & 255) as f32 / 255.0, (h & 255) as f32 / 255.0, 0.27]);
        let pose = b.pose(&Anim::default());
        let xf = Xf::yaw(PI - 0.3, V3::default());
        s.objects.push(Object { mesh: self.kit.stage.clone(), xf: Xf::at(v3(0.0, -0.002, 0.0)).scaled(v3(4.0, 4.0, 4.0)), tint: [0.86, 0.87, 0.88, 0.1], shadow: false, emissive: 0.0 });
        let crown = xf.then(pose.crown);
        let tint = v3((g.color >> 16 & 255) as f32, (g.color >> 8 & 255) as f32, (g.color & 255) as f32) * (1.0 / 255.0);
        let mut push = |m: &Shared, shine: f32| s.objects.push(Object { mesh: m.clone(), xf: crown, tint: tint.w(shine), shadow: false, emissive: 0.0 });
        match g.slot {
            Slot::Hat => self.extras.hats.get(g.make).into_iter().for_each(|m| push(m, 0.12)),
            Slot::Eyes => self.extras.glasses.get(g.make).into_iter().for_each(|(frame, fixed)| {
                push(frame, 0.75);
                push(fixed, 0.9);
            }),
            _ => {}
        }
        let mesh = if g.slot == Slot::Hat { &self.hair.flat } else { &self.hair.free };
        if mesh.count > 0 {
            s.skins.push(Skin { mesh: mesh.clone(), xf, bones: self.hair.pose(&pose.bones), palette: pal });
        }
        s.skins.push(b.skin(xf, pose.bones, pal, 1.0));
        let (y, far, pitch) = match g.slot {
            Slot::Top => (1.2, 1.95, 0.0),
            Slot::Legs => (0.56, 2.3, -0.04),
            Slot::Shoes => (0.08, 1.5, -0.3),
            Slot::Hat => (crown.t.y - 0.06, 0.95, 0.0),
            Slot::Eyes => (crown.t.y - 0.1, 0.72, 0.0),
        };
        let c = Xf::from_yp(0.0, pitch, V3::default());
        s.cam = Xf { t: v3(crown.t.x * if y > 1.0 { 0.8 } else { 0.0 }, y, 0.0) + c.z * far, ..c };
        s
    }
}
/// A product's picture in a square, or a plain field until it has been taken.
pub fn picture(u: &mut Ui, g: &Game, code: usize, [x, y, w, h]: [f32; 4]) {
    match g.mall.shots.at(code) {
        0 => u.rect(x, y, w, h, [214, 216, 218, 255]),
        t => u.image(x, y, w, h, ffi::target_texture(t), [0.0, 0.0, 1.0, 1.0], WHITE),
    }
}
/// What the button under a product says, and whether it does anything.
pub fn offer(g: &Game, code: usize) -> (&'static str, bool) {
    if g.holds(code) {
        (tr("Sende var", "You have it"), false)
    } else if g.coming(code) {
        (tr("Yolda", "On its way"), false)
    } else if g.mall.basket.contains(&code) {
        (tr("Sepetten çıkar", "Remove"), true)
    } else {
        (tr("Sepete ekle", "Add to basket"), true)
    }
}
pub fn vehicle_line(o: &crate::suite::Offer, plate: u32) -> String {
    let km = money(i64::from(o.km));
    let km = km.trim_start_matches('₺');
    match SPECS.get(o.kind) {
        Some(s) if o.kind != cars::BIKE => format!("{}   ·   {km} km   ·   {:.0} kW   ·   {:.0} km/h", crate::plates::text(plate), s.power, s.top * 3.6),
        _ => format!("{km} km   ·   {}", tr("Şehir bisikleti", "City bicycle")),
    }
}
pub fn colour(stage: Stage, dim: Col) -> Col {
    match stage {
        Stage::Packing => [196, 132, 28, 255],
        Stage::Road => [40, 112, 168, 255],
        Stage::There => GOOD,
        _ => dim,
    }
}

fn deal(d: Deal) -> Option<Tap> {
    Some(Tap::Deal(d))
}
/// The masthead and the row of departments under it.
fn masthead(p: &mut Pen, g: &Game, store: usize, tabs: &[(String, Leaf)]) {
    let f = front(store);
    let (x, w) = (p.left(), p.wide());
    let leaf = g.mall.leaf.get(store).copied().unwrap_or(Leaf::Orders);
    p.u.rect(x, p.y, w, 72.0, f.color);
    p.u.icon(v2(x + 42.0, p.y + 36.0), f.sign, 1.2, WHITE);
    p.u.text(Font::Head, x + 70.0, p.y + 10.0, tr(f.name[0], f.name[1]), WHITE);
    p.u.text(Font::Small, x + 71.0, p.y + 43.0, tr(f.line[0], f.line[1]), fade(WHITE, 0.78));
    let purse = money(g.me.money);
    let e = p.u.measure(Font::Label, &purse);
    p.u.text(Font::Label, x + w - 26.0 - e, p.y + 26.0, &purse, WHITE);
    p.y += 72.0;
    let (card, line, ink, dim) = (p.look.card, p.look.line, p.look.ink, p.look.dim);
    p.u.rect(x, p.y, w, 42.0, card);
    p.u.rect(x, p.y + 42.0, w, 1.0, line);
    let mut at = x + 16.0;
    for (s, l) in tabs {
        let wide = p.u.measure(Font::Label, s) + 22.0;
        let on = leaf == *l;
        let over = p.tap([at, p.y, wide, 42.0], Tap::Deal(Deal::Turn(store, *l)));
        p.u.text(Font::Label, at + 11.0, p.y + 10.0, s, if on || over { ink } else { dim });
        if on {
            let c = if p.look.dark { ink } else { f.color };
            p.u.rect(at + 11.0, p.y + 39.0, wide - 22.0, 3.0, c);
        }
        at += wide;
    }
    p.y += 58.0;
}
/// Today's price, with the usual one struck out beside it.
pub fn tag(u: &mut Ui, x: f32, y: f32, day: u32, code: usize, ink: Col, dim: Col) {
    let end = u.text(Font::Label, x, y, &money(price(day, code)), ink);
    let off = cut(day, code);
    if off > 0 {
        let was = money(list_price(code));
        let w = u.measure(Font::Small, &was);
        let at = end.max(x + u.measure(Font::Label, &money(price(day, code)))) + 8.0;
        u.text(Font::Small, at, y + 3.0, &was, dim);
        u.line(v2(at, y + 12.0), v2(at + w, y + 12.0), 1.2, dim);
        u.text(Font::Small, at + w + 8.0, y + 3.0, &format!("%{off}"), RED);
    }
}
fn empty(p: &mut Pen, s: &str) {
    let mid = p.left() + p.wide() * 0.5;
    let dim = p.look.dim;
    p.u.mid(Font::Label, mid, p.y + 60.0, s, dim);
    p.y += 160.0;
}
fn shelf(p: &mut Pen, g: &Game, store: usize, codes: &[usize]) {
    let (x, w) = (p.left(), p.wide());
    let (ink, dim) = (p.look.ink, p.look.dim);
    let n = ((w - 24.0) / 196.0).floor().clamp(1.0, 6.0);
    let cw = (w - 40.0 - (n - 1.0) * 12.0) / n;
    let (top, tall) = (p.y, cw + 104.0);
    for (i, code) in codes.iter().copied().enumerate() {
        let c = [x + 20.0 + (i as f32 % n) * (cw + 12.0), top + (i as f32 / n).floor() * (tall + 12.0), cw, tall];
        let over = p.tap([c[0], c[1], cw, cw + 60.0], Tap::Deal(Deal::Turn(store, Leaf::Ware(code))));
        p.card(c);
        picture(p.u, g, code, [c[0], c[1] + 6.0, cw, cw - 6.0]);
        if over {
            p.u.rect(c[0], c[1] + 6.0, cw, cw - 6.0, fade(ink, 0.06));
        }
        heart(p, g, code, v2(c[0] + cw - 22.0, c[1] + 26.0));
        chip(p.u, g, code, c[0] + 8.0, c[1] + cw - 28.0);
        let [t, e] = name(code);
        let s = p.cut(Font::Label, tr(&t, &e), cw - 24.0);
        p.u.text(Font::Label, c[0] + 12.0, c[1] + cw + 6.0, &s, ink);
        tag(p.u, c[0] + 12.0, c[1] + cw + 30.0, g.day, code, ink, dim);
        let (s, live) = offer(g, code);
        p.button([c[0] + 12.0, c[1] + cw + 60.0, cw - 24.0, 32.0], s, !g.mall.basket.contains(&code), live.then_some(Tap::Deal(Deal::Basket(code))));
    }
    p.y = top + (codes.len() as f32 / n).ceil() * (tall + 12.0) + 8.0;
}
/// The mean of a product's stars on a light pill over its picture.
pub fn chip(u: &mut Ui, g: &Game, code: usize, x: f32, y: f32) {
    let s = opinions::score(g, code);
    let w = u.measure(Font::Small, &opinions::mean(s.0)) + u.measure(Font::Small, &format!("({})", s.1)) + 33.0;
    u.round([x, y, w, 21.0], 10.5, [255, 255, 255, 224]);
    badge(u, x + 5.0, y + 1.0, s, [34, 38, 44, 255], [104, 110, 118, 255]);
}
/// What other buyers wrote, newest first.
fn verdicts(p: &mut Pen, g: &Game, code: usize) {
    let (x, w) = (p.left(), p.wide());
    let (ink, dim) = (p.look.ink, p.look.dim);
    let s = opinions::score(g, code);
    p.label(tr("Değerlendirmeler", "Reviews"));
    let e = x + 24.0 + p.u.text(Font::Head, x + 24.0, p.y, &opinions::mean(s.0), ink);
    let e = stars(p.u, e + 14.0, p.y + 16.0, 20.0, s.0.round() as u8, dim);
    p.u.text(Font::Small, e + 12.0, p.y + 8.0, &format!("{} {}", s.1, tr("değerlendirme", "ratings")), dim);
    p.y += 44.0;
    for o in opinions::latest(g.day, code, 5) {
        let h = if o.text.is_some() { 66.0 } else { 40.0 };
        p.card([x + 20.0, p.y, w - 40.0, h]);
        let e = x + 34.0 + p.u.text(Font::Label, x + 34.0, p.y + 9.0, o.who, ink);
        stars(p.u, e + 12.0, p.y + 19.0, 16.0, o.stars, dim);
        let when = opinions::since(o.ago);
        let m = p.u.measure(Font::Small, &when);
        p.u.text(Font::Small, x + w - 34.0 - m, p.y + 11.0, &when, dim);
        if let Some(t) = o.text {
            let t = p.cut(Font::Small, tr(t[0], t[1]), w - 72.0);
            p.u.text(Font::Small, x + 34.0, p.y + 37.0, &t, ink);
        }
        p.y += h + 8.0;
    }
    p.y += 14.0;
}
fn heart(p: &mut Pen, g: &Game, code: usize, c: V2) {
    let on = g.mall.liked.contains(&code);
    let over = p.tap([c.x - 15.0, c.y - 15.0, 30.0, 30.0], Tap::Deal(Deal::Like(code)));
    p.u.round([c.x - 14.0, c.y - 14.0, 28.0, 28.0], 14.0, [255, 255, 255, if over { 255 } else { 220 }]);
    p.u.icon(c, if on { icon::LOVED } else { icon::LOVE }, 0.62, if on { [198, 44, 62, 255] } else { [150, 154, 160, 255] });
}
fn single(p: &mut Pen, g: &Game, code: usize) {
    let (x, w) = (p.left(), p.wide());
    let (ink, dim) = (p.look.ink, p.look.dim);
    let side = (w * 0.42).clamp(180.0, 330.0);
    let top = p.y;
    p.card([x + 20.0, top, side, side]);
    picture(p.u, g, code, [x + 24.0, top + 4.0, side - 8.0, side - 8.0]);
    let (tx, room) = (x + side + 48.0, w - side - 76.0);
    let ([t, e], [ta, ea]) = (name(code), about(code));
    p.text(Font::Head, tx, room, tr(&t, &e), ink);
    p.y += 6.0;
    p.text(Font::Label, tx, room, tr(ta, ea), dim);
    p.y += 14.0;
    tag(p.u, tx, p.y, g.day, code, ink, dim);
    p.y += 40.0;
    let (s, live) = offer(g, code);
    p.button([tx, p.y, room.min(220.0), 38.0], s, true, live.then_some(Tap::Deal(Deal::Basket(code))));
    p.y += 50.0;
    let on = g.mall.liked.contains(&code);
    p.button([tx, p.y, room.min(220.0), 34.0], if on { tr("Favorilerden çıkar", "Remove from saved") } else { tr("Favorilere ekle", "Save for later") }, false, deal(Deal::Like(code)));
    p.y = p.y.max(top + side) + 28.0;
    verdicts(p, g, code);
}
fn basket(p: &mut Pen, g: &Game, store: usize) {
    let codes: Vec<usize> = g.mall.in_basket(store).collect();
    if codes.is_empty() {
        return empty(p, tr("Sepetin boş.", "Your basket is empty."));
    }
    let (x, w) = (p.left(), p.wide());
    let (ink, dim) = (p.look.ink, p.look.dim);
    for code in codes {
        let c = [x + 20.0, p.y, w - 40.0, 72.0];
        p.card(c);
        picture(p.u, g, code, [c[0] + 6.0, c[1] + 6.0, 60.0, 60.0]);
        let [t, e] = name(code);
        p.u.text(Font::Label, c[0] + 82.0, c[1] + 12.0, tr(&t, &e), ink);
        tag(p.u, c[0] + 82.0, c[1] + 38.0, g.day, code, ink, dim);
        p.button([c[0] + c[2] - 112.0, c[1] + 20.0, 98.0, 32.0], tr("Çıkar", "Remove"), false, deal(Deal::Basket(code)));
        p.y += 82.0;
    }
    p.y += 6.0;
    let far = g.branch_near(store).map_or_else(String::new, |b| g.world.district(b.1).to_string());
    p.label(tr("Teslimat", "Delivery"));
    let by = g.by_branch();
    let free = front(store).free;
    let door = format!("{} {}", money(free), tr("üzeri ücretsiz", "and over is free"));
    p.switch(icon::HOME, tr("Kapıma gelsin", "To my door"), if g.homes.is_empty() { tr("Önce bir evin olmalı", "You need a home first") } else { &door }, !by, Tap::Deal(Deal::Branch(!g.mall.branch)));
    p.switch(icon::PIN, tr("Teslim noktasından alırım", "I'll collect it"), &format!("{far}, {}", tr("ücretsiz", "free")), by, Tap::Deal(Deal::Branch(!g.mall.branch)));
    let when = if g.arrival(true) - g.hours() < 4.0 { tr("Üç saat içinde", "Within three hours") } else { tr("Yarın sabah", "Tomorrow morning") };
    p.switch(icon::GO, &format!("{} +{}", tr("Hızlı gönderim", "Express"), money(EXPRESS)), when, g.mall.fast, Tap::Deal(Deal::Fast(!g.mall.fast)));
    let [goods, way, total] = g.bill(store);
    p.y += 8.0;
    for (s, v, c) in [(tr("Ürünler", "Goods"), goods, dim), (tr("Gönderim", "Delivery"), way, dim), (tr("Toplam", "Total"), total, ink)] {
        let v = money(v);
        let e = p.u.measure(Font::Label, &v);
        p.u.text(Font::Label, x + 26.0, p.y, s, c);
        p.u.text(Font::Label, x + w - 26.0 - e, p.y, &v, c);
        p.y += 26.0;
    }
    p.y += 6.0;
    p.button([x + w - 240.0, p.y, 220.0, 40.0], tr("Siparişi ver", "Place order"), true, (g.me.money >= total).then_some(Tap::Deal(Deal::Pay(store))));
    p.y += 60.0;
}
fn orders(p: &mut Pen, g: &Game, store: usize) {
    let (x, w) = (p.left(), p.wide());
    let (ink, dim) = (p.look.ink, p.look.dim);
    let mut any = false;
    for o in g.mall.orders.iter().filter(|o| o.store == store) {
        any = true;
        let tall = 58.0 + o.lines.len() as f32 * 60.0;
        let c = [x + 20.0, p.y, w - 40.0, tall];
        p.card(c);
        p.u.text(Font::Label, c[0] + 14.0, c[1] + 8.0, &o.number(), ink);
        p.u.text(Font::Small, c[0] + 14.0, c[1] + 31.0, &g.progress(o), colour(o.stage, dim));
        let sum = money(o.paid());
        let e = p.u.measure(Font::Label, &sum);
        p.u.text(Font::Label, c[0] + c[2] - 14.0 - e, c[1] + 16.0, &sum, ink);
        let back = matches!(o.stage, Stage::Packing) || o.stage == Stage::There && o.store != RIHTIM;
        if back {
            let s = if o.stage == Stage::Packing { tr("İptal et", "Cancel") } else { tr("Açmadan iade et", "Send back unopened") };
            p.button([c[0] + c[2] - e - 200.0, c[1] + 11.0, 170.0, 30.0], s, false, deal(Deal::Cancel(o.no)));
        }
        for (k, l) in o.lines.iter().enumerate() {
            let y = c[1] + 54.0 + k as f32 * 60.0;
            picture(p.u, g, l.code, [c[0] + 14.0, y, 50.0, 50.0]);
            let [t, e] = name(l.code);
            p.u.text(Font::Label, c[0] + 78.0, y + 5.0, tr(&t, &e), ink);
            if o.store == RIHTIM {
                let at = c[0] + 78.0 + p.u.measure(Font::Label, tr(&t, &e)) + 14.0;
                known(p.u, g, o.who, at, y + 6.0, ink, dim);
            }
            if let Some(to) = g.rateable(o, l) {
                let r = [c[0] + c[2] - 264.0, y + 25.0];
                for k in 0..5u8 {
                    p.tap([r[0] + 24.0 * f32::from(k), r[1] - 13.0, 24.0, 26.0], Tap::Deal(Deal::Rate(to, k + 1)));
                }
                stars(p.u, r[0], r[1], 24.0, g.stars_for(to), dim);
            }
            let s = if l.fate == Fate::Returned && o.stage != Stage::Void { format!("{}  ·  {}", money(l.paid), tr("iade edildi", "returned")) } else { money(l.paid) };
            p.u.text(Font::Small, c[0] + 78.0, y + 27.0, &s, dim);
            if g.returnable(o, l) {
                p.button([c[0] + c[2] - 124.0, y + 10.0, 110.0, 30.0], tr("İade et", "Return"), false, deal(Deal::Return(o.no, k)));
            }
        }
        p.y += tall + 12.0;
    }
    if !any {
        empty(p, tr("Henüz siparişin yok.", "No orders yet."));
    }
}
/// Buttons under a listing: haggling once, then buying.
fn bargain(p: &mut Pen, g: &Game, c: [f32; 4], key: usize, held: bool, asked: i64, buy: Deal) {
    let talk = g.mall.talk(g.day, key);
    let sum = g.haggled(key, asked);
    let gone = talk == Some(Talk::Bought);
    let y = c[1] + c[3] - 46.0;
    let s = if gone {
        tr("Satıldı", "Sold")
    } else if held {
        tr("Sende var", "You have it")
    } else {
        tr("Satın al", "Buy")
    };
    let way = if matches!(buy, Deal::Take(_)) { POSTAGE } else { 0 };
    p.button([c[0] + c[2] - 134.0, y, 120.0, 34.0], s, true, (!gone && !held && g.me.money >= sum + way).then_some(Tap::Deal(buy)));
    if !gone && !held {
        let s = match talk {
            Some(Talk::Refused) => tr("Son fiyat", "Final price"),
            Some(_) => tr("Anlaştınız", "Agreed"),
            None => tr("Pazarlık et", "Haggle"),
        };
        p.button([c[0] + c[2] - 264.0, y, 120.0, 34.0], s, false, talk.is_none().then_some(Tap::Deal(Deal::Haggle(key))));
    }
}
fn listings(p: &mut Pen, g: &Game, snap: &dyn Fn(&mut Pen, usize, [f32; 4])) {
    let (x, w) = (p.left(), p.wide());
    let (ink, dim) = (p.look.ink, p.look.dim);
    let narrow = w < 560.0;
    let pic = if narrow { [106.0, 60.0] } else { [178.0, 100.0] };
    for (i, o) in offers(g.day).iter().enumerate() {
        let plate = g.offered(g.day, i, o.kind);
        let make = crate::lorry::title(o.kind, crate::lorry::Form::of(o.kind, plate));
        let c = [x + 20.0, p.y, w - 40.0, 116.0];
        p.card(c);
        snap(p, i, [c[0] + 8.0, c[1] + 8.0, pic[0], pic[1]]);
        let tx = c[0] + pic[0] + 26.0;
        p.u.text(Font::Text, tx, c[1] + 12.0, &make, ink);
        let s = p.cut(Font::Small, &vehicle_line(o, plate), c[0] + c[2] - tx - 14.0);
        p.u.text(Font::Small, tx, c[1] + 42.0, &s, dim);
        let sum = money(g.haggled(VEHICLES + i, o.price));
        let e = p.u.measure(Font::Head, &sum);
        let at = if narrow { v2(c[0] + 12.0, c[1] + 74.0) } else { v2(c[0] + c[2] - 20.0 - e, c[1] + 12.0) };
        p.u.text(Font::Head, at.x, at.y, &sum, ink);
        bargain(p, g, c, VEHICLES + i, false, o.price, Deal::Ride(i));
        p.y += 128.0;
    }
}
fn flea(p: &mut Pen, g: &Game) {
    let (x, w) = (p.left(), p.wide());
    let (ink, dim) = (p.look.ink, p.look.dim);
    for (i, f) in finds(g.day).iter().enumerate() {
        let c = [x + 20.0, p.y, w - 40.0, 116.0];
        p.card(c);
        picture(p.u, g, f.code, [c[0] + 8.0, c[1] + 8.0, 100.0, 100.0]);
        let [t, e] = name(f.code);
        p.u.text(Font::Text, c[0] + 126.0, c[1] + 10.0, tr(&t, &e), ink);
        let e = known(p.u, g, f.who, c[0] + 126.0, c[1] + 40.0, ink, dim);
        let late = if opinions::prompt(g, f.who) { "" } else { tr("   ·   geç gönderir", "   ·   posts late") };
        let s = p.cut(Font::Small, &format!("·   {}{late}", tr(f.state[0], f.state[1])), c[0] + c[2] - e - 24.0);
        p.u.text(Font::Small, e + 12.0, c[1] + 40.0, &s, dim);
        let sum = money(g.haggled(i, f.price));
        p.u.text(Font::Head, c[0] + 126.0, c[1] + 68.0, &sum, ink);
        bargain(p, g, c, i, g.holds(f.code) || g.coming(f.code), f.price, Deal::Take(i));
        p.y += 128.0;
    }
    p.y += 4.0;
    p.u.text(Font::Small, x + 24.0, p.y, &format!("{} {}", tr("Kargo alıcıya ait:", "Postage is on the buyer:"), money(POSTAGE)), dim);
    p.y += 30.0;
}
fn lot_picture(p: &mut Pen, g: &Game, lot: Lot, r: [f32; 4]) {
    match lot {
        Lot::Wear(k) => picture(p.u, g, crate::mall::CLOTHES + k, r),
        Lot::Car(_) => {
            p.u.rect(r[0], r[1], r[2], r[3], front(RIHTIM).color);
            p.u.icon(v2(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5), icon::CAR, 1.0, WHITE);
        }
    }
}
fn mine(p: &mut Pen, g: &Game) {
    let (x, w) = (p.left(), p.wide());
    let (ink, dim) = (p.look.ink, p.look.dim);
    if let Some(m) = g.standing() {
        let e = x + 24.0 + p.u.text(Font::Label, x + 24.0, p.y, tr("Satıcı puanın", "Your rating as a seller"), ink);
        badge(p.u, e + 12.0, p.y + 2.0, (m, g.mall.sold[0]), ink, dim);
        p.y += 34.0;
    }
    for (k, a) in g.mall.ads.iter().enumerate() {
        let tall = 72.0 + a.bids.len().max(1) as f32 * 40.0;
        let c = [x + 20.0, p.y, w - 40.0, tall];
        p.card(c);
        lot_picture(p, g, a.lot, [c[0] + 8.0, c[1] + 8.0, 56.0, 56.0]);
        let [t, e] = g.lot_name(a.lot);
        p.u.text(Font::Label, c[0] + 80.0, c[1] + 12.0, tr(&t, &e), ink);
        p.u.text(Font::Small, c[0] + 80.0, c[1] + 36.0, &format!("{} {}{}", tr("İstediğin:", "Asking:"), money(a.ask), if a.top { tr("   ·   öne çıkan", "   ·   at the top") } else { "" }), dim);
        p.button([c[0] + c[2] - 124.0, c[1] + 18.0, 110.0, 32.0], tr("Kaldır", "Remove"), false, deal(Deal::Withdraw(k)));
        if a.bids.is_empty() {
            p.u.text(Font::Small, c[0] + 80.0, c[1] + 74.0, tr("Henüz teklif yok.", "No bids yet."), dim);
        }
        for (b, x) in a.bids.iter().enumerate() {
            let y = c[1] + 70.0 + b as f32 * 40.0;
            p.u.text(Font::Label, c[0] + 80.0, y + 4.0, &format!("{}   {}", person(x.who), money(x.sum)), ink);
            let half = middle(a.ask, x.sum);
            if !x.firm && half > x.sum {
                p.button([c[0] + c[2] - 294.0, y, 160.0, 32.0], &format!("{} {}", tr("Karşı teklif", "Counter"), money(half)), false, deal(Deal::Counter(k, b)));
            }
            p.button([c[0] + c[2] - 124.0, y, 110.0, 32.0], tr("Kabul et", "Accept"), true, deal(Deal::Accept(k, b)));
        }
        p.y += tall + 12.0;
    }
    p.label(tr("Satabileceklerin", "Things you could sell"));
    let lots = g.lots();
    if lots.is_empty() {
        return empty(p, tr("Üzerindekiler dışında satacak bir şeyin yok.", "Nothing to sell besides what you're wearing."));
    }
    for lot in lots {
        let c = [x + 20.0, p.y, w - 40.0, 72.0];
        p.card(c);
        lot_picture(p, g, lot, [c[0] + 6.0, c[1] + 6.0, 60.0, 60.0]);
        let [t, e] = g.lot_name(lot);
        let s = p.cut(Font::Label, tr(&t, &e), c[2] - 430.0);
        p.u.text(Font::Label, c[0] + 80.0, c[1] + 24.0, &s, ink);
        let worth = g.worth(lot).unwrap_or(0);
        for (k, (s, share)) in LEVELS.iter().enumerate() {
            let sum = (worth * share / 500).max(1) * 5;
            let r = [c[0] + c[2] - 330.0 + k as f32 * 108.0, c[1] + 8.0, 100.0, 34.0];
            p.button(r, &money(sum), k == 1, deal(Deal::Post(lot, k)));
            p.u.mid(Font::Small, r[0] + 50.0, c[1] + 46.0, tr(s[0], s[1]), dim);
        }
        p.y += 80.0;
    }
}
/// A shop's page in the browser. `snap` shows the photograph of one of the day's vehicles.
pub fn page(p: &mut Pen, g: &Game, store: usize, snap: &dyn Fn(&mut Pen, usize, [f32; 4])) {
    let waiting = g.mall.orders.iter().filter(|o| o.store == store && o.stage == Stage::There).count();
    let count = |s: &str, n: usize| if n > 0 { format!("{s} ({n})") } else { s.to_string() };
    let mut tabs: Vec<(String, Leaf)> = match AISLES.get(store) {
        Some(a) => a
            .iter()
            .enumerate()
            .map(|(k, s)| (tr(s[0], s[1]).to_string(), Leaf::Aisle(k)))
            .chain([(tr("Favoriler", "Saved").to_string(), Leaf::Liked), (count(tr("Sepet", "Basket"), g.mall.in_basket(store).count()), Leaf::Basket)])
            .collect(),
        None => vec![
            (tr("Vasıta", "Vehicles").to_string(), Leaf::Cars),
            (tr("İkinci el", "Second-hand").to_string(), Leaf::Finds),
            (count(tr("İlanlarım", "My listings"), g.mall.ads.iter().map(|a| a.bids.len()).sum()), Leaf::Mine),
        ],
    };
    tabs.push((count(tr("Siparişler", "Orders"), waiting), Leaf::Orders));
    masthead(p, g, store, &tabs);
    match g.mall.leaf.get(store).copied().unwrap_or(Leaf::Orders) {
        Leaf::Aisle(k) => shelf(p, g, store, &aisle(store, k).collect::<Vec<_>>()),
        Leaf::Ware(c) => single(p, g, c),
        Leaf::Liked => {
            let list: Vec<usize> = g.mall.liked.iter().copied().filter(|c| crate::mall::worn(*c) == (store == MANDAL)).collect();
            if list.is_empty() {
                empty(p, tr("Kalbine dokunduğun ürünler burada durur.", "Products whose heart you touch are kept here."));
            } else {
                shelf(p, g, store, &list);
            }
        }
        Leaf::Basket => basket(p, g, store),
        Leaf::Orders => orders(p, g, store),
        Leaf::Cars => listings(p, g, snap),
        Leaf::Finds => flea(p, g),
        Leaf::Mine | Leaf::Sell(_) => mine(p, g),
    }
}

impl Plan {
    /// Parcels of every size on open shelves against a wall.
    fn rack(&mut self, at: V2, face: V2, long: f32) {
        let f = self.piece(at, face, v2(long * 0.5, 0.24));
        let steel = [92, 98, 104, 150];
        for s in [-1.0, 1.0] {
            for z in [0.03, 0.45] {
                self.part(f, tex::METAL, v3(s * (long * 0.5 - 0.02), 1.08, z), v3(0.018, 1.08, 0.018), 0.004, steel);
            }
        }
        for j in 0..4 {
            let y = 0.16 + j as f32 * 0.56;
            self.part(f, tex::METAL, v3(0.0, y, 0.24), v3(long * 0.5, 0.012, 0.23), 0.005, steel);
            let mut x = -long * 0.5 + 0.06;
            loop {
                let half = v3(self.r.range(0.08, 0.2), self.r.range(0.06, 0.2), self.r.range(0.1, 0.19));
                if x + half.x * 2.0 > long * 0.5 - 0.05 {
                    break;
                }
                let c = v3(x + half.x, y + 0.012 + half.y, 0.25);
                let kraft = self.r.pick(&[[178, 138, 92, 20], [164, 124, 82, 20], [192, 154, 108, 20], [214, 210, 200, 40]]);
                self.part(f, tex::PLASTER, c, half, 0.006, kraft);
                self.part(f, tex::FLAT, c + v3(0.0, half.y * 0.25, half.z), v3(half.x * 0.45, half.y * 0.4, 0.001), 0.0008, [236, 234, 226, 60]);
                self.part(f, tex::FLAT, c, v3(0.016, half.y + 0.001, half.z + 0.0008), 0.0005, [16, 88, 82, 110]);
                x += half.x * 2.0 + self.r.range(0.02, 0.09);
            }
        }
    }
    /// Numbered lockers people open by themselves.
    fn lockers(&mut self, at: V2, face: V2, columns: i32) {
        let long = columns as f32 * 0.46;
        let f = self.piece(at, face, v2(long * 0.5, 0.25));
        let (body, door) = ([12, 66, 62, 120], [22, 104, 96, 130]);
        self.part(f, tex::FLAT, v3(0.0, 0.98, 0.24), v3(long * 0.5, 0.98, 0.23), 0.012, body);
        for i in 0..columns {
            let mut y = 0.08;
            for h in [0.52, 0.3, 0.3, 0.42, 0.2] {
                let c = v3((i as f32 + 0.5) * 0.46 - long * 0.5, y + h * 0.5, 0.473);
                self.part(f, tex::FLAT, c, v3(0.215, h * 0.5 - 0.012, 0.008), 0.006, door);
                self.part(f, tex::METAL, c + v3(0.165, 0.0, 0.011), v3(0.008, 0.03, 0.005), 0.004, STEEL);
                self.part(f, tex::FLAT, c + v3(-0.16, h * 0.5 - 0.05, 0.0086), v3(0.022, 0.013, 0.001), 0.0008, [226, 178, 70, 60]);
                y += h + 0.012;
            }
        }
    }
    pub fn parcel_shop(&mut self, main: Rect, counter: Rect) {
        let long = counter.x1 - counter.x0;
        let cx = (counter.x0 + counter.x1) * 0.5;
        self.rack(v2(cx, main.z0 + 0.03), v2(0.0, 1.0), long);
        let deep = main.z1 - main.z0;
        let mut z = main.z0 + 1.2;
        while z + 1.9 < main.z1 - 1.6 {
            self.rack(v2(main.x0 + 0.03, z + 0.9), v2(1.0, 0.0), 1.8);
            z += 1.95;
        }
        let columns = (((deep - 4.6) / 0.46) as i32).clamp(2, 6);
        self.lockers(v2(main.x1 - 0.03, main.z1 - 0.5 - columns as f32 * 0.23), v2(-1.0, 0.0), columns);
        // The scales and a pile waiting for the courier on the counter's end.
        let top = Xf::at(v3(counter.x0 + 0.36, 1.06, counter.z1 + 0.28));
        self.part(top, tex::METAL, v3(0.0, 0.03, 0.0), v3(0.17, 0.03, 0.15), 0.012, STEEL);
        self.part(top, tex::PLASTER, v3(0.01, 0.15, 0.0), v3(0.12, 0.09, 0.1), 0.006, [178, 138, 92, 20]);
        self.part(top, tex::FLAT, v3(0.01, 0.15, 0.0), v3(0.016, 0.0908, 0.1008), 0.0005, [16, 88, 82, 110]);
        // A bench for wrapping: board, tape, flat cartons and one half packed.
        if deep > 6.4 && main.x1 - main.x0 > 6.4 {
            let c = v2(main.x0 + (main.x1 - main.x0) * 0.42, main.z0 + deep * 0.56);
            let f = self.piece(c - v2(0.0, 0.42), v2(0.0, 1.0), v2(0.95, 0.42));
            for x in [-0.88, 0.88] {
                for z in [0.07, 0.77] {
                    self.part(f, tex::METAL, v3(x, 0.43, z), v3(0.025, 0.43, 0.025), 0.005, [92, 98, 104, 150]);
                }
            }
            self.part(f, tex::WOOD, v3(0.0, 0.88, 0.42), v3(0.95, 0.022, 0.42), 0.01, [198, 160, 112, 70]);
            self.part(f, tex::METAL, v3(0.0, 0.3, 0.42), v3(0.88, 0.012, 0.36), 0.004, [92, 98, 104, 150]);
            for k in 0..7 {
                let turn = f.then(Xf::yaw(self.r.range(-0.05, 0.05), v3(-0.4, 0.322 + k as f32 * 0.013, 0.42)));
                self.part(turn, tex::PLASTER, V3::default(), v3(0.36, 0.006, 0.28), 0.002, [178, 138, 92, 20]);
            }
            let kraft = [178, 138, 92, 20];
            let o = v3(-0.36, 0.902, 0.42);
            for s in [-1.0f32, 1.0] {
                self.part(f, tex::PLASTER, o + v3(s * 0.2, 0.12, 0.0), v3(0.004, 0.12, 0.15), 0.002, kraft);
                self.part(f, tex::PLASTER, o + v3(0.0, 0.12, s * 0.15), v3(0.2, 0.12, 0.004), 0.002, kraft);
                let flap = f.then(Xf { t: o + v3(s * 0.27, 0.22, 0.0), ..Xf::ID }).then(Xf::axis(v3(0.0, 0.0, 1.0), -s * 0.5));
                self.part(flap, tex::PLASTER, V3::default(), v3(0.075, 0.003, 0.148), 0.002, kraft);
            }
            self.part(f, tex::PLASTER, o + v3(0.0, 0.006, 0.0), v3(0.2, 0.004, 0.15), 0.002, kraft);
            self.part(f, tex::FABRIC, o + v3(0.0, 0.1, 0.0), v3(0.185, 0.07, 0.135), 0.06, [226, 220, 206, 10]);
            let roll = f.point(v3(0.35, 0.95, 0.3));
            self.m.tube(tex::FLAT, &[(roll, 0.028), (roll, 0.05), (roll + f.x * 0.05, 0.05), (roll + f.x * 0.05, 0.028)], 22, [16, 88, 82, 120], false);
            self.part(f, tex::PLASTER, v3(0.68, 1.0, 0.45), v3(0.16, 0.098, 0.13), 0.006, kraft);
            self.part(f, tex::FLAT, v3(0.68, 1.0, 0.45), v3(0.02, 0.0988, 0.1308), 0.0005, [16, 88, 82, 110]);
        }
        self.words("KERVANSEPET", v3(main.x0 + (counter.x0 - main.x0) * 0.5, 2.3, main.z0 + 0.09), (counter.x0 - main.x0) * 0.8);
        self.plant(v2(main.x0 + 0.45, main.z1 - 0.5));
    }
    /// A pinboard of printed listings, each with its photograph and a few lines.
    fn board(&mut self, at: V2, face: V2, wide: f32) {
        let f = self.piece(at, face, v2(wide * 0.5, 0.02));
        self.part(f, tex::WOOD, v3(0.0, 1.5, 0.018), v3(wide * 0.5, 0.62, 0.016), 0.006, [96, 66, 44, 70]);
        self.part(f, tex::FABRIC, v3(0.0, 1.5, 0.032), v3(wide * 0.5 - 0.04, 0.58, 0.006), 0.003, [150, 122, 88, 10]);
        let n = ((wide - 0.12) / 0.3) as i32;
        for j in 0..3 {
            for i in 0..n {
                if self.r.below(7) == 0 {
                    continue;
                }
                let x = (i as f32 + 0.5 - n as f32 * 0.5) * 0.3 + self.r.range(-0.012, 0.012);
                let c = f.then(Xf::at(v3(x, 1.88 - j as f32 * 0.375, 0.041))).then(Xf::axis(v3(0.0, 0.0, 1.0), self.r.range(-0.035, 0.035)));
                self.part(c, tex::FLAT, V3::default(), v3(0.115, 0.155, 0.0012), 0.0008, [240, 238, 230, 40]);
                let sky = self.r.pick(&[[126, 158, 180, 60], [170, 180, 176, 60], [196, 172, 138, 60]]);
                self.part(c, tex::FLAT, v3(0.0, 0.058, 0.0014), v3(0.102, 0.08, 0.0008), 0.0005, sky);
                // A small car in side view: sill, cabin and two wheels.
                let paint = self.r.pick(&[[150, 44, 36, 90], [44, 70, 106, 90], [206, 202, 190, 90], [62, 92, 70, 90], [58, 60, 64, 90]]);
                self.part(c, tex::FLAT, v3(0.0, 0.034, 0.0026), v3(0.072, 0.014, 0.0008), 0.0006, paint);
                self.part(c, tex::FLAT, v3(-0.006, 0.058, 0.0026), v3(0.036, 0.013, 0.0008), 0.0006, paint);
                for s in [-1.0, 1.0] {
                    let w = c.point(v3(s * 0.045, 0.02, 0.003));
                    self.m.tube(tex::FLAT, &[(w, 0.011), (w + c.z * 0.001, 0.011), (w + c.z * 0.001, 0.0)], 14, [24, 24, 26, 60], false);
                }
                self.part(c, tex::FLAT, v3(-0.03, -0.05, 0.0014), v3(0.07, 0.011, 0.0005), 0.0004, [40, 42, 46, 40]);
                for k in 0..3 {
                    let w = self.r.range(0.05, 0.09);
                    self.part(c, tex::FLAT, v3(w - 0.1, -0.08 - k as f32 * 0.02, 0.0014), v3(w, 0.004, 0.0005), 0.0003, [130, 132, 136, 40]);
                }
                let pin = c.point(v3(0.0, 0.143, 0.001));
                self.m.tube(tex::FLAT, &[(pin, 0.007), (pin + c.z * 0.01, 0.007), (pin + c.z * 0.01, 0.0)], 10, [214, 128, 28, 160], false);
            }
        }
    }
    /// Where people have their things photographed: a paper sweep, a camera on legs and a lamp.
    fn studio(&mut self, at: V2) {
        let f = Xf::at(at.at(0.0));
        let paper = [232, 230, 224, 20];
        let line: Vec<(f32, f32)> = (0..=10).map(|k| k as f32 / 10.0 * PI * 0.5).map(|a| (0.75 - 0.4 * a.sin(), 0.42 - 0.4 * a.cos())).collect();
        let mut path = vec![(1.6, 0.012)];
        path.extend(line.iter().map(|(z, y)| (*z, y.max(0.012))));
        path.push((0.35, 2.15));
        for w in path.windows(2) {
            if let [(za, ya), (zb, yb)] = w {
                let q = [f.point(v3(-0.8, *ya, *za)), f.point(v3(0.8, *ya, *za)), f.point(v3(0.8, *yb, *zb)), f.point(v3(-0.8, *yb, *zb))];
                self.m.quad(tex::PLASTER, q, [[0.0, *za], [1.0, *za], [1.0, *za + 0.1], [0.0, *za + 0.1]], paper);
            }
        }
        self.m.tube(tex::PLASTER, &[(f.point(v3(-0.86, 2.18, 0.31)), 0.05), (f.point(v3(0.86, 2.18, 0.31)), 0.05)], 16, paper, true);
        for s in [-0.88, 0.88] {
            self.m.tube(tex::METAL, &[(f.point(v3(s, 0.0, 0.31)), 0.014), (f.point(v3(s, 2.2, 0.31)), 0.014)], 10, STEEL, true);
        }
        // The thing being photographed: a boxed lamp of brass on a block.
        self.part(f, tex::FLAT, v3(0.0, 0.2, 0.95), v3(0.2, 0.2, 0.2), 0.01, [206, 202, 192, 40]);
        let o = f.point(v3(0.0, 0.4, 0.95));
        self.m.tube(
            tex::METAL,
            &[(o, 0.075), (o + UP * 0.02, 0.07), (o + UP * 0.04, 0.014), (o + UP * 0.24, 0.012), (o + UP * 0.25, 0.1), (o + UP * 0.38, 0.055), (o + UP * 0.38, 0.0)],
            20,
            [190, 142, 66, 190],
            false,
        );
        let legs = |s: &mut Self, top: V3, spread: f32, col: [u8; 4]| {
            for k in 0..3 {
                let (a, b) = (k as f32 * TAU / 3.0 + 0.4).sin_cos();
                s.m.tube(tex::METAL, &[(v3(top.x + a * spread, 0.0, top.z + b * spread), 0.009), (top, 0.012)], 8, col, true);
            }
        };
        let cam = f.point(v3(0.1, 1.12, 2.3));
        legs(self, cam, 0.36, [38, 40, 44, 120]);
        let c = Xf::at(cam + UP * 0.07).then(Xf::axis(v3(1.0, 0.0, 0.0), -0.3));
        self.part(c, tex::FLAT, V3::default(), v3(0.072, 0.052, 0.035), 0.012, BLACK);
        self.part(c, tex::FLAT, v3(0.0, 0.06, 0.0), v3(0.026, 0.014, 0.026), 0.008, BLACK);
        let (a, b) = (c.point(v3(0.0, 0.0, -0.03)), c.point(v3(0.0, 0.0, -0.11)));
        self.m.tube(tex::FLAT, &[(a, 0.034), (b, 0.036), (b, 0.029), (a.lerp(b, 0.8), 0.0)], 20, [20, 21, 24, 220], false);
        let lamp = f.point(v3(-0.95, 1.75, 1.85));
        legs(self, lamp, 0.4, [38, 40, 44, 120]);
        let l = Xf::yaw(-0.75, lamp).then(Xf::axis(v3(1.0, 0.0, 0.0), -0.45));
        self.part(l, tex::FLAT, v3(0.0, 0.0, -0.02), v3(0.27, 0.27, 0.05), 0.03, BLACK);
        self.part(l, tex::FLAT, v3(0.0, 0.0, -0.075), v3(0.25, 0.25, 0.008), 0.006, [250, 246, 236, 30]);
        let (x, z) = (at.x, at.y);
        self.solid.extend([
            [x - 0.9, z + 0.2, x + 0.9, z + 0.45],
            [x - 0.2, z + 0.75, x + 0.2, z + 1.15],
            [cam.x - 0.25, cam.z - 0.25, cam.x + 0.25, cam.z + 0.25],
            [lamp.x - 0.25, lamp.z - 0.25, lamp.x + 0.25, lamp.z + 0.25],
        ]);
    }
    pub fn listing_office(&mut self, main: Rect, counter: Rect) {
        let (long, deep) = (counter.x1 - counter.x0, main.z1 - main.z0);
        self.board(v2((counter.x0 + counter.x1) * 0.5, main.z0 + 0.075), v2(0.0, 1.0), long);
        let mut z = main.z0 + 3.9;
        while z + 1.8 < main.z1 - 0.7 {
            self.board(v2(main.x0 + 0.02, z + 0.9), v2(1.0, 0.0), 1.75);
            z += 1.95;
        }
        let room = counter.x0 - main.x0;
        if room > 3.0 && deep > 5.2 {
            self.studio(v2(main.x0 + 1.25, main.z0 + 0.05));
        }
        for k in 0..3 {
            let z = main.z1 - 1.0 - k as f32 * 0.62;
            if z > counter.z1 + 1.6 {
                self.chair(v2(main.x1 - 0.42, z), v2(-1.0, 0.0), [92, 74, 58, 60]);
            }
        }
        self.words("RIHTIM İLAN", v3(main.x0 + room * 0.72, 2.45, main.z0 + 0.09), room * 0.42);
        self.plant(v2(main.x0 + 0.45, main.z1 - 0.5));
    }
    /// A word on the back wall, as tall as its width allows.
    fn words(&mut self, s: &str, at: V3, room: f32) {
        let m = crate::wear::sign(s, 1.0, [38, 46, 52, 60]);
        let wide = m.verts.iter().map(|v| v.pos[0].abs()).fold(0.1, f32::max) * 2.0;
        let k = (room / wide).min(0.24);
        self.m.append(&m, Xf::at(at).scaled(v3(k, k, 1.0)), None);
    }
    /// Shirts on hangers under a rail, sorted by colour.
    fn hangers(&mut self, at: V2, face: V2, long: f32) {
        let f = self.piece(at, face, v2(long * 0.5, 0.26));
        let y = 1.5;
        let tube = |s: &mut Self, a: V3, b: V3| s.m.tube(tex::METAL, &[(f.point(a), 0.013), (f.point(b), 0.013)], 10, STEEL, true);
        tube(self, v3(-long * 0.5, y, 0.27), v3(long * 0.5, y, 0.27));
        for s in [-1.0, 1.0] {
            tube(self, v3(s * (long * 0.5 - 0.02), 0.02, 0.27), v3(s * (long * 0.5 - 0.02), y, 0.27));
            tube(self, v3(s * (long * 0.5 - 0.02), 0.02, 0.04), v3(s * (long * 0.5 - 0.02), 0.02, 0.5));
        }
        let hue = self.r.below(6);
        let tones: [[u8; 4]; 6] = [[126, 40, 74, 10], [198, 182, 158, 10], [52, 64, 84, 10], [86, 104, 84, 10], [172, 96, 62, 10], [42, 42, 46, 10]];
        let n = ((long - 0.2) / 0.085) as i32;
        for i in 0..n {
            let x = -long * 0.5 + 0.1 + i as f32 * 0.085 + self.r.range(-0.012, 0.012);
            let col = tones.at((hue + i as usize * 3 / n.max(1) as usize) % tones.len());
            let k = self.r.range(0.88, 1.08);
            let col = col.map(|v| (f32::from(v) * k).min(255.0) as u8);
            let turn = f.then(Xf::yaw(PI * 0.5 + self.r.range(-0.12, 0.12), v3(x, 0.0, 0.27)));
            // Hook, shoulders, body and two hanging sleeves.
            self.m.tube(tex::METAL, &[(turn.point(v3(0.0, y + 0.012, 0.0)), 0.003), (turn.point(v3(0.0, y - 0.07, 0.0)), 0.003)], 6, STEEL, false);
            for s in [-1.0f32, 1.0] {
                let slope = turn.then(Xf { t: v3(s * 0.1, y - 0.1, 0.0), ..Xf::ID }).then(Xf::axis(v3(0.0, 0.0, 1.0), -s * 0.3));
                self.part(slope, tex::FABRIC, V3::default(), v3(0.115, 0.02, 0.016), 0.014, col);
                let arm = turn.then(Xf { t: v3(s * 0.222, y - 0.36, 0.0), ..Xf::ID }).then(Xf::axis(v3(0.0, 0.0, 1.0), s * 0.07));
                self.part(arm, tex::FABRIC, V3::default(), v3(0.034, 0.25, 0.014), 0.013, col);
            }
            self.part(turn, tex::FABRIC, v3(0.0, y - 0.4, 0.0), v3(0.178, 0.3, 0.02), 0.018, col);
        }
    }
    /// A dressmaker's dummy on a turned wooden foot.
    fn dummy(&mut self, at: V2, col: [u8; 4]) {
        let o = at.at(0.0);
        self.m.tube(tex::WOOD, &[(o, 0.17), (o + UP * 0.02, 0.165), (o + UP * 0.05, 0.03), (o + UP * 0.5, 0.022), (o + UP * 0.86, 0.022)], 18, [120, 84, 54, 90], true);
        let rows =
            [(0.84, 0.13, 0.1), (0.9, 0.17, 0.115), (1.0, 0.172, 0.12), (1.12, 0.145, 0.1), (1.28, 0.172, 0.115), (1.42, 0.19, 0.11), (1.49, 0.14, 0.08), (1.53, 0.062, 0.058), (1.62, 0.056, 0.054)];
        let n = 26;
        let ring = |(y, a, b): (f32, f32, f32), k: i32| {
            let (s, c) = (k as f32 / n as f32 * TAU).sin_cos();
            o + v3(c * a, y, s * b)
        };
        let line = |m: &mut Mesh, a: (f32, f32, f32), b: (f32, f32, f32), col: [u8; 4]| {
            let first = m.verts.len() as u32;
            for r in [a, b] {
                for k in 0..=n {
                    let (s, c) = (k as f32 / n as f32 * TAU).sin_cos();
                    m.vert(ring(r, k), v3(c / r.1, 0.0, s / r.2).norm(), [k as f32 * 0.06, r.0], col, 1.0);
                }
            }
            for k in 0..n as u32 {
                let (p, q) = (first + k, first + k + n as u32 + 1);
                m.tri(tex::FABRIC, [p, q, q + 1]);
                m.tri(tex::FABRIC, [p, q + 1, p + 1]);
            }
        };
        for w in rows.windows(2) {
            if let [a, b] = w {
                line(&mut self.m, *a, *b, if a.0 < 1.45 { col } else { [214, 200, 178, 20] });
            }
        }
        self.m.tube(tex::WOOD, &[(o + UP * 1.62, 0.056), (o + UP * 1.63, 0.05), (o + UP * 1.66, 0.018), (o + UP * 1.7, 0.0)], 18, [120, 84, 54, 90], false);
        self.solid.push([o.x - 0.18, o.z - 0.16, o.x + 0.18, o.z + 0.16]);
    }
    pub fn fashion_shop(&mut self, main: Rect, counter: Rect) {
        let long = counter.x1 - counter.x0;
        let cx = (counter.x0 + counter.x1) * 0.5;
        // Folded knitwear in open pigeonholes behind the counter.
        let f = self.piece(v2(cx, main.z0 + 0.03), v2(0.0, 1.0), v2(long * 0.5, 0.18));
        self.part(f, tex::WOOD, v3(0.0, 1.0, 0.02), v3(long * 0.5, 1.0, 0.016), 0.006, [204, 176, 136, 60]);
        let n = (long / 0.44) as i32;
        let step = long / n.max(1) as f32;
        for i in 0..=n {
            self.part(f, tex::WOOD, v3(i as f32 * step - long * 0.5, 1.0, 0.18), v3(0.012, 1.0, 0.17), 0.004, [204, 176, 136, 60]);
        }
        for j in 0..=5 {
            let y = 0.03 + j as f32 * 0.39;
            self.part(f, tex::WOOD, v3(0.0, y, 0.18), v3(long * 0.5, 0.012, 0.17), 0.004, [204, 176, 136, 60]);
            for i in 0..n * i32::from(j < 5) {
                for k in 0..self.r.below(4) {
                    let col = self.r.pick(&[[126, 40, 74, 10], [198, 182, 158, 10], [52, 64, 84, 10], [86, 104, 84, 10], [172, 96, 62, 10], [206, 204, 198, 10]]);
                    self.part(f, tex::FABRIC, v3((i as f32 + 0.5) * step - long * 0.5, y + 0.045 + k as f32 * 0.058, 0.19), v3(step * 0.38, 0.028, 0.13), 0.024, col);
                }
            }
        }
        let mut z = main.z0 + 1.0;
        while z + 1.6 < main.z1 - 1.3 {
            self.hangers(v2(main.x0 + 0.06, z + 0.8), v2(1.0, 0.0), 1.5);
            z += 1.8;
        }
        let mid = (counter.x0 + main.x0) * 0.5 + 0.3;
        if main.z1 - main.z0 > 6.2 {
            self.dummy(v2(mid, main.z0 + 1.1), [126, 40, 74, 14]);
            self.dummy(v2(mid + 0.75, main.z0 + 0.95), [52, 64, 84, 14]);
        }
        // A low table of folded jumpers in the middle of the floor.
        if main.z1 - main.z0 > 6.4 && main.x1 - main.x0 > 6.4 {
            let c = v2(main.x0 + (main.x1 - main.x0) * 0.45, main.z0 + (main.z1 - main.z0) * 0.58);
            let f = self.piece(c - v2(0.0, 0.45), v2(0.0, 1.0), v2(0.85, 0.45));
            let oak = [204, 176, 136, 60];
            self.part(f, tex::WOOD, v3(0.0, 0.72, 0.45), v3(0.85, 0.02, 0.45), 0.01, oak);
            self.part(f, tex::WOOD, v3(0.0, 0.24, 0.45), v3(0.8, 0.014, 0.4), 0.008, oak);
            for x in [-0.8, 0.8] {
                for z in [0.05, 0.85] {
                    self.part(f, tex::WOOD, v3(x, 0.35, z), v3(0.028, 0.35, 0.028), 0.008, oak);
                }
            }
            for i in 0..4 {
                for z in [0.24, 0.66] {
                    let col = self.r.pick(&[[126, 40, 74, 10], [198, 182, 158, 10], [52, 64, 84, 10], [86, 104, 84, 10], [172, 96, 62, 10]]);
                    for k in 0..2 + self.r.below(3) {
                        let y = 0.768 + k as f32 * 0.054;
                        self.part(f, tex::FABRIC, v3(-0.6 + i as f32 * 0.4, y, z), v3(0.15, 0.027, 0.16), 0.024, col);
                    }
                }
            }
        }
        // The fitting cabin: a rail bent round the corner and its curtain, half drawn.
        let (x, z) = (main.x1 - 1.05, main.z1 - 1.25);
        self.m.tube(tex::METAL, &[(v3(x, 2.1, main.z1 - 0.02), 0.012), (v3(x, 2.1, z), 0.012), (v3(main.x1 - 0.02, 2.1, z), 0.012)], 10, STEEL, false);
        let folds: Vec<V3> = (0..=40).map(|k| k as f32 / 40.0).map(|t| v3(x + (t * 44.0).sin() * 0.035, 0.0, lerp(main.z1 - 0.05, z, t))).collect();
        for w in folds.windows(2) {
            if let [a, b] = w {
                let q = [*a + UP * 0.12, *b + UP * 0.12, *b + UP * 2.08, *a + UP * 2.08];
                let uv = [[0.0, 0.0], [0.1, 0.0], [0.1, 1.0], [0.0, 1.0]];
                self.m.quad(tex::FABRIC, q, uv, [150, 62, 92, 10]);
                self.m.quad(tex::FABRIC, [q[1], q[0], q[3], q[2]], uv, [150, 62, 92, 10]);
            }
        }
        self.solid.push([x - 0.05, z, x + 0.05, main.z1]);
        self.words("MANDALLI", v3(main.x0 + (counter.x0 - main.x0) * 0.5, 2.3, main.z0 + 0.09), (counter.x0 - main.x0) * 0.7);
        self.plant(v2(main.x0 + 0.45, main.z1 - 0.5));
    }
}

/// Colour of a branch's own board over the door.
pub fn livery(u: crate::city::Use) -> Option<[u8; 4]> {
    let store = match u {
        crate::city::Use::Kervan => KERVAN,
        crate::city::Use::Mandal => MANDAL,
        crate::city::Use::Rihtim => RIHTIM,
        _ => return None,
    };
    let [r, g, b, _] = front(store).color;
    Some([r, g, b, 100])
}
