//! Conversations with the people about: who they are, what they remember of Selim, and what is said.
use crate::agents::{Mind, Person};
use crate::audio::{self, Snd};
use crate::city::Use;
use crate::config::{self, Act, Input, Settings};
use crate::game::Game;
use crate::game::HERO;
use crate::league::{self, CLUBS, Phase};
use crate::math::*;
use crate::neighbours::{Ask, PAINTS};
use crate::people::Dress;
use crate::ui::{Font, INK, OXIDE, PAPER, Ui, fade, tr};
use crate::world::{World, ci};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::OnceLock;

type Pair = [String; 2];
const WORDS: &str = include_str!("../assets/chat.mn");
const WOMEN: [&str; 18] = ["Ayla", "Sevgi", "Nurten", "Pelin", "Zeliha", "Esra", "Gülay", "Derya", "Meral", "Selma", "İpek", "Hatice", "Berna", "Tülay", "Nihal", "Sibel", "Güneş", "Asuman"];
const MEN: [&str; 18] = ["Cemil", "Orhan", "Levent", "Hakan", "Yusuf", "Mehmet", "Rıza", "Tolga", "Kadir", "Sinan", "Erdal", "Metin", "Volkan", "İsmail", "Uğur", "Ferit", "Bülent", "Sabri"];
const TRADES: [&str; 13] = ["baker", "fisher", "nurse", "teacher", "driver", "clerk", "student", "tailor", "electrician", "sailor", "cook", "gardener", "nightguard"];
/// Everything a heading in the word file may ask for.
#[cfg(test)]
const TAGS: [&str; 57] = [
    "warm",
    "formal",
    "short",
    "morning",
    "noon",
    "evening",
    "night",
    "rain",
    "hot",
    "cold",
    "named",
    "fond",
    "coldtie",
    "again",
    "keeper",
    "queue",
    "friendly",
    "reserved",
    "hasty",
    "mate",
    "hurt",
    "dirty",
    "shots",
    "village",
    "city",
    "sea",
    "far",
    "close",
    "headman",
    "studio",
    "cargo",
    "won",
    "lost",
    "drew",
    "neutral",
    "armed",
    "wanted",
    "bus",
    "retired",
    "farmer",
    "beekeeper",
    "market",
    "cafe",
    "clinic",
    "garage",
    "grill",
    "sweets",
    "police",
    "baker",
    "fisher",
    "nurse",
    "teacher",
    "driver",
    "clerk",
    "student",
    "tailor",
    "electrician",
];
/// Conditions that leave no room for small talk: with one of these, only the lines that ask for it will do.
const STRONG: [&str; 6] = ["coldtie", "armed", "wanted", "shots", "far", "close"];
/// Where people can send him.
const PLACES: [Use; 13] = [Use::Market, Use::Cafe, Use::Grill, Use::Clinic, Use::Garage, Use::Police, Use::Barber, Use::Clothes, Use::Phones, Use::Computers, Use::Post, Use::Headman, Use::Sweets];
/// Streets that share their people, in cells, and how many live there.
const QUARTER: i32 = 10;
const RESIDENTS: u32 = 44;
/// The least he can be liked before people turn away, and what makes a friend.
const COLD: f32 = -2.0;
const FOND: f32 = 5.0;
const KNOWN: usize = 160;

type Heading = (&'static str, Vec<(&'static str, bool)>);
struct Said {
    topic: &'static str,
    needs: Vec<(&'static str, bool)>,
    text: [&'static str; 2],
}
fn words() -> &'static [Said] {
    static ALL: OnceLock<Vec<Said>> = OnceLock::new();
    ALL.get_or_init(|| {
        let (mut out, mut head): (Vec<Said>, Heading) = (Vec::new(), ("", Vec::new()));
        for l in WORDS.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
            if let Some((t, e)) = l.strip_prefix("  ").and_then(|l| l.split_once(" | ")) {
                out.push(Said { topic: head.0, needs: head.1.clone(), text: [t.trim(), e.trim()] });
            } else {
                let mut w = l.split_whitespace();
                head = (w.next().unwrap_or(""), w.map(|t| t.strip_prefix('!').map_or((t, true), |t| (t, false))).collect());
            }
        }
        out
    })
}
/// Big letter at the start and after every full stop, for the parts filled in.
fn sentences(s: &str) -> String {
    let mut fresh = true;
    let turkish = tr("a", "b") == "a";
    s.chars()
        .flat_map(|c| {
            let up = fresh && c.is_alphabetic();
            fresh = matches!(c, '.' | '?' | '!') || fresh && !c.is_alphanumeric();
            if up && c == 'i' && turkish {
                vec!['İ']
            } else if up {
                c.to_uppercase().collect()
            } else {
                vec![c]
            }
        })
        .collect()
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Temper {
    #[default]
    Plain,
    Friendly,
    Reserved,
    Hasty,
}
/// What somebody has always been, read from the number they were born with.
#[derive(Clone, Copy, Debug)]
pub struct Nature {
    pub name: &'static str,
    pub temper: Temper,
    pub trade: &'static str,
    pub club: Option<usize>,
}
fn nature(soul: u32, female: bool, grey: bool, rural: bool, region: usize) -> Nature {
    let h = |k: u32| hash(soul ^ k) as usize;
    let list = if female { &WOMEN } else { &MEN };
    Nature {
        name: list.at(h(0x11) % list.len()),
        temper: [Temper::Plain, Temper::Friendly, Temper::Friendly, Temper::Reserved, Temper::Hasty, Temper::Plain].at(h(0x22) % 6),
        trade: if grey {
            "retired"
        } else if rural {
            if h(0x33).is_multiple_of(4) { "beekeeper" } else { "farmer" }
        } else {
            TRADES.at(h(0x33) % TRADES.len())
        },
        club: (h(0x44) % 3 < 2).then_some(region * 2 + h(0x44) % 3),
    }
}

/// What somebody remembers of Selim.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Tie {
    warm: f32,
    named: bool,
    /// In hours since the first day.
    last: f32,
}
impl Tie {
    /// Bad blood thins with the days; friendship keeps.
    fn now(self, hours: f32) -> Self {
        let days = ((hours - self.last) / 24.0).max(0.0);
        Self { warm: if self.warm < 0.0 { (self.warm + days * 0.7).min(0.0) } else { self.warm }, ..self }
    }
}
/// How a manner of speaking sits with somebody.
fn taste(t: Temper, tone: usize) -> f32 {
    match (t, tone) {
        (Temper::Friendly, 0) | (Temper::Reserved, 1) => 1.0,
        (Temper::Plain, 0) | (Temper::Hasty, 2) => 0.6,
        (Temper::Reserved, 2) => -1.2,
        (Temper::Friendly, 2) => -0.6,
        (Temper::Reserved, 0) => -0.3,
        (Temper::Hasty, 0) | (Temper::Plain, 2) => -0.1,
        _ => 0.3,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Topic {
    Hello,
    How,
    Way,
    Work,
    Trade,
    Area,
    Match,
    Name,
    Sorry,
    Bye,
    /// One of [`PLACES`], or the nearest stop past their end.
    To(usize),
    Never,
    /// Between neighbours: a glass of tea, a hand, something brought back, the colour of the hall.
    Tea,
    Help,
    Hand,
    Vote,
    Pick(usize),
    Yes,
    No,
}
impl Topic {
    fn key(self) -> &'static str {
        match self {
            Self::Hello => "hello",
            Self::How => "how",
            Self::Way => "way",
            Self::Work => "work",
            Self::Trade => "trade",
            Self::Area => "area",
            Self::Match => "match",
            Self::Name => "name",
            Self::Sorry => "sorry",
            Self::Bye | Self::Never => "bye",
            Self::To(_) => "way",
            Self::Tea => "tea",
            Self::Help => "help",
            Self::Hand => "hand",
            Self::Vote | Self::Pick(_) => "vote",
            Self::Yes => "yes",
            Self::No => "no",
        }
    }
}
/// What can be brought up next: at most three subjects and a goodbye.
fn subjects(said: &[Topic], cold: bool, named: bool, played: bool) -> Vec<Topic> {
    use Topic::{Area, Bye, Hello, How, Match, Name, Sorry, Trade, Way, Work};
    let open = |t: &Topic| !said.contains(t);
    let mut out: Vec<Topic> = Vec::new();
    if cold {
        out.push(Sorry);
    }
    out.push(Hello);
    if !open(&Hello) || cold && !open(&Sorry) {
        out.push(How);
        if !open(&How) {
            if !named {
                out.push(Name);
            }
            if played {
                out.push(Match);
            }
            out.extend([Trade, Area]);
        }
    }
    out.retain(open);
    // Directions can be asked for again and again.
    let asks: Vec<Topic> = [Way, Work].into_iter().filter(|t| *t == Way || open(t)).collect();
    out.truncate(3 - asks.len().min(if out.is_empty() || open(&Hello) { 2 } else { 1 }));
    out.extend(asks);
    out.truncate(3);
    out.push(Bye);
    out
}

struct Talk {
    id: u32,
    soul: u32,
    nature: Nature,
    tone: usize,
    cursor: usize,
    /// What Selim could say now, with the words he would use.
    menu: Vec<(Topic, Pair)>,
    said: Vec<Topic>,
    /// What he has just been asked for.
    ask: Option<Ask>,
    queue: VecDeque<(bool, Pair)>,
    /// Which way the arm points while the way is told.
    point: Option<V2>,
    over: bool,
    age: f32,
    health: f32,
}
#[derive(Default)]
pub struct Folk {
    ties: BTreeMap<u32, Tie>,
    gone: BTreeSet<u32>,
    talk: Option<Talk>,
    /// Lines heard lately, so nobody repeats them.
    heard: VecDeque<usize>,
    /// Who has just walked on, and for how long they are left alone.
    passed: (u32, f32),
    /// Seconds for which people still speak of shots.
    pub shots: f32,
}
impl Folk {
    pub fn talking(&self) -> bool {
        self.talk.is_some()
    }
    pub fn partner(&self) -> Option<u32> {
        self.talk.as_ref().map(|t| t.id)
    }
    /// They know each other by name now.
    pub fn meet(&mut self, soul: u32) {
        self.ties.entry(soul).or_default().named = true;
    }
    pub fn please(&mut self, soul: u32, by: f32) {
        self.ties.entry(soul).or_default().warm += by;
    }
    /// Remembers a blow; the dead do not come back.
    pub fn struck(&mut self, soul: u32, dead: bool, hours: f32) {
        if soul == 0 {
            return;
        }
        if dead {
            self.gone.insert(soul);
            self.ties.remove(&soul);
        } else {
            let t = self.ties.entry(soul).or_default();
            (t.warm, t.last) = (t.warm.min(0.0) - 5.0, hours);
        }
    }
    fn keep(&mut self) {
        while self.ties.len() > KNOWN {
            // Whoever matters least is forgotten first.
            let Some(k) = self.ties.iter().min_by(|a, b| (a.1.named, a.1.last).partial_cmp(&(b.1.named, b.1.last)).unwrap_or(std::cmp::Ordering::Equal)).map(|t| *t.0) else { return };
            self.ties.remove(&k);
        }
    }
}

impl Game {
    /// Somebody who lives around `p` and is not out already.
    pub fn neighbour_at(&mut self, p: V2) -> u32 {
        let (i, j) = World::cell_of(p);
        let block = (i.div_euclid(QUARTER), j.div_euclid(QUARTER));
        let resident = |k: u32| hash2(block.0, block.1, 0x50_0000 + k) | 1;
        let friends: Vec<u32> = if self.rng.chance(0.3) { (0..RESIDENTS).map(resident).filter(|s| self.folk.ties.contains_key(s)).collect() } else { Vec::new() };
        for n in 0..8 {
            let s = match friends.get(self.rng.below(friends.len().max(1))) {
                Some(s) if n < 2 => *s,
                _ => resident(self.rng.below(RESIDENTS as usize) as u32),
            };
            if !self.folk.gone.contains(&s) && self.people.iter().all(|p| p.soul != s) {
                return s;
            }
        }
        self.rng.u32() | 1
    }
    fn listener(&self) -> Option<&Person> {
        let (me, look) = (self.me.pos, heading(self.me.look.x));
        let indoors = self.room.is_some();
        self.people
            .iter()
            .filter(|p| {
                p.alive() && p.soul != 0 && p.inside == indoors && !p.script && p.dress == Dress::Civil && (matches!(p.mind, Mind::Walk | Mind::Stand) || p.mind == Mind::Queue && p.path.is_empty())
            })
            .filter(|p| {
                let d = p.pos - me;
                d.xz().len() < 1.9 && d.y.abs() < 1.6 && d.xz().at(0.0).norm().dot(look) > 0.55
            })
            .min_by(|a, b| (a.pos - me).len2().total_cmp(&(b.pos - me).len2()))
    }
    /// Whether somebody is a woman, and grey.
    pub fn looks(&self, p: &Person) -> (bool, bool) {
        let [r, g, b, _] = p.palette[4];
        (self.bodies.get(p.body).is_some_and(|b| b.female), r > 0.5 && (r - b).abs() < 0.04 && (r - g).abs() < 0.03)
    }
    fn natured(&self, p: &Person) -> Nature {
        if let Some(n) = self.block.nature(p.soul) {
            return n;
        }
        let (female, grey) = self.looks(p);
        let (i, j) = World::cell_of(p.pos.xz());
        let rural = !crate::world::is_city(self.world.owner.at(ci(i, j)));
        nature(p.soul, female, grey, rural, self.region(p.pos.xz()))
    }
    fn tie(&self, soul: u32) -> Tie {
        self.folk.ties.get(&soul).copied().unwrap_or_default().now(self.hours())
    }
    fn label(p: &Person) -> [&'static str; 2] {
        match p.mind {
            _ if p.tenant => ["Komşu", "Neighbour"],
            Mind::Keeper => ["Esnaf", "Shopkeeper"],
            Mind::Queue => ["Yolcu", "Passenger"],
            _ => ["Yoldan geçen", "Passer-by"],
        }
    }
    pub fn called(&self, p: &Person) -> String {
        if self.tie(p.soul).named { self.natured(p).name.into() } else { tr(Self::label(p)[0], Self::label(p)[1]).into() }
    }
    /// The last result of a club, if people still talk about it.
    fn result(&self, club: usize) -> Option<(String, std::cmp::Ordering)> {
        let now = league::current(self.day, self.hour);
        [now, now.wrapping_sub(1)].into_iter().filter(|n| *n < u32::MAX / 2).find_map(|n| {
            let phase = league::phase(n, self.day, self.hour);
            let fresh = matches!(phase, Phase::Over(m) if m < 60.0 * 40.0);
            let g = (0..3).find(|g| [league::fixture(n, *g).0, league::fixture(n, *g).1].contains(&club)).filter(|_| fresh)?;
            let ((a, b), [x, y]) = (league::fixture(n, g), league::score(n, g, phase));
            let name = |c: usize| CLUBS.get(c).map_or("", |c| c.name);
            Some((format!("{} {x}-{y} {}", name(a), name(b)), if a == club { x.cmp(&y) } else { y.cmp(&x) }))
        })
    }
    /// What holds here and now, as the headings of the word file ask for it.
    fn moment(&self, p: &Person, n: &Nature, tone: usize) -> Vec<&'static str> {
        let tie = self.tie(p.soul);
        let own = {
            let (i, j) = World::cell_of(p.pos.xz());
            self.world.owner.at(ci(i, j))
        };
        let warm = self.temperature();
        let usage = self.room.as_ref().filter(|_| p.mind == Mind::Keeper).map_or("", |r| match r.building.usage {
            Use::Market => "market",
            Use::Cafe => "cafe",
            Use::Clinic => "clinic",
            Use::Garage => "garage",
            Use::Grill => "grill",
            Use::Sweets => "sweets",
            Use::Police => "police",
            _ => "",
        });
        let day = match self.hour {
            h if (6.0..11.0).contains(&h) => "morning",
            h if (11.0..17.0).contains(&h) => "noon",
            h if (17.0..22.0).contains(&h) => "evening",
            _ => "night",
        };
        let score = n.club.and_then(|c| self.result(c)).map_or("neutral", |r| match r.1 {
            std::cmp::Ordering::Greater => "won",
            std::cmp::Ordering::Less => "lost",
            std::cmp::Ordering::Equal => "drew",
        });
        let temper = match n.temper {
            Temper::Plain => "",
            Temper::Friendly => "friendly",
            Temper::Reserved => "reserved",
            Temper::Hasty => "hasty",
        };
        let outside = !p.inside;
        let keeper = p.mind == Mind::Keeper;
        let mut out = vec![["warm", "formal", "short"].at(tone), day, score, temper, usage, if keeper { "keeper" } else { n.trade }];
        out.extend(
            [
                ("rain", outside && self.weather.rain > 0.2),
                ("hot", outside && warm > 24.5 && day == "noon"),
                ("cold", outside && warm < 9.0),
                ("named", tie.named),
                ("fond", tie.warm >= FOND),
                ("coldtie", tie.warm <= COLD),
                ("again", tie.last > 0.0 && self.hours() - tie.last < 2.0),
                ("queue", p.mind == Mind::Queue),
                ("tenant", p.tenant),
                ("stairs", p.tenant && p.vel.len() > 0.0),
                ("inside", p.tenant && self.room.as_ref().is_some_and(|r| r.inside_unit(p.pos).is_some())),
                ("mate", self.mate.with),
                ("hurt", self.me.hp < 40.0),
                ("dirty", self.utility.grime > 0.65),
                ("shots", self.folk.shots > 0.0),
                ("village", !crate::world::is_city(own) && !crate::world::is_town(own)),
                ("city", crate::world::is_city(own)),
                ("sea", outside && self.world.height(p.pos.xz()) < 4.0),
                ("armed", self.me.weapon > 0),
                ("wanted", self.wanted > 0),
            ]
            .into_iter()
            .filter(|t| t.1)
            .map(|t| t.0),
        );
        out
    }
    /// Picks a line on a topic: the closer it fits the moment the likelier, and not one heard lately.
    fn phrase(&mut self, topic: &str, tags: &[&str], fill: &[(&str, [String; 2])]) -> Pair {
        let mut fits: Vec<(usize, f32)> = words()
            .iter()
            .enumerate()
            .filter(|(_, l)| l.topic == topic && l.needs.iter().all(|(t, want)| tags.contains(t) == *want))
            .map(|(i, l)| (i, 1.0 + 3.0 * l.needs.iter().filter(|n| n.1).count() as f32))
            .collect();
        let grave = |k: usize| words().get(k).is_some_and(|l| l.needs.iter().any(|(t, want)| *want && STRONG.contains(t)));
        if fits.iter().any(|x| grave(x.0)) {
            fits.retain(|x| grave(x.0));
        }
        let fresh: Vec<(usize, f32)> = fits.iter().filter(|(i, _)| !self.folk.heard.contains(i)).copied().collect();
        let from = if fresh.is_empty() { fits } else { fresh };
        let mut roll = self.rng.f() * from.iter().map(|x| x.1).sum::<f32>();
        let Some(k) = from
            .iter()
            .find(|x| {
                roll -= x.1;
                roll <= 0.0
            })
            .or(from.last())
            .map(|x| x.0)
        else {
            return Pair::default();
        };
        if !topic.starts_with("me.") {
            self.folk.heard.push_back(k);
            if self.folk.heard.len() > 48 {
                self.folk.heard.pop_front();
            }
        }
        let text = words().get(k).map_or([""; 2], |l| l.text);
        std::array::from_fn(|side| {
            let s = fill.iter().fold(text.at(side).to_owned(), |s, (k, v)| s.replace(&format!("{{{k}}}"), v.get(side).map_or("", String::as_str)));
            sentences(&s)
        })
    }
    /// Offers to talk to whoever is in front; true when it takes the key.
    pub fn accost(&mut self, key: &str, hit: bool) -> bool {
        if self.film.is_some() || self.script.is_some() && self.line.is_some() || self.me.swim || self.mission_near().is_some() {
            return false;
        }
        let Some(p) = self.listener().filter(|p| self.folk.passed.0 != p.id) else { return false };
        let (id, who) = (p.id, self.called(p));
        self.prompt = Some(format!("{key}  {}: {who}", tr("Konuş", "Talk")));
        if hit {
            self.greet(id);
        }
        true
    }
    /// Stops somebody for a talk, unless they would rather not.
    pub fn greet(&mut self, id: u32) {
        let Some(p) = self.people.iter().find(|p| p.id == id) else { return };
        let n = self.natured(p);
        let (soul, tie, who) = (p.soul, self.tie(p.soul), self.called(p));
        let tags = self.moment(p, &n, 0);
        let mood = unit(hash(soul ^ (self.hours() * 0.5) as u32));
        let has = |t: &str| tags.contains(&t);
        let chance = if ["armed", "wanted", "shots"].iter().any(|t| has(t)) {
            1.0
        } else if tie.warm <= COLD {
            0.4
        } else if tie.warm >= FOND || p.mind == Mind::Queue || p.tenant {
            0.0
        } else if n.temper == Temper::Hasty && (has("rain") || has("night")) {
            0.6
        } else {
            0.07
        };
        if p.mind != Mind::Keeper && mood < chance {
            let says = self.phrase("refuse", &tags, &[]);
            self.folk.passed = (id, 25.0);
            self.speak_line(who, says);
            return;
        }
        let ask = self.errand_of(id);
        let queue = ask.map(|a| (false, self.phrase("ask", &[a.tag()], &[]))).into_iter().collect();
        self.folk.talk = Some(Talk { id, soul, nature: n, tone: 0, cursor: 0, menu: Vec::new(), said: Vec::new(), ask, queue, point: None, over: false, age: 0.0, health: self.me.hp });
        self.line = None;
        if ask.is_none() {
            self.offer();
        }
        audio::ui(Snd::Click);
    }
    /// Lays out what Selim could say next.
    fn offer(&mut self) {
        let Some(t) = &self.folk.talk else { return };
        let (id, tone, nature, said, ask) = (t.id, t.tone, t.nature, t.said.clone(), t.ask);
        let Some(p) = self.people.iter().find(|p| p.id == id) else { return };
        let (tie, tags) = (self.tie(p.soul), self.moment(p, &nature, tone));
        let own = if said.contains(&Topic::Hello) { self.neighbourly(p.soul) } else { Vec::new() };
        let menu: Vec<(Topic, Pair)> = if let Some(a) = ask {
            [Topic::Yes, Topic::No].map(|k| (k, self.phrase(&format!("me.{}", k.key()), &[a.tag()], &[]))).into()
        } else if said.last() == Some(&Topic::Vote) {
            PAINTS.iter().enumerate().map(|(k, p)| (Topic::Pick(k), p.0.map(String::from))).collect()
        } else if said.last() == Some(&Topic::Way) {
            (0..=PLACES.len())
                .map(|k| (Topic::To(k), PLACES.get(k).map_or(["Otobüs durağı", "Bus stop"], |u| crate::game::usage_name(*u)).map(String::from)))
                .chain([(Topic::Never, ["Boş ver, bulurum.".into(), "Never mind, I'll find it.".into()])])
                .collect()
        } else {
            let played = nature.club.is_some_and(|c| self.result(c).is_some());
            let name = [("name", [nature.name.to_owned(), nature.name.to_owned()])];
            let tags: Vec<&str> = tags.into_iter().chain(self.favour_tag()).collect();
            let mut all = subjects(&said, tie.warm <= COLD, tie.named, played);
            let own: Vec<Topic> = own.into_iter().filter(|t| !said.contains(t)).take(3).collect();
            if !own.is_empty() {
                all.retain(|t| !matches!(t, Topic::Way | Topic::Work));
                all.truncate(2);
                all.retain(|t| *t != Topic::Bye);
                all.extend(own);
                all.push(Topic::Bye);
            }
            all.into_iter().map(|k| (k, self.phrase(&format!("me.{}", k.key()), &tags, &name))).collect()
        };
        if let Some(t) = &mut self.folk.talk {
            t.cursor = t.cursor.min(menu.len().saturating_sub(1));
            t.menu = menu;
        }
    }
    /// Nearest of the places people can point to, by name.
    fn sought(&self, k: usize) -> Option<(V2, [&'static str; 2])> {
        match PLACES.get(k) {
            Some(u) => self.nearest_of(*u).map(|b| (b.door_pos().xz(), crate::game::usage_name(*u))),
            None => {
                let here = self.me.pos.xz();
                let stops = self.streamer.around(here, 3).flat_map(|t| &t.stops).map(|s| s.0.xz());
                stops.min_by(|a, b| (*a - here).len2().total_cmp(&(*b - here).len2())).map(|p| (p, ["Otobüs durağı", "Bus stop"]))
            }
        }
    }
    fn chosen(&mut self) {
        let Some(t) = &mut self.folk.talk else { return };
        let Some((topic, mine)) = t.menu.get(t.cursor).cloned() else { return };
        let asked = t.ask.take();
        let (id, soul, tone, nature) = (t.id, t.soul, t.tone, t.nature);
        t.said.push(topic);
        t.menu.clear();
        t.cursor = 0;
        t.point = None;
        audio::ui(Snd::Click);
        let hours = self.hours();
        let mut tie = self.tie(soul);
        let Some(p) = self.people.iter().find(|p| p.id == id) else { return };
        // Answers go by how things stood before this was said.
        let mut tags = self.moment(p, &nature, tone);
        let district = self.world.district(p.pos.xz());
        let same = |s: &str| [s.to_owned(), s.to_owned()];
        let mut fill = vec![("name", same(nature.name)), ("district", same(district))];
        let mut key = topic.key();
        let taste = taste(nature.temper, tone);
        match topic {
            Topic::Sorry => tie.warm = (tie.warm + if tone == 2 { 1.2 } else { 3.0 }).min(0.5),
            Topic::Hello => tie.warm += taste,
            _ => tie.warm += taste * 0.4,
        }
        let mut point = None;
        let mut wish = None;
        match topic {
            Topic::Tea | Topic::Help | Topic::Hand | Topic::Vote => {
                self.folk.ties.insert(soul, tie);
                let (k, more, ask) = self.neighbour_reply(topic, soul);
                tags.retain(|t| *t != "inside");
                tags.extend(more);
                (key, wish) = (k, ask);
                tie = self.tie(soul);
            }
            Topic::Pick(k) => {
                self.cast_vote(k);
                key = "voted";
            }
            Topic::Yes | Topic::No => {
                if let Some(a) = asked {
                    self.answer_ask(a, topic == Topic::Yes, soul);
                    tags.push(a.tag());
                    tie = self.tie(soul);
                }
                key = if topic == Topic::Yes { "okay" } else { "pity" };
            }
            Topic::Way => key = "ways",
            Topic::Name if tie.warm <= COLD => key = "noname",
            Topic::Name => tie.named = true,
            Topic::Match => {
                if let (Some((s, _)), Some(c)) = (nature.club.and_then(|c| self.result(c)), nature.club.and_then(|c| CLUBS.get(c))) {
                    fill.extend([("score", same(&s)), ("club", same(c.name))]);
                }
            }
            Topic::Work => {
                let kind = if tie.warm <= COLD { 2 } else { hash(soul ^ self.day) % 3 };
                let to = match kind {
                    0 => self.nearest_of(Use::Headman),
                    1 => self.nearest_of(Use::Studio),
                    _ => None,
                };
                tags.push(if to.is_none() { "cargo" } else { ["headman", "studio"].at(kind as usize) });
                if let Some(b) = to {
                    self.way = Some(b.door_pos().xz());
                    point = self.way;
                }
            }
            Topic::To(k) => match self.sought(k) {
                Some((at, name)) => {
                    let d = at - self.me.pos.xz();
                    let far = d.len();
                    let round = if far > 1000.0 { format!("{:.1} km", far / 1000.0) } else { format!("{:.0} m", (far / 10.0).round().max(1.0) * 10.0) };
                    let (f, r) = (d.norm().dot(heading(self.me.look.x).xz()), d.norm().dot(heading(self.me.look.x).xz().perp()));
                    let side = if f > 0.7 {
                        ["ileride", "straight ahead"]
                    } else if f < -0.7 {
                        ["arka tarafta", "behind you"]
                    } else if r > 0.0 {
                        ["sağ tarafta", "to the right"]
                    } else {
                        ["sol tarafta", "to the left"]
                    };
                    tags.extend([("far", far > 900.0), ("close", far < 60.0)].into_iter().filter(|t| t.1).map(|t| t.0));
                    fill.extend([("place", name.map(String::from)), ("side", side.map(String::from)), ("far", [round.replace('.', ","), round])]);
                    self.way = Some(at);
                    point = Some(at);
                }
                None => key = "nowhere",
            },
            _ => {}
        }
        tie.last = hours;
        let reply = if topic == Topic::Never { None } else { Some(self.phrase(key, &tags, &fill)) };
        self.folk.ties.insert(soul, tie);
        self.folk.keep();
        let mine = if let Topic::To(_) | Topic::Pick(_) = topic { mine.map(|m| m + ".") } else { mine };
        let patience = if nature.temper == Temper::Hasty { 4 } else { 9 };
        let parting = (topic != Topic::Bye && self.folk.talk.as_ref().is_some_and(|t| t.said.len() >= patience) && topic != Topic::Way && topic != Topic::Vote && wish.is_none())
            .then(|| self.phrase("bye", &tags, &fill));
        if let Some(t) = &mut self.folk.talk {
            t.point = point;
            t.ask = wish;
            let came = matches!(topic, Topic::Yes | Topic::No) && asked.is_some_and(|a| matches!(a, Ask::Ashure | Ask::Noise));
            t.over = topic == Topic::Bye || parting.is_some() || came || topic == Topic::Tea && tags.contains(&"doorway");
            t.queue.push_back((true, mine));
            t.queue.extend(reply.into_iter().chain(parting).map(|r| (false, r)));
        }
    }
    /// Lets go of whoever he was talking to.
    pub fn part_ways(&mut self) {
        if let Some(t) = self.folk.talk.take() {
            self.folk.passed = (t.id, 6.0);
            if let Some(p) = self.people.iter_mut().find(|p| p.id == t.id) {
                p.heed = 0.0;
            }
        }
    }
    pub fn run_folk(&mut self, input: &Input, set: &Settings, dt: f32) {
        self.folk.shots = (self.folk.shots - dt).max(0.0);
        self.folk.passed.1 -= dt;
        if self.folk.passed.1 <= 0.0 {
            self.folk.passed.0 = 0;
        }
        let Some(t) = &mut self.folk.talk else { return };
        t.age += dt;
        let (id, soul, point, age, hurt, pending, over, tone) = (t.id, t.soul, t.point, t.age, self.me.hp < t.health - 0.5, !t.queue.is_empty(), t.over, t.tone);
        let me = self.me.pos;
        let speaking = self.line.as_ref().is_some_and(|l| l.who != HERO);
        let Some(p) = self.people.iter_mut().find(|p| p.id == id && p.alive() && !matches!(p.mind, Mind::Flee | Mind::Dead) && (p.pos - me).len() < 3.4).filter(|_| !hurt && self.film.is_none())
        else {
            return self.part_ways();
        };
        let bus = p.mind == Mind::Queue && !p.path.is_empty() && (p.path.front().is_some_and(|q| (*q - p.pos.xz()).len() > 1.2));
        p.heed = 0.3;
        let local = point.map(|q| Xf::yaw(p.yaw, V3::default()).inv_dir((q - p.pos.xz()).norm().at(0.0)));
        if let Some(d) = local {
            p.anim.reach = v3(0.2 + d.x * 0.5, 1.38, (d.z * 0.5).min(0.05) - 0.08);
        }
        p.anim.pull = approach(p.anim.pull, f32::from(local.is_some() && speaking), dt * 3.0);
        let (at, nature) = (p.pos, t.nature);
        let to = (at - me).xz();
        self.me.vel = V3::default();
        self.me.yaw = wrap_angle(self.me.yaw + wrap_angle(yaw_of(to.at(0.0)) - self.me.yaw) * (1.0 - (-7.0 * dt).exp()));
        if age < 0.8 {
            let turn = wrap_angle(yaw_of(to.at(0.0)) - self.me.look.x);
            self.me.look.x = wrap_angle(self.me.look.x + turn * (1.0 - (-4.0 * dt).exp()));
        }
        self.me.anim.step(V2::default(), dt);
        if bus && !over {
            let tags = ["bus"];
            let says = self.phrase("bye", &tags, &[]);
            let who = self.people.iter().find(|p| p.id == id).map(|p| self.called(p)).unwrap_or_default();
            self.speak_line(who, says);
            return self.part_ways();
        }
        let next = input.pressed(set, Act::Use) || input.pressed(set, Act::Fire) || input.key(0x0D);
        if self.line.is_some() {
            if next && age > 0.3 && self.line.as_ref().is_some_and(|l| l.left > 0.15) {
                self.line = None;
                audio::speak(None);
            } else {
                return;
            }
        }
        if pending {
            let Some((mine, text)) = self.folk.talk.as_mut().and_then(|t| t.queue.pop_front()) else { return };
            let named = self.tie(soul).named;
            let who = match self.people.iter().find(|p| p.id == id) {
                _ if mine => HERO.to_owned(),
                _ if named => nature.name.to_owned(),
                Some(p) => tr(Self::label(p)[0], Self::label(p)[1]).to_owned(),
                None => String::new(),
            };
            self.speak_line(who, text);
            return;
        }
        if over {
            return self.part_ways();
        }
        if self.folk.talk.as_ref().is_some_and(|t| t.menu.is_empty()) {
            return self.offer();
        }
        if input.key(0x1B) || input.pressed(set, Act::Enter) || input.pressed(set, Act::Aim) || input.pad_key(0x2000) {
            return self.part_ways();
        }
        let step = i32::from(input.pressed(set, Act::Back) || input.key(0x28) || input.pad_key(2) || input.wheel < 0)
            - i32::from(input.pressed(set, Act::Forward) || input.key(0x26) || input.pad_key(1) || input.wheel > 0);
        let sway = i32::from(input.pressed(set, Act::Right) || input.key(0x27) || input.pad_key(8)) - i32::from(input.pressed(set, Act::Left) || input.key(0x25) || input.pad_key(4));
        let Some(t) = &mut self.folk.talk else { return };
        let list = t.said.last() == Some(&Topic::Way);
        if step != 0 {
            t.cursor = (t.cursor as i32 + step).rem_euclid(t.menu.len().max(1) as i32) as usize;
            audio::ui(Snd::Tick);
        }
        if sway != 0 && !list {
            t.tone = (tone as i32 + sway).rem_euclid(3) as usize;
            audio::ui(Snd::Tick);
            return self.offer();
        }
        let digit = (0..t.menu.len().min(9)).find(|k| input.key(0x31 + *k as i32));
        if let Some(k) = digit {
            t.cursor = k;
        }
        if next || digit.is_some() {
            self.chosen();
        }
    }
    pub fn save_folk(&self, m: &mut BTreeMap<String, String>) {
        let ties = self.folk.ties.iter().map(|(s, t)| format!("{s} {} {} {}", t.warm, u8::from(t.named), t.last));
        m.insert("folk".into(), ties.collect::<Vec<_>>().join(";"));
        m.insert("folk_gone".into(), self.folk.gone.iter().map(ToString::to_string).collect::<Vec<_>>().join(" "));
    }
    pub fn load_folk(&mut self, m: &BTreeMap<String, String>) {
        let get = |k: &str| m.get(k).map_or("", String::as_str);
        let tie = |r: &str| {
            let mut w = r.split_whitespace();
            let soul = w.next()?.parse().ok()?;
            Some((soul, Tie { warm: w.next()?.parse().ok()?, named: w.next()? == "1", last: w.next()?.parse().ok()? }))
        };
        self.folk = Folk { ties: get("folk").split(';').filter_map(tie).collect(), gone: get("folk_gone").split_whitespace().filter_map(|s| s.parse().ok()).collect(), ..Folk::default() };
    }
    /// Brings somebody before Selim for a talk.
    #[cfg(feature = "probe")]
    pub fn probe_folk(&mut self, soul: u32) {
        let at = self.me.pos + heading(self.me.look.x) * 1.3;
        let (id, soul) = (self.next_id(), soul | 1);
        self.people.retain(|p| p.soul != soul);
        let mut p = Person::new(id, Dress::Civil, soul, at.xz().at(self.world.ground(at.xz()).0), self.bodies.len());
        (p.soul, p.mind, p.timer) = (soul, Mind::Stand, 600.0);
        println!("  {:?} {:?}", self.natured(&p), self.tie(soul));
        self.people.push(p);
    }
}

/// What Selim can say, and in which manner.
pub fn panel(u: &mut Ui, g: &Game, set: &Settings, [w, h]: [f32; 2]) {
    let Some(t) = g.folk.talk.as_ref().filter(|t| !t.menu.is_empty() && g.line.is_none() && t.queue.is_empty()) else { return };
    let Some(p) = g.people.iter().find(|p| p.id == t.id) else { return };
    const ROW: f32 = 34.0;
    let list = t.said.last() == Some(&Topic::Way);
    // Long lists slide along with the cursor.
    let shown = t.menu.len().min(6);
    let from = t.cursor.saturating_sub(shown - 1).min(t.menu.len() - shown);
    let width = t.menu.iter().map(|m| u.measure(Font::Text, tr(&m.1[0], &m.1[1]))).fold(420.0, f32::max) + 44.0;
    let (x, y) = ((w - width) * 0.5, h - 72.0 - shown as f32 * ROW);
    u.rect(x, y - 34.0, width, 34.0 + shown as f32 * ROW + 30.0, fade(PAPER, 0.95));
    u.rect(x, y - 34.0, 4.0, 34.0 + shown as f32 * ROW + 30.0, OXIDE);
    let end = u.text(Font::Label, x + 22.0, y - 28.0, &g.called(p), INK);
    let tie = g.tie(t.soul);
    let standing = match tie {
        t if t.warm <= COLD => tr("sana kırgın", "holds a grudge"),
        t if t.warm >= FOND => tr("dostun", "a friend"),
        t if t.named => tr("tanışıyorsunuz", "you know each other"),
        t if t.last > 0.0 => tr("göz aşinalığı", "a familiar face"),
        _ => tr("yabancı", "a stranger"),
    };
    u.text(Font::Tiny, x + 22.0 + end + 12.0, y - 23.0, standing, if tie.warm <= COLD { OXIDE } else { fade(INK, 0.6) });
    if list {
        let s = format!("{} / {}", t.cursor + 1, t.menu.len());
        u.text(Font::Tiny, x + width - 16.0 - u.measure(Font::Tiny, &s), y - 23.0, &s, fade(INK, 0.6));
    } else {
        let mut at = x + width - 16.0;
        for (i, s) in [tr("Kısa", "Short"), tr("Resmî", "Formal"), tr("Sıcak", "Warm")].into_iter().enumerate() {
            let on = 2 - i == t.tone;
            let sw = u.measure(Font::Tiny, s);
            at -= sw;
            u.text(Font::Tiny, at, y - 23.0, s, if on { INK } else { fade(INK, 0.45) });
            if on {
                u.rect(at, y - 6.0, sw, 2.0, OXIDE);
            }
            at -= 16.0;
        }
    }
    for (k, (_, s)) in t.menu.iter().enumerate().skip(from).take(shown) {
        let y = y + (k - from) as f32 * ROW;
        let on = k == t.cursor;
        if on {
            u.rect(x + 4.0, y, width - 4.0, ROW, INK);
        }
        u.text(Font::Text, x + 22.0, y + 5.0, tr(&s[0], &s[1]), if on { PAPER } else { INK });
    }
    let key = |a: Act| config::key_name(set.key(a));
    let mut help = format!("{}: {}    {}: {}", key(Act::Use), tr("söyle", "say"), key(Act::Enter), tr("ayrıl", "leave"));
    if !list {
        help = format!("{help}    {} {}: {}", key(Act::Left), key(Act::Right), tr("tavır", "manner"));
    }
    u.text(Font::Tiny, x + 22.0, y + shown as f32 * ROW + 7.0, &help, fade(INK, 0.75));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_has_both_languages_and_known_conditions() {
        let more = ["sailor", "cook", "gardener", "nightguard", "tenant", "stairs", "inside", "doorway", "watered", "key", "parcel", "boxes", "ashure", "noise"];
        let topics = [
            "hello", "how", "ways", "way", "nowhere", "work", "trade", "area", "match", "name", "noname", "sorry", "bye", "refuse", "tea", "teanot", "help", "helpnone", "ask", "yes", "no", "okay",
            "pity", "hand", "vote", "votes", "voted",
        ];
        for l in words() {
            assert!(l.text.iter().all(|t| t.len() > 2 && t.matches('{').count() == t.matches('}').count()), "{:?}", l.text);
            assert!(topics.contains(&l.topic.trim_start_matches("me.")), "{}", l.topic);
            for (t, _) in &l.needs {
                assert!(TAGS.contains(t) || more.contains(t), "{t}");
            }
        }
        assert!(words().len() > 180, "{}", words().len());
        let lines = WORDS.lines().filter(|l| l.starts_with("  ")).count();
        assert_eq!(lines, words().len());
    }
    #[test]
    fn there_is_always_something_to_say() {
        let hit = |topic: &str, tags: &[&str]| words().iter().any(|l| l.topic == topic && l.needs.iter().all(|(t, w)| tags.contains(t) == *w));
        for tone in ["warm", "formal", "short"] {
            for day in ["morning", "noon", "evening", "night"] {
                for t in [
                    "me.hello", "me.how", "me.way", "me.work", "me.trade", "me.area", "me.match", "me.name", "me.sorry", "me.bye", "hello", "how", "ways", "way", "area", "name", "sorry", "bye",
                    "refuse", "nowhere", "noname",
                ] {
                    assert!(hit(t, &[tone, day]), "{t} {tone} {day}");
                }
            }
        }
        for t in TRADES.into_iter().chain(["retired", "farmer", "beekeeper", "keeper"]) {
            assert!(hit("trade", &[t]), "{t}");
        }
        for t in ["market", "cafe", "clinic", "garage", "grill", "sweets", "police"] {
            assert!(hit("trade", &["keeper", t]), "{t}");
        }
        assert!(["headman", "studio", "cargo"].iter().all(|t| hit("work", &[t])) && ["won", "lost", "drew", "neutral"].iter().all(|t| hit("match", &[t])));
    }
    #[test]
    fn subjects_come_in_order_and_never_run_out() {
        use Topic::{Bye, Hello, How, Name, Sorry, Way, Work};
        assert_eq!(subjects(&[], false, false, false), [Hello, Way, Work, Bye]);
        assert_eq!(subjects(&[], true, false, false).first(), Some(&Sorry));
        assert!(subjects(&[Hello, How], false, false, false).contains(&Name));
        assert!(!subjects(&[Hello, How], false, true, false).contains(&Name));
        let mut said = Vec::new();
        for _ in 0..12 {
            let s = subjects(&said, false, false, true);
            assert!((1..=4).contains(&s.len()) && s.last() == Some(&Bye), "{s:?}");
            said.extend(s.iter().find(|t| !matches!(**t, Bye | Way)));
        }
        assert_eq!(said.len(), 7);
    }
    #[test]
    fn grudges_fade_and_friendship_keeps() {
        let t = Tie { warm: -5.0, named: true, last: 24.0 };
        assert!(t.now(24.0).warm <= COLD && t.now(24.0 * 6.0).warm > COLD);
        let f = Tie { warm: 6.0, ..t };
        assert_eq!(f.now(24.0 * 90.0).warm, 6.0);
        assert!(taste(Temper::Reserved, 1) > 0.0 && taste(Temper::Reserved, 2) < 0.0);
        assert_eq!(sentences("bakkal: sağ tarafta. on adım"), "Bakkal: sağ tarafta. On adım");
    }
    #[test]
    fn people_stay_who_they_are() {
        for s in 1..500 {
            let (a, b) = (nature(s, true, false, false, 1), nature(s, true, false, false, 1));
            assert_eq!((a.name, a.temper, a.trade, a.club), (b.name, b.temper, b.trade, b.club));
            assert!(WOMEN.contains(&a.name) && a.club.is_none_or(|c| (2..4).contains(&c)));
        }
    }
}
