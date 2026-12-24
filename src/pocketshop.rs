//! The shops as the phone shows them.
use crate::game::Game;
use crate::mall::{AISLES, CLOTHES, Deal, EXPRESS, Fate, LEVELS, Leaf, Lot, MANDAL, POSTAGE, RIHTIM, Stage, Talk, VEHICLES, about, aisle, finds, front, middle, name, person, worn};
use crate::math::*;
use crate::opinions::{self, badge, known, stars};
use crate::phone::{App, Sheet, Tap, WHITE};
use crate::stall::{chip, colour, offer, picture, tag, vehicle_line};
use crate::suite::{money, offers};
use crate::ui::{Col, Font, fade, icon, tr};

const LEFT: f32 = 14.0;
const WIDE: f32 = 290.0;

fn deal(d: Deal) -> Tap {
    Tap::Deal(d)
}
fn to(store: usize, l: Leaf) -> Tap {
    Tap::Open(App::Mall(store, l))
}
impl Sheet<'_> {
    fn plate(&mut self, h: f32) -> V2 {
        let c = self.card();
        let o = self.o + v2(LEFT, self.y);
        self.u.round([o.x, o.y, WIDE, h], 16.0, c);
        o
    }
    fn short(&self, f: Font, s: &str, room: f32) -> String {
        let mut t = s.to_string();
        if self.u.measure(f, s) > room {
            while self.u.measure(f, &t) > room - 10.0 && t.pop().is_some() {}
            t = format!("{}…", t.trim_end());
        }
        t
    }
    /// A small button at a place of its own, in phone coordinates.
    fn pill(&mut self, r: [f32; 4], s: &str, col: Col, tap: Option<Tap>) {
        let over = tap.is_some_and(|t| self.tap(r, t));
        let (x, y) = (self.o.x + r[0], self.o.y + r[1]);
        let c = if tap.is_some() { col } else { fade(self.dim(), 0.35) };
        self.u.round([x, y, r[2], r[3]], r[3] * 0.5, c);
        if over {
            self.u.round([x, y, r[2], r[3]], r[3] * 0.5, fade(WHITE, 0.16));
        }
        let s = self.short(Font::Small, s, r[2] - 10.0);
        self.u.mid(Font::Small, x + r[2] * 0.5, y + r[3] * 0.5 - 9.0, &s, WHITE);
    }
    /// The shop's name over a flowing row of departments.
    fn shop(&mut self, g: &Game, store: usize, leaf: Leaf) {
        let f = front(store);
        let o = self.o + v2(LEFT, self.y);
        self.u.round([o.x, o.y, WIDE, 66.0], 18.0, f.color);
        self.u.icon(o + v2(32.0, 33.0), f.sign, 1.05, WHITE);
        self.u.text(Font::Text, o.x + 58.0, o.y + 9.0, tr(f.name[0], f.name[1]), WHITE);
        self.u.text(Font::Small, o.x + 58.0, o.y + 37.0, tr(f.line[0], f.line[1]), fade(WHITE, 0.8));
        self.y += 76.0;
        let count = |s: &str, n: usize| if n > 0 { format!("{s} {n}") } else { s.to_string() };
        let mut tabs: Vec<(String, Leaf)> = match AISLES.get(store) {
            Some(a) => a.iter().enumerate().map(|(k, s)| (tr(s[0], s[1]).to_string(), Leaf::Aisle(k))).collect(),
            None => vec![
                (tr("Vasıta", "Vehicles").into(), Leaf::Cars),
                (tr("İkinci el", "Second-hand").into(), Leaf::Finds),
                (count(tr("İlanlarım", "My listings"), g.mall.ads.iter().map(|a| a.bids.len()).sum()), Leaf::Mine),
            ],
        };
        if store != RIHTIM {
            tabs.push((tr("Favoriler", "Saved").into(), Leaf::Liked));
            tabs.push((count(tr("Sepet", "Basket"), g.mall.in_basket(store).count()), Leaf::Basket));
        }
        let there = g.mall.orders.iter().filter(|o| o.store == store && o.stage == Stage::There).count();
        tabs.push((count(tr("Siparişler", "Orders"), there), Leaf::Orders));
        let mut x = LEFT;
        for (s, l) in tabs {
            let w = self.u.measure(Font::Small, &s) + 22.0;
            if x + w > LEFT + WIDE {
                x = LEFT;
                self.y += 36.0;
            }
            let on = l == leaf;
            self.tap([x, self.y, w, 30.0], to(store, l));
            let (card, ink) = (self.card(), self.ink());
            self.u.round([self.o.x + x, self.o.y + self.y, w, 30.0], 15.0, if on { f.color } else { card });
            self.u.text(Font::Small, self.o.x + x + 11.0, self.o.y + self.y + 6.0, &s, if on { WHITE } else { ink });
            x += w + 6.0;
        }
        self.y += 42.0;
    }
    fn heart(&mut self, g: &Game, code: usize, c: V2) {
        let on = g.mall.liked.contains(&code);
        self.tap([c.x - 17.0, c.y - 17.0, 34.0, 34.0], deal(Deal::Like(code)));
        self.u.round([self.o.x + c.x - 14.0, self.o.y + c.y - 14.0, 28.0, 28.0], 14.0, fade(WHITE, 0.92));
        self.u.icon(self.o + c, if on { icon::LOVED } else { icon::LOVE }, 0.62, if on { [198, 44, 62, 255] } else { [150, 154, 160, 255] });
    }
    fn grid(&mut self, g: &Game, store: usize, codes: &[usize]) {
        const W: f32 = 141.0;
        let top = self.y;
        let (card, ink, dim) = (self.card(), self.ink(), self.dim());
        for (i, code) in codes.iter().copied().enumerate() {
            let (x, y) = (LEFT + (i % 2) as f32 * (W + 8.0), top + (i / 2) as f32 * 206.0);
            // Far rows are laid out but not drawn.
            if !(-220.0..700.0).contains(&y) {
                continue;
            }
            self.tap([x, y, W, 198.0], to(store, Leaf::Ware(code)));
            let o = self.o + v2(x, y);
            self.u.round([o.x, o.y, W, 198.0], 16.0, card);
            picture(self.u, g, code, [o.x, o.y + 12.0, W, W - 12.0]);
            chip(self.u, g, code, o.x + 6.0, o.y + W - 26.0);
            self.heart(g, code, v2(x + W - 20.0, y + 28.0));
            let [t, e] = name(code);
            let s = self.short(Font::Small, tr(&t, &e), W - 20.0);
            self.u.text(Font::Small, o.x + 10.0, o.y + W + 6.0, &s, ink);
            tag(self.u, o.x + 10.0, o.y + W + 26.0, g.day, code, ink, dim);
        }
        self.y = top + codes.len().div_ceil(2) as f32 * 206.0 + 6.0;
    }
    fn blank(&mut self, s: &str) {
        let dim = self.dim();
        self.y += 40.0;
        self.text(Font::Label, s, dim);
    }
    fn product(&mut self, g: &Game, store: usize, code: usize) {
        let (ink, dim) = (self.ink(), self.dim());
        let o = self.plate(WIDE);
        picture(self.u, g, code, [o.x + 12.0, o.y + 12.0, WIDE - 24.0, WIDE - 24.0]);
        self.heart(g, code, v2(LEFT + WIDE - 32.0, self.y + 32.0));
        self.y += WIDE + 12.0;
        let ([t, e], [ta, ea]) = (name(code), about(code));
        self.text(Font::Text, tr(&t, &e), ink);
        self.text(Font::Small, tr(ta, ea), dim);
        tag(self.u, self.o.x + 24.0, self.o.y + self.y, g.day, code, ink, dim);
        self.y += 30.0;
        let (s, live) = offer(g, code);
        self.button(s, front(store).color, live.then_some(deal(Deal::Basket(code))));
        let s = opinions::score(g, code);
        self.label(tr("Değerlendirmeler", "Reviews"));
        let o = self.o + v2(LEFT + 6.0, self.y);
        let e = o.x + self.u.text(Font::Text, o.x, o.y, &opinions::mean(s.0), ink);
        let e = stars(self.u, e + 10.0, o.y + 13.0, 19.0, s.0.round() as u8, dim);
        self.u.text(Font::Small, e + 10.0, o.y + 5.0, &s.1.to_string(), dim);
        self.y += 38.0;
        for v in opinions::latest(g.day, code, 4) {
            let lines = v.text.map_or_else(Vec::new, |t| self.u.wrap(Font::Small, tr(t[0], t[1]), WIDE - 28.0));
            let slack = if lines.is_empty() { 8.0 } else { 0.0 };
            let o = self.plate(44.0 - slack + lines.len() as f32 * 19.0);
            let e = o.x + 14.0 + self.u.text(Font::Small, o.x + 14.0, o.y + 9.0, v.who, ink);
            stars(self.u, e + 8.0, o.y + 18.0, 14.0, v.stars, dim);
            let when = opinions::since(v.ago);
            let w = self.u.measure(Font::Small, &when);
            self.u.text(Font::Small, o.x + WIDE - 14.0 - w, o.y + 9.0, &when, dim);
            for (k, l) in lines.iter().enumerate() {
                self.u.text(Font::Small, o.x + 14.0, o.y + 32.0 + k as f32 * 19.0, l, ink);
            }
            self.y += 52.0 - slack + lines.len() as f32 * 19.0;
        }
    }
    fn basket(&mut self, g: &Game, store: usize) {
        let codes: Vec<usize> = g.mall.in_basket(store).collect();
        if codes.is_empty() {
            return self.blank(tr("Sepetin boş.", "Your basket is empty."));
        }
        let (ink, dim) = (self.ink(), self.dim());
        for code in codes {
            let o = self.plate(66.0);
            picture(self.u, g, code, [o.x + 8.0, o.y + 6.0, 54.0, 54.0]);
            let [t, e] = name(code);
            let s = self.short(Font::Label, tr(&t, &e), 176.0);
            self.u.text(Font::Label, o.x + 72.0, o.y + 9.0, &s, ink);
            tag(self.u, o.x + 72.0, o.y + 34.0, g.day, code, ink, dim);
            self.tap([LEFT + WIDE - 46.0, self.y + 10.0, 42.0, 46.0], deal(Deal::Basket(code)));
            self.u.icon(o + v2(WIDE - 24.0, 33.0), icon::BIN, 0.7, dim);
            self.y += 74.0;
        }
        let by = g.by_branch();
        let near = g.branch_near(store).map_or("", |b| g.world.district(b.1));
        self.switch(icon::HOME, tr("Kapıma gelsin", "To my door"), !by, deal(Deal::Branch(!g.mall.branch)));
        self.switch(icon::GO, &format!("{} +{}", tr("Hızlı", "Express"), money(EXPRESS)), g.mall.fast, deal(Deal::Fast(!g.mall.fast)));
        let when = if g.arrival(g.mall.fast) - g.hours() < 4.0 { tr("üç saat içinde", "within three hours") } else { tr("yarın sabah", "tomorrow morning") };
        let place = if by { format!("{near} {}", tr("teslim noktası", "branch")) } else { tr("Ev", "Home").into() };
        self.text(Font::Small, &format!("{place}, {when}"), dim);
        let [goods, way, total] = g.bill(store);
        for (s, v, c) in [(tr("Ürünler", "Goods"), goods, dim), (tr("Gönderim", "Delivery"), way, dim), (tr("Toplam", "Total"), total, ink)] {
            let v = money(v);
            let e = self.u.measure(Font::Label, &v);
            self.u.text(Font::Label, self.o.x + 24.0, self.o.y + self.y, s, c);
            self.u.text(Font::Label, self.o.x + LEFT + WIDE - 10.0 - e, self.o.y + self.y, &v, c);
            self.y += 25.0;
        }
        self.button(tr("Siparişi ver", "Place order"), front(store).color, (g.me.money >= total).then_some(deal(Deal::Pay(store))));
    }
    fn orders(&mut self, g: &Game, store: usize) {
        let (ink, dim) = (self.ink(), self.dim());
        let list: Vec<&crate::mall::Order> = g.mall.orders.iter().filter(|o| o.store == store).collect();
        if list.is_empty() {
            return self.blank(tr("Henüz siparişin yok.", "No orders yet."));
        }
        for x in list {
            let call = x.stage == Stage::Packing || x.stage == Stage::There && x.store != RIHTIM;
            let tall = 58.0 + x.lines.len() as f32 * 52.0 + if call { 42.0 } else { 0.0 };
            let o = self.plate(tall);
            let sum = money(x.paid());
            let e = self.u.measure(Font::Label, &sum);
            self.u.text(Font::Label, o.x + 14.0, o.y + 9.0, &x.number(), ink);
            self.u.text(Font::Label, o.x + WIDE - 14.0 - e, o.y + 9.0, &sum, ink);
            self.u.text(Font::Small, o.x + 14.0, o.y + 32.0, &g.progress(x), colour(x.stage, dim));
            for (k, l) in x.lines.iter().enumerate() {
                let y = 56.0 + k as f32 * 52.0;
                picture(self.u, g, l.code, [o.x + 14.0, o.y + y, 44.0, 44.0]);
                let [t, e] = name(l.code);
                let back = g.returnable(x, l);
                let s = self.short(Font::Label, tr(&t, &e), if back { 126.0 } else { 200.0 });
                self.u.text(Font::Label, o.x + 68.0, o.y + y + 2.0, &s, ink);
                let s = if l.fate == Fate::Returned && x.stage != Stage::Void { tr("İade edildi", "Returned").into() } else { money(l.paid) };
                self.u.text(Font::Small, o.x + 68.0, o.y + y + 24.0, &s, dim);
                if let Some(to) = g.rateable(x, l) {
                    let r = v2(LEFT + 122.0, self.y + y + 33.0);
                    for n in 0..5u8 {
                        self.tap([r.x + 16.0 * f32::from(n), r.y - 12.0, 16.0, 24.0], deal(Deal::Rate(to, n + 1)));
                    }
                    stars(self.u, self.o.x + r.x, self.o.y + r.y, 16.0, g.stars_for(to), dim);
                }
                if back {
                    self.pill([LEFT + WIDE - 88.0, self.y + y + 7.0, 76.0, 30.0], tr("İade et", "Return"), front(store).color, Some(deal(Deal::Return(x.no, k))));
                }
            }
            if call {
                let s = if x.stage == Stage::Packing { tr("Siparişi iptal et", "Cancel order") } else { tr("Açmadan iade et", "Send back unopened") };
                self.pill([LEFT + 14.0, self.y + tall - 42.0, WIDE - 28.0, 32.0], s, [120, 126, 136, 255], Some(deal(Deal::Cancel(x.no))));
            }
            self.y += tall + 8.0;
        }
    }
    /// Price, haggling and buying under a listing.
    fn bargain(&mut self, g: &Game, key: usize, held: bool, asked: i64, at: f32, buy: Deal) {
        let (talk, sum) = (g.mall.talk(g.day, key), g.haggled(key, asked));
        let gone = talk == Some(Talk::Bought);
        let ink = self.ink();
        self.u.text(Font::Text, self.o.x + LEFT + 12.0, self.o.y + at + 3.0, &money(sum), ink);
        let s = if gone {
            tr("Satıldı", "Sold")
        } else if held {
            tr("Sende var", "Yours")
        } else {
            tr("Satın al", "Buy")
        };
        let way = if matches!(buy, Deal::Take(_)) { POSTAGE } else { 0 };
        self.pill([LEFT + WIDE - 90.0, at, 78.0, 32.0], s, front(RIHTIM).color, (!gone && !held && g.me.money >= sum + way).then_some(deal(buy)));
        if !gone && !held {
            let s = match talk {
                Some(Talk::Refused) => tr("Son fiyat", "Final"),
                Some(_) => tr("Anlaştınız", "Agreed"),
                None => tr("Pazarlık", "Haggle"),
            };
            self.pill([LEFT + WIDE - 172.0, at, 78.0, 32.0], s, [96, 104, 114, 255], talk.is_none().then_some(deal(Deal::Haggle(key))));
        }
    }
    fn vehicles(&mut self, g: &Game) {
        let (ink, dim) = (self.ink(), self.dim());
        for (i, x) in offers(g.day).iter().enumerate() {
            let plate = g.offered(g.day, i, x.kind);
            let make = crate::lorry::title(x.kind, crate::lorry::Form::of(x.kind, plate));
            let o = self.plate(100.0);
            let paint = crate::cars::COLORS.at(x.colour);
            self.u.round([o.x + 12.0, o.y + 10.0, 38.0, 38.0], 11.0, [(paint >> 16 & 255) as u8, (paint >> 8 & 255) as u8, (paint & 255) as u8, 255]);
            self.u.icon(o + v2(31.0, 29.0), icon::CAR, 0.8, WHITE);
            self.u.text(Font::Label, o.x + 60.0, o.y + 8.0, &make, ink);
            let s = self.short(Font::Small, &vehicle_line(x, plate), 220.0);
            self.u.text(Font::Small, o.x + 60.0, o.y + 31.0, &s, dim);
            self.bargain(g, VEHICLES + i, false, x.price, self.y + 60.0, Deal::Ride(i));
            self.y += 108.0;
        }
    }
    fn flea(&mut self, g: &Game) {
        let (ink, dim) = (self.ink(), self.dim());
        for (i, f) in finds(g.day).iter().enumerate() {
            let o = self.plate(122.0);
            picture(self.u, g, f.code, [o.x + 10.0, o.y + 8.0, 66.0, 66.0]);
            let [t, e] = name(f.code);
            let s = self.short(Font::Label, tr(&t, &e), 194.0);
            self.u.text(Font::Label, o.x + 86.0, o.y + 10.0, &s, ink);
            let s = self.short(Font::Small, tr(f.state[0], f.state[1]), 194.0);
            self.u.text(Font::Small, o.x + 86.0, o.y + 33.0, &s, dim);
            known(self.u, g, f.who, o.x + 86.0, o.y + 52.0, ink, dim);
            self.bargain(g, i, g.holds(f.code) || g.coming(f.code), f.price, self.y + 82.0, Deal::Take(i));
            self.y += 130.0;
        }
        self.text(Font::Small, &format!("{} {}", tr("Kargo alıcıya ait:", "Postage is on the buyer:"), money(POSTAGE)), dim);
    }
    fn lot(&mut self, g: &Game, lot: Lot, [x, y, w, h]: [f32; 4]) {
        match lot {
            Lot::Wear(k) => picture(self.u, g, CLOTHES + k, [x, y, w, h]),
            Lot::Car(_) => {
                self.u.round([x, y, w, h], 11.0, front(RIHTIM).color);
                self.u.icon(v2(x + w * 0.5, y + h * 0.5), icon::CAR, 0.8, WHITE);
            }
        }
    }
    fn mine(&mut self, g: &Game) {
        let (ink, dim) = (self.ink(), self.dim());
        if let Some(m) = g.standing() {
            let o = self.o + v2(LEFT + 8.0, self.y);
            let e = o.x + self.u.text(Font::Small, o.x, o.y, tr("Satıcı puanın", "Your rating as a seller"), dim);
            badge(self.u, e + 10.0, o.y, (m, g.mall.sold[0]), ink, dim);
            self.y += 28.0;
        }
        for (k, a) in g.mall.ads.iter().enumerate() {
            let tall = 66.0 + a.bids.len().max(1) as f32 * 38.0;
            let o = self.plate(tall);
            self.lot(g, a.lot, [o.x + 10.0, o.y + 9.0, 44.0, 44.0]);
            let [t, e] = g.lot_name(a.lot);
            let s = self.short(Font::Label, tr(&t, &e), 140.0);
            self.u.text(Font::Label, o.x + 64.0, o.y + 9.0, &s, ink);
            self.u.text(Font::Small, o.x + 64.0, o.y + 32.0, &format!("{}{}", money(a.ask), if a.top { tr(" · öne çıkan", " · at the top") } else { "" }), dim);
            self.pill([LEFT + WIDE - 84.0, self.y + 15.0, 72.0, 30.0], tr("Kaldır", "Remove"), [120, 126, 136, 255], Some(deal(Deal::Withdraw(k))));
            if a.bids.is_empty() {
                self.u.text(Font::Small, o.x + 14.0, o.y + 68.0, tr("Henüz teklif yok.", "No bids yet."), dim);
            }
            for (b, x) in a.bids.iter().enumerate() {
                let y = 62.0 + b as f32 * 38.0;
                self.u.text(Font::Small, o.x + 14.0, o.y + y + 6.0, &format!("{}  {}", person(x.who), money(x.sum)), ink);
                let half = middle(a.ask, x.sum);
                if !x.firm && half > x.sum {
                    self.pill([LEFT + WIDE - 178.0, self.y + y, 82.0, 30.0], &format!("{} {}", money(half), tr("iste", "ask")), [96, 104, 114, 255], Some(deal(Deal::Counter(k, b))));
                }
                self.pill([LEFT + WIDE - 92.0, self.y + y, 80.0, 30.0], tr("Kabul et", "Accept"), front(RIHTIM).color, Some(deal(Deal::Accept(k, b))));
            }
            self.y += tall + 8.0;
        }
        self.label(tr("Satabileceklerin", "Things you could sell"));
        let lots = g.lots();
        if lots.is_empty() {
            self.text(Font::Label, tr("Üzerindekiler dışında satacak bir şeyin yok.", "Nothing to sell besides what you're wearing."), dim);
        }
        for lot in lots {
            let [t, e] = g.lot_name(lot);
            let worth = money(g.worth(lot).map_or(0, |w| (w / 5).max(1) * 5));
            let sign = if matches!(lot, Lot::Car(_)) { icon::CAR } else { icon::TAG };
            self.row((sign, front(RIHTIM).color), tr(&t, &e), "", (&worth, ink), Some(to(RIHTIM, Leaf::Sell(lot))));
        }
    }
    fn sell(&mut self, g: &Game, lot: Lot) {
        let (ink, dim) = (self.ink(), self.dim());
        let o = self.plate(WIDE * 0.7);
        self.lot(g, lot, [o.x + (WIDE - 170.0) * 0.5, o.y + 16.0, 170.0, 170.0]);
        self.y += WIDE * 0.7 + 12.0;
        let [t, e] = g.lot_name(lot);
        self.text(Font::Text, tr(&t, &e), ink);
        let Some(worth) = g.worth(lot).filter(|_| g.mall.ads.iter().all(|a| a.lot != lot)) else {
            return self.text(Font::Label, tr("İlanda ya da üzerinde.", "Listed already, or you're wearing it."), dim);
        };
        if let Lot::Car(id) = lot
            && let Some(u) = g.cars.iter().find(|c| c.car.id == id)
        {
            self.row((icon::PIN, [38, 140, 96, 255]), tr("Haritada göster", "Show on the map"), g.world.district(u.car.pos.xz()), ("", WHITE), Some(Tap::Way(u.car.pos.xz())));
        }
        self.text(Font::Small, tr("Düşük fiyat çabuk, yüksek fiyat geç satılır.", "A low price sells fast, a high one takes its time."), dim);
        for (k, (s, share)) in LEVELS.iter().enumerate() {
            let sum = (worth * share / 500).max(1) * 5;
            self.button(&format!("{}  {}", tr(s[0], s[1]), money(sum)), if k == 1 { front(RIHTIM).color } else { [96, 104, 114, 255] }, Some(deal(Deal::Post(lot, k))));
        }
    }
    pub fn mall(&mut self, g: &Game, store: usize, leaf: Leaf) {
        match leaf {
            Leaf::Ware(c) => return self.product(g, store, c),
            Leaf::Sell(l) => return self.sell(g, l),
            _ => self.shop(g, store, leaf),
        }
        match leaf {
            Leaf::Aisle(k) => self.grid(g, store, &aisle(store, k).collect::<Vec<_>>()),
            Leaf::Liked => {
                let list: Vec<usize> = g.mall.liked.iter().copied().filter(|c| worn(*c) == (store == MANDAL)).collect();
                if list.is_empty() {
                    self.blank(tr("Kalbine dokunduğun ürünler burada durur.", "Products whose heart you touch are kept here."));
                }
                self.grid(g, store, &list);
            }
            Leaf::Basket => self.basket(g, store),
            Leaf::Cars => self.vehicles(g),
            Leaf::Finds => self.flea(g),
            Leaf::Mine => self.mine(g),
            _ => self.orders(g, store),
        }
    }
}
