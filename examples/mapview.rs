//! Dev tool: renders the generated map top-down to target/mapview.png (or a zoomed window).
//! Usage: mapview [seed] [cx cz size_m]

use manian::math::{Vec2, vec2};
use manian::world::buildings::Style;
use manian::world::roads::RoadClass;
use manian::world::zones::Zone;
use manian::world::{MAP, World};

const GLYPHS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789,.-'";
const FONT: [[u8; 7]; 40] = [
    [14, 17, 17, 31, 17, 17, 17],
    [30, 17, 17, 30, 17, 17, 30],
    [14, 17, 16, 16, 16, 17, 14],
    [30, 17, 17, 17, 17, 17, 30],
    [31, 16, 16, 30, 16, 16, 31],
    [31, 16, 16, 30, 16, 16, 16],
    [14, 17, 16, 23, 17, 17, 15],
    [17, 17, 17, 31, 17, 17, 17],
    [14, 4, 4, 4, 4, 4, 14],
    [7, 2, 2, 2, 2, 18, 12],
    [17, 18, 20, 24, 20, 18, 17],
    [16, 16, 16, 16, 16, 16, 31],
    [17, 27, 21, 21, 17, 17, 17],
    [17, 17, 25, 21, 19, 17, 17],
    [14, 17, 17, 17, 17, 17, 14],
    [30, 17, 17, 30, 16, 16, 16],
    [14, 17, 17, 17, 21, 18, 13],
    [30, 17, 17, 30, 20, 18, 17],
    [15, 16, 16, 14, 1, 1, 30],
    [31, 4, 4, 4, 4, 4, 4],
    [17, 17, 17, 17, 17, 17, 14],
    [17, 17, 17, 17, 17, 10, 4],
    [17, 17, 17, 21, 21, 21, 10],
    [17, 17, 10, 4, 10, 17, 17],
    [17, 17, 10, 4, 4, 4, 4],
    [31, 1, 2, 4, 8, 16, 31],
    [14, 17, 19, 21, 25, 17, 14],
    [4, 12, 4, 4, 4, 4, 14],
    [14, 17, 1, 2, 4, 8, 31],
    [30, 1, 1, 14, 1, 1, 30],
    [2, 6, 10, 18, 31, 2, 2],
    [31, 16, 30, 1, 1, 17, 14],
    [6, 8, 16, 30, 17, 17, 14],
    [31, 1, 2, 4, 8, 8, 8],
    [14, 17, 17, 14, 17, 17, 14],
    [14, 17, 17, 15, 1, 2, 12],
    [0, 0, 0, 0, 0, 4, 8],
    [0, 0, 0, 0, 0, 0, 4],
    [0, 0, 0, 31, 0, 0, 0],
    [4, 4, 8, 0, 0, 0, 0],
];

struct Img {
    w: usize,
    h: usize,
    px: Vec<[u8; 4]>,
}

impl Img {
    fn put(&mut self, x: i32, y: i32, c: [u8; 3], a: f32) {
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
            return;
        }
        if let Some(p) = self.px.get_mut(y as usize * self.w + x as usize) {
            for (d, s) in p.iter_mut().zip(c) {
                *d = (f32::from(*d) * (1.0 - a) + f32::from(s) * a) as u8;
            }
        }
    }
    fn text(&mut self, x: i32, y: i32, s: &str, scale: i32, c: [u8; 3]) {
        let fold = |ch: char| match ch {
            'Ç' | 'ç' => 'C',
            'Ş' | 'ş' => 'S',
            'Ğ' | 'ğ' => 'G',
            'İ' | 'ı' | 'i' => 'I',
            'Ö' | 'ö' => 'O',
            'Ü' | 'ü' => 'U',
            o => o.to_ascii_uppercase(),
        };
        let w = s.chars().count() as i32 * 6 * scale;
        let x0 = x - w / 2;
        for (k, ch) in s.chars().enumerate() {
            let ch = fold(ch);
            let Some(gi) = GLYPHS.find(ch) else { continue };
            let Some(g) = FONT.get(gi) else { continue };
            for (r, bits) in g.iter().enumerate() {
                for col in 0..5 {
                    if bits & (16 >> col) != 0 {
                        for sy in 0..scale {
                            for sx in 0..scale {
                                let px = x0 + (k as i32 * 6 + col) * scale + sx;
                                let py = y + r as i32 * scale + sy;
                                for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                                    self.put(px + dx, py + dy, [20, 20, 20], 0.5);
                                }
                                self.put(px, py, c, 1.0);
                            }
                        }
                    }
                }
            }
        }
    }
}

fn zone_rgb(z: Zone) -> [u8; 3] {
    match z {
        Zone::Sea => [52, 92, 128],
        Zone::Lake => [60, 104, 132],
        Zone::River => [64, 110, 140],
        Zone::Beach => [222, 204, 160],
        Zone::Urban(_) => [196, 188, 172],
        Zone::Wheat => [206, 186, 112],
        Zone::Sunflower => [214, 190, 60],
        Zone::Orchard => [120, 150, 80],
        Zone::Olive => [140, 150, 100],
        Zone::Vineyard => [150, 140, 90],
        Zone::Pasture => [140, 166, 96],
        Zone::PineForest => [56, 92, 58],
        Zone::Deciduous => [80, 116, 64],
        Zone::Scrub => [150, 146, 104],
        Zone::Rock => [150, 140, 130],
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seed = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(1u64);
    let t = std::time::Instant::now();
    let world = World::generate(seed);
    println!("generate: {:.0} ms {:?}", t.elapsed().as_secs_f32() * 1000.0, world.timings);
    println!(
        "roads: {} nodes, {} edges, {:.0} km; buildings {}; pois {}; structures {}",
        world.roads.nodes.len(),
        world.roads.edges.len(),
        world.roads.total_length() / 1000.0,
        world.buildings.len(),
        world.pois.len(),
        world.structures.len()
    );
    let mut per: std::collections::BTreeMap<String, (usize, f32)> = std::collections::BTreeMap::new();
    for e in &world.roads.edges {
        let v = per.entry(format!("{:?}", e.class)).or_insert((0, 0.0));
        v.0 += 1;
        v.1 += e.length / 1000.0;
    }
    println!("{per:?}");
    let (cx, cz, size) = match (args.get(2).and_then(|s| s.parse::<f32>().ok()), args.get(3).and_then(|s| s.parse::<f32>().ok()), args.get(4).and_then(|s| s.parse::<f32>().ok())) {
        (Some(a), Some(b), Some(c)) => (a, b, c),
        _ => (MAP * 0.5, MAP * 0.5, MAP),
    };
    let n = 1600usize;
    let mpp = size / n as f32;
    let org = vec2(cx - size * 0.5, cz - size * 0.5);
    let mut img = Img { w: n, h: n, px: vec![[0, 0, 0, 255]; n * n] };
    let threads = std::thread::available_parallelism().map_or(4, |x| x.get());
    let rows_per = n.div_ceil(threads);
    let wref = &world;
    std::thread::scope(|s| {
        for (k, chunk) in img.px.chunks_mut(rows_per * n).enumerate() {
            s.spawn(move || {
                for (i, px) in chunk.iter_mut().enumerate() {
                    let x = (i % n) as f32;
                    let y = (k * rows_per + i / n) as f32;
                    let p = org + vec2(x + 0.5, y + 0.5) * mpp;
                    let z = wref.zone_at(p.x, p.y);
                    let nrm = wref.normal_at(p.x, p.y);
                    let shade = (0.75 + 0.5 * (nrm.x * -0.5 + nrm.y * 0.6 + nrm.z * -0.5)).clamp(0.4, 1.25);
                    let c = zone_rgb(z);
                    let f = if matches!(z, Zone::Sea | Zone::Lake | Zone::River) { 1.0 } else { shade };
                    *px = [(f32::from(c[0]) * f).min(255.0) as u8, (f32::from(c[1]) * f).min(255.0) as u8, (f32::from(c[2]) * f).min(255.0) as u8, 255];
                }
            });
        }
    });
    let to_px = |p: Vec2| ((p.x - org.x) / mpp, (p.y - org.y) / mpp);
    let line = |img: &mut Img, a: Vec2, b: Vec2, w: f32, c: [u8; 3]| {
        let (ax, ay) = to_px(a);
        let (bx, by) = to_px(b);
        let steps = ((bx - ax).abs().max((by - ay).abs()) * 1.5).max(1.0) as i32;
        let r = (w / mpp * 0.5).max(0.5);
        for k in 0..=steps {
            let t = k as f32 / steps as f32;
            let (x, y) = (ax + (bx - ax) * t, ay + (by - ay) * t);
            let ri = r.ceil() as i32;
            for dy in -ri..=ri {
                for dx in -ri..=ri {
                    if ((dx * dx + dy * dy) as f32) <= r * r + 0.3 {
                        img.put(x as i32 + dx, y as i32 + dy, c, 1.0);
                    }
                }
            }
        }
    };
    for b in &world.buildings {
        let c = b.center();
        let col = match b.style {
            Style::Mosque | Style::Church => [230, 230, 240],
            Style::Factory | Style::Warehouse => [120, 110, 120],
            Style::Tower => [90, 110, 140],
            _ => [b.roof_rgb[0], b.roof_rgb[1], b.roof_rgb[2]],
        };
        let (x0, y0) = to_px(b.corners.iter().fold(c, |m, p| vec2(m.x.min(p.x), m.y.min(p.y))));
        let (x1, y1) = to_px(b.corners.iter().fold(c, |m, p| vec2(m.x.max(p.x), m.y.max(p.y))));
        for y in y0 as i32..=y1 as i32 {
            for x in x0 as i32..=x1 as i32 {
                let wp = org + vec2(x as f32 + 0.5, y as f32 + 0.5) * mpp;
                if manian::world::geo::point_in_poly(wp, &b.corners) || (x1 - x0) < 1.5 {
                    img.put(x, y, col, 1.0);
                }
            }
        }
    }
    let mut edges: Vec<&manian::world::roads::RoadEdge> = world.roads.edges.iter().collect();
    edges.sort_by_key(|e| std::cmp::Reverse(e.class as u8));
    for e in edges {
        let (w, c): (f32, [u8; 3]) = match e.class {
            RoadClass::Motorway => (26.0, [230, 150, 60]),
            RoadClass::Arterial => (22.0, [250, 220, 120]),
            RoadClass::Collector => (13.0, [250, 250, 240]),
            RoadClass::Country => (10.0, [240, 230, 200]),
            RoadClass::Local => (9.0, [236, 236, 236]),
            RoadClass::Lane => (6.0, [220, 210, 200]),
            RoadClass::Track => (4.0, [160, 130, 90]),
            RoadClass::Stairs => (4.0, [200, 120, 120]),
            RoadClass::Promenade => (6.0, [220, 200, 190]),
        };
        for wv in e.pts.windows(2) {
            if let [a, b] = wv {
                line(&mut img, a.xz(), b.xz(), w.max(mpp * if size < MAP { 1.0 } else { 1.6 }), c);
            }
        }
    }
    for r in &world.roads.rails {
        for wv in r.pts.windows(2) {
            if let [a, b] = wv {
                line(&mut img, a.xz(), b.xz(), 6.0f32.max(mpp * 1.2), [60, 40, 40]);
            }
        }
    }
    for p in &world.pois {
        let (x, y) = to_px(p.pos.xz());
        for dy in -2..=2 {
            for dx in -2..=2 {
                img.put(x as i32 + dx, y as i32 + dy, [200, 30, 40], 1.0);
            }
        }
    }
    let label_scale = if size < MAP * 0.5 { 2 } else { 1 };
    for pl in &world.places {
        let (x, y) = to_px(pl.center);
        let (sc, col) = match pl.kind {
            manian::world::PlaceKind::City => (label_scale + 1, [255, 255, 255]),
            manian::world::PlaceKind::District if size < MAP * 0.5 => (label_scale, [250, 240, 200]),
            manian::world::PlaceKind::District => continue,
            _ => (label_scale, [255, 250, 220]),
        };
        img.text(x as i32, y as i32, &pl.name, sc, col);
    }
    let bytes: Vec<u8> = img.px.iter().flatten().copied().collect();
    if let Some(png) = manian::png::encode_rgba(n as u32, n as u32, &bytes) {
        let name = if size < MAP { format!("target/mapview_{cx:.0}_{cz:.0}.png") } else { "target/mapview.png".to_string() };
        if std::fs::write(&name, png).is_ok() {
            println!("wrote {name}");
        }
    }
}
