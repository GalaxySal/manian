use super::MAP;
use super::geo::{point_in_poly, rnd, seg_closest};
use super::plan::{CityKind, LakePlan, Plan, lake_shape, wp};
use crate::math::{Vec2, Vec3, lerp, smoothstep, vec2, vec3};
use crate::noise::{fbm2, perlin2, ridged2};

pub const GRID: usize = 1025;
pub const GSTEP: f32 = MAP / 1024.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShoreKind {
    Natural,
    Beach,
    Quay,
}

#[derive(Clone, Debug)]
pub struct River {
    pub name: &'static str,
    pub pts: Vec<Vec2>,
    pub width: Vec<f32>,
    pub bed: Vec<f32>,
}

impl River {
    pub fn surface(&self, i: usize) -> f32 {
        let b = self.bed.get(i).copied().unwrap_or(0.0);
        let w = self.width.get(i).copied().unwrap_or(10.0);
        (b + 1.2 + w * 0.03).max(0.0)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CorrSeg {
    pub a: Vec2,
    pub b: Vec2,
    pub ya: f32,
    pub yb: f32,
    pub flat: f32,
    pub bank_a: f32,
    pub bank_b: f32,
    pub wa: f32,
    pub wb: f32,
    pub layer: u8,
}

pub const LAYER_MINOR: u8 = 0;
pub const LAYER_RAIL: u8 = 1;
pub const LAYER_MAJOR: u8 = 2;
pub const LAYER_MOTORWAY: u8 = 3;
pub const LAYER_RIVER: u8 = 4;

pub struct Terrain {
    pub seed: u32,
    coast: Vec<f32>,
    relief: Vec<f32>,
    shore: Vec<[u8; 4]>,
    pub coastline: Vec<(Vec2, Vec2, ShoreKind)>,
    pub land_polys: Vec<Vec<Vec2>>,
    pub terminal: [Vec2; 4],
    pub rivers: Vec<River>,
    pub lake_level: f32,
    pub lake: LakePlan,
    pub dam: (Vec2, Vec2),
    river_idx: SegIndex,
    river_info: Vec<(u32, u32)>,
    corr: Vec<CorrSeg>,
    corr_off: Vec<u32>,
    corr_idx: Vec<u32>,
}

fn gauss(p: Vec2, c: Vec2, r: f32) -> f32 {
    (-(p - c).length_sq() / (r * r)).exp()
}

fn gi(i: usize, j: usize) -> usize {
    j.min(GRID - 1) * GRID + i.min(GRID - 1)
}

pub fn relief_raw(plan: &Plan, p: Vec2, d: f32) -> f32 {
    let s = plan.seed;
    let inland = smoothstep(0.0, 9000.0, d);
    let (cw, ck) = plan.city_weight(p);
    let base = 18.0 + 125.0 * inland;
    let roll = fbm2(p * (1.0 / 2600.0), 5, 2.0, 0.5, s ^ 11) * 38.0 * (0.35 + 0.65 * inland) * (1.0 - 0.8 * cw);
    let hill_damp = if ck == Some(CityKind::Hill) { 0.3 } else { 0.85 };
    let hm = (fbm2(p * (1.0 / 8000.0), 3, 2.0, 0.5, s ^ 12) * 0.9 + 0.2).clamp(0.0, 1.0);
    let hills = hm * (fbm2(p * (1.0 / 1700.0), 4, 2.0, 0.5, s ^ 13) * 0.5 + 0.5) * 230.0 * (1.0 - hill_damp * cw);
    let mut bumps = 0.0;
    if let Some(c) = plan.city(CityKind::Port) {
        bumps += gauss(p, c.center + vec2(300.0, -2700.0), 2300.0) * 150.0;
    }
    if let Some(c) = plan.city(CityKind::Hill) {
        bumps += gauss(p, c.center + vec2(0.0, -1500.0), 2400.0) * 250.0 + gauss(p, citadel(plan), 420.0) * 45.0;
    }
    let dm = super::geo::seg_dist(p, plan.mtn.0, plan.mtn.1) + fbm2(p * (1.0 / 4000.0), 3, 2.0, 0.5, s ^ 14) * 1600.0;
    let mt = 1.0 - smoothstep(1800.0, 6500.0, dm);
    let notch = gauss(p, plan.pass, 4200.0);
    let mount = mt * (380.0 + ridged2(p * (1.0 / 5000.0), 6, s ^ 15) * 1300.0) * (1.0 - 0.6 * notch);
    let mut h = base + roll + hills + bumps + mount;
    match ck {
        Some(CityKind::Industrial) => h = lerp(h, 150.0, cw * 0.9),
        Some(CityKind::Beach) => h = lerp(h, 8.0 + 30.0 * inland, cw * 0.8),
        _ => {}
    }
    let pw = smoothstep(2600.0, 500.0, p.distance(plan.prison));
    if pw > 0.0 {
        h = lerp(h, 620.0 + 120.0 * smoothstep(500.0, 2600.0, p.distance(plan.prison)), pw * 0.85);
    }
    h
}

pub fn citadel(plan: &Plan) -> Vec2 {
    plan.city(CityKind::Hill).map_or(Vec2::ZERO, |c| c.center + vec2(-150.0, -650.0))
}

fn refine(a: Vec2, b: Vec2, rough: f32, seed: u32, depth: u32, out: &mut Vec<Vec2>) {
    let l = a.distance(b);
    if l < 50.0 || depth > 14 {
        out.push(b);
        return;
    }
    let off = (rnd(seed, (a.x * 0.37) as i32 ^ depth as i32, (b.y * 0.53) as i32) - 0.5) * l * rough;
    let m = (a + b) * 0.5 + (b - a).perp().normalize_or_zero() * off;
    refine(a, m, rough, seed, depth + 1, out);
    refine(m, b, rough, seed, depth + 1, out);
}

pub fn par_rows<T: Send>(out: &mut [T], width: usize, f: &(dyn Fn(usize, &mut [T]) + Sync)) {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).max(1);
    let rows = out.len() / width.max(1);
    let per = rows.div_ceil(threads).max(1);
    std::thread::scope(|sc| {
        for (k, chunk) in out.chunks_mut(per * width).enumerate() {
            sc.spawn(move || {
                for (r, row) in chunk.chunks_mut(width).enumerate() {
                    f(k * per + r, row);
                }
            });
        }
    });
}

struct SegIndex {
    cell: f32,
    n: usize,
    buckets: Vec<Vec<u32>>,
}

impl SegIndex {
    fn new(cell: f32, segs: &[(Vec2, Vec2)], pad: f32) -> SegIndex {
        let n = (MAP / cell).ceil() as usize + 1;
        let mut buckets = vec![Vec::new(); n * n];
        for (k, (a, b)) in segs.iter().enumerate() {
            let x0 = ((a.x.min(b.x) - pad) / cell).floor().max(0.0) as usize;
            let x1 = ((a.x.max(b.x) + pad) / cell).floor().max(0.0) as usize;
            let z0 = ((a.y.min(b.y) - pad) / cell).floor().max(0.0) as usize;
            let z1 = ((a.y.max(b.y) + pad) / cell).floor().max(0.0) as usize;
            for z in z0..=z1.min(n - 1) {
                for x in x0..=x1.min(n - 1) {
                    if let Some(bk) = buckets.get_mut(z * n + x) {
                        bk.push(k as u32);
                    }
                }
            }
        }
        SegIndex { cell, n, buckets }
    }
    fn at(&self, p: Vec2) -> &[u32] {
        let x = (p.x / self.cell).floor();
        let z = (p.y / self.cell).floor();
        if x < 0.0 || z < 0.0 {
            return &[];
        }
        let (x, z) = (x as usize, z as usize);
        if x >= self.n || z >= self.n {
            return &[];
        }
        self.buckets.get(z * self.n + x).map_or(&[], |v| v.as_slice())
    }
}

impl Terrain {
    pub fn bake(plan: &Plan) -> Terrain {
        let seed = plan.seed;
        let mut coast_pts = Vec::new();
        let mut kinds = Vec::new();
        if let Some(&(first, _)) = plan.coast_ctrl.first() {
            coast_pts.push(first);
        }
        for w in plan.coast_ctrl.windows(2) {
            if let [(a, r), (b, _)] = w {
                let start = coast_pts.len();
                refine(*a, *b, *r, seed, 0, &mut coast_pts);
                let k = if *r < 0.07 && a.x > 0.5 * MAP { ShoreKind::Beach } else { ShoreKind::Natural };
                kinds.extend(std::iter::repeat_n(k, coast_pts.len() - start));
            }
        }
        let port = plan.city(CityKind::Port).map_or(Vec2::ZERO, |c| c.center);
        let mut acc = 0.0;
        for (i, k) in kinds.iter_mut().enumerate() {
            let (Some(a), Some(b)) = (coast_pts.get(i), coast_pts.get(i + 1)) else {
                continue;
            };
            acc += a.distance(*b);
            let m = (*a + *b) * 0.5;
            if m.distance(port + vec2(0.0, 700.0)) < 1900.0 {
                *k = ShoreKind::Quay;
            } else if *k == ShoreKind::Natural && perlin2(vec2(acc / 2600.0, 3.7), seed ^ 77) > 0.28 {
                *k = ShoreKind::Beach;
            }
        }
        let mut land = coast_pts.clone();
        land.push(vec2(1.03 * MAP, -0.03 * MAP));
        land.push(vec2(-0.03 * MAP, -0.03 * MAP));

        let target = wp(0.205, 0.752);
        let mut best = (f32::MAX, 0usize);
        for (i, p) in coast_pts.iter().enumerate() {
            let d = p.distance(target);
            if d < best.0 {
                best = (d, i);
            }
        }
        let c0 = coast_pts.get(best.1).copied().unwrap_or(target);
        let c1 = coast_pts.get(best.1 + 6).copied().unwrap_or(c0 + vec2(1.0, 0.0));
        let t = (c1 - c0).normalize_or(vec2(1.0, 0.0));
        let mut nrm = t.perp();
        if point_in_poly(c0 + nrm * 200.0, &land) {
            nrm = -nrm;
        }
        let tc = c0 + nrm * 150.0;
        let mut terminal = [tc - t * 700.0 - nrm * 220.0, tc + t * 700.0 - nrm * 220.0, tc + t * 700.0 + nrm * 380.0, tc - t * 700.0 + nrm * 380.0];
        if super::geo::signed_area(&terminal) < 0.0 {
            terminal.reverse();
        }

        let mut coastline = Vec::new();
        for (i, k) in kinds.iter().enumerate() {
            if let (Some(a), Some(b)) = (coast_pts.get(i), coast_pts.get(i + 1)) {
                if !point_in_poly((*a + *b) * 0.5, &terminal) {
                    coastline.push((*a, *b, *k));
                }
            }
        }
        let (ic, ir) = plan.island;
        let mut island = Vec::new();
        for i in 0..48 {
            let a = i as f32 / 48.0 * crate::math::TAU;
            let r = ir * (1.0 + 0.3 * perlin2(vec2(a.cos() * 2.0, a.sin() * 2.0), seed ^ 5));
            island.push(ic + vec2(a.cos(), a.sin()) * r);
        }
        for i in 0..island.len() {
            if let (Some(a), Some(b)) = (island.get(i), island.get((i + 1) % island.len())) {
                coastline.push((*a, *b, if i % 7 < 2 { ShoreKind::Beach } else { ShoreKind::Natural }));
            }
        }
        for i in 0..4 {
            let (Some(a), Some(b)) = (terminal.get(i), terminal.get((i + 1) % 4)) else {
                continue;
            };
            let n = (a.distance(*b) / 25.0).ceil() as usize;
            for k in 0..n {
                let p = a.lerp(*b, k as f32 / n as f32);
                let q = a.lerp(*b, (k + 1) as f32 / n as f32);
                if !point_in_poly((p + q) * 0.5, &land) {
                    coastline.push((p, q, ShoreKind::Quay));
                }
            }
        }
        let land_polys = vec![land, island, terminal.to_vec()];

        let segs: Vec<(Vec2, Vec2)> = coastline.iter().map(|(a, b, _)| (*a, *b)).collect();
        let sidx = SegIndex::new(300.0, &segs, 650.0);
        let mut dist = vec![(f32::MAX, ShoreKind::Natural); GRID * GRID];
        par_rows(&mut dist, GRID, &|j, row| {
            for (i, out) in row.iter_mut().enumerate() {
                let p = vec2(i as f32 * GSTEP, j as f32 * GSTEP);
                for &k in sidx.at(p) {
                    if let Some((a, b, kind)) = coastline.get(k as usize) {
                        let d = seg_closest(p, *a, *b).1.sqrt();
                        if d < out.0 {
                            *out = (d, *kind);
                        }
                    }
                }
            }
        });
        chamfer(&mut dist);
        let mut mask = vec![false; GRID * GRID];
        par_rows(&mut mask, GRID, &|j, row| {
            let z = j as f32 * GSTEP;
            for poly in &land_polys {
                let mut xs = Vec::new();
                let n = poly.len();
                for (k, a) in poly.iter().enumerate() {
                    let Some(b) = poly.get((k + 1) % n) else { continue };
                    if (a.y > z) != (b.y > z) {
                        xs.push(a.x + (z - a.y) / (b.y - a.y) * (b.x - a.x));
                    }
                }
                xs.sort_by(f32::total_cmp);
                for pair in xs.chunks_exact(2) {
                    if let &[x0, x1] = pair {
                        let i0 = (x0 / GSTEP).ceil().max(0.0) as usize;
                        let i1 = (x1 / GSTEP).floor().min((GRID - 1) as f32);
                        if i1 < 0.0 {
                            continue;
                        }
                        for c in row.iter_mut().take(i1 as usize + 1).skip(i0) {
                            *c = true;
                        }
                    }
                }
            }
        });
        let coast: Vec<f32> = dist.iter().zip(&mask).map(|(d, m)| if *m { d.0 } else { -d.0 }).collect();
        let mut shore: Vec<[u8; 4]> = dist
            .iter()
            .map(|(d, k)| {
                let near = *d < 400.0;
                [u8::from(near && *k == ShoreKind::Beach) * 255, u8::from(near && *k == ShoreKind::Quay) * 255, 0, 0]
            })
            .collect();
        blur_shore(&mut shore);
        blur_shore(&mut shore);

        let mut ter = Terrain {
            seed,
            coast,
            relief: vec![0.0; GRID * GRID],
            shore,
            coastline,
            land_polys,
            terminal,
            rivers: Vec::new(),
            lake_level: 0.0,
            lake: plan.lake.clone(),
            dam: (Vec2::ZERO, Vec2::ZERO),
            river_idx: SegIndex::new(1000.0, &[], 0.0),
            river_info: Vec::new(),
            corr: Vec::new(),
            corr_off: Vec::new(),
            corr_idx: Vec::new(),
        };
        let mut rough = vec![0u8; GRID * GRID];
        par_rows(&mut rough, GRID, &|j, row| {
            for (i, r) in row.iter_mut().enumerate() {
                let p = vec2(i as f32 * GSTEP, j as f32 * GSTEP);
                let (cw, _) = plan.city_weight(p);
                *r = ((1.0 - cw * 0.9) * 255.0) as u8;
            }
        });
        for (s, r) in ter.shore.iter_mut().zip(rough) {
            s[2] = ((f32::from(r) / 255.0) * (1.0 - f32::from(s[0].max(s[1])) / 255.0) * 255.0) as u8;
        }

        let lake = &plan.lake;
        let mut lake_min = f32::MAX;
        for k in 0..24 {
            let a = k as f32 / 24.0 * crate::math::TAU;
            let p = lake.center + vec2(a.cos() * lake.rx, a.sin() * lake.rz).rotate(lake.rot);
            lake_min = lake_min.min(ter.pre_height(plan, p));
        }
        let center_h = ter.pre_height(plan, lake.center);
        ter.lake_level = (lake_min - 8.0).max(center_h - 110.0).max(120.0);
        let dam_dir = plan.rivers.get(1).and_then(|r| r.first()).map_or(vec2(0.0, 1.0), |p| (*p - lake.center).normalize_or(vec2(0.0, 1.0)));
        let mut dam_c = lake.center;
        for k in 0..400 {
            let p = lake.center + dam_dir * (k as f32 * 10.0);
            if plan.lake_shape(p) >= 1.0 {
                dam_c = p;
                break;
            }
        }
        let side = dam_dir.perp();
        ter.dam = (dam_c - side * 260.0, dam_c + side * 260.0);

        let level = ter.lake_level;
        for (ri, ctrl) in plan.rivers.iter().enumerate() {
            let mut pts = Vec::new();
            if let Some(&f) = ctrl.first() {
                pts.push(f);
            }
            for w in ctrl.windows(2) {
                if let [a, b] = w {
                    refine(*a, *b, 0.22, seed ^ 0x51, 4, &mut pts);
                }
            }
            if ri == 1 {
                if let Some(f) = pts.first_mut() {
                    *f = dam_c + dam_dir * 40.0;
                }
            }
            let pts = super::geo::resample(&super::geo::chaikin(&pts, 2), 40.0);
            let n = pts.len().max(1);
            let mut bed = Vec::with_capacity(n);
            let mut prev = f32::MAX;
            for (i, p) in pts.iter().enumerate() {
                let pre = ter.pre_height(plan, *p) - 3.5;
                let ds = if i == 0 { 0.0 } else { 40.0 };
                let mut b = pre.min(prev - 0.0004 * ds);
                if ri == 2 && plan.lake_shape(*p) < 1.1 {
                    b = b.min(level - 3.0);
                }
                if ri < 2 && ter.coast_d(*p) < 300.0 {
                    b = b.min(lerp(-3.0, b, smoothstep(-100.0, 300.0, ter.coast_d(*p))));
                }
                if ri == 1 && i == 0 {
                    b = b.min(level - 30.0);
                }
                bed.push(b);
                prev = b;
            }
            for _ in 0..3 {
                let src = bed.clone();
                for (i, b) in bed.iter_mut().enumerate().skip(1) {
                    let s0 = src.get(i - 1).copied().unwrap_or(*b);
                    let s1 = src.get(i + 1).copied().unwrap_or(*b);
                    *b = ((s0 + *b + s1) / 3.0).min(s0);
                }
            }
            let width = (0..n)
                .map(|i| {
                    let f = i as f32 / n as f32;
                    if ri == 2 { lerp(5.0, 12.0, f) } else { lerp(10.0, 46.0, f) }
                })
                .collect();
            let name = super::names::RIVERS.get(ri).copied().unwrap_or("Dere");
            ter.rivers.push(River { name, pts, width, bed });
        }

        let mut rsegs = Vec::new();
        let mut rinfo = Vec::new();
        for (ri, r) in ter.rivers.iter().enumerate() {
            for i in 0..r.pts.len().saturating_sub(1) {
                if let (Some(a), Some(b)) = (r.pts.get(i), r.pts.get(i + 1)) {
                    rsegs.push((*a, *b));
                    rinfo.push((ri, i));
                }
            }
        }
        let ridx = SegIndex::new(300.0, &rsegs, 900.0);
        let mut relief = vec![0.0f32; GRID * GRID];
        let terr = &ter;
        par_rows(&mut relief, GRID, &|j, row| {
            for (i, out) in row.iter_mut().enumerate() {
                let p = vec2(i as f32 * GSTEP, j as f32 * GSTEP);
                let d = terr.coast.get(gi(i, j)).copied().unwrap_or(0.0);
                let mut h = relief_raw(plan, p, d);
                for &k in ridx.at(p) {
                    let (Some((a, b)), Some(&(ri, si))) = (rsegs.get(k as usize), rinfo.get(k as usize)) else { continue };
                    let Some(r) = terr.rivers.get(ri) else { continue };
                    let (t, d2) = seg_closest(p, *a, *b);
                    let bed = lerp(r.bed.get(si).copied().unwrap_or(0.0), r.bed.get(si + 1).copied().unwrap_or(0.0), t);
                    let w = r.width.get(si).copied().unwrap_or(10.0);
                    let d = d2.sqrt();
                    let target = bed + 2.5 + 0.15 * (d - (w * 0.5 + 40.0)).max(0.0);
                    h = lerp(h, h.min(target), smoothstep(850.0, 550.0, d));
                }
                let s = plan.lake_shape(p);
                if s < 1.0 {
                    h = level - 3.0 - 35.0 * (1.0 - s);
                } else if s < 1.3 {
                    let rim = level - 3.0 + (s - 1.0) * 60.0;
                    let wl = 1.0 - smoothstep(1.0, 1.3, s);
                    let in_dam = (p - plan.lake.center).normalize_or_zero().dot(dam_dir) > 0.95;
                    let v = lerp(h, rim, wl);
                    h = if in_dam { h.min(v) } else { v };
                }
                *out = h;
            }
        });
        ter.relief = relief;
        ter.river_idx = SegIndex::new(150.0, &rsegs, 40.0);
        ter.river_info = rinfo.iter().map(|&(a, b)| (a as u32, b as u32)).collect();
        ter
    }

    pub fn lake_shape(&self, p: Vec2) -> f32 {
        lake_shape(&self.lake, self.seed, p)
    }

    /// Nearest river within reach: (river, segment, t, distance).
    pub fn river_near(&self, p: Vec2) -> Option<(usize, usize, f32, f32)> {
        let mut best: Option<(usize, usize, f32, f32)> = None;
        for &k in self.river_idx.at(p) {
            let Some(&(ri, si)) = self.river_info.get(k as usize) else { continue };
            let Some(r) = self.rivers.get(ri as usize) else { continue };
            let (Some(a), Some(b)) = (r.pts.get(si as usize), r.pts.get(si as usize + 1)) else { continue };
            let (t, d2) = seg_closest(p, *a, *b);
            let d = d2.sqrt();
            if best.is_none_or(|x| d < x.3) {
                best = Some((ri as usize, si as usize, t, d));
            }
        }
        best
    }

    /// Water surface height over `p` if `p` lies in the sea, the lake or a river channel.
    pub fn water_level(&self, p: Vec2) -> Option<f32> {
        if self.coast_d(p) < 0.0 {
            return Some(0.0);
        }
        if self.lake_shape(p) < 1.12 && self.height_at(p.x, p.y) < self.lake_level {
            return Some(self.lake_level);
        }
        let (ri, si, t, d) = self.river_near(p)?;
        let r = self.rivers.get(ri)?;
        let w = lerp(r.width.get(si).copied().unwrap_or(10.0), r.width.get(si + 1).copied().unwrap_or(10.0), t);
        if d > w * 0.5 + 6.0 {
            return None;
        }
        let lvl = lerp(r.surface(si), r.surface(si + 1), t);
        (self.height_at(p.x, p.y) < lvl).then_some(lvl)
    }

    fn pre_height(&self, plan: &Plan, p: Vec2) -> f32 {
        let d = self.coast_d(p);
        let (b, q, _) = self.shore_at(p);
        self.compose(p, d, b, q, relief_raw(plan, p, d), 0.0)
    }

    fn bilinear<F: Fn(usize) -> f32>(p: Vec2, f: F) -> f32 {
        let fx = (p.x / GSTEP).clamp(0.0, (GRID - 1) as f32 - 0.001);
        let fz = (p.y / GSTEP).clamp(0.0, (GRID - 1) as f32 - 0.001);
        let (i, j) = (fx as usize, fz as usize);
        let (tx, tz) = (fx - i as f32, fz - j as f32);
        let a = lerp(f(gi(i, j)), f(gi(i + 1, j)), tx);
        let b = lerp(f(gi(i, j + 1)), f(gi(i + 1, j + 1)), tx);
        lerp(a, b, tz)
    }

    pub fn coast_d(&self, p: Vec2) -> f32 {
        Self::bilinear(p, |k| self.coast.get(k).copied().unwrap_or(0.0))
    }

    fn shore_at(&self, p: Vec2) -> (f32, f32, f32) {
        let b = Self::bilinear(p, |k| self.shore.get(k).map_or(0.0, |s| f32::from(s[0]) / 255.0));
        let q = Self::bilinear(p, |k| self.shore.get(k).map_or(0.0, |s| f32::from(s[1]) / 255.0));
        let r = Self::bilinear(p, |k| self.shore.get(k).map_or(0.0, |s| f32::from(s[2]) / 255.0));
        (b, q, r)
    }

    fn relief_at(&self, p: Vec2) -> f32 {
        let fx = (p.x / GSTEP).clamp(1.0, (GRID - 3) as f32);
        let fz = (p.y / GSTEP).clamp(1.0, (GRID - 3) as f32);
        let (i, j) = (fx as usize, fz as usize);
        let (tx, tz) = (fx - i as f32, fz - j as f32);
        let cr = |a: f32, b: f32, c: f32, d: f32, t: f32| b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)));
        let g = |ii: usize, jj: usize| self.relief.get(gi(ii, jj)).copied().unwrap_or(0.0);
        let mut rows = [0.0f32; 4];
        for (k, r) in rows.iter_mut().enumerate() {
            let jj = j + k - 1;
            *r = cr(g(i - 1, jj), g(i, jj), g(i + 1, jj), g(i + 2, jj), tx);
        }
        cr(rows[0], rows[1], rows[2], rows[3], tz)
    }

    fn compose(&self, p: Vec2, d: f32, b: f32, q: f32, relief: f32, rough: f32) -> f32 {
        let cliff = if d >= 0.0 { 11.0 * (1.0 - (-d / 35.0).exp()) } else { (d * 0.12).max(-45.0) };
        let beach = if d >= 0.0 { 2.2 * (d / 110.0).min(1.0) } else { (d * 0.025).max(-30.0) };
        let shore = lerp(cliff, beach, b);
        let ramp = smoothstep(0.0, lerp(250.0, 650.0, b), d);
        let nat = shore + relief * ramp;
        let quay = if d >= 0.0 { 2.6 + relief * smoothstep(120.0, 600.0, d) } else { lerp(2.6, -9.0, smoothstep(0.0, -5.0, d)) };
        let detail = if rough > 0.01 && d > 0.0 { fbm2(p * (1.0 / 150.0), 3, 2.0, 0.5, self.seed ^ 99) * 3.5 * rough * smoothstep(0.0, 80.0, d) } else { 0.0 };
        lerp(nat, quay, q) + detail
    }

    pub fn base_height(&self, x: f32, z: f32) -> f32 {
        let p = vec2(x, z);
        let d = self.coast_d(p);
        let (b, q, r) = self.shore_at(p);
        self.compose(p, d, b, q, self.relief_at(p), r)
    }

    pub fn set_corridors(&mut self, mut segs: Vec<CorrSeg>) {
        segs.sort_by_key(|s| s.layer);
        let n = super::CELLS;
        let mut counts = vec![0u32; n * n + 1];
        let range = |s: &CorrSeg| {
            let pad = s.flat + s.bank_a.max(s.bank_b);
            let x0 = ((s.a.x.min(s.b.x) - pad) / super::CELL).floor().clamp(0.0, (n - 1) as f32) as usize;
            let x1 = ((s.a.x.max(s.b.x) + pad) / super::CELL).floor().clamp(0.0, (n - 1) as f32) as usize;
            let z0 = ((s.a.y.min(s.b.y) - pad) / super::CELL).floor().clamp(0.0, (n - 1) as f32) as usize;
            let z1 = ((s.a.y.max(s.b.y) + pad) / super::CELL).floor().clamp(0.0, (n - 1) as f32) as usize;
            (x0, x1, z0, z1)
        };
        for s in &segs {
            let (x0, x1, z0, z1) = range(s);
            for z in z0..=z1 {
                for x in x0..=x1 {
                    if let Some(c) = counts.get_mut(z * n + x + 1) {
                        *c += 1;
                    }
                }
            }
        }
        for i in 1..counts.len() {
            let prev = counts.get(i - 1).copied().unwrap_or(0);
            if let Some(c) = counts.get_mut(i) {
                *c += prev;
            }
        }
        let mut fill = counts.clone();
        let mut idx = vec![0u32; counts.last().copied().unwrap_or(0) as usize];
        for (k, s) in segs.iter().enumerate() {
            let (x0, x1, z0, z1) = range(s);
            for z in z0..=z1 {
                for x in x0..=x1 {
                    if let Some(f) = fill.get_mut(z * n + x) {
                        if let Some(slot) = idx.get_mut(*f as usize) {
                            *slot = k as u32;
                        }
                        *f += 1;
                    }
                }
            }
        }
        self.corr = segs;
        self.corr_off = counts;
        self.corr_idx = idx;
    }

    pub fn height_at(&self, x: f32, z: f32) -> f32 {
        let mut h = self.base_height(x, z);
        let n = super::CELLS;
        let cx = (x / super::CELL).floor();
        let cz = (z / super::CELL).floor();
        if cx < 0.0 || cz < 0.0 || cx >= n as f32 || cz >= n as f32 {
            return h;
        }
        let c = cz as usize * n + cx as usize;
        let (Some(&o0), Some(&o1)) = (self.corr_off.get(c), self.corr_off.get(c + 1)) else {
            return h;
        };
        let p = vec2(x, z);
        let mut layer = u8::MAX;
        let (mut se, mut sw, mut wmax) = (0.0f32, 0.0f32, 0.0f32);
        let flush = |h: &mut f32, layer: u8, se: f32, sw: f32, wmax: f32| {
            if wmax > 0.0 && sw > 0.0 {
                let mut e = se / sw;
                if layer == LAYER_RIVER {
                    e = e.min(*h);
                }
                *h = lerp(*h, e, wmax);
            }
        };
        for k in self.corr_idx.get(o0 as usize..o1 as usize).unwrap_or(&[]) {
            let Some(s) = self.corr.get(*k as usize) else { continue };
            if s.layer != layer {
                flush(&mut h, layer, se, sw, wmax);
                layer = s.layer;
                se = 0.0;
                sw = 0.0;
                wmax = 0.0;
            }
            let (t, d2) = seg_closest(p, s.a, s.b);
            let bank = lerp(s.bank_a, s.bank_b, t);
            let reach = s.flat + bank;
            if d2 >= reach * reach {
                continue;
            }
            let w = (1.0 - smoothstep(s.flat, reach, d2.sqrt())) * lerp(s.wa, s.wb, t);
            if w <= 0.0 {
                continue;
            }
            let ww = w * w * w * w + 1e-9;
            se += lerp(s.ya, s.yb, t) * ww;
            sw += ww;
            wmax = wmax.max(w);
        }
        flush(&mut h, layer, se, sw, wmax);
        h
    }

    /// Corridor segments (road beds, rails, river channels) that can shape the terrain at a point.
    pub fn corridors_at(&self, x: f32, z: f32) -> impl Iterator<Item = &CorrSeg> {
        let n = super::CELLS;
        let c = ((z / super::CELL).floor().clamp(0.0, (n - 1) as f32) as usize) * n + (x / super::CELL).floor().clamp(0.0, (n - 1) as f32) as usize;
        let (o0, o1) = (self.corr_off.get(c).copied().unwrap_or(0), self.corr_off.get(c + 1).copied().unwrap_or(0));
        self.corr_idx.get(o0 as usize..o1 as usize).unwrap_or(&[]).iter().filter_map(|k| self.corr.get(*k as usize))
    }

    pub fn normal_at(&self, x: f32, z: f32) -> Vec3 {
        let e = 1.5;
        let dx = self.height_at(x + e, z) - self.height_at(x - e, z);
        let dz = self.height_at(x, z + e) - self.height_at(x, z - e);
        vec3(-dx, 2.0 * e, -dz).normalize_or(Vec3::Y)
    }

    pub fn shore_weights(&self, p: Vec2) -> (f32, f32) {
        let (b, q, _) = self.shore_at(p);
        (b, q)
    }

    pub fn is_land_mask(&self, p: Vec2) -> bool {
        self.coast_d(p) > 0.0
    }
}

fn chamfer(d: &mut [(f32, ShoreKind)]) {
    let s = GSTEP;
    let diag = s * std::f32::consts::SQRT_2;
    let n = GRID;
    let get = |d: &[(f32, ShoreKind)], i: usize, j: usize| d.get(j * n + i).copied().unwrap_or((f32::MAX, ShoreKind::Natural));
    for j in 0..n {
        for i in 0..n {
            let mut best = get(d, i, j);
            let mut cand = |v: (f32, ShoreKind), w: f32| {
                if v.0 + w < best.0 {
                    best = (v.0 + w, v.1);
                }
            };
            if i > 0 {
                cand(get(d, i - 1, j), s);
            }
            if j > 0 {
                cand(get(d, i, j - 1), s);
                if i > 0 {
                    cand(get(d, i - 1, j - 1), diag);
                }
                if i + 1 < n {
                    cand(get(d, i + 1, j - 1), diag);
                }
            }
            if let Some(x) = d.get_mut(j * n + i) {
                *x = best;
            }
        }
    }
    for j in (0..n).rev() {
        for i in (0..n).rev() {
            let mut best = get(d, i, j);
            let mut cand = |v: (f32, ShoreKind), w: f32| {
                if v.0 + w < best.0 {
                    best = (v.0 + w, v.1);
                }
            };
            if i + 1 < n {
                cand(get(d, i + 1, j), s);
            }
            if j + 1 < n {
                cand(get(d, i, j + 1), s);
                if i + 1 < n {
                    cand(get(d, i + 1, j + 1), diag);
                }
                if i > 0 {
                    cand(get(d, i - 1, j + 1), diag);
                }
            }
            if let Some(x) = d.get_mut(j * n + i) {
                *x = best;
            }
        }
    }
}

fn blur_shore(s: &mut [[u8; 4]]) {
    let n = GRID;
    let src = s.to_vec();
    for j in 0..n {
        for i in 0..n {
            let mut acc = [0u32; 2];
            let mut cnt = 0u32;
            for dj in 0..3usize {
                for di in 0..3usize {
                    let (ii, jj) = ((i + di).wrapping_sub(1), (j + dj).wrapping_sub(1));
                    if ii < n && jj < n {
                        if let Some(v) = src.get(jj * n + ii) {
                            acc[0] += u32::from(v[0]);
                            acc[1] += u32::from(v[1]);
                            cnt += 1;
                        }
                    }
                }
            }
            if let Some(v) = s.get_mut(j * n + i) {
                v[0] = (acc[0] / cnt.max(1)) as u8;
                v[1] = (acc[1] / cnt.max(1)) as u8;
            }
        }
    }
}
