//! Fittings of the phone shop and the computer shop: what stands on their tables and hangs on their walls.
use crate::interior::{BLACK, CREAM, Plan, Rect, STEEL};
use crate::math::*;
use crate::tex;

const LIT: [[u8; 4]; 5] = [[70, 148, 170, 252], [226, 148, 88, 252], [94, 122, 196, 252], [120, 176, 128, 252], [196, 96, 110, 252]];
const PALE: [u8; 4] = [236, 236, 232, 120];

impl Plan {
    /// A long low cabinet to show things on; returns the frame of its top.
    fn island(&mut self, c: V2, half: V2) -> Xf {
        let f = self.piece(c - v2(0.0, half.y), v2(0.0, 1.0), half);
        self.part(f, tex::FLAT, v3(0.0, 0.05, half.y), v3(half.x - 0.05, 0.05, half.y - 0.05), 0.01, BLACK);
        self.part(f, tex::FLAT, v3(0.0, 0.46, half.y), v3(half.x, 0.36, half.y), 0.02, PALE);
        self.part(f, tex::WOOD, v3(0.0, 0.835, half.y), v3(half.x + 0.02, 0.018, half.y + 0.02), 0.012, [190, 150, 104, 110]);
        Xf { t: f.point(v3(0.0, 0.853, half.y)), ..f }
    }
    fn letters(&mut self, words: &str, at: V3, h: f32) {
        self.m.append(&crate::wear::sign(words, h, [38, 46, 52, 60]), Xf::at(at), None);
    }
    /// Phones on slanted stands, half of them facing either way round the table.
    fn handsets(&mut self, top: Xf, half: f32) {
        let n = ((half * 2.0 / 0.3) as i32).max(2);
        for k in 0..n {
            for side in [-1.0, 1.0f32] {
                let x = -half + (k as f32 + 0.5) * half * 2.0 / n as f32;
                let f = top.then(Xf::yaw(if side > 0.0 { 0.0 } else { PI }, v3(x, 0.0, 0.15 * side)));
                self.part(f, tex::FLAT, v3(0.0, 0.02, 0.0), v3(0.03, 0.02, 0.022), 0.006, BLACK);
                let g = f.then(Xf::at(v3(0.0, 0.09, 0.006))).then(Xf::axis(v3(1.0, 0.0, 0.0), -0.55));
                let shell = self.r.pick(&[[44, 52, 58, 190], [206, 210, 214, 200], [120, 66, 52, 190], [58, 84, 74, 190]]);
                self.part(g, tex::FLAT, V3::default(), v3(0.037, 0.078, 0.004), 0.0038, shell);
                let screen = self.r.pick(&LIT);
                self.part(g, tex::FLAT, v3(0.0, 0.0, 0.0036), v3(0.0335, 0.0745, 0.0008), 0.0006, screen);
            }
        }
    }
    pub fn phone_shop(&mut self, main: Rect, counter: Rect) {
        let (cx, cz) = ((counter.x0 + counter.x1) * 0.5, counter.z1);
        self.shelf(v2(cx, main.z0 + 0.08), v2(0.0, 1.0), counter.x1 - counter.x0, 1.9, 2);
        let mut z = main.z0 + 2.3;
        while z < main.z1 - 1.5 {
            let top = self.island(v2(main.x0 + 1.75, z), v2(0.72, 0.31));
            self.handsets(top, 0.66);
            if main.x1 - main.x0 > 7.4 && z > cz + 1.5 {
                let top = self.island(v2(main.x1 - 1.75, z), v2(0.72, 0.31));
                self.handsets(top, 0.66);
            }
            z += 2.0;
        }
        // Covers hang on a board along the side wall.
        let long = (main.z1 - main.z0 - 2.4).clamp(1.0, 3.0);
        let mid = (main.z0 + main.z1) * 0.5;
        let f = Self::hang(v2(main.x0 + 0.02, mid), v2(1.0, 0.0));
        self.part(f, tex::WOOD, v3(0.0, 1.5, 0.015), v3(long * 0.5, 0.52, 0.014), 0.008, CREAM);
        let n = (long / 0.15) as i32;
        for j in 0..4 {
            for i in 0..n {
                let c = v3((i as f32 - (n as f32 - 1.0) * 0.5) * 0.15, 1.88 - j as f32 * 0.25, 0.05);
                let col = self.r.pick(&crate::gadgets::CASES.map(|c| c.1));
                self.part(f, tex::FLAT, c, v3(0.038, 0.08, 0.005), 0.0048, col);
                self.part(f, tex::FLAT, c + v3(-0.017, 0.055, 0.005), v3(0.014, 0.017, 0.0012), 0.001, [18, 20, 22, 190]);
                self.m.tube(tex::FLAT, &[(f.point(c + v3(0.0, 0.092, -0.03)), 0.0025), (f.point(c + v3(0.0, 0.092, 0.012)), 0.0025)], 5, STEEL, false);
            }
        }
        self.letters("TELEFON", v3(main.x0 + (counter.x0 - main.x0) * 0.5, 2.25, main.z0 + 0.09), 0.2);
        self.plant(v2(main.x1 - 0.45, main.z1 - 0.5));
        self.cooler(v2(main.x0 + 0.02, main.z1 - 1.0), v2(1.0, 0.0));
    }
    /// A flat screen on a foot; `half` is that of the panel.
    fn screen(&mut self, f: Xf, half: V2) {
        self.part(f, tex::FLAT, v3(0.0, 0.006, -0.02), v3(0.11, 0.006, 0.075), 0.005, BLACK);
        self.part(f, tex::FLAT, v3(0.0, 0.1, -0.035), v3(0.018, 0.1, 0.01), 0.008, BLACK);
        let c = v3(0.0, 0.13 + half.y, -0.012);
        self.part(f, tex::FLAT, c, v3(half.x + 0.008, half.y + 0.01, 0.012), 0.008, BLACK);
        let glow = self.r.pick(&LIT);
        self.part(f, tex::FLAT, c + v3(0.0, 0.002, 0.0118), v3(half.x, half.y, 0.0012), 0.001, glow);
        // A window or two on the desktop.
        for (x, y, w, h) in [(-0.35, 0.1, 0.45, 0.6), (0.42, -0.15, 0.4, 0.45)] {
            self.part(f, tex::FLAT, c + v3(half.x * x, half.y * y, 0.0132), v3(half.x * w, half.y * h, 0.0006), 0.0005, [238, 240, 242, 252]);
        }
    }
    /// A tower with three lit fans behind glass.
    fn case(&mut self, f: Xf) {
        self.part(f, tex::FLAT, v3(0.0, 0.225, 0.0), v3(0.105, 0.215, 0.215), 0.014, BLACK);
        let glow = self.r.pick(&[[90, 210, 236, 254], [240, 96, 150, 254], [250, 170, 70, 254], [130, 236, 140, 254]]);
        for y in [0.1, 0.225, 0.35] {
            let ring: Vec<(V3, f32)> = (0..=20).map(|i| (i as f32 / 20.0 * TAU).sin_cos()).map(|(s, c)| (f.point(v3(c * 0.05, y + s * 0.05, 0.217)), 0.0035)).collect();
            self.m.tube(tex::FLAT, &ring, 5, glow, false);
        }
    }
    pub fn computer_shop(&mut self, main: Rect, counter: Rect) {
        let (cx, cz) = ((counter.x0 + counter.x1) * 0.5, counter.z1);
        self.shelf(v2(cx, main.z0 + 0.08), v2(0.0, 1.0), counter.x1 - counter.x0, 1.9, 2);
        let laptop = crate::rig::shell();
        let mut z = main.z0 + 2.3;
        let mut turn = 0;
        while z < main.z1 - 1.5 {
            for x in [Some(main.x0 + 1.75), (main.x1 - main.x0 > 7.4 && z > cz + 1.5).then_some(main.x1 - 1.75)].into_iter().flatten() {
                let top = self.island(v2(x, z), v2(0.78, 0.34));
                if turn % 2 == 0 {
                    for x in [-0.46, 0.0, 0.46] {
                        let f = Xf { t: top.point(v3(x, 0.0, 0.0)), ..top };
                        self.m.append(&laptop, f, None);
                        let g = f.then(crate::rig::glass());
                        let glow = self.r.pick(&LIT);
                        self.part(g, tex::FLAT, v3(0.0, 0.0, 0.0004), v3(crate::rig::HALF.x, crate::rig::HALF.y, 0.0006), 0.0005, glow);
                        self.part(g, tex::FLAT, v3(-0.03, 0.01, 0.0012), v3(0.07, 0.05, 0.0005), 0.0004, [238, 240, 242, 252]);
                    }
                } else {
                    self.screen(Xf { t: top.point(v3(-0.3, 0.0, 0.0)), ..top }, v2(0.3, 0.17));
                    self.case(Xf { t: top.point(v3(0.4, 0.0, 0.02)), ..top });
                    self.part(top, tex::FLAT, v3(-0.32, 0.012, 0.22), v3(0.19, 0.011, 0.06), 0.008, [40, 42, 46, 90]);
                    self.part(top, tex::FLAT, v3(0.02, 0.014, 0.22), v3(0.03, 0.013, 0.048), 0.012, [40, 42, 46, 120]);
                }
                turn += 1;
            }
            z += 2.0;
        }
        self.shelf(v2(main.x0 + 0.02, (main.z0 + main.z1) * 0.5), v2(1.0, 0.0), (main.z1 - main.z0 - 2.4).clamp(1.0, 2.6), 1.9, 2);
        self.letters("BİLGİSAYAR", v3(main.x0 + (counter.x0 - main.x0) * 0.5, 2.25, main.z0 + 0.09), 0.18);
        self.plant(v2(main.x1 - 0.45, main.z1 - 0.5));
        self.cooler(v2(main.x0 + 0.02, main.z1 - 1.0), v2(1.0, 0.0));
    }
}
