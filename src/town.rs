//! Headmen: one office in every settlement, with errands for whoever asks and word of homes for sale.
use crate::audio::{self, Snd};
use crate::city::{self, Building, HOUSE, Use};
use crate::game::{Buy, Game, HOSTS, Item, Shop};
use crate::math::*;
use crate::script::{self, Machine};
use crate::ui::tr;
use crate::world::{CELL, Kind, Place, World, ni};
use std::collections::BTreeMap;
use std::rc::Rc;

fn settled(p: &Place) -> bool {
    matches!(p.kind, Kind::City | Kind::Village | Kind::Town)
}
/// The building nearest the middle of each settlement that can serve as its office.
pub fn offices(w: &World) -> Vec<(Building, &'static str)> {
    let find = |p: &Place| {
        let c = w.node(ni(p.node.0, p.node.1));
        let fit =
            |b: &Building| b.id != HOUSE && if p.kind == Kind::City { matches!(b.usage, Use::Market | Use::Clothes) } else { matches!(b.usage, Use::Home | Use::Market | Use::Cafe | Use::Clothes) };
        for r in 0i32..9 {
            let ring = (-r - 1..=r).flat_map(|j| (-r - 1..=r).map(move |i| (i, j))).filter(|(i, j)| *i == -r - 1 || *i == r || *j == -r - 1 || *j == r);
            let near = ring.flat_map(|(i, j)| city::buildings(w, (p.node.0 + i, p.node.1 + j))).filter(fit).min_by(|a, b| (a.door_pos().xz() - c).len2().total_cmp(&(b.door_pos().xz() - c).len2()));
            if let Some(b) = near {
                return Some((Building { usage: Use::Headman, ..b }, p.name));
            }
        }
        None
    };
    w.places.iter().filter(|p| settled(p)).filter_map(find).collect()
}
/// What a building really houses, decided without disturbing how the town was laid out.
pub fn refit(w: &World, id: u32, usage: Use) -> Use {
    if w.offices.iter().any(|o| o.0 == id) {
        return Use::Headman;
    }
    if w.posts.iter().any(|o| o.0 == id) {
        return Use::Post;
    }
    if let Some(h) = w.hubs.iter().find(|h| h.0 == id) {
        return h.1;
    }
    match (usage, hash(id ^ 0x5EE7) % 3) {
        (Use::Market, 0) => Use::Grill,
        (Use::Market, 1) => Use::Sweets,
        (Use::Office, 0 | 1) => Use::Studio,
        (Use::Clothes, _) if hash(id ^ 0x7E1E).is_multiple_of(4) => Use::Phones,
        (Use::Clothes, _) if hash(id ^ 0x7E1E) % 4 == 1 => Use::Computers,
        _ => usage,
    }
}

impl Game {
    fn town_here(&self) -> Option<&'static str> {
        let id = self.room.as_ref()?.building.id;
        self.world.offices.iter().find(|o| o.0 == id).map(|o| o.1)
    }
    pub fn open_office(&mut self) {
        let Some(name) = self.town_here() else { return };
        let item = |t: &str, e: &str, act: Buy| Item { name: [t.into(), e.into()], price: 0, act };
        let items = vec![item("Yapılacak bir iş var mı?", "Is there any work?", Buy::Errand), item("Satılık ev var mı?", "Any homes for sale?", Buy::Estate)];
        self.shop = Some(Shop { usage: Use::Headman, title: Some(name), cursor: 0, items });
        audio::ui(Snd::Click);
    }
    pub fn answer_office(&mut self, act: Buy) {
        self.shop = None;
        if act == Buy::Estate {
            let homes = self.homes.clone();
            let Some(b) = self.nearest_by(&|b| b.usage == Use::Home && !homes.contains(&b.id) && self.vacancy(b)) else { return };
            self.way = Some(b.door_pos().xz());
            self.note(tr("Satılık ev haritada işaretlendi.", "A home for sale is marked on your map."));
            return;
        }
        let Some(name) = self.town_here() else { return };
        if self.script.is_some() || self.job.is_some() {
            return self.note(tr("Önce elindeki işi bitir.", "Finish the job you have first."));
        }
        if self.errands.get(name) == Some(&self.day) {
            return self.note(tr("Bugünlük iş kalmadı. Yarın uğra.", "That's all for today. Come by tomorrow."));
        }
        let Some(src) = self.errand(name) else { return };
        if let Some(m) = script::compile(&src, &HOSTS).ok().and_then(|p| Machine::new(Rc::new(p), Some("errand"))) {
            self.errands.insert(name, self.day);
            self.stats.jobs += 1;
            self.roll_script(m);
        }
    }
    /// The errand of the day, written out as a script.
    fn errand(&self, name: &str) -> Option<String> {
        let at = self.world.places.iter().find(|p| p.name == name)?;
        let mid = |p: &Place| self.world.node(ni(p.node.0, p.node.1));
        let mut near: Vec<&Place> = self.world.places.iter().filter(|p| settled(p) && p.name != name).collect();
        near.sort_by(|a, b| (mid(a) - mid(at)).len2().total_cmp(&(mid(b) - mid(at)).len2()));
        let pick = hash(self.day ^ hash(at.node.0 as u32 * 977 + at.node.1 as u32));
        let to = near.get(pick as usize % near.len().clamp(1, 3))?;
        let far = (mid(to) - mid(at)).len();
        let ((i, j), (x, z), there) = (to.node, at.node, to.name);
        // Trouble sits just outside the settlement.
        let (ox, oz) = (x + (at.radius / CELL * 0.6) as i32 + 1, z + 1);
        let pay = |base: f32, rate: f32| ((base + far * rate) / 10.0).round() * 10.0;
        Some(match (pick >> 8) % 4 {
            0 => format!(
                r#"fn errand() {{
  say("Muhtar", "Komşunun eczanesinde insülin bitmiş. Yerini haritana yazdım. Kutu ısınmadan yetiştir.", "The next town's pharmacy is out of insulin. I've marked it on your map. Get this box there while it's still cold.")
  goal("İlacı götür: {there}", "Take the medicine to {there}")
  timer({:.0})
  goto({i}, {j}, 16)
  timer(0)
  say("Eczacı", "Yetişti. Muhtara selam söyle.", "Just in time. Give the headman my regards.")
  pay({})
}}"#,
                120.0 + far / 6.0,
                pay(80.0, 0.035)
            ),
            1 => format!(
                r#"fn errand() {{
  say("Muhtar", "Köyün çıkışında iki kişi yol kesip para topluyor. Jandarma akşama gelirmiş.", "Two men are stopping cars on the way out of here and taking money. The gendarmes say they'll come by evening.")
  say("Selim", "Akşama kalmaz.", "It won't take until evening.")
  goal("Yol kesenlerle ilgilen", "Deal with the men on the road")
  goto({ox}, {oz}, 45)
  foe(1, {ox}, {oz}, 2)
  clear()
  pay({})
  note("Yol açıldı. {name} rahat bir nefes aldı.", "The road is open. {name} can breathe again.")
}}"#,
                pay(260.0, 0.0)
            ),
            2 => format!(
                r#"fn errand() {{
  say("Muhtar", "Traktör parçası için gönderdiğimiz kamyonet yolda kaldı. Şoför otobüsle döndü. Anahtar üstünde, yerini haritana yazdım.", "The pickup we sent for tractor parts got stuck on the way. The driver came home by bus. The key is in it, and I've marked the spot on your map.")
  car("pickup", {i}, {j}, 2)
  goal("Kamyoneti bul: {there}", "Find the pickup near {there}")
  enter()
  goal("Kamyoneti getir: {name}", "Bring the pickup back to {name}")
  drive({x}, {z}, 26)
  goal("Kamyonetten in", "Get out of the pickup")
  leave()
  pay({})
}}"#,
                pay(140.0, 0.06)
            ),
            _ => format!(
                r#"fn errand() {{
  say("Muhtar", "Yalnız yaşayan bir teyzemiz var, bakkala inemiyor. Listesi bende.", "One of our old ladies lives alone and can't get to the grocer. I have her list.")
  goal("Bakkaldan alışveriş yap", "Pick up the groceries")
  inside("market")
  wait(1.5)
  goal("Torbaları götür: {name}", "Take the bags to {name}")
  goto({x}, {z}, 16)
  say("Safiye Teyze", "Eline sağlık evladım. Üstü kalsın.", "Bless you, child. Keep the change.")
  pay({})
}}"#,
                pay(110.0, 0.0)
            ),
        })
    }
    pub fn save_towns(&self, m: &mut BTreeMap<String, String>) {
        let list: Vec<String> = self.world.offices.iter().enumerate().filter_map(|(i, o)| self.errands.get(o.1).map(|d| format!("{i} {d}"))).collect();
        m.insert("muhtar".into(), list.join(" "));
    }
    pub fn load_towns(&mut self, m: &BTreeMap<String, String>) {
        self.errands = crate::config::list(m, "muhtar").as_chunks::<2>().0.iter().filter_map(|[i, d]| self.world.offices.get(*i as usize).map(|o| (o.1, *d as u32))).collect();
    }
    /// Stands the player across from the door of the nearest headman's office.
    #[cfg(feature = "probe")]
    pub fn probe_office(&mut self, u: Use) {
        let Some(b) = self.nearest_by(&|b| b.usage == u) else { return println!("  no office near") };
        let door = b.door_pos();
        let out = b.frame().dir(v3(0.0, 0.0, 1.0));
        let q = (door + out * 5.0).xz();
        self.me.pos = q.at(self.world.ground(q).0);
        self.me.look = v2(yaw_of(-out), 0.1);
        (self.riding, self.room) = (None, None);
    }
    /// Takes the errand of one sort from the headman of the first settlement, on whatever day it comes up.
    #[cfg(feature = "probe")]
    pub fn probe_errand(&mut self, sort: usize) {
        println!("  errand {sort}: money {} jobs {} hp {:.0}", self.me.money, self.stats.jobs, self.me.hp);
        let key = ["pharmacy", "foe(", "car(", "market"].at(sort);
        let Some(name) = self.town_here() else { return println!("  not at an office") };
        let from = self.day;
        while self.day < from + 90 && (self.errands.get(name) == Some(&self.day) || !self.errand(name).is_some_and(|s| s.contains(key))) {
            self.day += 1;
        }
        self.answer_office(Buy::Errand);
        println!("  {name} day {} running {}", self.day, self.script.is_some());
    }
    #[cfg(feature = "probe")]
    pub fn probe_errands(&self) -> usize {
        self.world.offices.iter().filter(|o| self.errand(o.1).is_some_and(|s| script::compile(&s, &HOSTS).inspect_err(|e| println!("  {} {e}", o.1)).is_ok())).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_city_sells_phones_computers_and_clothes() {
        let w = World::generate();
        for p in w.places.iter().filter(|p| p.kind == Kind::City) {
            let near: Vec<Use> = (-22..22).flat_map(|j| (-22..22).map(move |i| (i, j))).flat_map(|(i, j)| city::buildings(&w, (p.node.0 + i, p.node.1 + j))).map(|b| b.usage).collect();
            for u in [Use::Phones, Use::Computers, Use::Clothes] {
                let n = near.iter().filter(|x| **x == u).count();
                println!("{} {} {n}", p.name, crate::game::usage_name(u)[1]);
                assert!(n > 0, "{} {}", p.name, crate::game::usage_name(u)[1]);
            }
        }
    }
    #[test]
    fn every_settlement_has_one_headman() {
        let w = World::generate();
        assert_eq!(w.offices.len(), w.places.iter().filter(|p| settled(p)).count());
        for (id, name) in &w.offices {
            let at = w.places.iter().find(|p| p.name == *name).map(|p| p.node);
            assert!(at.is_some(), "{name}");
            let (x, y) = at.unwrap_or_default();
            let found = (-10..10).flat_map(|j| (-10..10).map(move |i| (i, j))).flat_map(|(i, j)| city::buildings(&w, (x + i, y + j))).any(|b| b.id == *id && b.usage == Use::Headman);
            assert!(found, "{name}");
        }
    }
}
