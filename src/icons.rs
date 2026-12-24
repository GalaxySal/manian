//! Our own icons, cut like a linoleum print: solid shapes on a 24-unit grid with the light carved out of them.
//! `l` line, `p` polygon, `d` disc, `o` ring, `a` arc, `r` rectangle, `s` star; a capital carves instead of printing.
use crate::math::*;

pub mod icon {
    macro_rules! icons {
        ($($name:ident $art:literal)*) => {
            #[allow(clippy::upper_case_acronyms, non_camel_case_types)]
            #[repr(u32)]
            enum At { $($name),* }
            $(pub const $name: char = match char::from_u32(0xE000 + At::$name as u32) { Some(c) => c, None => ' ' };)*
            pub const ART: &[(char, &str)] = &[$(($name, $art)),*];
        };
    }
    icons! {
        PIN "d 12 9.5 7.2 p 5.8 13.2 18.2 13.2 12 22.5 D 12 9.5 2.8"
        CHAT "r 2 4 20 13 2 p 5.5 16 12 16 5.5 21.8 L 1.7 6 8.5 18 8.5 L 1.7 6 12.4 14 12.4"
        CALL "a 21 3 14.5 3.6 182 268 r 3 2 6.4 6.4 1.4 r 15.6 14.6 6.4 6.4 1.4"
        CAMERA "r 2 6 20 14 1.6 p 7.6 6.2 9.4 3.2 14.6 3.2 16.4 6.2 D 12 13 4.6 d 12 13 2.5"
        PHOTO "r 2 4 20 16 1.2 R 4 6 16 12 0 p 4 18.2 9 10.5 12.5 15 15 12.4 20 18.2 d 15.6 9.2 1.7"
        GEAR "l 3.6 12 1.8 12 22.2 l 3.6 1.8 12 22.2 12 l 3.6 4.8 4.8 19.2 19.2 l 3.6 19.2 4.8 4.8 19.2 d 12 12 7.4 D 12 12 3.2"
        CARD "r 2 5 20 14 1.8 R 2 8.2 20 2.8 0 R 5 14.4 5 1.7 0"
        CAR "p 1.5 16.6 1.5 12.2 5 11 8 6.4 16 6.4 19.2 11 22.5 12.4 22.5 16.6 D 6.8 16.8 3.6 D 17.2 16.8 3.6 d 6.8 16.8 2.6 d 17.2 16.8 2.6 P 7 11 8.9 8.1 11.3 8.1 11.3 11 P 12.8 11 12.8 8.1 15.2 8.1 17 11"
        SUN "d 12 12 4.8 l 2 12 1.4 12 4.8 l 2 12 19.2 12 22.6 l 2 1.4 12 4.8 12 l 2 19.2 12 22.6 12 l 2 4.5 4.5 6.9 6.9 l 2 17.1 17.1 19.5 19.5 l 2 19.5 4.5 17.1 6.9 l 2 6.9 17.1 4.5 19.5"
        CLOUD "d 7 14.4 4.8 d 13 10.8 5.8 d 18 15 4.2 r 7 13.4 11 5.8 0"
        MUSIC "d 6.6 18.2 3.1 d 16.8 16.2 3.1 l 2 8.7 18 8.7 5 l 2 18.9 16 18.9 3 l 3.6 8.7 6 18.9 4"
        PARCEL "r 3 8.4 18 12.8 .6 p 3 7.2 6 3 18 3 21 7.2 R 10.7 2 2.6 10.6 0"
        HOME "p 12 2.2 22.8 12.2 1.2 12.2 r 4.4 11 15.2 10.4 .4 R 9.9 14 4.2 7.6 0"
        BACK "l 2.5 21 12 4.6 12 l 2.5 11.4 4.6 4 12 11.4 19.4"
        NEXT "l 2.7 8.8 4.4 16.4 12 8.8 19.6"
        CLOSE "l 2.5 5 5 19 19 l 2.5 19 5 5 19"
        BIN "r 3.8 4.8 16.4 2.3 0 r 8.8 2.4 6.4 3 .5 p 5.4 8.6 18.6 8.6 17.3 21.8 6.7 21.8 L 1.5 9.9 11.2 10.3 19.2 L 1.5 14.1 11.2 13.7 19.2"
        HANG "a 12 21.4 10.4 3.8 -52 52 r 1.2 12 6.4 5.6 1.3 r 16.4 12 6.4 5.6 1.3"
        PERSON "d 12 7.4 4.8 p 3.2 21.4 4.4 16.6 8.4 13.6 15.6 13.6 19.6 16.6 20.8 21.4"
        STAR "s 12 12.8 10.8 4.6"
        HOLLOW "s 12 12.8 10.8 4.6 S 12 12.8 6.9 2.9"
        WRENCH "l 4.4 5.6 18.4 14 10 d 16.4 7.6 5.4 P 15 9 16.4 .5 23.5 .5 23.5 7.6 D 5.9 18.1 1.1"
        HEART "d 7.3 8.7 5.2 d 16.7 8.7 5.2 p 2.7 11.2 21.3 11.2 12 21.8 p 7 7 17 7 17 12 7 12 L 1.6 0 12.6 8.4 12.6 10.4 8.6 13.4 16 15 12.6 24 12.6"
        LOVE "d 7.3 8.7 5.2 d 16.7 8.7 5.2 p 2.7 11.2 21.3 11.2 12 21.8 p 7 7 17 7 17 12 7 12 D 7.6 8.9 3.1 D 16.4 8.9 3.1 P 4.9 10.4 19.1 10.4 12 18.6 P 7.4 9 16.6 9 16.6 11 7.4 11"
        LOVED "d 7.3 8.7 5.2 d 16.7 8.7 5.2 p 2.7 11.2 21.3 11.2 12 21.8 p 7 7 17 7 17 12 7 12"
        PAPER "r 3 3.6 18 16.8 .8 R 5.4 6.2 6 5 0 R 13.4 6.2 5.2 1.6 0 R 13.4 9.6 5.2 1.6 0 R 5.4 13.2 13.2 1.6 0 R 5.4 16.4 13.2 1.6 0"
        PLAY "p 6 3.2 21 12 6 20.8"
        PAUSE "r 5.4 3.6 4.6 16.8 0 r 14 3.6 4.6 16.8 0"
        MOON "d 11.4 12.4 9.4 D 16.2 8.6 8.2"
        BELL "d 12 10 5.8 p 6.2 10 17.8 10 17.8 13.6 19.6 17.2 4.4 17.2 6.2 13.6 r 3.2 16.4 17.6 2.2 .4 d 12 20.4 1.9 d 12 3.9 1.5"
        MUTE "d 12 10 5.8 p 6.2 10 17.8 10 17.8 13.6 19.6 17.2 4.4 17.2 6.2 13.6 r 3.2 16.4 17.6 2.2 .4 d 12 20.4 1.9 L 5 3 3 21 21 l 2 3 3 21 21"
        TAG "p 2.8 2.8 12 2.8 21.8 12.6 12.6 21.8 2.8 12 D 7.4 7.4 1.9"
        GO "p 12 1.8 20.6 21.6 12 17 3.4 21.6"
        FOLDER "p 2 4.6 9 4.6 11.2 7.2 22 7.2 22 20 2 20 R 2 9 20 1.4 0"
        GLOBE "d 12 12 10.2 L 1.4 12 1 12 23 L 1.4 1 12 23 12 A 3.2 12 13.4 1.4 40 140 A 20.8 12 13.4 1.4 220 320"
        MAIL "r 2 5 20 14.4 .8 L 1.8 1.4 5.8 12 13.8 22.6 5.8"
        CALC "r 4 2 16 20 1.2 R 6.4 4.4 11.2 4.2 0 D 8 12.2 1.3 D 12 12.2 1.3 D 16 12.2 1.3 D 8 15.6 1.3 D 12 15.6 1.3 D 16 15.6 1.3 D 8 19 1.3 D 12 19 1.3 D 16 19 1.3"
        GAME "r 2 6.6 20 11 5 d 5.6 16.4 3.6 d 18.4 16.4 3.6 L 1.9 4.8 11.6 9.8 11.6 L 1.9 7.3 9.1 7.3 14.1 D 15.4 13.2 1.3 D 18 10.5 1.3"
        PROMPT "r 2 4 20 16 1 L 1.9 5.6 8.2 9.2 11.8 5.6 15.4 L 1.9 11 16 17.4 16"
        SEARCH "o 9.8 9.8 6.6 2.7 l 3.4 14.8 14.8 21.2 21.2"
        WIFI "a 12 19.8 15.6 2.5 -44 44 a 12 19.8 10.4 2.5 -44 44 a 12 19.8 5.4 2.4 -44 44 d 12 19.4 1.9"
        VOLUME "p 1.8 8.8 6.2 8.8 12 3.6 12 20.4 6.2 15.2 1.8 15.2 a 10.6 12 5 2.1 48 132 a 10.6 12 9.6 2.1 48 132"
        LEAST "l 1.7 5 12 19 12"
        MOST "r 5 5 14 14 0 R 6.7 6.7 10.6 10.6 0"
        LESS "r 8.4 4.6 11 11 0 R 10 6.2 7.8 7.8 0 R 4.6 8.4 11 11 0 r 4.6 8.4 11 11 0 R 6.2 10 7.8 7.8 0"
        CROSS "l 1.7 6 6 18 18 l 1.7 18 6 6 18"
        POWER "a 12 13 8 2.7 36 324 l 2.7 12 1.8 12 11.4"
        LOCK "r 4.2 10.4 15.6 11.4 .8 a 12 8 4.6 2.4 -90 90 l 2.4 7.4 7.8 7.4 11 l 2.4 16.6 7.8 16.6 11 D 12 15 1.7 L 1.5 12 15 12 18.8"
        BULB "d 12 9 7 p 7.6 13.4 16.4 13.4 15.2 17.2 8.8 17.2 r 8.8 18.2 6.4 1.6 0 r 10 20.6 4 1.6 0 A 12 9 4.4 1.4 -80 0"
        KEYS "r 1.4 5.6 21.2 13 1.2 R 4 8 2 2 0 R 7.5 8 2 2 0 R 11 8 2 2 0 R 14.5 8 2 2 0 R 18 8 2 2 0 R 4 11.2 2 2 0 R 7.5 11.2 2 2 0 R 11 11.2 2 2 0 R 14.5 11.2 2 2 0 R 18 11.2 2 2 0 R 7 14.4 10 2 0"
        MOUSE "r 5.8 2.2 12.4 19.6 6.2 L 1.5 5.8 10.6 18.2 10.6 L 2.4 12 5 12 8"
        HEADSET "a 12 12.6 8.8 2.5 -92 92 r 2 12.2 4.8 8.4 1.4 r 17.2 12.2 4.8 8.4 1.4"
        SPEAKER "r 5.8 2 12.4 20 1.2 D 12 15 4 d 12 15 1.8 D 12 6.6 1.8"
        AGAIN "a 12 12.4 8 2.6 14 306 p 9 10 2.6 4.6 9.8 2.6"
        NOTE "p 4 2.6 20 2.6 20 14.2 13.2 21.4 4 21.4 P 13 22 13 14 20.6 14 p 14.6 15.6 18.8 15.6 14.6 20 L 1.6 7 7.4 17 7.4 L 1.6 7 11.2 13.6 11.2"
        LAPTOP "r 3.8 3.8 16.4 11.8 .8 R 5.8 5.8 12.4 7.8 0 p .8 17 23.2 17 21 20.2 3 20.2"
        MINE "l 2.4 6 2.6 6 22 p 7.6 3 21 8.4 7.6 13.8"
        PLUS "l 2.6 12 4 12 20 l 2.6 4 12 20 12"
        CHART "r 2.8 12.4 4.8 8.8 0 r 9.6 3.6 4.8 17.6 0 r 16.4 8.2 4.8 13 0"
        COLOUR "d 12 12 10.2 D 17.4 17.6 3.8 D 6.6 11.4 1.8 D 10.4 6.4 1.8 D 16.4 7.8 1.8 D 8.6 16.6 1.8"
        UP "l 2.5 12 21 12 4.6 l 2.5 4.6 11.4 12 4 19.4 11.4"
        CART "l 2.2 1 3.6 4.4 3.6 7.6 15.6 19.6 15.6 p 5.4 6 22.4 6 19.8 13.4 7.2 13.4 d 9.2 19.6 2.1 d 17.8 19.6 2.1"
        SCISSORS "o 6.4 18 2.8 2.1 o 17.6 18 2.8 2.1 l 2.2 8 15.8 17 2.2 l 2.2 16 15.8 7 2.2"
        PANEL "r 2.4 4 19.2 16 .8 R 9.4 5.9 10.3 12.2 0"
        PAIR "r 2.4 4 19.2 16 .8 R 4.3 5.9 6.7 12.2 0 R 13 5.9 6.7 12.2 0"
        WIDE "l 2.3 6 18 18 6 p 12.6 3 21 3 21 11.4 p 3 12.6 3 21 11.4 21"
        WEIGHT "r 5 4.6 4 14.8 .8 r 15 4.6 4 14.8 .8 r 1.6 7.6 2.8 8.8 .6 r 19.6 7.6 2.8 8.8 .6 l 2.8 8 12 16 12"
        WHEEL "o 12 12 9.2 2.6 d 12 12 3 l 2.6 3.4 11 20.6 11 l 2.8 12 12 12 20.6"
        LORRY "r 1.2 5 13 11.6 .5 p 15 8 19.4 8 22.8 12 22.8 16.6 15 16.6 D 6 17.4 3.4 D 18.4 17.4 3.4 d 6 17.4 2.4 d 18.4 17.4 2.4 P 16.6 9.6 18.7 9.6 20.6 12 16.6 12"
        TARGET "o 12 12 9.4 2.2 o 12 12 5 2 d 12 12 1.9"
        FIST "r 4 6 15 10.5 2.4 r 5.4 3.4 3.6 6 1.6 r 9 2.8 3.6 6 1.6 r 12.6 3.2 3.6 6 1.6 r 8 15 10 6.4 .6 L 1.3 9 4.4 9 10 L 1.3 12.6 4.4 12.6 10 L 1.4 6.4 11.6 15 11.6 L 1.4 7 17.4 19 17.4"
        CLIMB "r 2.6 16.4 4.6 5 0 r 9.7 11.6 4.6 9.8 0 r 16.8 6.6 4.6 14.8 0 l 2.2 3 11 9.6 4.4 p 7.6 2.4 12.4 2 11.2 6.8"
    }
}

/// Signed distance to a polygon: negative inside.
fn polygon(p: V2, c: &[V2]) -> f32 {
    let (mut d, mut inside) = (f32::MAX, false);
    let mut b = c.last().copied().unwrap_or_default();
    for &a in c {
        d = d.min(line(p, a, b));
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        b = a;
    }
    if inside { -d } else { d }
}
fn line(p: V2, a: V2, b: V2) -> f32 {
    let (e, w) = (b - a, p - a);
    (w - e * (w.dot(e) / e.dot(e).max(1e-6)).clamp(0.0, 1.0)).len()
}
/// A stroke with its ends cut off square.
fn stroke(p: V2, a: V2, b: V2, w: f32) -> f32 {
    let e = b - a;
    let (long, along) = (e.len(), e.norm());
    let q = p - (a + b) * 0.5;
    let d = v2(q.dot(along).abs() - long * 0.5, q.dot(v2(-along.y, along.x)).abs() - w * 0.5);
    v2(d.x.max(0.0), d.y.max(0.0)).len() + d.x.max(d.y).min(0.0)
}
fn distance(kind: u8, n: &[f32], p: V2) -> f32 {
    let c = v2(n.at(0), n.at(1));
    let points = |n: &[f32]| n.chunks(2).map(|q| v2(q.at(0), q.at(1))).collect::<Vec<_>>();
    match kind {
        b'd' => (p - c).len() - n.at(2),
        b'o' => ((p - c).len() - n.at(2)).abs() - n.at(3) * 0.5,
        b'r' => {
            let (half, r) = (v2(n.at(2), n.at(3)) * 0.5, n.at(4));
            let q = p - c - half;
            let d = v2(q.x.abs() - half.x + r, q.y.abs() - half.y + r);
            v2(d.x.max(0.0), d.y.max(0.0)).len() + d.x.max(d.y).min(0.0) - r
        }
        b'a' => {
            let (r, w, from, to) = (n.at(2), n.at(3), n.at(4).to_radians(), n.at(5).to_radians());
            let q = p - c;
            let (mid, half) = ((from + to) * 0.5, (to - from) * 0.5);
            let off = (q.x.atan2(-q.y) - mid + std::f32::consts::PI).rem_euclid(TAU) - std::f32::consts::PI;
            ((q.len() - r).abs() - w * 0.5).max((off.abs() - half) * q.len())
        }
        b's' => {
            let tips: Vec<V2> = (0..10).map(|i| (i as f32 * TAU * 0.1).sin_cos()).zip([n.at(2), n.at(3)].into_iter().cycle()).map(|((s, k), r)| c + v2(s, -k) * r).collect();
            polygon(p, &tips)
        }
        b'l' => {
            let q = points(n.get(1..).unwrap_or_default());
            let ends = q.len().saturating_sub(1);
            let joints = q.iter().take(ends).skip(1).map(|j| (p - *j).len() - n.at(0) * 0.5);
            q.windows(2).map(|s| stroke(p, s.at(0), s.at(1), n.at(0))).chain(joints).fold(f32::MAX, f32::min)
        }
        _ => polygon(p, &points(n)),
    }
}
/// Prints an icon `size` pixels square, one byte of coverage a pixel.
pub fn print(art: &str, size: u32) -> Vec<u8> {
    let mut cuts: Vec<(u8, Vec<f32>)> = Vec::new();
    for word in art.split_whitespace() {
        match (word.parse(), cuts.last_mut()) {
            (Ok(v), Some(c)) => c.1.push(v),
            _ => cuts.extend(word.bytes().next().map(|k| (k, Vec::new()))),
        }
    }
    let k = size as f32 / 24.0;
    let dot = |i: u32| {
        let p = v2((i % size) as f32 + 0.5, (i / size) as f32 + 0.5) * (1.0 / k);
        let ink = cuts.iter().fold(0.0f32, |ink, (kind, n)| {
            let cover = (0.5 - distance(kind.to_ascii_lowercase(), n, p) * k).clamp(0.0, 1.0);
            if kind.is_ascii_uppercase() { ink.min(1.0 - cover) } else { ink.max(cover) }
        });
        (ink * 255.0) as u8
    };
    (0..size * size).map(dot).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_icon_prints_and_stays_on_its_sheet() {
        for (c, art) in icon::ART {
            let ink = print(art, 48);
            let share = ink.iter().filter(|v| **v > 127).count() as f32 / ink.len() as f32;
            assert!((0.02..0.85).contains(&share), "{:x} covers {share}", *c as u32);
        }
        let mut all: Vec<_> = icon::ART.iter().map(|a| a.1).collect();
        all.sort_unstable();
        assert!(all.windows(2).all(|w| w.first() != w.last()));
    }
}
