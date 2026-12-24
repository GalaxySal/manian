//! The light behind the monitor when it follows the picture: colours read back from what was just drawn.
use crate::desk::{Desk, H, W};
use crate::ffi::Vertex;
use crate::game::Game;
use crate::math::*;
use crate::photo::Album;
use crate::rig::{CELLS, WATCH};
use crate::ui::Ui;

const POINTS: usize = 16;
const PACE: f32 = 0.12;

/// Where on the desktop the `k`-th point of the ring looks.
fn spot(k: usize) -> V2 {
    let (s, c) = (k as f32 / POINTS as f32 * TAU).sin_cos();
    v2(W * (0.5 + c * 0.42), H * (0.5 - s * 0.4))
}
fn rgb(c: [u8; 4]) -> V3 {
    v3(f32::from(c[0]), f32::from(c[1]), f32::from(c[2])) * (1.0 / 255.0)
}
/// Lays every plain shape over `under`, as the screen itself does. Letters and pictures are left out.
fn seen(verts: &[Vertex], p: V2, under: V3) -> V3 {
    let mut out = under;
    for q in verts.as_chunks::<4>().0 {
        if q.iter().any(|v| v.uv != q[0].uv) {
            continue;
        }
        let at = q.each_ref().map(|v| v2(v.pos[0], v.pos[1]));
        for [a, b, c] in [[0usize, 1, 2], [0, 2, 3]] {
            let (pa, pb, pc) = (at.at(a), at.at(b), at.at(c));
            let area = (pb - pa).perp().dot(pc - pa);
            if area.abs() < 0.01 {
                continue;
            }
            let (u, v) = ((p - pa).perp().dot(pc - pa) / area, (pb - pa).perp().dot(p - pa) / area);
            if u < 0.0 || v < 0.0 || u + v > 1.0 {
                continue;
            }
            let w = [1.0 - u - v, u, v];
            let cols = [a, b, c].map(|i| q.get(i).map_or([0; 4], |x| x.col));
            let mix = cols.iter().zip(w).fold(V3::default(), |s, (c, w)| s + rgb(*c) * w);
            let veil: f32 = cols.iter().zip(w).map(|(c, w)| f32::from(c[3]) / 255.0 * w).sum();
            out = out.lerp(mix, veil.clamp(0.0, 1.0));
            break;
        }
    }
    out
}

impl Desk {
    /// Looks at the picture drawn since vertex `from` and remembers its colours round the edge.
    pub fn watch(&mut self, u: &Ui, from: usize, g: &Game, album: &Album) {
        if g.rig.ring != WATCH || !g.rig.tower || (self.time - self.watched).abs() < PACE {
            return;
        }
        self.watched = self.time;
        let racing = self.racing(g).then(|| self.race.sky());
        let photo = album.find(&g.rig.photo);
        let verts = u.batch.verts.get(from..).unwrap_or_default();
        self.halo = std::array::from_fn(|k| {
            let p = spot(k);
            if let Some([high, mid, low]) = racing {
                let y = p.y / H;
                return if y < 0.5 { high.lerp(mid, y * 2.0) } else { mid.lerp(low, y * 2.0 - 1.0) };
            }
            let under = photo.map_or(V3::default(), |s| s.colour(p.x / W, p.y / H));
            seen(verts, (p + u.origin) * u.k, under)
        });
    }
    /// Lets the light move over to the colours last seen.
    pub fn follow_picture(&self, g: &mut Game, dt: f32) {
        let step = CELLS[0] / POINTS;
        for (i, c) in g.rig.aura.iter_mut().enumerate() {
            let (a, b) = (self.halo.at(i / step), self.halo.at((i / step + 1) % POINTS));
            let to = if g.rig.tower { a.lerp(b, (i % step) as f32 / step as f32) } else { V3::default() };
            *c = c.lerp(to, 1.0 - (-dt * 7.0).exp());
        }
    }
}
pub type Halo = [V3; POINTS];

#[cfg(test)]
mod tests {
    use super::*;

    fn slab(x: [f32; 2], col: [u8; 4], uv: f32) -> Vec<Vertex> {
        [[x[0], 0.0], [x[1], 0.0], [x[1], 100.0], [x[0], 100.0]].into_iter().enumerate().map(|(i, p)| Vertex { pos: [p[0], p[1], 0.0], nrm: [0; 4], uv: [uv * i as f32, 0.0], col }).collect()
    }
    #[test]
    fn the_light_sees_what_lies_on_top() {
        let mut v = slab([0.0, 100.0], [255, 0, 0, 255], 0.0);
        v.extend(slab([50.0, 100.0], [0, 0, 255, 255], 0.0));
        v.extend(slab([0.0, 100.0], [255; 4], 1.0));
        assert!((seen(&v, v2(20.0, 40.0), V3::default()) - v3(1.0, 0.0, 0.0)).len() < 0.01);
        assert!((seen(&v, v2(80.0, 70.0), V3::default()) - v3(0.0, 0.0, 1.0)).len() < 0.01);
        assert!((seen(&v, v2(180.0, 70.0), v3(0.0, 1.0, 0.0)) - v3(0.0, 1.0, 0.0)).len() < 0.01);
    }
}
