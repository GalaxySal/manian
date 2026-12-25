//! Standing in front of a mirror: the barber's chair, the tailor's fitting and the wardrobe at home.
use crate::agents::Mind;
use crate::audio::{self, Snd};
use crate::bikes::Saddle;
use crate::city::Use;
use crate::config::{self, Act, Input, Settings};
use crate::game::{Buy, Game, building_name_of};
use crate::hair::{CUTS, DYES, Groom, TRIMS};
use crate::math::*;
use crate::ui::{Font, INK, MOSS, OXIDE, PAPER, Ui, fade, tr, upper};
use crate::wear::{Closet, GOODS, SLOTS, Slot};

const EXTENSION: i64 = 450;
/// Seconds under the scissors.
const WORK: f32 = 2.6;
const ROWS: usize = 13;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Chair,
    Tailor,
    Closet,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Pick {
    Cut(usize),
    Trim(usize),
    Dye(usize),
    Good(usize),
    Bare(Slot),
}
struct Row {
    pick: Pick,
    name: [&'static str; 2],
    price: i64,
    /// Worn or done already, owned, or why it cannot be had.
    have: bool,
    owned: bool,
    why: Option<[&'static str; 2]>,
    chip: Option<u32>,
}
pub struct Mirror {
    pub place: Place,
    tab: usize,
    row: usize,
    turn: V2,
    ease: f32,
    /// Where the person is, and which way they look.
    pub at: V3,
    pub yaw: f32,
    from: (V3, V2),
    job: Option<(f32, Pick, i64)>,
    snip: f32,
    /// What the row under the cursor would look like.
    pub groom: Groom,
    pub closet: Closet,
}
impl Mirror {
    pub fn seated(&self) -> bool {
        self.place == Place::Chair
    }
    fn tabs(&self) -> Vec<[&'static str; 2]> {
        if self.seated() { vec![["Saç", "Hair"], ["Sakal", "Beard"], ["Boya", "Colour"]] } else { SLOTS.iter().map(|s| s.1).collect() }
    }
}

impl Game {
    pub fn look_groom(&self) -> Groom {
        self.mirror.as_ref().map_or(self.me.groom, |m| m.groom)
    }
    pub fn look_closet(&self) -> &Closet {
        self.mirror.as_ref().map_or(&self.me.closet, |m| &m.closet)
    }
    pub fn face_mirror(&mut self, place: Place, at: V3, yaw: f32) {
        // The tailor's racks would hide the view, so people step out onto the floor.
        let stand = match &self.room {
            Some(r) if place != Place::Chair => r.open(self.me.pos + heading(yaw) * 0.5),
            _ => self.me.pos,
        };
        self.mirror = Some(Mirror {
            place,
            tab: 0,
            row: 0,
            turn: V2::default(),
            ease: 0.0,
            at: if place == Place::Chair { at } else { stand },
            yaw,
            from: (self.me.pos, self.me.look),
            job: None,
            snip: 0.0,
            groom: self.me.groom,
            closet: self.me.closet.clone(),
        });
        self.me.pos = stand;
        self.me.vel = V3::default();
        self.me.weapon = 0;
        self.me.anim.aim = 0.0;
        if place == Place::Chair {
            // Forearms on the rests, feet on the step.
            let hand = |x: f32| v3(x * 0.3, 0.15, -0.28);
            self.me.anim.saddle = Some(Saddle { bend: -0.12, hands: [hand(-1.0), hand(1.0)], feet: [v3(-0.11, -0.36, -0.5), v3(0.11, -0.36, -0.5)], toes: [0.1; 2] });
            self.me.anim.sit = 1.0;
            let side = Xf::yaw(yaw, at).point(v3(0.52, 0.0, 0.2));
            let floor = self.me.pos.y;
            if let Some(k) = self.people.iter_mut().find(|p| p.mind == Mind::Keeper && p.inside) {
                k.pos = side.xz().at(floor);
                k.yaw = yaw_of((at - side).xz().at(0.0));
            }
        }
        audio::ui(Snd::Click);
        self.show_row();
    }
    fn rows(&self) -> Vec<Row> {
        let Some(m) = &self.mirror else { return Vec::new() };
        let g = self.me.groom;
        let short = ["daha uzaması gerek", "needs to grow first"];
        if m.seated() {
            return match m.tab {
                0 => CUTS
                    .iter()
                    .enumerate()
                    .map(|(k, c)| {
                        let (to, short) = g.cut(k);
                        Row {
                            pick: Pick::Cut(k),
                            name: c.name,
                            price: c.price + if short { EXTENSION } else { 0 },
                            have: !to.differs(&g),
                            owned: false,
                            why: short.then_some(["kaynak saç", "extensions"]),
                            chip: None,
                        }
                    })
                    .collect(),
                1 => TRIMS
                    .iter()
                    .enumerate()
                    .map(|(k, t)| {
                        let (to, less) = g.trim(k);
                        Row { pick: Pick::Trim(k), name: t.name, price: t.price, have: !less && !to.differs(&g), owned: false, why: less.then_some(short), chip: None }
                    })
                    .collect(),
                _ => DYES.iter().enumerate().map(|(k, d)| Row { pick: Pick::Dye(k), name: d.name, price: d.price, have: g.dye == k, owned: false, why: None, chip: Some(d.color) }).collect(),
            };
        }
        let Some((slot, _)) = SLOTS.get(m.tab) else { return Vec::new() };
        let on = self.me.closet.on.at(*slot as usize);
        let none = Closet::bare(*slot).then(|| Row { pick: Pick::Bare(*slot), name: ["Takma", "None"], price: 0, have: on.is_none(), owned: true, why: None, chip: None });
        let goods = Closet::of(*slot).filter(|k| m.place == Place::Tailor || self.me.closet.owned.at(*k)).filter_map(|k| {
            let g = GOODS.get(k)?;
            let owned = self.me.closet.owned.at(k);
            Some(Row { pick: Pick::Good(k), name: g.name, price: if owned { 0 } else { g.price }, have: on == Some(k), owned, why: None, chip: Some(g.color) })
        });
        none.into_iter().chain(goods).collect()
    }
    fn picked(&self, p: Pick) -> (Groom, Closet) {
        let (mut g, mut c) = (self.me.groom, self.me.closet.clone());
        match p {
            Pick::Cut(k) => g = g.cut(k).0,
            Pick::Trim(k) => g = g.trim(k).0,
            Pick::Dye(k) => g.dye = k,
            Pick::Good(k) => c.put_on(k),
            Pick::Bare(s) => put(&mut c.on, s as usize, None),
        }
        (g, c)
    }
    fn show_row(&mut self) {
        let rows = self.rows();
        let look = self.mirror.as_ref().and_then(|m| rows.get(m.row)).map(|r| self.picked(r.pick));
        if let (Some(m), Some((g, c))) = (&mut self.mirror, look) {
            (m.groom, m.closet) = (g, c);
        }
    }
    /// Runs the fitting; the rest of the body stands still.
    pub fn fitting(&mut self, input: &Input, set: &Settings, dt: f32) {
        let rows = self.rows();
        let Some(m) = &mut self.mirror else { return };
        m.ease = (m.ease + dt * 2.6).min(1.0);
        m.turn.x = (m.turn.x + input.mouse.x * 0.004 * set.mouse).clamp(-3.0, 3.0);
        m.turn.y = (m.turn.y + input.mouse.y * 0.002 * set.mouse).clamp(-0.25, 0.5);
        let (at, seated) = (m.at, m.seated());
        self.me.anim.step(V2::default(), dt);
        self.me.anim.look = 0.0;
        self.me.anim.pitch = 0.0;
        if let Some((left, pick, price)) = m.job {
            let next = left - dt;
            m.job = (next > 0.0).then_some((next, pick, price));
            m.snip -= dt;
            let tick = m.snip <= 0.0;
            let machine = matches!(pick, Pick::Trim(_)) || matches!(pick, Pick::Cut(0..=2));
            if tick {
                m.snip = if machine { 1.25 } else { 0.24 + 0.3 * self.rng.f() };
            }
            let head = at + UP * 0.72;
            if tick {
                audio::vary(if machine { Snd::Clipper } else { Snd::Snip }, head, 0.7, 0.94 + 0.12 * self.rng.f());
            }
            if !matches!(pick, Pick::Dye(_)) && self.rng.chance(dt * 26.0) {
                let c = self.me.groom.color();
                let col = [(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0, 0.95];
                self.clipping(head, col);
            }
            // Halfway through the new shape shows.
            if left > WORK * 0.45 && next <= WORK * 0.45 {
                let (g, c) = self.picked(pick);
                (self.me.groom, self.me.closet) = (g, c);
            }
            if next <= 0.0 {
                self.me.money -= price;
                self.hour += 0.35;
                audio::ui(Snd::Cash);
                self.disguise();
            }
            self.show_row();
            return;
        }
        let n = rows.len().max(1);
        let tabs = m.tabs().len();
        let (up, down) =
            (input.pressed(set, Act::Forward) || input.key(0x26) || input.pad_key(1) || input.wheel > 0, input.pressed(set, Act::Back) || input.key(0x28) || input.pad_key(2) || input.wheel < 0);
        let (left, right) = (input.pressed(set, Act::Left) || input.key(0x25) || input.pad_key(4), input.pressed(set, Act::Right) || input.key(0x27) || input.pad_key(8));
        if left || right {
            m.tab = (m.tab + if left { tabs - 1 } else { 1 }) % tabs;
            m.row = 0;
        }
        if up || down {
            m.row = (m.row + if up { n - 1 } else { 1 }) % n;
        }
        if left || right || up || down {
            audio::ui(Snd::Tick);
            self.show_row();
            return;
        }
        if input.pressed(set, Act::Enter) || input.pressed(set, Act::Aim) || input.key(0x1B) || input.key(0x08) {
            self.leave_mirror();
            return;
        }
        if !(input.pressed(set, Act::Use) || input.key(0x0D) || input.pressed(set, Act::Fire)) {
            return;
        }
        let Some(r) = rows.get(m.row) else { return };
        if r.have {
            return;
        }
        if let (Some(w), Pick::Trim(_)) = (r.why, r.pick) {
            self.note(format!("{}: {}.", tr("Sakalın kısa", "Your beard is short"), tr(w[0], w[1])));
            return;
        }
        if self.me.money < r.price {
            self.note(tr("Paran yetmiyor.", "Not enough money."));
            return;
        }
        if seated {
            m.job = Some((WORK, r.pick, r.price));
            m.snip = 0.0;
            return;
        }
        let top = matches!(r.pick, Pick::Good(k) if GOODS.get(k).is_some_and(|g| g.slot == Slot::Top));
        let (_, c) = self.picked(r.pick);
        self.me.closet = c;
        if let Pick::Good(k) = r.pick {
            put(&mut self.me.closet.owned, k, true);
        }
        self.me.money -= r.price;
        audio::ui(if r.price > 0 { Snd::Cash } else { Snd::Stroke });
        if top {
            self.disguise();
        }
        self.show_row();
    }
    fn leave_mirror(&mut self) {
        if let Some(m) = self.mirror.take() {
            (self.me.pos, self.me.look) = m.from;
            self.me.anim.saddle = None;
            self.me.anim.sit = 0.0;
            self.me.yaw = self.me.look.x;
            audio::ui(Snd::Click);
        }
    }
    /// A new look shakes off a police search as long as nobody watched the change.
    fn disguise(&mut self) {
        if (1..=3).contains(&self.wanted) && self.unseen > 3.0 {
            self.clear_wanted(true);
            self.note(tr("Eşkâlin artık tutmuyor.", "You no longer fit the description."));
        }
    }
    /// Moves the eye in front of the person, leaving room for the list.
    pub fn reflect(&mut self) {
        let Some(m) = &self.mirror else { return };
        let head = matches!(SLOTS.get(m.tab), Some((Slot::Hat | Slot::Eyes, _))) && !m.seated();
        let (mid, dist, fov): (V3, f32, f32) = if m.seated() {
            (m.at + UP * 0.81, 0.74, 0.72)
        } else if head {
            (m.at + UP * 1.76, 0.78, 0.72)
        } else {
            (m.at + UP * 0.98, 2.42, 0.86)
        };
        let yaw = m.yaw + PI + m.turn.x;
        let mut c = Xf::from_yp(yaw, -m.turn.y - 0.04, mid);
        let dist = self.room.as_ref().map_or(dist, |r| (1..=12).map(|k| dist * k as f32 / 12.0).take_while(|d| r.within(mid + c.z * *d, 0.1)).last().unwrap_or(0.4));
        // The figure stands in the left third.
        c.t = mid + c.z * dist + c.x * (dist * (fov * 0.5).tan() * 0.46);
        let k = smooth(0.0, 1.0, m.ease);
        let z = self.cam.z.lerp(c.z, k).norm();
        let x = UP.cross(z).norm();
        self.cam = Xf { x, y: z.cross(x), z, t: self.cam.t.lerp(c.t, k) };
        self.fov = lerp(self.fov, fov, k);
    }
}

pub fn draw(u: &mut Ui, g: &Game, set: &Settings) {
    let Some(m) = &g.mirror else { return };
    let (w, bw, row) = (u.w, 430.0, 36.0);
    let (x, y) = (w - 28.0 - bw + (1.0 - m.ease) * 90.0, 84.0);
    let rows = g.rows();
    let first = (m.row + 1).saturating_sub(ROWS).min(rows.len().saturating_sub(ROWS));
    let shown = rows.len().min(ROWS);
    let tall = 166.0 + shown as f32 * row + 74.0;
    u.rect(x, y, bw, tall, PAPER);
    u.rect(x, y, bw, 5.0, OXIDE);
    let title = match m.place {
        Place::Chair => building_name_of(Use::Barber),
        Place::Tailor => building_name_of(Use::Clothes),
        Place::Closet => tr("Dolap", "Wardrobe"),
    };
    u.text(Font::Name, x + 22.0, y + 18.0, title, INK);
    let purse = format!("₺{}", g.me.money);
    u.text(Font::Text, x + bw - 22.0 - u.measure(Font::Text, &purse), y + 28.0, &purse, INK);
    let line = if m.seated() {
        let [top, side, _] = g.me.groom.hair;
        let cm = |v: f32| format!("{v:.1}").replace('.', tr(",", "."));
        format!("{} {} / {} cm    {} {} cm", tr("Saç", "Hair"), cm(top), cm(side), tr("Sakal", "Beard"), cm(g.me.groom.beard[1]))
    } else {
        format!("{} {}", g.me.closet.owned.iter().filter(|o| **o).count(), tr("parça giysin var", "garments of your own"))
    };
    u.text(Font::Small, x + 22.0, y + 66.0, &line, fade(INK, 0.7));
    let mut tx = x + 22.0;
    for (i, t) in m.tabs().iter().enumerate() {
        let s = upper(tr(t[0], t[1]));
        let tw = u.measure(Font::Label, &s);
        u.text(Font::Label, tx, y + 104.0, &s, if i == m.tab { INK } else { fade(INK, 0.45) });
        if i == m.tab {
            u.rect(tx, y + 126.0, tw, 3.0, OXIDE);
        }
        tx += tw + 22.0;
    }
    for (i, r) in rows.iter().enumerate().skip(first).take(shown) {
        let y = y + 142.0 + (i - first) as f32 * row;
        let on = i == m.row;
        if on {
            u.rect(x, y, bw, row, INK);
        } else {
            u.rect(x + 22.0, y + row - 1.0, bw - 44.0, 1.0, fade(INK, 0.16));
        }
        let c = if on { PAPER } else { INK };
        let mut left = x + 22.0;
        if let Some(h) = r.chip {
            u.rect(left, y + 10.0, 16.0, 16.0, fade(c, 0.5));
            u.rect(left + 1.0, y + 11.0, 14.0, 14.0, [(h >> 16) as u8, (h >> 8) as u8, h as u8, 255]);
            left += 28.0;
        }
        let name = tr(r.name[0], r.name[1]);
        u.text(Font::Text, left, y + 7.0, name, c);
        if let Some(why) = r.why {
            u.text(Font::Small, left + u.measure(Font::Text, name) + 10.0, y + 10.0, tr(why[0], why[1]), if on { fade(PAPER, 0.75) } else { OXIDE });
        }
        let (s, c) = if r.have {
            (tr("üstünde", "current").to_string(), if on { PAPER } else { MOSS })
        } else if r.owned {
            (tr("senin", "owned").to_string(), fade(c, 0.6))
        } else {
            (format!("₺{}", r.price), if r.price > g.me.money { OXIDE } else { c })
        };
        u.text(Font::Text, x + bw - 22.0 - u.measure(Font::Text, &s), y + 7.0, &s, c);
    }
    let y = y + 142.0 + shown as f32 * row + 16.0;
    if let Some((left, ..)) = m.job {
        u.rect(x + 22.0, y + 12.0, bw - 44.0, 6.0, fade(INK, 0.2));
        u.rect(x + 22.0, y + 12.0, (bw - 44.0) * (1.0 - left / WORK), 6.0, OXIDE);
        return;
    }
    let key = |a: Act| config::key_name(set.key(a));
    let go = match m.place {
        Place::Chair => tr("yaptır", "have it done"),
        Place::Tailor => tr("satın al, giy", "buy and wear"),
        Place::Closet => tr("giy", "wear"),
    };
    u.text(Font::Tiny, x + 22.0, y, &format!("{}: {go}    {}: {}", key(Act::Use), key(Act::Enter), if m.place == Place::Chair { tr("kalk", "get up") } else { tr("ayrıl", "leave") }), INK);
    u.text(Font::Tiny, x + 22.0, y + 22.0, &format!("{} / {}: {}    {}", key(Act::Left), key(Act::Right), tr("bölüm", "section"), tr("Fare: etrafında dön", "Mouse: look around")), INK);
}

/// Prices for the advertisements on television.
pub fn prices(g: &Game, usage: Use) -> Vec<([String; 2], i64)> {
    let own = |n: [&str; 2]| n.map(String::from);
    match usage {
        Use::Barber => CUTS.iter().map(|c| (own(c.name), c.price)).chain(TRIMS.iter().map(|c| (own(c.name), c.price))).collect(),
        Use::Clothes => GOODS.iter().map(|c| (own(c.name), c.price)).collect(),
        _ => g.stock(usage).into_iter().filter(|i| i.act != Buy::Fine).map(|i| (i.name, i.price)).collect(),
    }
}
