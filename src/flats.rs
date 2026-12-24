//! Flats of the blocks: how a floor is shared out, and the doors on its hall.
use crate::city::{Building, Use};
use crate::math::*;
use crate::stairs::{Span, Well};

/// One flat on a floor, between two walls that never cross a window.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Unit {
    pub x0: f32,
    pub x1: f32,
    pub first: u32,
    pub bays: u32,
    /// Middle of its door on the hall.
    pub door: f32,
    /// Number on the door, counted through the block.
    pub no: u32,
}
/// How a floor is to be fitted out.
#[derive(Clone, Copy, Default)]
pub struct Setup {
    /// Selim's games room and wedding picture.
    pub den: bool,
    /// The floor that is one home, as Selim's family has it.
    pub whole: Option<u32>,
    /// The flat whose door stands open to him; all others stay shut.
    pub unit: Option<usize>,
    /// What the residents agreed to paint the hall.
    pub paint: Option<[u8; 4]>,
    /// Chance and taste of whoever lives there.
    pub taste: u32,
}
impl Setup {
    /// Whether a floor has bells and locked doors.
    pub fn shared(&self, b: &Building, floor: u32) -> bool {
        block(b) && floor > 0 && self.whole != Some(floor)
    }
}
/// Blocks have several flats to a floor; houses are one home.
pub fn block(b: &Building) -> bool {
    b.usage == Use::Home && b.floors > 2
}
fn shares(b: &Building, floor: u32, keep: u32) -> &'static [u32] {
    let k = hash(b.id ^ floor.wrapping_mul(0x5d)) as usize;
    let of: &[&[u32]] = match keep {
        0..=2 => return &[],
        3 => &[&[2, 1]],
        4 => &[&[2, 2], &[2, 1, 1], &[3, 1]],
        6 => &[&[2, 2, 2], &[3, 3], &[2, 1, 3], &[2, 1, 1, 2]],
        7.. => &[&[3, 2, 2], &[2, 2, 1, 2], &[2, 3, 2]],
        _ => &[&[2, 3], &[3, 2], &[2, 2, 1], &[2, 1, 2], &[2, 1, 1, 1]],
    };
    // A bay on its own has to be wide enough for a studio.
    let roomy = b.width() / b.bays() as f32 > 2.85;
    let fit: Vec<&[u32]> = of.iter().copied().filter(|p| roomy || !p.contains(&1)).collect();
    fit.get(k % fit.len().max(1)).copied().unwrap_or_default()
}
/// Lasting name of a flat, for saves and for what stands in it.
pub fn id(b: &Building, no: u32) -> u32 {
    hash(b.id ^ no.wrapping_mul(0x9e37_79b9)) | 1
}
/// The flats of a floor from the stairs onwards; `whole` is the floor that is one home.
pub fn units(b: &Building, floor: u32, whole: Option<u32>) -> Vec<Unit> {
    if !block(b) || floor == 0 {
        return Vec::new();
    }
    let s = Span::of(b, floor);
    let well = Well::of(b, s);
    let bw = b.width() / b.bays() as f32;
    let count = |f: u32| if whole == Some(f) { 1 } else { shares(b, f, s.keep).len().max(1) as u32 };
    let mut no = (1..floor).map(count).sum::<u32>();
    let parts = shares(b, floor, s.keep);
    if count(floor) == 1 {
        return vec![Unit { x0: s.x0, x1: s.x1, first: s.first, bays: s.keep, door: well.gap, no: no + 1 }];
    }
    let mut bay = s.first;
    parts
        .iter()
        .enumerate()
        .map(|(k, n)| {
            let (a, c) = (bay as f32 * bw, (bay + n) as f32 * bw);
            let (x0, x1) = (a.max(s.x0), c.min(s.x1));
            let first = bay;
            bay += n;
            no += 1;
            let side = (bw - 0.7).min(2.4);
            let door = match (*n, k) {
                (1, _) => x0 + 0.68,
                (3, _) => (x0 + x1) * 0.5,
                (_, 0) => x1 - side,
                _ => x0 + side,
            };
            Unit { x0, x1, first, bays: *n, door: door.max(well.foot + 0.55), no }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flats_fill_their_floor() {
        let w = crate::world::World::generate();
        let (mut seen, mut split) = (0, [0; 5]);
        let mut narrow = [99.0f32; 8];
        for b in (0..512).step_by(3).flat_map(|i| (0..512).step_by(5).map(move |j| (i, j))).flat_map(|c| crate::city::buildings(&w, c)).filter(block) {
            for f in 1..b.floors {
                let u = units(&b, f, Some(1));
                let s = Span::of(&b, f);
                assert!(u.windows(2).all(|p| (p.at(0).x1 - p.at(1).x0).abs() < 1e-3 && p.at(0).no + 1 == p.at(1).no));
                assert!((u.at(0).x0 - s.x0).abs() < 1e-3 && (u.at(u.len() - 1).x1 - s.x1).abs() < 1e-3);
                for q in &u {
                    let n = (q.x1 - q.x0).min(narrow.at(q.bays as usize));
                    put(&mut narrow, q.bays as usize, n);
                    assert!(q.door - 0.5 > q.x0 && q.door + 0.5 < q.x1 && q.door > Well::of(&b, s).foot + 0.5, "{q:?} foot {}", Well::of(&b, s).foot);
                }
                let n = split.at(u.len()) + 1;
                put(&mut split, u.len(), n);
            }
            seen += 1;
        }
        println!("seen {seen} blocks, floors by flats {split:?} narrowest {narrow:.2?}");
        let home = w.node(crate::world::ni(crate::game::HOME.0, crate::game::HOME.1));
        let (i, j) = crate::world::World::cell_of(home);
        let near = (-6..=6).flat_map(|x| (-6..=6).map(move |y| (i + x, j + y))).flat_map(|c| crate::city::buildings(&w, c)).filter(block);
        let mut all: Vec<Building> = near.collect();
        all.sort_by(|a, b| (a.door_pos().xz() - home).len().total_cmp(&(b.door_pos().xz() - home).len()));
        for b in all.iter().take(3) {
            let s = Span::of(b, 1);
            println!(
                "home seen {} {:.0} m floors {} bays {} keep {} depth {:.1} span {:.1} {:.1} d {:.1}",
                b.id,
                (b.door_pos().xz() - home).len(),
                b.floors,
                b.bays(),
                s.keep,
                b.depth(),
                s.x0,
                s.x1,
                s.d
            );
            for f in 1..b.floors {
                println!("  seen {f}: {:.1?}", units(b, f, Some(1)).iter().map(|u| (u.no, u.bays, u.x0, u.x1, u.door)).collect::<Vec<_>>());
            }
        }
        assert!(seen > 100);
    }
}
