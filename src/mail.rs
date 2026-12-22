//! Kırlangıç Posta, the postal service: a branch in every settlement that takes errands off Selim's hands. Nobody works there on the player's account.
use crate::audio::{self, Snd};
use crate::city::{self, Building, HOUSE, Use};
use crate::desk;
use crate::game::{Buy, Game, Item, Shop};
use crate::math::*;
use crate::mesh::{Mesh, Shared};
use crate::render::Object;
use crate::tex;
use crate::ui::tr;
use crate::world::{Kind, World, ni};
use std::collections::BTreeMap;
use std::rc::Rc;

pub const NAME: &str = "Kırlangıç Posta";
const CARD: i64 = 25;
const PARCEL: i64 = 160;
/// Days a parcel needs, there and back with an answer.
const TRIP: u32 = 2;
/// The hour the postman has been round by.
const ROUND: f32 = 10.0;
/// A standing order does not wait for Monday once the bills reach this.
const PRESSING: i64 = 900;

struct Letter {
    from: [&'static str; 2],
    /// The mission it follows; empty for an answer to a parcel.
    after: &'static str,
    text: [&'static str; 2],
}
const LETTERS: [Letter; 7] = [
    Letter {
        from: ["Ozan", "Ozan"],
        after: "hearing",
        text: [
            "Abi, burada herkes erken kalkıyor, ben de alıştım. Kütüphanede iş verdiler. Sen koşturma, salıyı beklerim.",
            "Brother, everyone gets up early here and I've got used to it. They gave me work in the library. Don't rush about, I can wait for Tuesday.",
        ],
    },
    Letter {
        from: ["Rasim", "Rasim"],
        after: "hearing",
        text: [
            "İfademi verdikten sonra ilk kez deliksiz uyudum. Yolun düşerse çayım hazır. Düşmezse de darılmam.",
            "I slept through the night for the first time since I testified. There's tea if you're passing. If you aren't, no hard feelings.",
        ],
    },
    Letter {
        from: ["Ozan", "Ozan"],
        after: "harbour",
        text: [
            "Varnalı'yı gazetede gördüm, sayfayı kesip duvara astım. Defne'ye selam söyle. Bir tek sana borcum kaldı.",
            "I saw Varnalı in the paper, cut the page out and put it on the wall. Say hello to Defne. You're the only one I still owe.",
        ],
    },
    Letter {
        from: ["Safiye Teyze", "Aunt Safiye"],
        after: "",
        text: [
            "Koli geldi evladım, un tam bitmişti. Zahmet edip buralara kadar gelme, sesini duysam yeter.",
            "The parcel came, child, just as I ran out of flour. Don't trouble yourself to come all this way, a word from you is enough.",
        ],
    },
    Letter {
        from: ["Safiye Teyze", "Aunt Safiye"],
        after: "",
        text: ["Çayın yarısını komşuya verdim, o da bana yumurta getirdi. Bereketli koliymiş.", "I gave half the tea to my neighbour and she brought me eggs. That parcel went a long way."],
    },
    Letter {
        from: ["Safiye Teyze", "Aunt Safiye"],
        after: "",
        text: [
            "Postacı koliyi mutfağa kadar taşıdı, terbiyeli çocuk. Dizim de bu hafta daha iyi.",
            "The postman carried it right into the kitchen, such a polite boy. And my knee is better this week.",
        ],
    },
    Letter {
        from: ["Safiye Teyze", "Aunt Safiye"],
        after: "",
        text: ["Sana bir kavanoz reçel ayırdım. Acelesi yok, dolapta bekler.", "I've put a jar of jam aside for you. No hurry, it will keep in the cupboard."],
    },
];
const STORY: usize = 3;
const THANKS: [[&str; 2]; 3] = [
    ["Kartın geldi. Aynı evde oturup kart atan bir tek sen varsın. Buzdolabına astım.", "Your card came. Only you would post a card to your own address. It's on the fridge."],
    ["Postacı kartı elime verdi, kapıda okudum. Akşam erken gel.", "The postman put your card in my hand and I read it at the door. Come home early tonight."],
    ["Kartı işe götürdüm, dolabımın içinde duruyor.", "I took your card to work. It's inside my locker."],
];

pub struct Mail {
    /// Bills are paid without being asked.
    pub standing: bool,
    /// The last day the postman came by.
    round: u32,
    paid: u32,
    /// Days on which a card and a parcel went out; none is zero.
    card: u32,
    parcel: u32,
    /// Everything ever sent, which picks the answer.
    sent: u32,
    /// Story letters already delivered, a bit each.
    got: u32,
    /// Unopened letters on the doormat.
    waiting: Vec<usize>,
    look: Shared,
}
impl Mail {
    pub fn new() -> Self {
        Self { standing: false, round: 0, paid: 0, card: 0, parcel: 0, sent: 0, got: 0, waiting: Vec::new(), look: Rc::new(envelope().upload()) }
    }
}

/// One branch for every settlement, a short walk from its middle; asked for once everything else has its place.
pub fn branches(w: &World) -> Vec<(u32, &'static str)> {
    let towns = w.places.iter().filter(|p| matches!(p.kind, Kind::City | Kind::Village | Kind::Town));
    towns
        .filter_map(|p| {
            let c = w.node(ni(p.node.0, p.node.1));
            let city = p.kind == Kind::City;
            let fit = |b: &Building| b.id != HOUSE && if city { b.usage == Use::Market } else { b.usage == Use::Home };
            let near = |r: i32| (-r - 1..=r).flat_map(move |j| (-r - 1..=r).map(move |i| (i, j))).filter(move |(i, j)| *i == -r - 1 || *i == r || *j == -r - 1 || *j == r);
            (0..12).find_map(|r| {
                near(r)
                    .flat_map(|(i, j)| city::buildings(w, (p.node.0 + i, p.node.1 + j)))
                    .filter(fit)
                    .min_by(|a, b| (a.door_pos().xz() - c).len2().total_cmp(&(b.door_pos().xz() - c).len2()))
                    .map(|b| (b.id, p.name))
            })
        })
        .collect()
}
fn envelope() -> Mesh {
    let mut m = Mesh::default();
    m.boxed(tex::FLAT, Xf::at(v3(0.0, 0.004, 0.0)), v3(0.115, 0.003, 0.078), 1.0, [238, 232, 214, 40]);
    m.boxed(tex::FLAT, Xf::at(v3(0.085, 0.0075, -0.05)), v3(0.018, 0.0006, 0.021), 1.0, [184, 62, 44, 60]);
    for k in 0..3 {
        m.boxed(tex::FLAT, Xf::at(v3(0.012 - 0.008 * k as f32, 0.0075, 0.008 + 0.017 * k as f32)), v3(0.05 - 0.008 * k as f32, 0.0005, 0.0018), 1.0, [66, 72, 96, 20]);
    }
    for (x, z) in [(1.0, 0.0), (0.0, 1.0)] {
        for s in [-1.0, 1.0] {
            m.boxed(tex::FLAT, Xf::at(v3(x * s * 0.109, 0.0073, z * s * 0.072)), v3(0.109 * z + 0.004 * x, 0.0005, 0.072 * x + 0.004 * z), 1.0, [52, 92, 132, 40]);
        }
    }
    m
}

impl Game {
    pub fn open_mail(&mut self) {
        let item = |t: &str, e: &str, price: i64, act: Buy| Item { name: [t.into(), e.into()], price, act };
        let bills = self.bills();
        let standing = if self.mail.standing {
            item("Ödeme talimatını iptal et", "Cancel the standing order", 0, Buy::Standing)
        } else {
            item("Faturalar için ödeme talimatı", "Standing order for the bills", 0, Buy::Standing)
        };
        let items = [
            (bills > 0).then(|| item("Ev faturalarını öde", "Pay the household bills", bills, Buy::Bills)),
            Some(standing),
            (self.married() && self.mail.card == 0).then(|| item("Defne'ye kart gönder", "Post a card to Defne", CARD, Buy::Card)),
            (self.mail.parcel == 0).then(|| item("Safiye Teyze'ye erzak kolisi", "Groceries for Aunt Safiye", PARCEL, Buy::Parcel)),
        ];
        self.shop = Some(Shop { usage: Use::Post, title: None, cursor: 0, items: items.into_iter().flatten().collect() });
        audio::ui(Snd::Click);
    }
    pub fn answer_mail(&mut self, act: Buy) {
        self.shop = None;
        match act {
            Buy::Bills => {
                self.cell.why = Some(["Ev faturaları".into(), "Household bills".into()]);
                self.pay_bills();
            }
            Buy::Standing => self.toggle_standing(),
            Buy::Card | Buy::Parcel => {
                let card = act == Buy::Card;
                self.cell.why = Some([NAME.into(), NAME.into()]);
                self.earn(if card { -CARD } else { -PARCEL });
                self.mail.sent += 1;
                if card {
                    self.mail.card = self.day;
                    self.note(tr("Kart yarın elinde olur.", "She'll have the card tomorrow."));
                } else {
                    self.mail.parcel = self.day;
                    self.note(tr("Koliyi postacı götürecek. Senin gitmen gerekmiyor.", "The postman will take it. You don't have to go."));
                }
            }
            _ => {}
        }
    }
    pub fn toggle_standing(&mut self) {
        self.mail.standing = !self.mail.standing;
        audio::ui(Snd::Click);
        self.note(if self.mail.standing {
            tr("Faturalar her pazartesi kendiliğinden ödenecek.", "The bills will be paid by themselves every Monday.")
        } else {
            tr("Ödeme talimatı iptal edildi.", "The standing order is cancelled.")
        });
    }
    /// The postman's round, once a day, and what it brings.
    pub fn run_mail(&mut self) {
        if self.mail.round >= self.day || self.hour < ROUND {
            return;
        }
        let day = self.day;
        self.mail.round = day;
        let post = || [NAME.to_string(), NAME.to_string()];
        let bills = self.bills();
        if self.mail.standing && bills > 0 && self.mail.paid != day && (desk::weekday(day) == 0 || bills >= PRESSING) {
            self.mail.paid = day;
            if self.me.money >= bills {
                self.cell.why = Some(["Ödeme talimatı".into(), "Standing order".into()]);
                self.pay_bills();
                self.receive(post(), [format!("Ev faturaların ödendi: ₺{bills}."), format!("Your household bills have been paid: ₺{bills}.")], None);
            } else {
                self.receive(
                    post(),
                    [format!("Bakiyen ₺{bills} tutarındaki faturalara yetmedi. Yarın yeniden deneriz."), format!("Your balance didn't cover the bills of ₺{bills}. We'll try again tomorrow.")],
                    None,
                );
            }
        }
        let pick = self.mail.sent as usize;
        if self.mail.card > 0 && day > self.mail.card {
            self.mail.card = 0;
            self.receive([crate::spouse::NAME.into(), crate::spouse::NAME.into()], THANKS.at(pick % THANKS.len()).map(String::from), None);
        }
        let had = self.mail.waiting.len();
        if self.mail.parcel > 0 && day >= self.mail.parcel + TRIP {
            self.mail.parcel = 0;
            self.mail.waiting.push(STORY + pick % (LETTERS.len() - STORY));
        }
        let next = LETTERS.iter().take(STORY).enumerate().find(|(k, l)| self.mail.got >> k & 1 == 0 && self.done.contains(l.after));
        if let Some((k, _)) = next {
            self.mail.got |= 1 << k;
            self.mail.waiting.push(k);
        }
        if self.mail.waiting.len() > had {
            self.receive(post(), ["Mektubun kapının altından bırakıldı. Eve uğradığında okursun.".into(), "A letter has been slipped under your door. Read it whenever you're home.".into()], None);
        }
    }
    /// Where the letters lie, just inside the street door of the family house.
    fn doormat(&self) -> Option<Xf> {
        let r = self.room.as_ref().filter(|r| r.floor == 0 && self.homes.first() == Some(&r.building.id) && !self.mail.waiting.is_empty())?;
        Some(r.frame.then(Xf::yaw(0.5, r.entry + v3(0.12, 0.016, 0.3))))
    }
    /// Offers the letter at his feet; true when it takes the key.
    pub fn read_mail(&mut self, key: &str, hit: bool) -> bool {
        let Some(at) = self.doormat().filter(|f| (f.t - self.me.pos).xz().len() < 1.0) else { return false };
        if self.film.is_some() || self.script.is_some() && self.line.is_some() {
            return false;
        }
        let Some(l) = self.mail.waiting.first().and_then(|k| LETTERS.get(*k)) else { return false };
        let [t, e] = l.from;
        self.prompt = Some(format!("{key}  {}: {}", tr("Mektubu oku", "Read the letter"), tr(t, e)));
        if hit {
            self.mail.waiting.remove(0);
            audio::play(Snd::StepSoft, at.t, 0.5);
            self.speak_line(tr(t, e).into(), l.text.map(String::from));
        }
        true
    }
    pub fn draw_mail(&self, out: &mut Vec<Object>) {
        if let Some(xf) = self.doormat() {
            let mesh = &self.mail.look;
            for k in 0..self.mail.waiting.len().min(3) {
                let f = Xf::yaw(k as f32 * 0.7, v3(k as f32 * 0.05, k as f32 * 0.008, k as f32 * 0.03));
                out.push(Object { mesh: mesh.clone(), xf: xf.then(f), tint: [1.0; 4], shadow: false, emissive: 0.0 });
            }
        }
    }
    pub fn save_mail(&self, m: &mut BTreeMap<String, String>) {
        let a = &self.mail;
        let list: Vec<String> = [u32::from(a.standing), a.round, a.paid, a.card, a.parcel, a.sent, a.got].into_iter().chain(a.waiting.iter().map(|k| *k as u32)).map(|v| v.to_string()).collect();
        m.insert("posta".into(), list.join(" "));
    }
    pub fn load_mail(&mut self, m: &BTreeMap<String, String>) {
        let v: Vec<u32> = crate::config::list(m, "posta").into_iter().map(|x| x as u32).collect();
        let waiting = v.iter().skip(7).map(|k| *k as usize).filter(|k| *k < LETTERS.len()).collect();
        let look = self.mail.look.clone();
        self.mail = Mail { standing: v.at(0) == 1, round: v.at(1), paid: v.at(2), card: v.at(3), parcel: v.at(4), sent: v.at(5), got: v.at(6), waiting, look };
        // A flat bought before the branch opened there is bought back.
        let w = self.world.clone();
        let taken = |id: &u32| w.posts.iter().any(|p| p.0 == *id);
        self.me.money += self.homes.iter().filter(|id| taken(id)).map(|id| crate::game::flat_price(*id)).sum::<i64>();
        self.homes.retain(|id| !taken(id));
    }
    /// Puts the player inside the street door with a letter at his feet.
    #[cfg(feature = "probe")]
    pub fn probe_doormat(&mut self) {
        self.family_flat();
        let id = self.homes.first().copied().unwrap_or(0);
        let Some(b) = self.search(&|b| b.id == id, self.home_door()) else { return println!("  no home") };
        self.riding = None;
        self.open_floor(&b, 0, false);
        self.mail.waiting = vec![0, 3];
        if let Some(f) = self.doormat() {
            self.me.pos = f.t - f.z * 0.7;
            self.me.look.y = -0.9;
            println!("  letter at {:?}", f.t.arr());
        }
    }
    #[cfg(feature = "probe")]
    pub fn probe_mail(&mut self) {
        let tell = |g: &Self, what: &str| {
            println!(
                "  {what}: day {} money {} bills {} standing {} waiting {:?} inbox {:?}",
                g.day,
                g.me.money,
                g.bills(),
                g.mail.standing,
                g.mail.waiting,
                g.cell.inbox.front().map(|t| t.body[1].clone())
            )
        };
        self.hour = 11.0;
        self.me.money = 3000;
        self.probe_debt(420.0);
        self.done.extend(["return".to_string(), "hearing".to_string()]);
        tell(self, "before");
        for act in [Buy::Standing, Buy::Card, Buy::Parcel] {
            self.answer_mail(act);
        }
        for _ in 0..8 {
            self.day += 1;
            self.run_mail();
            tell(self, "round");
        }
        let mut m = BTreeMap::new();
        self.save_mail(&mut m);
        self.load_mail(&m);
        tell(self, "loaded");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_settlement_has_one_branch() {
        let w = World::generate();
        assert_eq!(w.posts.len(), w.offices.len());
        for (id, name) in &w.posts {
            assert!(*id != HOUSE && w.offices.iter().all(|o| o.0 != *id), "{name}");
            let (x, y) = w.places.iter().find(|p| p.name == *name).map(|p| p.node).unwrap_or_default();
            let found = (-13..13).flat_map(|j| (-13..13).map(move |i| (i, j))).flat_map(|(i, j)| city::buildings(&w, (x + i, y + j))).find(|b| b.id == *id);
            assert!(found.is_some_and(|b| b.usage == Use::Post), "{name}");
        }
    }
}
