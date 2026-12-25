//! World state, the player, combat, interaction, missions and scene assembly.
use crate::agents::{Mind, Person, Rider, Role, Unit, limit, road_node, route_by};
use crate::audio::{self, Engine, Loop, Snd};
use crate::brew::{Brew, Drink};
use crate::cargo::Load;
use crate::cars::{self, Model, SPECS};
use crate::cell::Cell;
use crate::chunk::Streamer;
use crate::city::{Building, Use};
use crate::config::{self, Act, Input, Settings};
use crate::den::Den;
use crate::drapes::Drapes;
use crate::face;
use crate::farm::Fields;
use crate::fauna::Herd;
use crate::film::Film;
use crate::flag::Flags;
use crate::hair::{Groom, Hair};
use crate::interior::{Fit, Interior};
use crate::lorry::Form;
use crate::math::*;
use crate::mesh::Shared;
use crate::mirror::{Mirror, Place};
use crate::music::{Director, Mood, Track};
use crate::net::Net;
use crate::people::{self, Anim, Body, Dress, Hold};
use crate::phys::{Controls, SEA, cast, crash, ray, slide, tread};
use crate::props;
use crate::radio::{self, OnAir, STATIONS};
use crate::render::{Env, Lamp, Object, Puff, Scene};
use crate::rig::{Kit, Rig};
use crate::script::{self, Machine, Program, Reply, State, Val};
use crate::shore::Shore;
use crate::skill::Skill;
use crate::sleep::Sleep;
use crate::spouse::Mate;
use crate::stock::Stock;
use crate::tv::Telly;
use crate::ui::tr;
use crate::utility::Utility;
use crate::voice::{self, Take};
use crate::weapons::{self, ALL, Weapon};
use crate::wear::{Closet, Extras, Slot};
use crate::wild::Wild;
use crate::world::{World, ci};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MarkKind {
    Goal,
    Story,
    Job,
    Way,
    Home,
}
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub pos: V2,
    pub kind: MarkKind,
}
#[derive(Default)]
pub struct Me {
    pub pos: V3,
    pub yaw: f32,
    pub vel: V3,
    pub hp: f32,
    pub armor: f32,
    pub anim: Anim,
    pub money: i64,
    pub owned: [bool; 7],
    pub clip: [u32; 7],
    pub ammo: [u32; 7],
    pub weapon: usize,
    pub look: V2,
    pub swim: bool,
    /// Head below the surface.
    pub under: bool,
    /// Air left while diving, 0..1.
    pub lungs: f32,
    pub breath: f32,
    pub groom: Groom,
    pub closet: Closet,
    pub hurt: f32,
    step: f32,
    cool: f32,
    pub reload: f32,
    pub ground: f32,
    kind: u8,
    /// Seconds left lying on the ground after coming off a bike.
    pub daze: f32,
}
#[derive(Default, Clone)]
pub struct Weather {
    pub cloud: f32,
    pub rain: f32,
    pub wet: f32,
    pub next: VecDeque<(f32, f32)>,
    pub hold: f32,
    flash: f32,
}
impl Weather {
    /// Seconds until the `i`th entry of the forecast begins.
    pub fn until(&self, i: usize) -> f32 {
        self.hold + (i as f32 - 1.0) * 300.0
    }
}
#[derive(Clone)]
pub struct Mission {
    pub id: String,
    pub title: [String; 2],
    pub at: V2,
    pub pay: i64,
    pub story: bool,
    /// Sender and wording of the message that announces it.
    pub letter: Option<[String; 3]>,
    entry: String,
    pub program: Rc<Program>,
    /// Finished top level, whose globals every run starts from.
    pub top: Rc<Machine>,
}
pub struct Running {
    pub index: usize,
    machine: Option<Machine>,
    pub goal: [String; 2],
    pub car: u32,
    pub timer: Option<f32>,
    wait: Option<f32>,
    failed: bool,
}
/// What letting go of a ring's key means.
enum Choice {
    None,
    Tap,
    Pick(usize),
}
/// A choice laid out in a circle: a tap of the key cycles, holding it opens the ring.
#[derive(Default)]
pub struct Ring {
    held: f32,
    pub open: bool,
    /// Eased visibility, 0..1.
    pub show: f32,
    pub point: V2,
    pub pick: usize,
}
impl Ring {
    fn hold(&mut self, able: bool, held: bool, now: usize, dt: f32) -> Choice {
        let mut out = Choice::None;
        if able && held {
            self.held += dt;
            if self.held > 0.17 && !self.open {
                (self.open, self.pick, self.point) = (true, now, V2::default());
                audio::ui(Snd::Tick);
            }
        } else {
            if able && self.open {
                out = Choice::Pick(self.pick);
            } else if able && self.held > 0.0 {
                out = Choice::Tap;
            }
            (self.open, self.held) = (false, 0.0);
        }
        self.show = approach(self.show, f32::from(self.open), dt * 7.0);
        out
    }
    /// Points at one of `n` choices; the mouse wheel steps over those not `free`.
    fn turn(&mut self, input: &Input, n: usize, free: impl Fn(usize) -> bool) {
        if !self.open {
            return;
        }
        let (mouse, pad) = input.steer();
        self.point += mouse * 0.011;
        if pad.len() > 0.5 {
            self.point = v2(pad.x, -pad.y);
        }
        if self.point.len() > 1.0 {
            self.point = self.point.norm();
        }
        let n = n as i32;
        let mut k = self.pick;
        if input.wheel != 0 {
            for _ in 0..n {
                k = (k as i32 - input.wheel.signum()).rem_euclid(n) as usize;
                if free(k) {
                    break;
                }
            }
            self.point = V2::default();
        } else if self.point.len() > 0.4 {
            let turn = self.point.x.atan2(-self.point.y) / TAU;
            k = ((turn * n as f32).round() as i32).rem_euclid(n) as usize;
        }
        if k != self.pick {
            self.pick = k;
            audio::ui(Snd::Tick);
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum JobKind {
    Taxi,
    /// A shift with one of the haulage firms.
    Cargo(usize),
    /// Learning to drive a rig.
    Course,
}
pub struct Job {
    pub kind: JobKind,
    pub stage: u32,
    pub target: V2,
    pub timer: f32,
    pub reward: i64,
    pub fare: u32,
    pub load: Load,
}
impl Job {
    /// What the customer adds for being quick; nobody is fined for taking their time.
    pub fn tip(&self) -> Option<i64> {
        let rate = match self.kind {
            JobKind::Taxi if self.stage % 2 == 1 => 0.8,
            JobKind::Cargo(_) if self.stage > 0 => 0.5,
            _ => return None,
        };
        Some((self.timer * rate) as i64).filter(|t| *t > 0)
    }
}
pub struct Shop {
    pub usage: Use,
    /// Somebody's name instead of the shop's.
    pub title: Option<&'static str>,
    pub cursor: usize,
    pub items: Vec<Item>,
}
#[derive(Clone)]
pub struct Item {
    pub name: [String; 2],
    pub price: i64,
    pub act: Buy,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Buy {
    Voyage(crate::ferry::Trip),
    Heal(u32),
    Cup(Drink),
    Gun(usize),
    Ammo(usize),
    Vest,
    Repair,
    /// A word with whoever keeps the shop.
    Chat,
    /// A bell in the entrance, and a vacant flat: rented, or bought.
    Buzz(u32),
    Lease(u32, bool),
    /// Ten rounds on the shooting lane.
    Lane,
    // At a sports club
    Enrol,
    Lesson(crate::fight::Blow),
    Exam(usize),
    Spar,
    Paint(u32),
    Wash,
    /// A plate with a number of his own choosing.
    Plate,
    Fine,
    Talk,
    Hug,
    Join,
    Part,
    Errand,
    Estate,
    // At the post office
    Bills,
    Standing,
    Card,
    Parcel,
    // At a school and a software house
    Fetch,
    Books,
    Plans,
    Round,
    /// A stop of the lift.
    Floor(u32),
    // At the phone shop and the computer shop
    Handset(usize),
    Cover(usize),
    Quick,
    Disc,
    Clip(usize),
    /// A new battery for the phone or the laptop.
    Renew(usize),
    Bank,
    Fill,
    Gear(usize),
    Fitting(usize),
    // At a branch of the marketplaces
    Collect(u32),
    Browse,
    Track,
    /// The day's vehicles, and a place at the top for his own listings.
    Advice,
    Promote,
}
pub struct Fx {
    pub p: Puff,
    vel: V3,
    grow: f32,
    life: f32,
    span: f32,
    fall: f32,
}
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum View {
    #[default]
    Third,
    First,
}
#[derive(Default)]
pub struct Line {
    pub who: String,
    pub text: [String; 2],
    pub left: f32,
    age: f32,
    take: Option<Take>,
}
impl Line {
    /// Mouth shape now: letters set the shape, the recording sets how far it opens.
    fn lips(&self) -> face::Lips {
        let text = tr(&self.text[0], &self.text[1]);
        match &self.take {
            Some(t) => face::follow(text, self.age / t.secs().max(0.1), t.level(self.age)),
            None => face::read(text, self.age),
        }
    }
}

pub struct Game {
    #[cfg(feature = "probe")]
    pub probe_last: String,
    pub world: Arc<World>,
    pub streamer: Streamer,
    pub models: Vec<Model>,
    pub bodies: Vec<Body>,
    pub hair: Hair,
    /// Defne's hair.
    pub waves: crate::hair::Tresses,
    pub extras: Extras,
    pub herd: Herd,
    pub wild: Wild,
    /// Times one car has overtaken another.
    #[cfg(feature = "probe")]
    pub passes: u32,
    pub stock: Stock,
    pub mirror: Option<Mirror>,
    /// Hour since the start up to which hair has grown.
    pub grown: f32,
    guns: Vec<Shared>,
    /// The phone people carry, Selim's old one, and the one he has now.
    pub handset: [Shared; 3],
    pub pocket: crate::gadgets::Pocket,
    pub rotor: Shared,
    /// The parcel, and the firms' boards by vehicle and firm.
    pub parcel: Shared,
    boards: [Vec<Shared>; 2],
    pub me: Me,
    pub people: Vec<Person>,
    pub cars: Vec<Unit>,
    pub riding: Option<u32>,
    pub last_car: u32,
    pub bus: crate::bus::Bus,
    pub taken: HashSet<(i32, i32)>,
    /// Parking places already looked at on this visit; one that empties in sight stays empty.
    pub bays: HashSet<(i32, i32)>,
    pub rng: Rng,
    pub ids: u32,
    pub tick: u32,
    pub age: f32,
    pub hour: f32,
    pub day: u32,
    pub weather: Weather,
    pub env_night: f32,
    pub focus: V3,
    pub cam: Xf,
    pub view: View,
    pub fov: f32,
    orbit: f32,
    pub shake: f32,
    pub wanted: u8,
    pub heat: f32,
    pub known: V3,
    pub unseen: f32,
    pub dispatch: f32,
    pub look_timer: f32,
    pub hold: f32,
    pub scare: V3,
    pub room: Option<Interior>,
    pub fixtures: HashMap<(u32, u32), [u64; 2]>,
    pub homes: Vec<u32>,
    /// The family house and its street door.
    house: Option<(u32, V2)>,
    /// The latest news as read aloud, and whether the news channel was on a moment ago.
    bulletin: Option<audio::Clip>,
    watching: bool,
    /// Where the current line of dialogue comes from.
    mouth: Option<V3>,
    /// Station switched on, counted from one.
    pub radio: usize,
    /// Seconds the stations have been on the air.
    pub air: f64,
    /// The music of the games room.
    pub deck: crate::lofi::Deck,
    pub mains: crate::power::Mains,
    pub plates: crate::plates::Plates,
    pub folk: crate::folk::Folk,
    pub block: crate::neighbours::Block,
    pub skills: crate::skill::Skills,
    pub duel: crate::fight::Duel,
    pub club: crate::club::Club,
    pub gym_kit: [Shared; 3],
    pub guide: Shared,
    pub clips: crate::clips::Clips,
    /// What the nearest set is playing, and how long its card stays up.
    pub heard: Option<OnAir>,
    pub dial: f32,
    pub ring: Ring,
    pub tuner: Ring,
    /// Standing at a set that is switched on.
    by_radio: bool,
    pub crowd: f32,
    /// Seconds of satisfaction left after finished work.
    cheer: f32,
    #[cfg(feature = "probe")]
    pub probe_hits: f32,
    #[cfg(feature = "probe")]
    pub probe_face: Option<(face::Mood, face::Lips)>,
    score: Director,
    pub shop: Option<Shop>,
    pub missions: Vec<Mission>,
    pub done: HashSet<String>,
    pub script: Option<Running>,
    pub job: Option<Job>,
    pub cell: Cell,
    pub rig: Rig,
    pub kit: Kit,
    pub den: Den,
    pub sleep: Sleep,
    pub drapes: Drapes,
    pub mate: Mate,
    pub shore: Shore,
    pub arena: crate::derby::Arena,
    pub fan: crate::league::Fan,
    pub classes: crate::school::Classes,
    /// Satchel and ball.
    pub satchels: [crate::mesh::Shared; 2],
    pub rollout: crate::rollout::Rollout,
    pub flags: Flags,
    /// Day of the last errand run for each settlement's headman.
    pub errands: BTreeMap<&'static str, u32>,
    pub utility: Utility,
    pub mail: crate::mail::Mail,
    pub mall: crate::mall::Mall,
    pub visit: Option<crate::courier::Visit>,
    pub patrol: crate::patrol::Patrol,
    pub semi: crate::semi::Kit,
    pub office: crate::typist::Office,
    pub road: crate::longhaul::Road,
    /// Bodies and goods of light lorries, and the place where one is being loaded.
    pub rack: crate::lorry::Rack,
    pub yard: Option<crate::haul::Yard>,
    pub dropped: Vec<crate::haul::Dropped>,
    /// A piece of goods in Selim's arms, and how it looks.
    pub arms_full: Option<(crate::lorry::Goods, usize)>,
    pub door: Option<crate::doors::Door>,
    /// Hour the meters were last read.
    pub utility_clock: f32,
    pub telly: Telly,
    pub net: Net,
    pub fields: Fields,
    pub brew: Brew,
    headset: (Shared, Shared),
    helmets: [Shared; 2],
    pub marks: Vec<Mark>,
    pub way: Option<V2>,
    pub path: Vec<V2>,
    path_timer: f32,
    pub line: Option<Line>,
    pub notes: VecDeque<(String, f32)>,
    pub news: VecDeque<(String, [String; 2])>,
    pub prompt: Option<String>,
    pub blackout: f32,
    /// The prologue while it runs.
    pub film: Option<Film>,
    /// Tiles around the camera that are still loading.
    pub missing: usize,
    pub after: Option<After>,
    pub banner: Option<([String; 2], f32)>,
    pull: f32,
    pub fx: Vec<Fx>,
    flash: Vec<(V3, f32)>,
    pub hit_mark: f32,
    pub stats: Stats,
    pub save_now: bool,
    pub tunnels: crate::bridge::Tunnels,
    pub goal_at: Option<V2>,
    pub cctv: bool,
    bumped: f32,
    pub idle_look: f32,
}
#[derive(Default, Clone)]
pub struct Stats {
    pub km: f32,
    pub earned: i64,
    pub arrests: u32,
    pub deaths: u32,
    pub jobs: u32,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum After {
    Clinic,
    Station,
    Leave,
    Enter(u32),
    Sleep,
    Rise,
    Cab,
    /// Asleep in the bus until the terminus.
    Doze,
    /// Off the coach or the ferry in another city.
    Land(crate::ferry::Trip),
    /// Opening to the courier, and closing after them.
    Answer,
    Shut,
    /// Taking places on the mat.
    Drill,
}

const STORY: &str = include_str!("../assets/story.mn");
pub const HOSTS: [&str; 31] = [
    "mission", "say", "goal", "goto", "drive", "car", "enter", "leave", "foe", "clear", "wanted", "lose", "pay", "wait", "timer", "hour", "rain", "give", "fail", "random", "money", "health", "note",
    "inside", "home", "kill_car", "news", "letter", "title", "shot", "credit",
];
pub const HERO: &str = "Selim";
/// Eye height of Selim, who stands 1.91.
pub const EYES: f32 = 1.72;
/// What six years in the prison workshop left him.
const SAVINGS: i64 = 3500;
/// What a game began with before saves of version 2.
const POCKET: i64 = 350;
pub const HOME: (i32, i32) = (24, 336);

pub fn usage_name(u: Use) -> [&'static str; 2] {
    match u {
        Use::Market => ["Bakkal", "Grocer"],
        Use::Cafe => ["Kıraathane", "Coffee house"],
        Use::Arms => ["Av Bayii", "Gun shop"],
        Use::Garage => ["Oto Sanayi", "Garage"],
        Use::Clothes => ["Terzi", "Tailor"],
        Use::Police => ["Karakol", "Police station"],
        Use::Clinic => ["Dispanser", "Clinic"],
        Use::Barber => ["Berber", "Barber"],
        Use::Grill => ["Köfte & Burger", "Grill & Burger"],
        Use::Sweets => ["Tatlıcı", "Pastry shop"],
        Use::Headman => ["Muhtarlık", "Headman's office"],
        Use::Post => [crate::mail::NAME; 2],
        Use::Kervan => crate::mall::front(crate::mall::KERVAN).name,
        Use::Mandal => crate::mall::front(crate::mall::MANDAL).name,
        Use::Rihtim => crate::mall::front(crate::mall::RIHTIM).name,
        Use::School => ["İlkokul", "Primary school"],
        Use::Studio => ["Lodos Yazılım", "Lodos Software"],
        Use::Phones => ["Telefoncu", "Phone shop"],
        Use::Computers => ["Bilgisayarcı", "Computer shop"],
        Use::Mosque => ["Cami", "Mosque"],
        Use::Hall => ["Ambar", "Warehouse"],
        Use::Office => ["Büro", "Office"],
        Use::Home => ["Konut", "Residence"],
        Use::Club => ["Spor Kulübü", "Sports club"],
    }
}
pub fn flat_price(id: u32) -> i64 {
    9000 + i64::from(id % 40) * 350
}
pub fn building_name_of(u: Use) -> &'static str {
    let [a, e] = usage_name(u);
    tr(a, e)
}
pub fn building_name(b: &Building) -> &'static str {
    building_name_of(b.usage)
}

impl Game {
    pub fn new(world: Arc<World>) -> Self {
        let streamer = Streamer::new(world.clone());
        let guns = (0..ALL.len()).map(|k| Rc::new(weapons::model(k).upload())).collect();
        let (bodies, [scalp, hers]) = people::load();
        let mut g = Self {
            #[cfg(feature = "probe")]
            probe_last: String::new(),
            streamer,
            models: cars::load(),
            extras: Extras::new(bodies.get(people::body_for(Dress::Police, 0, 0))),
            bodies,
            waves: crate::hair::Tresses::new(&hers),
            hair: Hair::new(scalp),
            herd: Herd::new(),
            wild: Wild::default(),
            #[cfg(feature = "probe")]
            passes: 0,
            stock: Stock::new(),
            mirror: None,
            grown: 0.0,
            guns,
            pocket: crate::gadgets::Pocket::default(),
            handset: [props::handset(crate::gadgets::HANDSETS[0].shell, false), props::old_handset(), props::handset(crate::gadgets::HANDSETS[0].shell, false)].map(|m| Rc::new(m.upload())),
            rotor: Rc::new(crate::sites::rotor().upload()),
            parcel: Rc::new(props::parcel().upload()),
            rig: Rig::default(),
            kit: Kit::new(),
            den: Den::new(),
            sleep: Sleep::default(),
            drapes: Drapes::default(),
            mate: Mate::default(),
            shore: Shore::new(),
            arena: Default::default(),
            fan: Default::default(),
            classes: crate::school::Classes::default(),
            satchels: crate::school::meshes(),
            rollout: crate::rollout::Rollout::default(),
            flags: Flags::new(),
            errands: BTreeMap::new(),
            utility: Utility::default(),
            mail: crate::mail::Mail::new(),
            visit: None,
            patrol: Default::default(),
            semi: crate::semi::Kit::new(),
            office: crate::typist::Office::new(),
            road: Default::default(),
            rack: crate::lorry::Rack::new(),
            yard: None,
            dropped: Vec::new(),
            arms_full: None,
            door: None,
            mall: crate::mall::Mall::new(crate::stall::parcels(), crate::stall::models()),
            utility_clock: 0.0,
            telly: Telly::default(),
            net: Net::new(),
            fields: Fields::new(),
            brew: Brew::new(),
            headset: crate::rig::worn(),
            helmets: crate::bikes::helmets().map(|m| Rc::new(m.upload())),
            boards: [cars::VAN, cars::TRUCK].map(|k| (0..crate::cargo::FIRMS.len()).map(|f| Rc::new(cars::board(k, f).upload())).collect()),
            me: Me::default(),
            people: Vec::new(),
            cars: Vec::new(),
            riding: None,
            last_car: 0,
            bus: crate::bus::Bus::default(),
            taken: HashSet::new(),
            bays: HashSet::new(),
            rng: Rng::new(7),
            ids: 100,
            tick: 0,
            age: 0.0,
            hour: 16.6,
            day: 1,
            weather: Weather { cloud: 0.3, ..Weather::default() },
            env_night: 0.0,
            focus: V3::default(),
            cam: Xf::ID,
            view: View::Third,
            fov: 1.05,
            orbit: 4.0,
            shake: 0.0,
            wanted: 0,
            heat: 0.0,
            known: V3::default(),
            unseen: 0.0,
            dispatch: 0.0,
            look_timer: 0.0,
            hold: 0.0,
            scare: V3::default(),
            room: None,
            fixtures: HashMap::new(),
            homes: Vec::new(),
            house: None,
            bulletin: None,
            watching: false,
            mouth: None,
            radio: 0,
            air: 0.0,
            heard: None,
            dial: 0.0,
            ring: Ring::default(),
            tuner: Ring::default(),
            by_radio: false,
            deck: Default::default(),
            mains: crate::power::Mains::new(),
            plates: Default::default(),
            folk: Default::default(),
            block: Default::default(),
            skills: Default::default(),
            duel: crate::fight::Duel::fresh(0),
            club: Default::default(),
            gym_kit: crate::club::kit(),
            guide: crate::skill::block(),
            clips: crate::clips::Clips::new(),
            crowd: 1.0,
            cheer: 0.0,
            #[cfg(feature = "probe")]
            probe_hits: 0.0,
            #[cfg(feature = "probe")]
            probe_face: None,
            score: Director::default(),
            shop: None,
            missions: Vec::new(),
            done: HashSet::new(),
            script: None,
            job: None,
            cell: Cell::default(),
            marks: Vec::new(),
            way: None,
            path: Vec::new(),
            path_timer: 0.0,
            line: None,
            notes: VecDeque::new(),
            news: VecDeque::new(),
            prompt: None,
            blackout: 1.0,
            film: None,
            missing: 0,
            after: None,
            banner: None,
            fx: Vec::new(),
            pull: 3.0,
            flash: Vec::new(),
            hit_mark: 0.0,
            stats: Stats::default(),
            save_now: false,
            tunnels: crate::bridge::Tunnels::default(),
            goal_at: None,
            cctv: false,
            bumped: 0.0,
            idle_look: 0.0,
            world,
        };
        if let Err(e) = g.add_missions(STORY, true) {
            g.note(e);
        }
        for f in std::fs::read_dir("mods").into_iter().flatten().flatten() {
            let p = f.path();
            if p.extension().is_some_and(|e| e == "mn")
                && let Ok(src) = std::fs::read_to_string(&p)
                && let Err(e) = g.add_missions(&src, false)
            {
                g.note(format!("{}: {e}", p.display()));
            }
        }
        g.reset();
        g
    }
    pub fn reset(&mut self) {
        let home = self.spot(HOME.0, HOME.1);
        let p = slide(&self.streamer, home.at(self.world.ground(home).0), 0.4, 1.8);
        self.me = Me { pos: p, hp: 100.0, money: SAVINGS, breath: 1.0, lungs: 1.0, anim: Anim::new(1), ..Me::default() };
        put(&mut self.me.owned, 0, true);
        self.me.look = v2(0.6, -0.12);
        self.focus = p;
        self.people.clear();
        self.cars.clear();
        self.bays.clear();
        self.road = Default::default();
        self.riding = None;
        self.room = None;
        self.script = None;
        self.job = None;
        self.wanted = 0;
        self.heat = 0.0;
        self.done.clear();
        self.homes.clear();
        self.fixtures.clear();
        self.news.clear();
        self.hour = 16.6;
        self.day = 1;
        self.age = 0.0;
        self.blackout = 1.0;
        self.film = None;
        self.after = None;
        self.shop = None;
        self.plates = Default::default();
        self.folk = Default::default();
        self.block = Default::default();
        self.skills = Default::default();
        (self.duel, self.club) = (crate::fight::Duel::fresh(0), Default::default());
        self.mirror = None;
        self.herd.clear();
        self.grown = self.hours();
        self.line = None;
        audio::speak(None);
        self.way = None;
        self.stats = Stats::default();
        self.sleep = Sleep::default();
        self.mate = Mate::default();
        self.errands.clear();
        self.utility = Utility::default();
        self.mail = crate::mail::Mail::new();
        self.mall.fresh();
        self.visit = None;
        self.cell = Cell::default();
        self.rig = Rig::default();
        self.net = Net::new();
        self.load_farm(&BTreeMap::new());
        self.settle();
        self.receive(
            ["Mobil Kıyı".into(), "Kıyı Mobile".into()],
            [
                "Hattın açıldı. Haritadan yer işaretleyebilir, taksi çağırabilir, Kargo'dan iş alabilirsin.".into(),
                "Your line is active. Mark places on the map, call a cab, or pick up work in Cargo.".into(),
            ],
            None,
        );
    }
    /// The chosen view; looking through the phone's camera is always first person.
    pub fn eye(&self) -> View {
        if self.cell.lens.is_some() || self.rig.ease > 0.0 || self.telly.ease > 0.0 {
            View::First
        } else if self.mirror.is_some() || self.sleep.on {
            View::Third
        } else {
            self.view
        }
    }
    /// Where the family flat stands.
    pub fn home_door(&self) -> V2 {
        self.spot(HOME.0, HOME.1)
    }
    /// Selim starts out with the key to the family flat.
    pub fn family_flat(&mut self) {
        if self.homes.is_empty()
            && let Some(b) = self.search(&|b| b.usage == Use::Home, self.home_door())
        {
            self.homes.push(b.id);
        }
        if let Some(id) = self.homes.first().copied().filter(|id| self.house.is_none_or(|h| h.0 != *id)) {
            let at = self.search(&|b| b.id == id, self.home_door()).map_or(self.home_door(), |b| b.door_pos().xz());
            self.house = Some((id, at));
        }
    }
    /// The door of the family house, or its street until it is known.
    pub fn front_door(&self) -> V2 {
        self.house.map_or_else(|| self.home_door(), |h| h.1)
    }
    /// Kerbside point next to a road node.
    pub fn spot(&self, i: i32, j: i32) -> V2 {
        let n = road_node(&self.world, self.world.node(crate::world::ni(i, j)));
        let c = self.world.node(n);
        let Some((m, _, _, class)) = self.world.neighbours(n).max_by_key(|x| x.3) else { return c };
        let d = (self.world.node(m) - c).norm();
        c + d * 16.0 + d.perp() * (crate::world::HALF_W.at(class as usize) + 1.3)
    }
    pub fn note(&mut self, s: impl Into<String>) {
        self.notes.push_back((s.into(), 5.0));
        if self.notes.len() > 4 {
            self.notes.pop_front();
        }
    }
    /// Puts a story on the news and has it read on the air; `spoken` is the reader's wording.
    pub fn report(&mut self, turkish: String, english: String, spoken: Option<[&str; 2]>) {
        let words = spoken.map_or(tr(&turkish, &english), |[a, b]| tr(a, b));
        self.bulletin = voice::find(voice::READER, words).map(|t| t.pcm);
        if let Some(b) = &self.bulletin {
            audio::flash(b.clone());
        }
        let stamp = format!("{:02}:{:02}", self.hour as u32, (self.hour.fract() * 60.0) as u32);
        self.news.push_front((stamp, [turkish, english]));
        self.news.truncate(6);
    }
    pub fn earn(&mut self, n: i64) {
        self.me.money += n;
        self.stats.earned += n.max(0);
        self.note(format!("{}₺{}", if n > 0 { "+" } else { "-" }, n.abs()));
        audio::ui(Snd::Cash);
    }
    pub fn riding_car(&self) -> Option<&Unit> {
        self.riding.and_then(|id| self.cars.iter().find(|c| c.car.id == id))
    }
    fn place_name(&self) -> String {
        let p = self.me.pos.xz();
        let (i, j) = World::cell_of(p);
        let own = usize::from(self.world.owner.at(ci(i, j)));
        let city = own.checked_sub(1).filter(|k| *k < crate::world::CITIES).and_then(|k| self.world.cities().nth(k)).map_or("", |c| c.name);
        let d = self.world.district(p);
        if city.is_empty() { d.to_string() } else { format!("{city}, {d}") }
    }

    pub fn crime(&mut self, amount: f32) {
        let before = self.wanted;
        self.heat += amount;
        let level = [0.45, 1.6, 3.6, 7.0, 12.0].iter().filter(|t| self.heat >= **t).count() as u8;
        if level > before {
            self.wanted = level;
            self.known = self.me.pos;
            self.unseen = 0.0;
            self.dispatch = if before == 0 { 3.5 } else { 1.0 };
            let at = self.place_name();
            let who =
                if crate::world::is_city(self.world.owner.at(ci(World::cell_of(self.me.pos.xz()).0, World::cell_of(self.me.pos.xz()).1))) { ["Polis", "Police"] } else { ["Jandarma", "Gendarmerie"] };
            let [t, e] = [
                ["{w} {p} çevresinde bir şüpheliyi arıyor.", "{w} are looking for a suspect near {p}."],
                ["{p}: saldırı ihbarı. {w} ekip gönderdi.", "{p}: assault reported. {w} dispatched."],
                ["{p} çevresinde silah sesleri. Yollar tutuldu.", "Gunfire near {p}. Roads are being blocked."],
                ["{p}: çatışma sürüyor, evden çıkmayın çağrısı.", "{p}: firefight continues, residents told to stay in."],
                ["Bütün birlikler {p} yönünde.", "All units heading for {p}."],
            ]
            .at(level as usize - 1);
            self.report(t.replace("{w}", who.at(0)).replace("{p}", &at), e.replace("{w}", who.at(1)).replace("{p}", &at), voice::ALERTS.get(level as usize - 1).copied());
        } else if before > 0 {
            self.unseen = self.unseen.min(4.0);
        }
    }
    pub fn clear_wanted(&mut self, lost: bool) {
        if self.wanted > 0 && lost {
            self.note(tr("İzini kaybettirdin.", "You lost them."));
            let at = self.place_name();
            self.report(format!("{at}: aranan şüphelinin izi kaybedildi."), format!("{at}: police lose track of suspect."), voice::ALERTS.last().copied());
        }
        self.wanted = 0;
        self.heat = 0.0;
        self.unseen = 0.0;
    }
    pub fn busted(&mut self) {
        if self.after.is_none() {
            self.banner = Some((["Gözaltına alındın".into(), "Arrested".into()], 4.0));
            self.stats.arrests += 1;
            self.after = Some(After::Station);
            self.fail(["Yakalandın.", "You were arrested."]);
        }
    }

    pub fn spark(&mut self, pos: V3, vel: V3, size: f32, grow: f32, life: f32, color: [f32; 4], add: bool, fall: f32) {
        if self.fx.len() < 900 {
            self.fx.push(Fx { p: Puff { pos, size, color, stretch: V3::default(), soft: true, add }, vel, grow, life, span: life, fall });
        }
    }
    /// Cut hair falling past the shoulders.
    pub fn clipping(&mut self, head: V3, color: [f32; 4]) {
        let at = head + v3(self.rng.range(-0.1, 0.1), self.rng.range(-0.02, 0.1), self.rng.range(-0.1, 0.1));
        let vel = v3(self.rng.range(-0.12, 0.12), -0.05, self.rng.range(-0.12, 0.12));
        let size = self.rng.range(0.002, 0.0045);
        self.spark(at, vel, size, 0.0, 0.9, color, false, 1.6);
    }
    fn dust(&mut self, at: V3, n: V3, count: usize, col: [f32; 3]) {
        for _ in 0..count {
            let v = n * self.rng.range(0.6, 2.4) + v3(self.rng.range(-1.0, 1.0), self.rng.range(-0.2, 1.2), self.rng.range(-1.0, 1.0));
            let size = self.rng.range(0.05, 0.16);
            self.spark(at, v, size, 0.6, 0.7, [col[0], col[1], col[2], 0.55], false, 2.0);
        }
    }

    pub fn hurt(&mut self, id: u32, amount: f32, dir: V3, mine: bool) {
        let Some(p) = self.people.iter_mut().find(|p| p.id == id) else { return };
        if !p.alive() || p.tenant || p.inside && p.mind == Mind::Keeper && !mine || matches!(p.dress, Dress::Wife | Dress::Pupil) {
            return;
        }
        p.hp -= amount;
        p.anim.face.pain = 1.0;
        let (pos, dead, cop) = (p.pos, p.hp <= 0.0, p.mind == Mind::Cop || p.mind == Mind::Warden && crate::patrol::on_duty(p.dress));
        let soul = p.soul;
        if dead {
            p.mind = Mind::Dead;
            p.timer = 45.0;
            p.anim.hold = Hold::None;
            p.anim.phone = 0.0;
            p.anim.fear = 0.0;
            p.vel += dir.xz().at(0.0) * 1.2;
        } else if matches!(p.mind, Mind::Walk | Mind::Stand | Mind::Queue | Mind::Reap | Mind::Crew | Mind::Courier | Mind::Loader) {
            if p.mind == Mind::Reap {
                p.drop_tools(&self.world);
            }
            p.mind = Mind::Flee;
            p.timer = 14.0;
        }
        audio::vary(Snd::Breath, pos, 0.7, 0.8 + unit(hash(id)) * 0.35);
        let red = [0.32, 0.03, 0.025, 0.7];
        for _ in 0..4 {
            let v = dir * self.rng.range(0.5, 2.0) + v3(self.rng.range(-0.6, 0.6), self.rng.range(0.0, 1.0), self.rng.range(-0.6, 0.6));
            self.spark(pos + UP * 1.2, v, 0.05, 0.25, 0.45, red, false, 5.0);
        }
        if mine || dead {
            let hours = self.hours();
            self.folk.struck(soul, dead, hours);
        }
        if mine {
            self.hit_mark = 0.18;
            let k = if cop { 2.0 } else { 1.0 };
            self.crime(k * if dead { 1.1 } else { 0.5 });
        }
        self.alarm(pos, 38.0);
    }
    pub fn wound(&mut self, amount: f32) {
        if self.me.hp <= 0.0 || self.after.is_some() {
            return;
        }
        let soak = (amount * 0.7).min(self.me.armor);
        self.me.armor -= soak;
        self.me.hp -= amount - soak;
        self.me.hurt = 1.0;
        self.shake = self.shake.max(0.25);
        if self.me.hp <= 0.0 {
            self.me.hp = 0.0;
            self.stats.deaths += 1;
            self.banner = Some((["Ağır yaralandın".into(), "Critically wounded".into()], 5.0));
            self.after = Some(After::Clinic);
            self.blackout = -1.6;
            self.fail(["Yaralandın.", "You were wounded."]);
        }
    }

    pub fn shoot(&mut self, o: V3, d: V3, weapon: usize, owner: u32) {
        let Some(w) = ALL.get(weapon).copied() else { return };
        let mine = owner == 0;
        audio::vary([Snd::Shot0, Snd::Shot1, Snd::Shot2, Snd::Shot3, Snd::Shot4, Snd::Shot5].at_or(w.sound, Snd::Shot0), o, 1.0, 0.97 + self.rng.f() * 0.06);
        self.flash.push((o + d * 0.3, 0.05));
        self.spark(o + d * 0.15, d * 2.0, 0.1, 0.9, 0.05, [1.0, 0.75, 0.35, 0.9], true, 0.0);
        self.spark(o + d * 0.2, d * 1.2 + UP * 0.3, 0.05, 0.5, 0.7, [0.6, 0.6, 0.6, 0.25], false, -0.4);
        let steady = 1.0 - self.edge(Skill::Aim);
        let mut paper = false;
        for _ in 0..w.pellets {
            let s = if mine { w.spread * steady * if self.me.anim.aim > 0.8 { 0.6 } else { 1.6 } * (1.0 + self.me.vel.len() * 0.2) } else { 0.0 };
            let j = |r: &mut Rng| r.range(-s, s);
            let dir = (d + v3(j(&mut self.rng), j(&mut self.rng), j(&mut self.rng))).norm();
            if mine && self.on_lane(o, dir) {
                paper = true;
                continue;
            }
            self.bullet(o, dir, &w, owner);
        }
        if paper {
            return;
        }
        if self.tick.is_multiple_of(3) {
            self.alarm(o, 60.0);
            self.folk.shots = 90.0;
        }
        if mine && self.people.iter().any(|p| p.alive() && !p.script && (p.pos - o).len() < 55.0) {
            self.crime(0.12);
        }
    }
    fn bullet(&mut self, o: V3, d: V3, w: &Weapon, owner: u32) {
        let mine = owner == 0;
        let max = 160.0;
        let (mut best, mut normal) = match &self.room {
            Some(r) if mine => (r.ray(o, d, max), -d),
            _ => ray(&self.streamer, o, d, max).unwrap_or((max, -d)),
        };
        enum Hit {
            Wall,
            Person(u32, bool),
            Car(usize),
            Me,
        }
        let mut hit = Hit::Wall;
        for p in &self.people {
            // Children are never in the line of fire.
            if p.id == owner || p.dress == Dress::Pupil || p.anim.fall > 0.5 || p.inside != self.room.is_some() && mine {
                continue;
            }
            let rel = p.pos - o;
            let flat = d.xz().len().max(1e-3);
            let t = rel.xz().dot(d.xz()) / (flat * flat);
            if t > 0.0 && t < best {
                let q = o + d * t - p.pos;
                if q.xz().len() < 0.3 && q.y > 0.0 && q.y < 1.86 {
                    best = t;
                    hit = Hit::Person(p.id, q.y > 1.52);
                }
            }
        }
        for (i, c) in self.cars.iter().enumerate() {
            if mine && self.riding == Some(c.car.id) || (c.car.pos - o).len() > max {
                continue;
            }
            if let Some(t) = SPECS.get(c.car.kind).and_then(|s| c.car.ray(s, o, d))
                && t < best
                && t > 0.05
            {
                best = t;
                normal = -d;
                hit = Hit::Car(i);
            }
        }
        if !mine && self.riding.is_none() && self.room.is_none() {
            let rel = self.me.pos - o;
            let t = rel.xz().dot(d.xz()) / d.xz().len2().max(1e-4);
            let q = o + d * t - self.me.pos;
            if t > 0.0 && t < best && q.xz().len() < 0.32 && q.y > 0.0 && q.y < 1.92 {
                best = t;
                hit = Hit::Me;
            }
        }
        let at = o + d * best;
        if self.rng.chance(0.6) {
            let l = best.min(14.0);
            self.fx.push(Fx {
                p: Puff { pos: o + d * (best * self.rng.f()), size: 0.012, color: [1.0, 0.85, 0.55, 0.5], stretch: d * l * 0.4, soft: false, add: true },
                vel: V3::default(),
                grow: 0.0,
                life: 0.04,
                span: 0.04,
                fall: 0.0,
            });
        }
        match hit {
            Hit::Me => {
                let k = self.rng.range(0.28, 0.5);
                self.wound(w.damage * k);
                audio::play(Snd::Punch, at, 0.8);
            }
            Hit::Person(id, head) => {
                audio::play(Snd::Punch, at, 0.6);
                self.hurt(id, w.damage * if head { 3.2 } else { 1.0 }, d, mine);
            }
            Hit::Car(i) => {
                audio::vary(Snd::Metal, at, 0.7, 0.9 + self.rng.f() * 0.4);
                let v = d * -2.0;
                self.spark(at, v, 0.03, 0.1, 0.12, [1.0, 0.8, 0.4, 1.0], true, 0.0);
                let mut inside = false;
                if let Some(c) = self.cars.get_mut(i) {
                    c.car.health -= w.damage * 0.35;
                    c.touched = true;
                    inside = Some(c.car.id) == self.riding;
                }
                if inside && self.rng.chance(0.4) {
                    self.wound(w.damage * 0.22);
                }
                self.scatter(i);
                if mine {
                    self.crime(0.08);
                }
            }
            Hit::Wall if best < max - 1.0 => {
                self.dust(at, normal, 4, [0.55, 0.52, 0.47]);
                if self.rng.chance(0.25) {
                    audio::vary(Snd::Ricochet, at, 0.5, 0.8 + self.rng.f() * 0.4);
                }
            }
            Hit::Wall => {}
        }
    }
    /// Civilian drivers abandon a car under fire.
    fn scatter(&mut self, i: usize) {
        let Some(u) = self.cars.get_mut(i) else { return };
        if u.role == Role::Traffic
            && u.car.vel.len() < 6.0
            && let Some(r) = u.rider.take()
        {
            u.role = Role::Loose;
            let (at, from, to) = (u.car.pos - u.car.right() * 1.6, u.from, u.to);
            self.eject(r, at, from, to);
        }
    }
    /// Sends whoever was on a two-wheeler flying after a hard hit.
    fn throw(&mut self, i: usize, v: f32) {
        let Some(u) = self.cars.get_mut(i) else { return };
        u.car.fallen = true;
        u.car.ridden = false;
        let (at, vel) = (u.car.pos + UP * 0.7, u.car.vel * 0.6 + UP * (1.5 + v * 0.12).min(4.0));
        if u.role == Role::Player {
            self.alight();
            self.me.pos.y = self.me.pos.y.max(at.y);
            self.me.vel = vel;
            self.me.daze = 2.2;
            return;
        }
        u.role = Role::Loose;
        let (from, to) = (u.from, u.to);
        if let Some(r) = u.rider.take() {
            self.eject(r, at, from, to);
            if let Some(p) = self.people.last_mut() {
                p.vel = vel;
                let id = p.id;
                self.hurt(id, (v - 3.0) * 6.0, vel.norm(), false);
            }
        }
    }
    fn eject(&mut self, r: Rider, at: V3, from: usize, to: usize) {
        let id = self.next_id();
        let mut p = Person::new(id, r.dress, r.seed, at, self.bodies.len());
        (p.from, p.to) = (from, to);
        p.mind = if matches!(r.dress, Dress::Civil | Dress::Driver | Dress::Courier | Dress::Medic | Dress::Tow) { Mind::Flee } else { Mind::Cop };
        p.weapon = usize::from(p.mind == Mind::Cop);
        p.timer = 16.0;
        self.people.push(p);
    }
    pub fn explode(&mut self, at: V3, mine: bool) {
        audio::play(Snd::Boom, at, 1.6);
        self.flash.push((at + UP, 0.35));
        for k in 0..46 {
            let v = v3(self.rng.range(-5.0, 5.0), self.rng.range(1.0, 9.0), self.rng.range(-5.0, 5.0));
            let hot = k < 22;
            let size = self.rng.range(0.5, 1.1);
            let life = self.rng.range(0.4, if hot { 0.8 } else { 2.8 });
            self.spark(at + UP * 0.6, v * if hot { 1.0 } else { 0.5 }, size, 1.8, life, if hot { [1.0, 0.5, 0.14, 0.9] } else { [0.09, 0.085, 0.08, 0.7] }, hot, -0.6);
        }
        let list: Vec<(u32, V3)> = self.people.iter().filter(|p| (p.pos - at).len() < 7.5).map(|p| (p.id, p.pos)).collect();
        for (id, p) in list {
            let d = (p - at).norm();
            self.hurt(id, 170.0 - (p - at).len() * 20.0, d, mine);
        }
        let l = (self.me.pos - at).len();
        if l < 8.0 && self.room.is_none() {
            self.wound(95.0 - l * 11.0);
        }
        self.shake = self.shake.max((1.2 - l / 40.0).clamp(0.0, 1.0));
        for c in &mut self.cars {
            let d = c.car.pos - at;
            let l = d.len();
            if l > 0.1 && l < 8.0 {
                c.car.vel += (d * (1.0 / l) + UP * 0.6) * (26.0 / (1.0 + l));
                c.car.spin += 1.5 / l;
                c.car.health -= 90.0 / (1.0 + l * 0.6);
                c.touched = true;
            }
        }
        self.alarm(at, 90.0);
    }

    pub fn update(&mut self, input: &Input, set: &Settings, dt: f32) {
        self.crowd = set.crowd;
        self.tick = self.tick.wrapping_add(1);
        self.air += f64::from(dt);
        self.run_deck(dt);
        self.dial = (self.dial - dt).max(0.0);
        self.pick_weapon(input, set, dt);
        self.pick_station(input, set, dt);
        let dt = dt * lerp(1.0, 0.2, self.ring.show.max(self.tuner.show));
        self.age += dt;
        self.clock(dt);
        self.fov = self.cell.lens.map_or(set.fov, |z| 58.0 / z).to_radians();
        if !self.ring.open && !self.tuner.open {
            self.me.look += input.look(set, 1.0 / 60.0) * (1.0 / self.cell.lens.unwrap_or(1.0).max(1.0));
        }
        self.me.look = v2(wrap_angle(self.me.look.x), self.me.look.y.clamp(-1.35, 1.3));
        for n in &mut self.notes {
            n.1 -= dt;
        }
        self.notes.retain(|n| n.1 > 0.0);
        if let Some(b) = &mut self.banner {
            b.1 -= dt;
            if b.1 <= 0.0 {
                self.banner = None;
            }
        }
        self.hit_mark = (self.hit_mark - dt).max(0.0);
        self.me.hurt = (self.me.hurt - dt * 1.4).max(0.0);
        self.shake = (self.shake - dt * 1.6).max(0.0);
        self.prompt = None;
        self.transition(dt);
        let busy = self.after.is_some() || self.me.hp <= 0.0;
        self.tire(dt);
        self.me.anim.hug = 0.0;
        self.run_mate(dt);
        self.run_utility(dt);
        self.run_plates();
        self.run_folk(input, set, dt);
        self.run_block(dt);
        self.run_lane(dt);
        self.run_duel(input, set, dt);
        self.run_club(input, set, dt);
        self.run_shore(dt);
        self.run_school(dt);
        self.run_office(dt);
        self.run_rollout(dt);
        self.run_bed(input, set, dt);
        self.run_drapes(input, set, dt);
        if self.sleep.on || self.embracing() {
            self.me.anim.step(V2::default(), dt);
        } else if self.mirror.is_some() {
            self.fitting(input, set, dt);
        } else if self.folk.talking() {
            self.me.anim.pull = 0.0;
        } else if self.shop.is_some() {
            self.shopping(input, set);
        } else if self.rig.on || self.telly.on {
            self.me.anim.step(V2::default(), dt);
        } else if self.film.is_some() {
            self.me.look.y = -0.1;
        } else if !busy && self.brew.still() {
            if input.pressed(set, Act::View) {
                self.view = if self.view == View::Third { View::First } else { View::Third };
            }
            self.at_table(input, set, dt);
        } else if !busy {
            if input.pressed(set, Act::View) {
                self.view = if self.view == View::Third { View::First } else { View::Third };
            }
            if self.hanging() {
                self.run_bar(input, set, dt);
            } else if self.bus.step.is_some() {
                self.climb(dt);
            } else if self.bus.aboard {
                self.commute(input, set, dt);
            } else if self.riding.is_some() {
                self.ride(input, set, dt);
            } else {
                self.walk(input, set, dt);
            }
        } else {
            if self.me.hp <= 0.0 {
                self.me.anim.fall = approach(self.me.anim.fall, 1.0, dt * 2.0);
                self.me.anim.step(V2::default(), dt);
            }
            let id = self.riding;
            if let Some(c) = self.cars.iter_mut().find(|c| Some(c.car.id) == id) {
                c.car.ctrl = Controls { brake: 1.0, ..Controls::default() };
            }
        }
        self.run_league();
        self.run_mail();
        self.run_courier(dt);
        self.run_patrol(dt);
        self.run_beds(dt);
        self.run_dropped(dt);
        self.run_road(set, dt);
        self.run_door(dt);
        self.run_mall();
        self.run_arena(input, set, dt);
        self.focus = self.me.pos;
        self.bus_sign();
        self.bus_stops(dt);
        self.sway_hair(dt);
        self.sway_waves(dt);
        self.populate();
        self.drive_all(dt);
        self.move_cars(dt);
        self.think(dt);
        self.trample();
        self.animals(dt);
        self.police(dt);
        self.run_script(input, set, dt);
        self.run_job(input, set, dt);
        self.run_cell(dt);
        self.run_rig(dt);
        self.run_net(dt);
        self.run_modem(dt);
        self.run_farm(dt);
        self.run_wild(dt);
        self.run_brew(input, set, dt);
        self.family_flat();
        self.effects(dt);
        self.navigate(dt);
        self.indoors(dt);
        self.run_floors();
        self.camera(dt);
        self.bed_camera();
        self.sit(dt);
        self.watch(dt);
        self.reflect();
        self.direct(dt);
        self.express(dt);
        self.run_film(input, set, dt);
    }

    /// How much the camera of the best phone lifts the dark.
    pub fn night_eye(&self) -> f32 {
        let dark = 1.0 - ((self.hour - 12.0).abs() - 6.0).mul_add(-0.5, 1.0).clamp(0.0, 1.0);
        if self.cell.lens.is_some() && self.pocket.model == crate::gadgets::FLAGSHIP { 1.0 + 0.45 * dark } else { 1.0 }
    }
    /// Sun on the glass of any phone but the best.
    pub fn glare(&self) -> f32 {
        if self.room.is_some() || self.me.under || self.pocket.model == crate::gadgets::FLAGSHIP {
            return 0.0;
        }
        (((self.hour - 6.0) / 12.0 * PI).sin().max(0.0) * 1.4).min(1.0) * (1.0 - self.weather.cloud.max(self.weather.rain))
    }
    pub fn temperature(&self) -> f32 {
        let sun = ((self.hour - 9.0) / 12.0 * PI).sin();
        19.0 + sun * 7.0 - self.weather.cloud * 3.0 - self.weather.rain * 3.0 - self.me.pos.y.max(0.0) * 0.0065
    }
    pub fn force_rain(&mut self, r: f32) {
        self.weather.next.push_front((if r > 0.0 { 1.0 } else { 0.3 }, r));
        self.weather.hold = 400.0;
    }
    pub fn reroute(&mut self) {
        self.path_timer = 0.0;
        self.navigate(0.0);
    }
    /// Runs the city behind the title page with a slow aerial camera.
    pub fn idle(&mut self, dt: f32) {
        self.tick = self.tick.wrapping_add(1);
        self.age += dt;
        self.fov = 0.9;
        self.blackout = (self.blackout - dt).max(0.0);
        let a = self.age * 0.014;
        let c = self.world.places.first().map_or(V2::default(), |p| self.world.node(crate::world::ni(p.node.0, p.node.1)));
        let p = c + v2(a.cos(), a.sin()) * 260.0;
        let y = self.world.height(p).max(0.0) + 34.0;
        self.cam = Xf::from_yp(a + PI * 0.94, -0.16, p.at(y));
        self.focus = c.lerp(p, 0.7).at(0.0);
        self.room = None;
        self.populate();
        self.drive_all(dt);
        self.move_cars(dt);
        self.think(dt);
    }
    /// Scene seen by the traffic camera at the junction nearest to the player.
    pub fn draw_junction(&mut self, s: &mut Scene) {
        let n = road_node(&self.world, self.me.pos.xz());
        let c = self.world.node(n);
        let d = self.world.neighbours(n).max_by_key(|x| x.3).map_or(v2(1.0, 0.0), |x| (self.world.node(x.0) - c).norm());
        let p = c - d * 9.0 + d.perp() * 6.0;
        let eye = p.at(self.world.height(p) + 6.8);
        let keep = (self.cam, self.fov, self.room.take(), self.blackout);
        self.cam = Xf::from_yp(yaw_of(d.at(0.0)) - 0.1, -0.3, eye);
        self.fov = 1.1;
        self.blackout = 0.0;
        self.cctv = true;
        self.draw(s, 0.6);
        self.cctv = false;
        (self.cam, self.fov, self.room, self.blackout) = keep;
    }
    #[cfg(feature = "probe")]
    pub fn probe_car(&mut self, kind: usize) {
        let n = road_node(&self.world, self.me.pos.xz());
        let c = self.world.node(n);
        let d = self.world.neighbours(n).max_by_key(|x| x.3).map_or(v2(0.0, 1.0), |x| (self.world.node(x.0) - c).norm());
        let p = c + d * 14.0 + d.perp() * 1.8;
        let i = self.add_car(kind, p.at(0.0), yaw_of(d.at(0.0)), Role::Loose, 77);
        if let Some(u) = self.cars.get_mut(i) {
            u.touched = true;
            let id = u.car.id;
            self.board(id);
        }
    }
    #[cfg(feature = "probe")]
    /// Stands the player next to a fixture of the current room.
    /// Adds traffic seconds spent moving, on the wrong half of the road, off the road, standing, and crashes.
    #[cfg(feature = "probe")]
    pub fn probe_lanes(&mut self, sum: &mut [f32; 6], dt: f32) {
        for u in self.cars.iter().filter(|u| u.role == Role::Traffic && u.rider.is_some()) {
            if u.car.speed().abs() < 0.8 {
                sum[3] += dt;
                continue;
            }
            sum[0] += dt;
            let p = u.car.pos.xz();
            let near = self.world.edges_near(p).into_iter().filter(|e| e.class >= 2).map(|e| (e.nearest(p), e.class)).min_by(|a, b| a.0.0.total_cmp(&b.0.0));
            let Some(((d, q, along), class)) = near else { continue };
            let node = self.world.node(crate::agents::road_node(&self.world, p));
            if (node - p).len() < 9.5 {
                sum[5] += dt;
                continue;
            }
            let f = u.car.forward().xz();
            let along = if along.dot(f) < 0.0 { along * -1.0 } else { along };
            if (p - q).dot(along.perp()) < -0.4 {
                sum[1] += dt;
            }
            if d > crate::world::HALF_W.at(class as usize) + 0.5 {
                sum[2] += dt;
            }
        }
        sum[4] += std::mem::take(&mut self.probe_hits);
    }
    #[cfg(feature = "probe")]
    pub fn probe_near(&mut self, what: &str) -> bool {
        let Some(r) = &self.room else { return false };
        let Some(f) = r.fixtures.iter().find(|f| if what == "deskplug" { f.kind == Fit::Charger && f.pos.y > 0.65 } else { format!("{:?}", f.kind).eq_ignore_ascii_case(what) }) else { return false };
        let t = r.frame.point(f.pos);
        let ahead = r.frame.dir(heading(f.yaw));
        let q = match f.kind {
            Fit::Tv => t + ahead * 1.8,
            Fit::Laptop | Fit::Charger | Fit::Socket => t + ahead * 0.62,
            _ => t + r.frame.z * 0.7,
        };
        self.me.pos = q.xz().at(r.frame.t.y);
        self.me.look = v2(yaw_of(t - q), if matches!(f.kind, Fit::Laptop | Fit::Charger | Fit::Socket) { -0.8 } else { -0.1 });
        true
    }
    /// Goes up to a flat, switches everything on and faces one kind of fixture.
    #[cfg(feature = "probe")]
    pub fn probe_flat(&mut self, what: &str) {
        let home = self.homes.first().copied();
        let Some(b) = self.nearest_by(&|b| home.map_or(b.usage == Use::Home, |h| b.id == h)) else { return };
        self.riding = None;
        self.open_floor(&b, 1.min(b.floors - 1), false);
        let Some(r) = &mut self.room else { return };
        for f in &mut r.fixtures {
            f.on = true;
        }
        let kinds: Vec<String> = r.fixtures.iter().map(|f| format!("{:?}", f.kind)).collect();
        println!("  fixtures {}", kinds.join(" "));
        if let Some(k) = what.strip_prefix("clock") {
            return self.probe_clock(k.parse().unwrap_or(0));
        }
        if let Some(f) = r.fixtures.iter().find(|f| format!("{:?}", f.kind).eq_ignore_ascii_case(what)) {
            let t = r.frame.point(f.pos);
            let mid = r.frame.point(v3((r.lo.x + r.size.x) * 0.5, 0.0, -r.size.z * 0.5));
            let d = (0..16)
                .map(|i| heading(i as f32 / 16.0 * TAU))
                .max_by(|a, b| r.ray(t.xz().at(r.frame.t.y + 1.0) + *a * 0.5, *a, 3.0).total_cmp(&r.ray(t.xz().at(r.frame.t.y + 1.0) + *b * 0.5, *b, 3.0)))
                .unwrap_or((mid - t).norm());
            let d = if matches!(f.kind, Fit::Tv | Fit::Tea | Fit::Coffee | Fit::Seat | Fit::Cooler | Fit::Fan | Fit::Washer | Fit::Dryer | Fit::Boiler | Fit::Fuse | Fit::Meter) {
                r.frame.dir(f.out())
            } else {
                d
            };
            let far = (r.ray(t.xz().at(r.frame.t.y + 1.0) + d * 0.4, d, 3.0) + 0.1).clamp(0.6, 1.7);
            self.me.pos = (t + d * far).xz().at(r.frame.t.y);
            self.me.look = v2(yaw_of(-d), -0.2);
            self.me.yaw = self.me.look.x;
        }
    }
    /// Stands in front of a wall clock of the current room.
    #[cfg(feature = "probe")]
    pub fn probe_clock(&mut self, k: usize) {
        let Some(r) = &self.room else { return };
        println!("  clocks {}", r.clocks.len());
        let Some(c) = r.clocks.get(k).map(|c| r.frame.then(*c)) else { return };
        let far = (r.ray(c.t.xz().at(r.frame.t.y + 1.0) + c.z * 0.4, c.z, 3.0) + 0.1).clamp(0.6, 1.9);
        self.me.pos = (c.t + c.z * far).xz().at(r.frame.t.y);
        self.me.look = v2(yaw_of(-c.z), 0.12);
        self.me.yaw = self.me.look.x;
    }
    /// Drops the current vehicle at the stop of the running job.
    #[cfg(feature = "probe")]
    pub fn probe_lineup(&mut self, from: usize, count: usize) {
        for k in 0..count {
            let id = self.next_id();
            let (at, body) = (Xf::yaw(self.me.look.x, self.me.pos).point(v3((k as f32 - count as f32 * 0.5 + 0.5) * 0.8, 0.0, -3.0)), from + k);
            let mut p = Person::new(
                id,
                match body {
                    crate::spouse::BODY => Dress::Wife,
                    23..=26 => Dress::Pupil,
                    _ => Dress::Swim,
                },
                body as u32,
                at,
                self.bodies.len(),
            );
            (p.mind, p.script, p.body, p.yaw) = (Mind::Act, true, body, wrap_angle(self.me.look.x + PI));
            self.people.push(p);
        }
    }
    #[cfg(feature = "probe")]
    pub fn probe_arm(&mut self) {
        for k in [1, 3, 4, 6] {
            self.give(k, 90);
        }
    }
    #[cfg(feature = "probe")]
    pub fn probe_job(&mut self) {
        let Some(j) = &self.job else { return println!("  no job, money {} done {}", self.me.money, self.stats.jobs) };
        println!("  job {:?} stage {} timer {:.0} reward {} money {} done {}", j.kind, j.stage, j.timer, j.reward, self.me.money, self.stats.jobs);
        let p = j.target.at(self.world.ground(j.target).0);
        if let (0, van @ 1..) = (j.stage, j.load.lent) {
            return self.board(van);
        }
        let r = self.riding;
        if let Some(u) = self.cars.iter_mut().find(|c| Some(c.car.id) == r) {
            u.car.pos = p;
            u.car.vel = V3::default();
        }
        self.me.pos = p;
    }
    /// Blows up the closest car that nobody sits in.
    #[cfg(feature = "probe")]
    pub fn probe_boom(&mut self) {
        let (at, r) = (self.me.pos, self.riding);
        if let Some(u) = self.cars.iter_mut().filter(|c| Some(c.car.id) != r).min_by(|a, b| (a.car.pos - at).len2().total_cmp(&(b.car.pos - at).len2())) {
            u.car.health = 0.0;
        }
    }
    /// Walks a mission through its steps without a player.
    #[cfg(feature = "probe")]
    pub fn probe_auto(&mut self) -> bool {
        let Some(car) = self.script.as_ref().map(|s| s.car) else { return false };
        self.me.hp = 100.0;
        self.line = None;
        audio::speak(None);
        if let Some(s) = &mut self.script {
            s.wait = s.wait.map(|_| 0.0);
        }
        self.clear_wanted(true);
        for p in self.people.iter_mut().filter(|p| p.mind == Mind::Foe) {
            p.hp = 0.0;
        }
        let here = self.me.pos.xz();
        if let Some(p) = self.goal_at {
            let shop = [(Use::Cafe, "cafe"), (Use::Market, "market")].into_iter().find(|(u, _)| self.room.is_none() && self.nearest_of(*u).is_some_and(|b| (b.door_pos().xz() - p).len() < 1.0));
            if self.room.is_none() && (p - self.front_door()).len() < 1.0 && (p - here).len() < 1.0 {
                self.probe_house();
            } else if let Some((_, name)) = shop {
                self.probe_shop(name);
            } else if (p - here).len() > 6.0 {
                self.room = None;
                self.me.pos = p.at(self.world.ground(p).0);
                let r = self.riding;
                if let Some(u) = self.cars.iter_mut().find(|c| Some(c.car.id) == r) {
                    u.car.pos = self.me.pos;
                    u.car.vel = V3::default();
                }
            }
        } else if car != 0 {
            self.room = None;
            let leaving = self.riding == Some(car);
            if leaving && self.age % 1.0 < 0.5 {
                self.riding = None;
            } else if let Some(u) = self.cars.iter_mut().find(|c| c.car.id == car) {
                u.role = Role::Player;
                self.me.pos = u.car.pos;
                self.riding = Some(car);
            }
        } else if self.room.as_ref().is_some_and(|r| r.building.usage == Use::Home) {
            if let Some(b) = self.room.as_ref().filter(|r| r.floor == 0).map(|r| r.building) {
                self.open_floor(&b, 1, true);
            }
        } else if self.line.is_none() && self.room.as_ref().is_some_and(|r| matches!(r.building.usage, Use::Headman | Use::Cafe)) {
            let door = self.room.take().map(|r| r.building.door_pos().xz()).unwrap_or(here);
            self.me.pos = door.at(self.world.ground(door).0);
        }
        true
    }
    /// Stands the player at the desk in the family flat.
    #[cfg(feature = "probe")]
    pub fn probe_desk(&mut self) {
        self.family_flat();
        let id = self.homes.first().copied().unwrap_or(0);
        if self.laptop().is_none()
            && let Some(b) = self.search(&|b| b.id == id, self.home_door())
        {
            self.riding = None;
            let floor = u32::from(b.floors > 2);
            self.open_floor(&b, floor, floor > 0);
        }
        if let Some(f) = self.laptop() {
            self.me.pos = v3(0.0, self.me.pos.y, 0.0) + f.point(v3(0.0, 0.0, 0.9)).xz().at(0.0);
            self.me.look = v2(yaw_of(-f.z), -0.35);
            self.me.yaw = self.me.look.x;
        }
        println!("  desk {} homes {:?}", self.laptop().is_some(), self.homes);
    }
    /// Stands the player inside the door of the games room.
    #[cfg(feature = "probe")]
    pub fn probe_den(&mut self) {
        let Some(f) = self.fixture_frame(Fit::Tower) else { return println!("  no den") };
        self.me.pos = v3(0.0, self.me.pos.y, 0.0) + f.point(v3(0.75, 0.0, 0.95)).xz().at(0.0);
        self.me.look = v2(yaw_of(-f.z) - 0.4, -0.2);
        self.me.yaw = self.me.look.x;
    }
    /// Stands across the pavement from the door of the family house.
    #[cfg(feature = "probe")]
    pub fn probe_door(&mut self) {
        let id = self.homes.first().copied().unwrap_or(0);
        let Some(b) = self.search(&|b| b.id == id, self.home_door()) else { return };
        let out = b.frame().dir(v3(0.0, 0.0, 1.0));
        let q = (b.door_pos() + out * 1.2).xz();
        self.me.pos = q.at(self.world.ground(q).0);
        self.me.look = v2(yaw_of(-out), 0.0);
        (self.riding, self.room) = (None, None);
    }
    /// Goes in through the front door of the family house.
    #[cfg(feature = "probe")]
    fn probe_house(&mut self) {
        let id = self.homes.first().copied().unwrap_or(0);
        if let Some(b) = self.search(&|b| b.id == id, self.home_door()) {
            println!("  house of {} floors", b.floors);
            self.riding = None;
            self.open_floor(&b, 0, false);
        }
    }
    #[cfg(feature = "probe")]
    fn probe_use(name: &str) -> Use {
        match name {
            "home" => Use::Home,
            "cafe" => Use::Cafe,
            "market" => Use::Market,
            "arms" => Use::Arms,
            "clothes" => Use::Clothes,
            "barber" => Use::Barber,
            "grill" => Use::Grill,
            "sweets" => Use::Sweets,
            "headman" => Use::Headman,
            "post" => Use::Post,
            "kervan" => Use::Kervan,
            "mandal" => Use::Mandal,
            "rihtim" => Use::Rihtim,
            "school" => Use::School,
            "studio" => Use::Studio,
            "club" => Use::Club,
            "phones" => Use::Phones,
            "computers" => Use::Computers,
            "garage" => Use::Garage,
            "police" => Use::Police,
            "office" => Use::Office,
            "hall" => Use::Hall,
            "mosque" => Use::Mosque,
            _ => Use::Clinic,
        }
    }
    /// Stands across the pavement from the nearest shop of a kind.
    #[cfg(feature = "probe")]
    pub fn probe_front(&mut self, name: &str) {
        if let Some(b) = self.nearest_of(Self::probe_use(name)) {
            let out = b.frame().dir(v3(0.0, 0.0, 1.0));
            let q = (b.door_pos() + out * 6.5).xz();
            self.me.pos = q.at(self.world.ground(q).0);
            self.me.look = v2(yaw_of(-out), 0.12);
            (self.riding, self.room) = (None, None);
        }
    }
    #[cfg(feature = "probe")]
    pub fn probe_shop(&mut self, name: &str) {
        if let Some(b) = self.nearest_of(Self::probe_use(name)) {
            self.riding = None;
            self.open_floor(&b, 0, false);
        }
    }

    /// The list of a shop, without going to its counter.
    #[cfg(feature = "probe")]
    pub fn probe_list(&mut self, name: &str) {
        self.open_shop(Self::probe_use(name));
    }
    pub fn hours(&self) -> f32 {
        self.day as f32 * 24.0 + self.hour
    }
    fn clock(&mut self, dt: f32) {
        let before = (self.hour * 60.0) as u32;
        self.hour += dt / 120.0;
        // The long hand of a clock close by moves on with a tick.
        if (self.hour * 60.0) as u32 != before
            && let Some(at) = self.room.as_ref().and_then(|r| r.clocks.iter().map(|c| r.frame.point(c.t)).find(|p| (*p - self.me.pos).len() < 4.5))
        {
            audio::play(Snd::Tick, at, 0.1);
        }
        if self.hour >= 24.0 {
            self.hour -= 24.0;
            self.day += 1;
            self.new_day_block();
        }
        // However the time went by, asleep or in a cell, hair grew with it.
        let passed = self.hours() - self.grown;
        if passed > 0.05 && self.mirror.is_none() {
            self.me.groom.grow(passed.min(72.0) / 24.0);
        }
        if passed > 0.05 || passed < 0.0 {
            self.grown = self.hours();
        }
        let w = &mut self.weather;
        while w.next.len() < 4 {
            let r = self.rng.f();
            w.next.push_back(if r < 0.45 {
                (self.rng.range(0.1, 0.4), 0.0)
            } else if r < 0.75 {
                (self.rng.range(0.5, 0.85), 0.0)
            } else {
                (1.0, self.rng.range(0.4, 1.0))
            });
        }
        w.hold -= dt;
        if w.hold <= 0.0 {
            w.hold = 300.0;
            w.next.rotate_left(1);
            w.next.pop_back();
        }
        if let Some((c, r)) = w.next.front().copied() {
            w.cloud = approach(w.cloud, c, dt * 0.02);
            w.rain = approach(w.rain, if w.cloud > 0.8 { r } else { 0.0 }, dt * 0.03);
        }
        w.wet = if w.rain > 0.05 { (w.wet + dt * 0.04 * w.rain).min(1.0) } else { (w.wet - dt * 0.008).max(0.0) };
        w.flash = (w.flash - dt * 4.0).max(0.0);
        if w.rain > 0.7 && self.rng.chance(dt * 0.035) {
            w.flash = 1.0;
            let a = self.rng.range(0.0, TAU);
            audio::vary(Snd::Thunder, self.me.pos + v3(a.cos(), 0.6, a.sin()) * self.rng.range(120.0, 380.0), 5.0, self.rng.range(0.8, 1.1));
        }
    }

    fn transition(&mut self, dt: f32) {
        match self.after {
            Some(a) => {
                let slow = matches!(a, After::Clinic | After::Station);
                self.blackout += dt * if slow { 0.9 } else { 4.5 };
                if self.blackout >= 1.0 {
                    self.blackout = 1.0;
                    self.after = None;
                    self.arrive(a);
                }
            }
            None => self.blackout = (self.blackout - dt * 2.2).max(0.0),
        }
    }
    /// The closest building of a kind, or the one in the closest city that has it.
    pub fn nearest_of(&self, usage: Use) -> Option<Building> {
        self.nearest_by(&|b| b.usage == usage)
    }
    pub fn nearest_by(&self, fits: &dyn Fn(&Building) -> bool) -> Option<Building> {
        let here = self.me.pos.xz();
        self.search(fits, here).or_else(|| {
            let mut cities: Vec<V2> = self.world.places.iter().filter(|p| p.kind == crate::world::Kind::City).map(|p| self.world.node(crate::world::ni(p.node.0, p.node.1))).collect();
            cities.sort_by(|a, b| (*a - here).len().total_cmp(&(*b - here).len()));
            cities.into_iter().find_map(|c| self.search(fits, c))
        })
    }
    pub fn search(&self, fits: &dyn Fn(&Building) -> bool, here: V2) -> Option<Building> {
        let (i, j) = World::cell_of(here);
        let mut best: Option<(f32, Building)> = None;
        for r in 0..26 {
            for b in -r..=r {
                for a in -r..=r {
                    let c = (i + a, j + b);
                    if i32::max(a.abs(), b.abs()) == r && self.world.zone.at(ci(c.0, c.1)).paved() {
                        for q in crate::city::buildings(&self.world, c) {
                            let d = (q.door_pos().xz() - here).len();
                            if fits(&q) && best.as_ref().is_none_or(|x| d < x.0) {
                                best = Some((d, q));
                            }
                        }
                    }
                }
            }
            if best.is_some() {
                break;
            }
        }
        best.map(|b| b.1)
    }
    fn arrive(&mut self, a: After) {
        match a {
            After::Clinic | After::Station => {
                let clinic = a == After::Clinic;
                let fee = (self.me.money / 10).clamp(0, 2500);
                self.me.money -= fee;
                self.me.hp = 100.0;
                self.me.anim = Anim::new(1);
                self.riding = None;
                self.room = None;
                self.people.retain(|p| !p.inside);
                self.clear_wanted(false);
                if !clinic {
                    for (i, (o, m)) in self.me.owned.iter_mut().zip(self.me.ammo.iter_mut()).enumerate() {
                        *o &= i == 0;
                        *m = 0;
                    }
                    self.me.weapon = 0;
                }
                if let Some(b) = self.nearest_of(if clinic { Use::Clinic } else { Use::Police }) {
                    let p = b.door_pos() + b.frame().z * 1.2;
                    self.me.pos = v3(p.x, self.world.ground(p.xz()).0, p.z);
                    self.me.look.x = yaw_of(b.frame().z);
                }
                self.me.vel = V3::default();
                self.hour = (self.hour + 5.0) % 24.0;
                self.note(if clinic {
                    tr("Dispanserde pansuman yapıldı.", "Patched up at the clinic.")
                } else {
                    tr("Kefaletle bırakıldın, silahlarına el kondu.", "Released on bail, weapons confiscated.")
                });
                self.note(format!("-₺{fee}"));
            }
            After::Enter(id) => {
                let found = self.streamer.around(self.me.pos.xz(), 1).flat_map(|t| &t.buildings).find(|b| b.id == id).copied();
                if let Some(b) = found {
                    self.open_floor(&b, 0, false);
                }
            }
            After::Leave => {
                self.leave_drapes();
                if let Some(b) = self.room.as_ref().map(|r| r.building) {
                    let p = b.door_pos() + b.frame().z * 0.5;
                    self.me.pos = v3(p.x, self.world.ground(p.xz()).0, p.z);
                    self.me.look.x = yaw_of(b.frame().z);
                    self.room = None;
                    self.brew.clear();
                    self.people.retain(|p| !p.inside);
                    audio::play(Snd::Door, self.me.pos, 0.8);
                }
            }
            After::Cab => self.cab_ride(),
            After::Doze => self.doze_off(),
            After::Land(t) => self.land(t),
            After::Sleep => self.lie_down(),
            After::Rise => self.get_up(),
            After::Answer => self.answer_door(),
            After::Shut => self.shut_door(),
            After::Drill => self.begin_drill(),
        }
    }
    /// Fits out one floor and brings in whoever works there; Selim stays where he is.
    pub fn furnish(&mut self, b: &Building, floor: u32, unit: Option<usize>) -> Interior {
        self.leave_drapes();
        self.know_block(b);
        let mut r = Interior::build(b, floor, &self.setup(b, floor, unit), &|f, i| {
            let bits = self.fixtures.get(&(b.id, f)).copied().unwrap_or_default();
            (i < 64 && bits.at(1) >> i & 1 == 1).then_some(bits.at(0) >> i & 1 == 1)
        });
        r.home = self.home_id(&r);
        self.hang_drapes(&mut r);
        let along = self.mate.with;
        let kept: Vec<u32> = self.people.iter().filter(|p| self.stays(p)).map(|p| p.id).collect();
        self.people.retain(|p| !p.inside || along && p.mind == Mind::Mate || kept.contains(&p.id));
        self.brew.clear();
        if let Some((p, yaw)) = r.keeper {
            let id = self.next_id();
            let dress = if b.usage == Use::Police { Dress::Police } else { Dress::Civil };
            let mut k = Person::new(id, dress, b.id ^ 0x3131, r.frame.point(p), self.bodies.len());
            k.mind = Mind::Keeper;
            k.inside = true;
            k.soul = (b.id ^ 0x3131) | 1;
            k.yaw = wrap_angle(yaw_of(r.frame.dir(heading(yaw))));
            self.people.push(k);
        }
        r
    }
    pub fn open_floor(&mut self, b: &Building, floor: u32, landing: bool) {
        let r = self.furnish(b, floor, None);
        let at = if landing { r.landing } else { r.entry };
        self.me.pos = r.frame.point(at);
        self.me.look = v2(yaw_of(r.frame.dir(v3(0.0, 0.0, -1.0))), -0.08);
        self.me.vel = V3::default();
        self.me.yaw = self.me.look.x;
        self.room = Some(r);
        self.fill_desks();
        self.fill_club();
        audio::play(Snd::Door, self.me.pos, 0.8);
    }
    /// Steps over to another floor of the building he is in, on the stairs or in the lift.
    fn change_floor(&mut self, floor: u32) {
        let Some((b, lift)) = self.room.as_mut().map(|r| (r.building, r.way.as_mut().and_then(|w| w.lift.take()))) else { return };
        let mut r = self.furnish(&b, floor, None);
        if let Some(w) = &mut r.way {
            w.lift = lift;
        }
        self.room = Some(r);
        self.fill_desks();
        self.fill_club();
    }
    /// Lets the building follow where he has climbed or ridden to.
    fn run_floors(&mut self) {
        let Some(r) = &self.room else { return };
        let lift = r.way.as_ref().and_then(|w| w.lift.as_ref());
        if lift.is_some_and(|l| l.rang) {
            audio::play(Snd::Lift, self.me.pos + UP, if r.aboard(self.me.pos) { 0.7 } else { 0.4 });
        }
        let ride = lift.filter(|l| l.moving() && r.aboard(self.me.pos)).and_then(|l| l.target());
        if let Some(f) = ride.or_else(|| r.passed(self.me.pos)).filter(|f| *f != r.floor) {
            self.change_floor(f);
        }
    }
    /// The buttons inside the cabin.
    fn open_lift(&mut self) {
        let Some(l) = self.room.as_ref().and_then(|r| r.way.as_ref()?.lift.as_ref()) else { return };
        let here = l.floor() as usize;
        let items = (0..l.stops())
            .rev()
            .map(|f| Item { name: if f == 0 { ["Zemin kat".into(), "Ground floor".into()] } else { [format!("{f}. kat"), format!("Floor {f}")] }, price: 0, act: Buy::Floor(f as u32) })
            .collect::<Vec<_>>();
        self.shop = Some(Shop { usage: Use::Home, title: Some(tr("Asansör", "Lift")), cursor: items.len() - 1 - here, items });
        audio::ui(Snd::Click);
    }
    pub fn send_lift(&mut self, floor: u32) {
        self.shop = None;
        if let Some(l) = self.room.as_mut().and_then(|r| r.way.as_mut()?.lift.as_mut()) {
            l.send(floor);
        }
        audio::play(Snd::Switch, self.me.pos + UP, 0.6);
    }

    fn walk(&mut self, input: &Input, set: &Settings, dt: f32) {
        self.me.daze = (self.me.daze - dt).max(0.0);
        let stick = if self.me.daze > 0.0 || self.rooted() || self.fields.busy() || self.stock.busy() { V2::default() } else { input.walk(set) };
        let look = self.me.look;
        let w = ALL.get(self.me.weapon).copied().unwrap_or(ALL[0]);
        let armed = self.me.weapon > 0;
        let aiming = armed && !self.brew.holding() && !self.me.swim && !self.ring.open && (input.held(set, Act::Aim) || (input.held(set, Act::Fire) && self.me.reload <= 0.0));
        if self.me.swim {
            self.me.anim.crouch = 0.0;
        } else if input.pressed(set, Act::Crouch) {
            self.me.anim.crouch = if self.me.anim.crouch > 0.5 { 0.0 } else { 0.51 };
        }
        let low = self.me.anim.crouch > 0.5;
        self.me.anim.crouch = if low { approach(self.me.anim.crouch, 1.0, dt * 4.0) } else { approach(self.me.anim.crouch, 0.0, dt * 4.0) };
        let sprint = input.held(set, Act::Sprint) && !aiming && !low && self.me.breath > 0.02 && stick.len() > 0.4;
        self.me.breath = if sprint { (self.me.breath - dt * 0.055 / (1.0 + self.edge(Skill::Wind))).max(0.0) } else { (self.me.breath + dt * 0.11).min(self.sleep.wind()) };
        let laden = self.me.anim.carry > 0.5;
        if self.me.vel.xz().len() > 1.0 {
            if sprint || self.me.swim {
                self.learn(Skill::Wind, dt * if sprint { 0.8 } else { 0.4 });
            }
            if laden {
                self.learn(Skill::Power, dt * 0.5);
            }
        }
        let depth = if self.room.is_some() { 0.0 } else { (SEA - self.me.ground).max(0.0) };
        let wade = 1.0 - 0.5 * smooth(0.1, 1.3, depth);
        let pace = if self.me.swim {
            if sprint { 2.7 } else { 1.7 }
        } else if low {
            1.5
        } else if aiming {
            1.7
        } else if self.duel.me.guard {
            1.5
        } else if sprint {
            6.6
        } else if self.room.is_some() {
            2.1
        } else {
            3.1
        } * if self.me.swim { 1.0 } else { wade }
            * if laden { 0.84 + 0.6 * self.edge(Skill::Power) } else { 1.0 };
        let (f, r) = (heading(look.x), v3(look.x.cos(), 0.0, look.x.sin()));
        let mut want = (r * stick.x + f * stick.y) * pace;
        let lift = f32::from(input.held(set, Act::Jump)) - f32::from(input.held(set, Act::Crouch));
        if self.me.swim && self.me.under {
            let ahead = -Xf::from_yp(look.x, look.y, V3::default()).z;
            want = (r * stick.x + ahead * stick.y) * pace;
        }
        want.y += lift * 1.5;
        let floor = self.me.pos.y <= self.me.ground + 0.02;
        let grip = if self.me.swim || self.me.daze > 0.0 {
            2.6
        } else if floor {
            10.0
        } else {
            1.6
        };
        let k = 1.0 - (-grip * dt).exp();
        self.me.vel.x += (want.x - self.me.vel.x) * k;
        self.me.vel.z += (want.z - self.me.vel.z) * k;
        if floor && input.pressed(set, Act::Jump) && self.room.is_none() && !self.me.swim && !self.duel.me.guard && !self.kicks() {
            self.me.vel.y = 4.6;
            self.me.breath = (self.me.breath - 0.05).max(0.0);
        }
        let mut p = self.me.pos + self.me.vel * dt;
        if let Some(room) = &self.room {
            let was = self.me.pos.y;
            let steep = room.on_stairs(p);
            p = room.slide(if steep { self.me.pos + self.me.vel * (dt * 0.72) } else { p }, 0.26);
            let y = room.ground(p.xz().at(was));
            for q in self.people.iter().filter(|q| q.inside && !steep && !self.tied(q.id)) {
                let d = (p - q.pos).xz();
                if d.len() < 0.6 && d.len() > 1e-3 {
                    p += (d.norm() * (0.6 - d.len())).at(0.0);
                }
            }
            p.y = if steep { damp(was, y, 22.0, dt) } else { y };
            self.me.ground = y;
            self.me.kind = if steep { 1 } else { 4 };
            self.me.vel.y = 0.0;
        } else {
            p = slide(&self.streamer, p, 0.3, 1.8);
            for c in &self.cars {
                if let Some(d) = SPECS.get(c.car.kind).and_then(|s| c.car.contains(s, p, 0.28)) {
                    p += d;
                    let hit = c.car.vel.len();
                    if hit > 5.0 {
                        self.me.vel += c.car.vel * 0.7 + UP * 2.0;
                        let k = hit * hit * 0.14;
                        self.wound(k);
                        break;
                    }
                }
            }
            for q in self.people.iter().filter(|q| q.alive() && !q.inside && !self.tied(q.id)) {
                let d = (p - q.pos).xz();
                if d.len() < 0.55 && d.len() > 1e-3 {
                    p += (d.norm() * (0.55 - d.len())).at(0.0);
                }
            }
            let (g, kind) = self.world.ground_by(p);
            let (g, kind) = tread(&self.streamer, p).filter(|y| *y > g).map_or((g, kind), |y| (y, 2));
            (self.me.ground, self.me.kind) = (g, kind);
            self.me.swim = SEA - g > if self.me.swim { 1.3 } else { 1.45 } && p.y < SEA + 0.2;
            if self.me.swim {
                p.y = self.buoy(p, want.y, g, dt);
            } else if p.y > g + 0.02 && (self.me.vel.y > 0.0 || p.y > g + 0.45) {
                self.me.vel.y -= 11.5 * dt;
            } else {
                if self.me.vel.y < -9.5 {
                    let k = (self.me.vel.y.abs() - 9.0) * 9.0;
                    self.wound(k);
                }
                if self.me.vel.y < -2.5 {
                    self.me.anim.thud = (self.me.vel.y * -0.14).min(1.0);
                    self.me.step = 1.0;
                }
                self.me.vel.y = 0.0;
                p.y = if p.y < g { damp(p.y, g, 22.0, dt).max(g - 0.25) } else { g };
            }
        }
        self.me.pos = p;
        if !self.me.swim {
            self.me.under = false;
        }
        let speed = self.me.vel.xz().len();
        let turn = if let Some(y) = self.facing() {
            y
        } else if aiming || self.eye() == View::First {
            look.x
        } else if speed > 0.3 {
            yaw_of(self.me.vel)
        } else {
            self.me.yaw
        };
        let old = self.me.yaw;
        self.me.yaw = wrap_angle(self.me.yaw + wrap_angle(turn - self.me.yaw) * (1.0 - (-if self.me.swim { 4.0 } else { 13.0 } * dt).exp()));
        let yaw = self.me.yaw;
        let local = v2(self.me.vel.dot(v3(yaw.cos(), 0.0, yaw.sin())), self.me.vel.dot(heading(yaw)));
        let before = self.me.anim.phase;
        let air = f32::from(self.me.pos.y > self.me.ground + 0.3 && !self.me.swim);
        let a = &mut self.me.anim;
        let wet = self.me.swim;
        let flow = if wet { v2(local.x, local.y.hypot(self.me.vel.y * f32::from(self.me.under))) } else { local };
        a.step(flow, dt);
        a.swim = damp(a.swim, f32::from(wet), 6.0, dt);
        a.flat = damp(a.flat, if wet { smooth(0.35, 1.1, flow.len()) } else { 0.0 }, 3.2, dt);
        a.under = damp(a.under, f32::from(self.me.under), 4.0, dt);
        let climb = if self.me.under { self.me.vel.y.atan2(speed.max(0.25)).clamp(-1.35, 1.35) } else { 0.0 };
        a.climb = damp(a.climb, climb, 4.0, dt);
        let bank = if wet || speed < 1.0 { 0.0 } else { (wrap_angle(yaw - old) / dt.max(1e-3) * speed * -0.011).clamp(-0.16, 0.16) };
        a.lean = damp(a.lean, bank, 7.0, dt);
        a.air = damp(a.air, air, 12.0, dt);
        a.sit = 0.0;
        a.saddle = None;
        a.fall = if self.me.daze > 0.0 { damp(a.fall, smooth(0.0, 0.9, self.me.daze), 9.0, dt) } else { 0.0 };
        a.hold = if !armed || self.me.swim || self.fields.busy() || self.stock.busy() || self.brew.holding() {
            Hold::None
        } else if w.long {
            Hold::Long
        } else {
            Hold::Pistol
        };
        a.aim = approach(a.aim, f32::from(aiming), dt * 7.0);
        a.pitch = look.y;
        a.look = if aiming { 0.0 } else { wrap_angle(look.x - yaw).clamp(-0.9, 0.9) };
        self.me.step += (a.phase - before).rem_euclid(1.0);
        if self.me.swim {
            self.stroke(before);
        } else if self.me.step > 0.5 && speed > 0.5 && air < 0.5 {
            self.me.step = 0.0;
            let s = match self.me.kind {
                4 => Snd::StepWood,
                1 | 2 => Snd::StepHard,
                3 => Snd::StepSoft,
                _ => Snd::StepGravel,
            };
            if depth > 0.12 {
                audio::vary(Snd::Stroke, self.me.pos, 0.3 + speed * 0.05, 1.1 + self.rng.f() * 0.3);
                self.splash(self.me.pos, 7, 1.3);
            }
            audio::vary(s, self.me.pos, (0.14 + speed * 0.05) * if low { 0.4 } else { 1.0 }, 0.9 + self.rng.f() * 0.2);
        }
        self.fight(input, set, dt, &w, aiming);
        self.reach(input, set, dt);
        if self.me.hp < 45.0 && self.me.hurt <= 0.0 {
            self.me.hp += dt * 1.2;
        }
    }

    /// Vertical motion in water: falling in, floating, diving and running out of air.
    fn buoy(&mut self, p: V3, want: f32, bed: f32, dt: f32) -> f32 {
        let float = SEA - 1.42;
        let mut y = p.y;
        if y > float + 0.3 {
            self.me.vel.y -= 11.5 * dt;
        } else {
            if self.me.vel.y < -3.0 {
                self.splash(p, 60, 4.2);
                audio::play(Snd::Splash, p, 0.9);
                self.me.vel.y *= 0.45;
            }
            let sunk = float - y;
            let goal = if self.me.under || want < 0.0 { if want.abs() > 0.1 { want } else { 0.12 } } else { sunk * 4.0 };
            self.me.vel.y = damp(self.me.vel.y, goal, 3.4, dt);
            if y > float && self.me.vel.y > 0.0 {
                y = damp(y, float, 8.0, dt);
                self.me.vel.y = 0.0;
            }
        }
        let low = bed - 0.55 * self.me.anim.flat;
        if y < low {
            y = low;
            self.me.vel.y = self.me.vel.y.max(0.0);
        }
        let head = float - y;
        let was = self.me.under;
        self.me.under = head > if was { 0.2 } else { 0.5 };
        if was && !self.me.under {
            self.splash(p, 24, 2.2);
            audio::vary(Snd::Stroke, p, 0.6, 0.9);
            if self.me.lungs < 0.6 {
                audio::play(Snd::Breath, p, 0.7);
            }
        } else if !was && self.me.under {
            audio::play(Snd::Bubble, p, 0.6);
        }
        if self.me.under {
            self.me.lungs = (self.me.lungs - dt / 40.0).max(0.0);
            if self.me.lungs <= 0.0 {
                self.wound(9.0 * dt);
            }
        } else {
            self.me.lungs = (self.me.lungs + dt / 5.0).min(1.0);
        }
        y
    }

    /// Splashes, bubbles and sound tied to the arm cycle.
    fn stroke(&mut self, before: f32) {
        let (flat, now) = (self.me.anim.flat, self.me.anim.phase);
        let passed = |t: f32| (now - t).rem_euclid(1.0) < 0.5 && (before - t).rem_euclid(1.0) > 0.5;
        let (f, r) = (heading(self.me.yaw), v3(self.me.yaw.cos(), 0.0, self.me.yaw.sin()));
        let at = self.me.pos + f * (0.9 * flat);
        if self.me.under {
            if passed(0.6) {
                audio::vary(Snd::Bubble, at, 0.3, 0.8 + self.rng.f() * 0.4);
                for _ in 0..9 {
                    let j = v3(self.rng.range(-0.2, 0.2), self.rng.range(0.5, 1.1), self.rng.range(-0.2, 0.2));
                    let size = self.rng.range(0.008, 0.028);
                    self.spark(at + UP * 1.3 + j * 0.3, j, size, 0.006, 2.0, [0.75, 0.9, 0.95, 0.55], false, -0.7);
                }
            }
        } else if flat > 0.5 {
            for (t, s) in [(0.98, -1.0), (0.48, 1.0)] {
                if passed(t) {
                    let hand = self.me.pos + f * 1.25 + r * (0.2 * s);
                    self.splash(hand, 10, 1.5);
                    audio::vary(Snd::Stroke, hand, 0.28 + self.me.anim.speed * 0.06, 0.9 + self.rng.f() * 0.25);
                }
            }
            if self.rng.chance(0.2) {
                self.splash(self.me.pos - f * 0.85, 2, 1.1);
            }
        } else if passed(0.5) {
            audio::vary(Snd::Stroke, at, 0.12, 0.7 + self.rng.f() * 0.2);
        }
    }
    fn splash(&mut self, at: V3, count: usize, power: f32) {
        for _ in 0..count {
            let a = self.rng.f() * TAU;
            let k = self.rng.range(0.15, 0.6) * power;
            let v = v3(a.cos() * k, self.rng.range(0.5, 1.2) * power, a.sin() * k);
            let size = self.rng.range(0.012, 0.05);
            self.spark(v3(at.x, SEA + 0.02, at.z) + v * 0.06, v, size, 0.05, 0.55, [0.86, 0.92, 0.95, 0.6], false, 9.0);
        }
    }

    /// Sets what the player's face shows and gives the current line to whoever says it.
    /// Lips of somebody who is not one of the people about, while their line is up.
    pub fn lips_of(&self, who: &str) -> crate::face::Lips {
        self.line.as_ref().filter(|l| l.who == who).map_or([0.0; 3], Line::lips)
    }
    fn express(&mut self, dt: f32) {
        self.cheer = (self.cheer - dt).max(0.0);
        let lips = self.line.as_ref().map_or([0.0; 3], Line::lips);
        self.mouth = None;
        let mine = self.line.as_ref().is_some_and(|l| l.who == HERO);
        let me = self.me.pos;
        let hot = self.wanted > 1 || self.me.anim.aim > 0.5 || self.brawling();
        let (up, held) = (self.cell.on && self.riding.is_none(), self.job.as_ref().is_some_and(|j| j.load.held) || self.block.carrying() || self.arms_full.is_some());
        self.me.anim.phone = approach(self.me.anim.phone, f32::from(up && !held), dt * 5.0);
        self.me.anim.carry = approach(self.me.anim.carry, f32::from(held), dt * 5.0);
        let f = &mut self.me.anim.face;
        f.say = if mine { lips } else { [0.0; 3] };
        f.pain = f.pain.max(self.me.hurt);
        f.mood = if hot {
            face::ANGRY
        } else if self.cheer > 0.0 {
            face::GLAD
        } else {
            face::CALM
        };
        #[cfg(feature = "probe")]
        if let Some((mood, say)) = self.probe_face {
            (f.mood, f.say) = (mood, say);
        }
        if mine {
            self.mouth = Some(me + UP * 1.6);
        }
        if mine || self.line.as_ref().is_none_or(|l| l.who == crate::derby::clerk_name()) {
            return;
        }
        let near = |p: &&mut Person| p.alive() && (p.pos - me).len() < 9.0;
        let partner = self.folk.partner();
        if let Some(p) = self.people.iter_mut().filter(near).filter(|p| partner.is_none_or(|id| p.id == id)).min_by(|a, b| (a.pos - me).len2().total_cmp(&(b.pos - me).len2())) {
            p.anim.face.say = lips;
            self.mouth = Some(p.pos + UP * 1.6);
        }
    }
    fn direct(&mut self, dt: f32) {
        let me = self.me.pos;
        let playing = |r: &crate::interior::Interior| {
            r.fixtures.iter().any(|f| f.on && (f.kind == Fit::Radio || f.kind == Fit::Tv && (self.telly.tune.is_some() || self.telly.news || self.telly.cast.is_some())))
        };
        let (i, j) = World::cell_of(me.xz());
        let mood = Mood {
            wanted: self.wanted,
            seen: self.unseen < 6.0,
            foes: self.people.iter().any(|p| p.mind == Mind::Foe && p.alive() && (p.pos - me).len() < 70.0),
            night: self.hour > 20.5 || self.hour < 5.5,
            urban: self.world.owner.at(ci(i, j)) > 0,
            busy: self.cell.tune > 0 || self.lofi().is_some() || self.riding.is_some() && self.radio > 0 || self.room.as_ref().is_some_and(playing) || self.me.hp <= 0.0,
            quiet: self.room.is_some() || self.me.under,
        };
        self.score.step(mood, dt);
    }

    fn pick_weapon(&mut self, input: &Input, set: &Settings, dt: f32) {
        let able = self.riding.is_none()
            && !self.me.swim
            && self.me.hp > 0.0
            && self.after.is_none()
            && self.shop.is_none()
            && self.mirror.is_none()
            && !self.sleep.on
            && !self.brew.holding()
            && !self.brew.still();
        let choice = self.ring.hold(able, input.held(set, Act::Next) || input.pressed(set, Act::Next), self.me.weapon, dt);
        match choice {
            Choice::Tap => self.cycle(1),
            Choice::Pick(k) => self.draw_weapon(k),
            Choice::None => {}
        }
        let owned = self.me.owned;
        self.ring.turn(input, ALL.len(), |k| k == 0 || owned.at(k));
    }
    /// The radio ring, in a car or beside a set that is playing; only a car's radio has an off position.
    fn pick_station(&mut self, input: &Input, set: &Settings, dt: f32) {
        let car = self.riding.is_some() && !self.bus.aboard;
        let able = (car || std::mem::take(&mut self.by_radio)) && self.me.hp > 0.0 && self.after.is_none();
        let last = self.radio;
        let choice = self.tuner.hold(able, input.held(set, Act::Radio) || input.pressed(set, Act::Radio), last, dt);
        self.tuner.turn(input, STATIONS.len() + 1, |k| k > 0 || car);
        self.radio = match choice {
            Choice::Tap if car => (last + 1) % (STATIONS.len() + 1),
            Choice::Tap => last.max(1) % STATIONS.len() + 1,
            Choice::Pick(k) if k > 0 || car => k,
            _ => last,
        };
        if self.radio != last {
            audio::ui(Snd::Switch);
            if self.radio == 0 {
                self.notes.push_back((tr("Radyo kapalı", "Radio off").into(), 2.5));
            }
        }
    }
    fn cycle(&mut self, step: i32) {
        let n = ALL.len() as i32;
        let mut k = self.me.weapon as i32;
        for _ in 0..n {
            k = (k + step).rem_euclid(n);
            if self.me.owned.at(k as usize) || k == 0 {
                break;
            }
        }
        self.draw_weapon(k as usize);
    }
    pub fn draw_weapon(&mut self, k: usize) {
        if k == self.me.weapon || !(self.me.owned.at(k) || k == 0) {
            return;
        }
        self.me.weapon = k;
        self.me.reload = 0.0;
        self.me.anim.reload = 0.0;
        self.me.cool = 0.25;
        audio::ui(Snd::Switch);
    }

    fn fight(&mut self, input: &Input, set: &Settings, dt: f32, w: &Weapon, aiming: bool) {
        self.me.cool -= dt;
        if self.ring.open || self.brew.holding() {
            return;
        }
        if input.wheel != 0 {
            self.cycle(-input.wheel.signum());
            return;
        }
        let k = self.me.weapon;
        if self.me.reload > 0.0 {
            self.me.reload -= dt;
            self.me.anim.reload = (1.0 - self.me.reload / w.reload).clamp(0.0, 1.0);
            if self.me.reload <= 0.0 {
                let need = w.clip - self.me.clip.at(k).min(w.clip);
                let take = need.min(self.me.ammo.at(k));
                let (c, a) = (self.me.clip.at(k) + take, self.me.ammo.at(k) - take);
                put(&mut self.me.clip, k, c);
                put(&mut self.me.ammo, k, a);
                self.me.anim.reload = 0.0;
            }
            return;
        }
        let pull = input.pressed(set, Act::Fire);
        if k == 0 {
            return self.fists(input, set, dt);
        }
        let empty = self.me.clip.at(k) == 0;
        if (input.pressed(set, Act::Reload) && self.me.clip.at(k) < w.clip || (pull && empty)) && self.me.ammo.at(k) > 0 {
            self.me.reload = w.reload;
            audio::play(Snd::Reload, self.me.pos + UP, 0.8);
            return;
        }
        if pull && empty {
            audio::play(Snd::Empty, self.me.pos + UP, 0.7);
        }
        if aiming && (pull || w.auto && input.held(set, Act::Fire)) && self.me.cool <= 0.0 && !empty && self.me.anim.aim > 0.55 {
            self.me.cool = w.gap;
            let left = self.me.clip.at(k) - 1;
            put(&mut self.me.clip, k, left);
            let d = -self.cam.z;
            let start = self.cam.t + d * if self.eye() == View::Third { self.orbit * 0.8 } else { 0.2 };
            let far = match &self.room {
                Some(r) => r.ray(start, d, 100.0),
                None => ray(&self.streamer, start, d, 150.0).map_or(150.0, |h| h.0),
            };
            let near = self
                .people
                .iter()
                .filter(|p| p.alive())
                .filter_map(|p| {
                    let t = (p.pos + UP - start).dot(d);
                    (t > 1.0 && t < far && ((start + d * t) - p.pos).xz().len() < 0.4).then_some(t)
                })
                .fold(far, f32::min);
            let from = self.muzzle(w);
            let to = (start + d * near - from).norm();
            self.me.anim.recoil = w.kick;
            self.me.look.y += w.kick * 0.012 * (1.0 - self.edge(Skill::Aim));
            self.me.look.x += self.rng.range(-0.004, 0.004) * w.kick;
            self.shake = self.shake.max(w.kick * 0.05);
            self.shoot(from, to, k, 0);
        }
    }
    fn muzzle(&self, w: &Weapon) -> V3 {
        let Some(b) = self.bodies.first() else { return self.me.pos };
        let h = Xf::yaw(self.me.yaw, self.me.pos).then(b.pose(&self.me.anim).hand);
        h.point(w.muzzle)
    }
    fn reach(&mut self, input: &Input, set: &Settings, dt: f32) {
        let use_key = config::key_name(set.key(Act::Use));
        let hit = input.pressed(set, Act::Use);
        let look = heading(self.me.look.x);
        if self.room.as_ref().is_some_and(|r| r.aboard(self.me.pos)) {
            if self.room.as_ref().and_then(|r| r.way.as_ref()?.lift.as_ref()).is_some_and(|l| !l.moving()) {
                self.prompt = Some(format!("{use_key}  {}", tr("Kat seç", "Choose a floor")));
                if hit {
                    self.open_lift();
                }
            }
            return;
        }
        let calls = self.room.as_ref().is_some_and(|r| r.nearest(self.me.pos, look).and_then(|i| r.fixtures.get(i)).is_some_and(|f| f.kind == Fit::Lift));
        if !calls && self.near_mate() {
            self.prompt = Some(format!("{use_key}  {}", crate::spouse::NAME));
            if hit {
                self.open_mate();
            }
            return;
        }
        if !calls && self.meet_courier(&use_key, hit) {
            return;
        }
        if !calls && self.read_parcel(&use_key, hit) {
            return;
        }
        if !calls && self.read_mail(&use_key, hit) {
            return;
        }
        if !calls && self.room.is_some() && (self.lift_box(&use_key, hit) || self.accost(&use_key, hit)) {
            return;
        }
        if !calls && self.room.is_some() && self.chat(&use_key, hit) {
            return;
        }
        if !calls && self.draw_curtain(&use_key, hit) {
            self.change_cloth(input, set);
            return;
        }
        if let Some(room) = &self.room {
            let Some(i) = room.nearest(self.me.pos, look) else { return };
            let Some(f) = room.fixtures.get(i).cloned() else { return };
            let b = room.building;
            let floor = room.floor;
            let owned = self.homes.contains(&room.home);
            let switches = room.switches(i);
            let price = flat_price(b.id);
            let label: String = match f.kind {
                Fit::Exit => tr("Dışarı çık", "Go outside").into(),
                Fit::Up | Fit::Down => return,
                Fit::Lift => tr("Asansörü çağır", "Call the lift").into(),
                Fit::Light => tr("Işık", "Light").into(),
                Fit::Tv => if f.on { tr("Televizyon izle", "Watch TV") } else { tr("Televizyonu aç", "Turn TV on") }.into(),
                Fit::Tap => tr("Musluk", "Tap").into(),
                Fit::Shower => tr("Duş", "Shower").into(),
                Fit::Stove => tr("Ocak", "Stove").into(),
                Fit::Fridge => {
                    if f.on {
                        tr("Bir şeyler ye", "Eat something").into()
                    } else {
                        tr("Buzdolabı", "Fridge").into()
                    }
                }
                Fit::Bed if owned => tr("Yatağa uzan", "Lie down").into(),
                Fit::Socket if self.cell.plug.is_none() && !self.clips.bag => return,
                Fit::Charger if self.clips.bag && self.desk_charger(i) => tr("Şarj aletini yerine tak", "Put the charger back").into(),
                Fit::Charger | Fit::Socket if self.cell.plug.is_some() => format!("{} %{:.0}", tr("Telefonu al, şarj", "Take the phone, charge"), self.mains.phone.charge * 100.0),
                Fit::Charger | Fit::Socket => format!("{} %{:.0}", tr("Telefonu kabloya tak, şarj", "Plug the phone in, now at"), self.mains.phone.charge * 100.0),
                Fit::Bed if crate::flats::block(&b) => return,
                Fit::Doorbell => {
                    let Some(l) = self.doorbell_label(i) else { return };
                    l
                }
                Fit::Names => tr("Ziller ve posta kutuları", "Bells and letter boxes").into(),
                Fit::Lane if self.on_range() => return,
                Fit::Lane => format!("{}  ₺{}", tr("Atış hattı, 10 mermi", "Shooting lane, 10 rounds"), crate::skill::LANE_FEE),
                Fit::Bed => format!("{} ₺{price}", tr("Daireyi satın al", "Buy this home")),
                Fit::Wardrobe if b.usage != Use::Clothes && !owned => return,
                Fit::Wardrobe => tr("Üstünü değiştir", "Change clothes").into(),
                Fit::Barber => tr("Koltuğa otur", "Take a seat").into(),
                Fit::Toilet => tr("Sifon", "Flush").into(),
                Fit::Counter if matches!(b.usage, Use::School | Use::Studio | Use::Headman | Use::Post | Use::Kervan | Use::Mandal | Use::Rihtim | Use::Club) => tr("Konuş", "Talk").into(),
                Fit::Counter => tr("Alışveriş", "Shop").into(),
                Fit::Radio => tr("Radyo", "Radio").into(),
                Fit::Laptop => self.laptop_label().into(),
                Fit::Tower => tr("Oyun bilgisayarını aç", "Use the gaming computer").into(),
                Fit::Modem if f.on => tr("Modemi kapat", "Switch the modem off").into(),
                Fit::Modem => tr("Modemi aç", "Switch the modem on").into(),
                Fit::Cooler | Fit::Fan | Fit::Washer | Fit::Dryer | Fit::Boiler | Fit::Fuse | Fit::Meter => self.supply_label(&f),
                Fit::Tea | Fit::Coffee | Fit::Seat => {
                    let Some(l) = self.brew_label(f.kind) else { return };
                    l
                }
            };
            self.prompt = Some(format!("{use_key}  {label}"));
            let at = room.frame.point(f.pos);
            let facing = yaw_of(room.frame.dir(heading(f.yaw)));
            self.by_radio = f.kind == Fit::Radio && f.on;
            let beside = match f.kind {
                Fit::Laptop if owned => Some(self.lead_label()),
                Fit::Charger if self.cell.plug.is_none() && self.plate_at(i) => Some(if self.stands(i) { tr("Standa koy", "Put it on the stand") } else { tr("Diske koy", "Lay it on the disc") }),
                _ => None,
            };
            if let Some(what) = beside {
                let key = config::key_name(set.key(Act::Radio));
                self.prompt = self.prompt.take().map(|p| format!("{p}   {key}  {what}"));
                if self.pressed_beside(input.held(set, Act::Radio) || input.pressed(set, Act::Radio), dt) {
                    if f.kind == Fit::Laptop {
                        self.turn_lead(self.fixture_frame(Fit::Laptop).map_or(at, |f| f.point(v3(-0.19, 0.01, -0.085))))
                    } else {
                        self.plug_phone(i, true, at)
                    }
                    return;
                }
            }
            if self.desk_charger(i) && self.cell.plug.is_none() && !self.clips.bag {
                self.prompt = self.prompt.take().map(|p| format!("{p}   {}  {}", config::key_name(set.key(Act::Reload)), tr("Çantaya al", "Take it along")));
                if input.pressed(set, Act::Reload) {
                    self.pack_charger(at);
                    return;
                }
            }
            if f.kind == Fit::Tower {
                let key = config::key_name(set.key(Act::Radio));
                let what = if self.deck.on { tr("Sonraki parça, basılı tut: kapat", "Next piece, hold to stop") } else { tr("Müziği aç", "Play music") };
                self.prompt = self.prompt.take().map(|p| format!("{p}   {key}  {what}"));
                self.press_speaker(input.held(set, Act::Radio) || input.pressed(set, Act::Radio), dt);
            }
            if !hit {
                return;
            }
            let flip = |g: &mut Self| {
                let mut state = false;
                if let Some(x) = g.room.as_mut().and_then(|r| r.fixtures.get_mut(i)) {
                    x.on = !x.on;
                    state = x.on;
                }
                if i < 64 {
                    let e = g.fixtures.entry((b.id, switches)).or_default();
                    let [on, set] = e;
                    *on = *on & !(1 << i) | u64::from(state) << i;
                    *set |= 1 << i;
                }
            };
            if !f.on
                && let Some(why) = self.no_supply(f.kind).filter(|_| matches!(f.kind, Fit::Light | Fit::Stove | Fit::Radio | Fit::Modem | Fit::Tv))
            {
                self.note(why);
                return;
            }
            match f.kind {
                Fit::Lane => self.pay_lane(),
                Fit::Cooler | Fit::Fan | Fit::Washer | Fit::Dryer | Fit::Boiler | Fit::Fuse | Fit::Meter => {
                    if self.use_supply(f.kind, at) {
                        flip(self);
                    }
                }
                Fit::Tea | Fit::Coffee | Fit::Seat => self.use_brew(f.kind, at, facing),
                Fit::Exit => self.after = Some(After::Leave),
                Fit::Up | Fit::Down => {}
                Fit::Doorbell => self.ring_bell(i),
                Fit::Names => self.open_names(),
                Fit::Lift => self.send_lift(floor),
                Fit::Light | Fit::Tap | Fit::Shower | Fit::Stove | Fit::Radio | Fit::Modem => {
                    if f.kind == Fit::Tap {
                        self.water_plants();
                    }
                    audio::play(Snd::Switch, at, 0.7);
                    flip(self);
                }
                Fit::Fridge => {
                    if f.on {
                        self.me.hp = (self.me.hp + 25.0).min(100.0);
                    }
                    audio::play(Snd::Door, at, 0.4);
                    flip(self);
                }
                Fit::Tv => {
                    self.telly.on = true;
                    if !f.on {
                        audio::play(Snd::Switch, at, 0.7);
                        flip(self);
                    }
                }
                Fit::Charger if self.clips.bag && self.desk_charger(i) => self.pack_charger(at),
                Fit::Charger | Fit::Socket => {
                    self.plug_phone(i, false, at);
                }
                Fit::Bed if owned => self.after = Some(After::Sleep),
                Fit::Bed => {
                    if self.me.money >= price {
                        self.me.money -= price;
                        self.homes.push(b.id);
                        audio::ui(Snd::Cash);
                        self.note(tr("Daire artık senin. Burada uyuyup kaydedebilirsin.", "The flat is yours. Sleep here to save."));
                    } else {
                        self.note(tr("Paran yetmiyor.", "Not enough money."));
                    }
                }
                Fit::Wardrobe => {
                    audio::play(Snd::Door, at, 0.3);
                    self.face_mirror(if b.usage == Use::Clothes { Place::Tailor } else { Place::Closet }, at, facing);
                }
                Fit::Barber => self.face_mirror(Place::Chair, at, facing),
                Fit::Toilet => audio::play(Snd::Flush, at, 0.7),
                Fit::Counter if b.usage == Use::Clothes => self.face_mirror(Place::Tailor, at, facing + PI),
                Fit::Counter if b.usage == Use::Headman => self.open_office(),
                Fit::Counter if b.usage == Use::Post => self.open_mail(),
                Fit::Counter if b.usage == Use::Club => self.open_club(),
                Fit::Counter if matches!(b.usage, Use::Kervan | Use::Mandal | Use::Rihtim) => self.open_hub(),
                Fit::Counter if b.usage == Use::School => self.open_school(),
                Fit::Counter if b.usage == Use::Studio => self.open_studio(),
                Fit::Counter => self.open_shop(b.usage),
                Fit::Laptop | Fit::Tower => {
                    self.rig.on = owned;
                    self.rig.tower = f.kind == Fit::Tower;
                    audio::play(Snd::Click, at, 0.5);
                }
            }
            return;
        }
        if self.at_address() {
            return;
        }
        if let Some(i) = self.cat_near() {
            self.prompt = Some(format!("{use_key}  {}", tr("Kediyi sev", "Pet the cat")));
            if hit {
                self.pet(i);
                return;
            }
        }
        if self.at_farm(hit, &use_key) {
            return;
        }
        if self.at_terminal(input, set) || self.at_stop(input, set, dt) {
            return;
        }
        let turn_key = config::key_name(set.key(Act::Reload));
        if self.at_hitch(&use_key, &turn_key, [hit, input.pressed(set, Act::Reload)]) {
            return;
        }
        if self.at_dropped(&use_key, hit) || self.at_bar(&use_key, hit) || self.mend(&use_key, hit, dt) {
            return;
        }
        let enter_key = config::key_name(set.key(Act::Enter));
        let me = self.me.pos;
        let near = self
            .cars
            .iter()
            .filter(|c| !c.car.dead() && c.tow.is_none())
            .filter_map(|c| {
                let s = SPECS.get(c.car.kind)?;
                c.car.contains(s, me, 1.5).map(|_| (c.car.id, (c.car.pos - me).len(), s.name))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((id, _, name)) = near {
            self.prompt = Some(format!("{enter_key}  {name}"));
            if input.pressed(set, Act::Enter) {
                self.board(id);
                return;
            }
        }
        if self.at_bed(&use_key, hit) {
            return;
        }
        let door = self.streamer.around(me.xz(), 1).flat_map(|t| &t.buildings).map(|b| (b, (b.door_pos() - me).xz().len())).filter(|x| x.1 < 1.8).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| *x.0);
        if let Some(b) = door {
            let shut = b.usage.is_shop() && !matches!(b.usage, Use::Clinic | Use::Police | Use::Cafe) && !(7.0..22.0).contains(&self.hour);
            let bell = (b.usage == Use::School).then(|| self.school_shut()).flatten();
            if let Some(why) = bell {
                self.prompt = Some(format!("{}: {why}", building_name(&b)));
            } else if shut {
                self.prompt = Some(format!("{}: {}", building_name(&b), tr("kapalı, 07:00'de açılır", "closed, opens at 07:00")));
            } else {
                let name = if self.homes.contains(&b.id) || self.block.owned_in(b.id) { tr("Evine gir", "Enter your home") } else { building_name(&b) };
                self.prompt = Some(format!("{use_key}  {name}"));
                if hit {
                    self.after = Some(After::Enter(b.id));
                }
            }
        }
        if door.is_none() && (self.flash(&use_key, input.held(set, Act::Use), dt) || self.accost(&use_key, hit) || near.is_none() && self.chat(&use_key, hit)) {
            return;
        }
        if near.is_none() && door.is_none() {
            let loot = self.people.iter_mut().find(|p| p.mind == Mind::Dead && !p.looted && (p.pos - me).len() < 1.4);
            if let Some(p) = loot {
                self.prompt = Some(format!("{use_key}  {}", tr("Üstünü ara", "Search")));
                if hit {
                    p.looted = true;
                    let (w, cash) = (p.weapon, 10 + i64::from(hash(p.id) % 70));
                    if w > 0 {
                        self.give(w, ALL.get(w).map_or(0, |x| x.clip));
                    }
                    self.earn(cash);
                }
            }
        }
    }
    pub fn give(&mut self, w: usize, ammo: u32) {
        let Some(x) = ALL.get(w) else { return };
        if !self.me.owned.at(w) {
            put(&mut self.me.owned, w, true);
            put(&mut self.me.clip, w, x.clip);
            self.me.weapon = w;
        }
        let a = (self.me.ammo.at(w) + ammo).min(x.clip * 12);
        put(&mut self.me.ammo, w, a);
        let [t, e] = x.name;
        self.note(format!("{} +{ammo}", tr(t, e)));
    }

    pub fn board(&mut self, id: u32) {
        let watched = self.people.iter().any(|p| p.alive() && !p.inside && (p.pos - self.me.pos).len() < 30.0);
        let Some(u) = self.cars.iter_mut().find(|c| c.car.id == id) else { return };
        let old = u.rider.take();
        let stolen = matches!(u.role, Role::Traffic | Role::Police | Role::Field) || (u.role == Role::Parked && !u.touched);
        if let Some(k) = u.spot.take() {
            self.taken.insert(k);
        }
        let (at, from, to) = (u.car.pos - u.car.right() * 1.8, u.from, u.to);
        let cop = matches!(u.car.kind, cars::POLICE | cars::GENDARME);
        u.role = Role::Player;
        u.crew = 0;
        u.car.siren = false;
        u.car.rpm = 900.0;
        u.touched = true;
        self.me.look.x = u.car.yaw;
        let two = two_wheels(u.car.kind);
        (u.car.fallen, u.car.ridden) = (false, two);
        if u.car.kind == cars::BIKE {
            u.car.rpm = 0.0;
        }
        if !self.swing_door(id) {
            audio::play(if two { Snd::Switch } else { Snd::CarDoor }, at, 0.9);
        }
        self.riding = Some(id);
        self.last_car = id;
        self.me.anim = Anim::new(1);
        if let Some(r) = old {
            self.eject(r, at, from, to);
        }
        if stolen && (old.is_some() || watched || cop) {
            self.crime(if cop { 1.7 } else { 0.5 });
        }
    }
    fn alight(&mut self) {
        let Some(id) = self.riding.take() else { return };
        let Some(u) = self.cars.iter_mut().find(|c| c.car.id == id) else { return };
        u.role = if self.script.as_ref().is_some_and(|s| s.car == id) { Role::Script } else { Role::Loose };
        u.car.rpm = 0.0;
        u.car.horn = 0.0;
        u.car.siren = false;
        let two = two_wheels(u.car.kind);
        u.car.ridden = false;
        // Stepping off at speed lets the machine slide away on its side.
        u.car.fallen |= two && u.car.vel.len() > 3.0;
        let (half, seat) = SPECS.get(u.car.kind).map_or((1.0, 0.0), |s| (s.w * 0.5, if two { 0.0 } else { s.seat.z }));
        let (pos, right, vel, yaw) = (u.car.pos - u.car.forward() * seat, u.car.right(), u.car.vel, u.car.yaw);
        let mut p = pos - right * (half + 0.5);
        for side in [-1.0, 1.0] {
            let q = pos + right * (side * (half + 0.5));
            if (slide(&self.streamer, q, 0.3, 1.8) - q).len() < 0.05 {
                p = q;
                break;
            }
        }
        p.y = self.world.ground_by(p).0.max(pos.y - 0.2);
        self.me.pos = p;
        self.me.vel = vel * 0.6;
        self.me.yaw = yaw;
        self.me.anim = Anim::new(1);
        if !self.swing_door(id) {
            audio::play(if two { Snd::Switch } else { Snd::CarDoor }, p, 0.9);
        }
        if two && vel.len() > 4.0 {
            self.me.daze = 1.6;
        }
        if vel.len() > 9.0 {
            self.wound(vel.len() * 1.6);
        }
    }

    fn ride(&mut self, input: &Input, set: &Settings, dt: f32) {
        let id = self.riding;
        if self.road.nap.is_some() {
            if let Some(c) = self.cars.iter_mut().find(|c| Some(c.car.id) == id) {
                c.car.ctrl = Controls { brake: 1.0, hand: true, ..Controls::default() };
            }
            return;
        }
        if input.pressed(set, Act::Enter) {
            self.alight();
            return;
        }
        self.work_bed(input, set);
        self.at_terminal(input, set);
        self.bunk(input, set);
        let stick = input.walk(set);
        let view = self.eye();
        let wind = self.edge(Skill::Wind);
        let kind = self.riding_car().map_or(0, |c| c.car.kind);
        let hold = self.hold_of(kind);
        let slow = self.slow_hand();
        let Some(u) = self.cars.iter_mut().find(|c| Some(c.car.id) == id) else {
            self.riding = None;
            return;
        };
        let c = &mut u.car;
        let v = c.speed();
        let (mut gas, mut stop) = (stick.y.max(0.0), (-stick.y).max(0.0));
        if let Some((l, r)) = input.triggers() {
            gas = gas.max(r);
            stop = stop.max(l);
        }
        if c.kind == cars::BIKE {
            // Standing on the pedals costs breath, just like running.
            let hard = gas > 0.05 && input.held(set, Act::Sprint) && self.me.breath > 0.02;
            self.me.breath = (self.me.breath + dt * if hard { -0.06 / (1.0 + wind) } else { 0.09 }).clamp(0.0, 1.0);
            gas *= if hard { 2.6 } else { 1.0 };
        }
        let mut k = Controls { steer: stick.x, hand: input.held(set, Act::Jump), ..Controls::default() };
        if stop > 0.05 {
            if v > 0.8 { k.brake = stop } else { k.throttle = -stop }
        }
        if gas > 0.05 {
            if v < -0.8 { k.brake = gas } else { k.throttle = gas }
        }
        if v < 0.3 && k.throttle < 0.0 || v < -0.3 {
            k.steer *= slow;
        }
        c.ctrl = k;
        c.skill = hold;
        let special = matches!(c.kind, cars::POLICE | cars::GENDARME);
        if special {
            if input.pressed(set, Act::Horn) {
                c.siren = !c.siren;
            }
        } else if c.kind == cars::BIKE {
            if input.pressed(set, Act::Horn) {
                audio::play(Snd::Bell, c.pos + UP, 0.8);
            }
        } else if input.held(set, Act::Horn) {
            c.horn = 0.1;
        }
        if input.pressed(set, Act::Lights) {
            c.lights = !c.lights;
            audio::ui(Snd::Switch);
        }
        let (pos, yaw, steer, dead) = (c.pos, c.yaw, c.steer, c.dead());
        let saddle = SPECS.get(c.kind).filter(|s| s.two()).map(|s| c.saddle(s));
        self.stats.km += v.abs() * dt / 1000.0;
        self.drove(kind, v.abs() * dt);
        self.me.pos = pos;
        self.me.vel = V3::default();
        let turning = input.mouse.len() > 0.5 || input.pad.is_some_and(|p| p.rx.unsigned_abs() > 9000);
        self.idle_look = if turning { 1.6 } else { (self.idle_look - dt).max(0.0) };
        if self.idle_look <= 0.0 && v.abs() > 2.0 && view == View::Third {
            let k = 1.0 - (-3.2 * dt).exp();
            self.me.look.x = wrap_angle(self.me.look.x + wrap_angle(yaw - self.me.look.x) * k);
            self.me.look.y = damp(self.me.look.y, -0.17, 3.0, dt);
        }
        self.me.yaw = yaw;
        let a = &mut self.me.anim;
        a.step(V2::default(), dt);
        a.sit = 1.0;
        a.saddle = saddle;
        a.face.effort = if saddle.is_some() && self.me.breath < 0.9 { 1.0 - self.me.breath } else { a.face.effort };
        a.hold = Hold::None;
        a.steer = damp(a.steer, -steer * 2.0, 12.0, dt);
        if dead {
            self.alight();
        }
    }

    fn move_cars(&mut self, dt: f32) {
        let wet = self.weather.wet;
        let night = self.env_night > 0.35 || self.weather.rain > 0.3;
        let mut events: Vec<(usize, f32, V3, V3)> = Vec::new();
        let here = self.focus;
        for (i, u) in self.cars.iter_mut().enumerate() {
            let Some(s) = SPECS.get(u.car.kind).filter(|_| u.tow.is_none()) else { continue };
            let asleep = matches!(u.role, Role::Parked | Role::Loose | Role::Script) && u.car.vel.len2() < 0.02 && u.car.spin.abs() < 0.02 && u.car.id != 0;
            if asleep {
                u.car.vel = V3::default();
                u.car.spin = 0.0;
                continue;
            }
            let mine = u.role == Role::Player;
            u.car.ridden = mine || u.rider.is_some();
            if matches!(u.role, Role::Traffic | Role::Police) {
                u.car.lights = night;
            }
            u.car.step(s, &self.world, dt, wet, mine || u.role == Role::Loose);
            if mine {
                let soft = matches!(self.world.ground(u.car.pos.xz()).1, 0 | 3);
                let rate = if soft { 0.0011 * (1.0 + wet * 1.5) } else { 0.00002 + wet * 0.00012 };
                u.car.mud = (u.car.mud + (u.car.vel.len() * rate - self.weather.rain * 0.004) * dt).clamp(0.0, 1.0);
            }
            if (mine || u.role != Role::Traffic || u.car.vel.len() > u.limit + 2.0 || u.car.spin.abs() > 1.6 || self.tick as usize % 5 == i % 5)
                && (u.car.pos - here).len() < 180.0
                && let Some((v, at, n)) = u.car.collide(s, &self.streamer)
            {
                events.push((i, v, at, n));
            }
        }
        let n = self.cars.len();
        for i in 0..n {
            let (head, tail) = self.cars.split_at_mut(i + 1);
            let Some(a) = head.last_mut() else { continue };
            for (k, b) in tail.iter_mut().enumerate() {
                if a.car.vel.len2() + b.car.vel.len2() < 0.01 || crate::semi::joined(a, b) {
                    continue;
                }
                let (Some(sa), Some(sb)) = (SPECS.get(a.car.kind), SPECS.get(b.car.kind)) else { continue };
                if let Some((v, at, d)) = crash(&mut a.car, sa, &mut b.car, sb) {
                    #[cfg(feature = "probe")]
                    if v > 0.5 && a.role == Role::Traffic && b.role != Role::Player || v > 0.5 && b.role == Role::Traffic && a.role != Role::Player {
                        self.probe_hits += 1.0;
                    }
                    if v > 1.0 {
                        events.push((i, v, at, -d));
                        events.push((i + 1 + k, v, at, d));
                    }
                    let police = a.role == Role::Player && matches!(b.car.kind, cars::POLICE | cars::GENDARME) || b.role == Role::Player && matches!(a.car.kind, cars::POLICE | cars::GENDARME);
                    if police && v > 5.0 {
                        self.bumped += 0.6;
                    }
                }
            }
        }
        if self.bumped > 0.0 {
            let k = std::mem::take(&mut self.bumped);
            self.crime(k);
        }
        for (i, v, at, d) in events {
            self.impact(i, v, at, d);
        }
        self.run_trailers(dt);
        self.wrecks(dt);
    }
    pub fn impact(&mut self, i: usize, v: f32, at: V3, d: V3) {
        let Some(u) = self.cars.get_mut(i) else { return };
        u.touched = true;
        let mine = u.role == Role::Player;
        self.patrol.knock(at.xz(), u.car.id, v);
        if v > 2.2 {
            audio::vary(if v > 7.0 { Snd::Crash } else { Snd::Metal }, at, (v * 0.09).min(1.0), 0.9 + unit(hash(self.tick)) * 0.25);
        }
        if v > 4.5 {
            let two = two_wheels(u.car.kind);
            u.car.health -= (v - 3.0).powi(2) * 0.16 * (1400.0 / SPECS.get(u.car.kind).map_or(1400.0, |s| s.mass)).min(1.4);
            if u.car.kind == cars::BIKE {
                u.car.health = u.car.health.max(5.0);
            }
            if let Some(m) = self.models.get(u.car.kind).filter(|_| !two && u.tow.is_none()) {
                u.car.crumple(m, at, d, v);
            }
            if v > 11.0 && !two {
                audio::play(Snd::Glass, at, 0.7);
            }
            for _ in 0..6 {
                let j = v3(self.rng.range(-3.0, 3.0), self.rng.range(0.5, 4.0), self.rng.range(-3.0, 3.0));
                self.spark(at + UP * 0.5, j, 0.03, 0.0, 0.35, [1.0, 0.75, 0.35, 1.0], true, 9.0);
            }
        }
        if mine {
            if v > 2.2 {
                self.knocked();
            }
            self.shake = self.shake.max((v * 0.05).min(0.8));
            if v > 9.0 {
                self.wound((v - 8.0) * 2.2);
            }
        }
        if v > 5.0 && self.cars.get(i).is_some_and(|u| two_wheels(u.car.kind) && u.car.ridden) {
            self.throw(i, v);
        }
    }
    fn wrecks(&mut self, dt: f32) {
        let mut boom = Vec::new();
        let mut smoke = Vec::new();
        for (i, u) in self.cars.iter_mut().enumerate() {
            let h = u.car.health;
            if h > 38.0 || u.car.kind == cars::BIKE || u.tow.is_some() {
                continue;
            }
            let bonnet = u.car.xf().point(v3(0.0, 0.8, -SPECS.get(u.car.kind).map_or(1.5, |s| s.l * 0.36)));
            if u.car.burning >= 0.0 {
                smoke.push((bonnet, h < 14.0, u.car.vel));
            }
            if h < 14.0 && u.car.burning >= 0.0 {
                u.car.burning += dt;
                if u.car.burning > 7.0 || h <= -30.0 {
                    u.car.burning = -1.0;
                    u.car.health = -100.0;
                    u.car.tint = [0.07, 0.065, 0.06, 0.12];
                    u.car.siren = false;
                    u.car.lights = false;
                    u.car.rpm = 0.0;
                    boom.push((i, u.car.pos, u.rider.take()));
                    u.car.vel.y += 4.0;
                    if u.role != Role::Player {
                        u.role = Role::Loose;
                    }
                }
            }
        }
        for (p, fire, v) in smoke {
            if self.rng.chance(dt * 22.0) {
                let j = v3(self.rng.range(-0.3, 0.3), self.rng.range(1.0, 2.0), self.rng.range(-0.3, 0.3)) + v * 0.4;
                self.spark(p, j, 0.22, 0.9, 1.8, if fire { [0.08, 0.075, 0.07, 0.6] } else { [0.6, 0.6, 0.6, 0.35] }, false, -0.5);
                if fire {
                    self.spark(p, j * 0.7, 0.24, 0.25, 0.5, [1.0, 0.48, 0.12, 0.8], true, -1.0);
                }
            }
        }
        for (_, p, _) in boom {
            self.explode(p, false);
        }
    }

    fn effects(&mut self, dt: f32) {
        for f in &mut self.fx {
            f.life -= dt;
            f.vel.y -= f.fall * dt;
            f.vel = f.vel * (1.0 - (dt * 1.6).min(0.5));
            f.p.pos += f.vel * dt;
            f.p.size += f.grow * dt;
        }
        self.fx.retain(|f| f.life > 0.0 && (f.fall < 8.9 || f.vel.y > 0.0 || f.p.pos.y > SEA - 0.03));
        for f in &mut self.flash {
            f.1 -= dt;
        }
        self.flash.retain(|f| f.1 > 0.0);
        let mut puffs = Vec::new();
        for u in &self.cars {
            if u.car.slip > 0.55 && u.car.grounded {
                let half = SPECS.get(u.car.kind).map_or(1.3, |s| s.base * 0.5);
                puffs.push(u.car.pos - u.car.forward() * half + u.car.right() * if self.tick.is_multiple_of(2) { 0.7 } else { -0.7 });
            }
        }
        for p in puffs {
            if self.rng.chance(dt * 40.0) {
                let v = v3(self.rng.range(-0.5, 0.5), 0.5, self.rng.range(-0.5, 0.5));
                self.spark(p + UP * 0.1, v, 0.25, 1.3, 1.1, [0.82, 0.82, 0.82, 0.28], false, -0.2);
            }
        }
    }

    fn indoors(&mut self, dt: f32) {
        let Some(room) = &mut self.room else { return };
        if self.after.is_none() {
            let two: Vec<V3> = [self.me.pos].into_iter().chain(self.people.iter().filter(|p| p.mind == Mind::Mate).map(|p| p.pos)).collect();
            room.update(&two, self.mate.with, dt);
            let draught = if self.weather.rain > 0.5 { 0.0025 } else { 0.0 };
            room.stir(&two, draught, dt);
        }
        let mut drops = Vec::new();
        for f in room.fixtures.iter().filter(|f| f.on) {
            let at = room.frame.then(Xf::yaw(f.yaw, f.pos));
            match f.kind {
                Fit::Tap => drops.push((at.point(v3(0.0, 0.03, 0.03)), 0.012, 0.1, 1)),
                Fit::Shower => drops.push((at.t, 0.012, 0.42, 4)),
                _ => {}
            }
        }
        for (p, size, life, n) in drops {
            for _ in 0..n {
                let j = v3(self.rng.range(-0.35, 0.35), -3.6, self.rng.range(-0.35, 0.35)) * if n > 1 { 1.0 } else { 0.0 } + UP * if n > 1 { 0.0 } else { -1.5 };
                self.fx.push(Fx { p: Puff { pos: p, size, color: [0.75, 0.85, 0.9, 0.5], stretch: UP * -0.12, soft: false, add: false }, vel: j, grow: 0.0, life, span: life, fall: 0.0 });
            }
        }
    }

    fn camera(&mut self, dt: f32) {
        let look = self.me.look;
        let jitter = |k: f32| (k * self.age * 37.0).sin() * self.shake * 0.02;
        let (yaw, pitch) = (look.x + jitter(1.0), look.y + jitter(1.3));
        let ride = self.riding_car().map(|u| (u.car.xf(), u.car.kind, u.car.speed(), u.car.yaw, u.car.tilt.y));
        if let Some((xf, kind, v, cy, lean)) = ride {
            let Some(s) = SPECS.get(kind) else { return };
            if self.eye() == View::First {
                let rel = wrap_angle(yaw - cy).clamp(-2.4, 2.4);
                let two = s.two();
                let eye = xf.point(if self.bus.aboard { crate::bus::SEAT } else { s.seat } + if two { v3(0.0, 0.7, -0.3) } else { v3(0.0, 0.7, -0.12) });
                // The horizon tips only half as far as the machine.
                let xf = if two { xf.then(crate::bikes::upright(-lean * 0.55)) } else { xf };
                let mut c = xf.then(Xf::from_yp(rel, pitch - 0.13, V3::default()));
                c.t = eye;
                self.cam = c;
                return;
            }
            // Behind a trailer the eye goes further back and looks over its roof.
            let tow = self.trailer_of(self.riding.unwrap_or(0)).and_then(|t| SPECS.get(t.car.kind)).map_or((0.0, 0.0), |t| (t.l * 0.62, (t.h - 1.4).max(0.6) * 0.7));
            let long = s.l * 0.95 + if s.two() { 1.5 } else { 2.1 } + (v.abs() * 0.03).min(1.6) + tow.0;
            self.orbit = damp(self.orbit, long, 5.0, dt);
            let pivot = xf.t + UP * if s.two() { 1.45 } else { s.h * 0.72 + 0.35 + tow.1 };
            self.cam = self.clear(pivot, Xf::from_yp(yaw, pitch, pivot), self.orbit, dt);
            self.fov *= 1.0 + (v.abs() / 60.0).min(1.0) * 0.16;
            return;
        }
        let a = self.me.anim.aim;
        let (wet, flat) = (self.me.anim.swim, self.me.anim.flat * self.me.anim.swim);
        let tall = lerp(lerp(lerp(EYES, 1.18, self.me.anim.crouch), 1.55, wet), 0.74, smooth(0.0, 1.0, self.me.anim.sit));
        let tall = lerp(tall, 0.4, self.me.anim.bout.low.min(1.0));
        if self.eye() == View::First && self.me.hp > 0.0 {
            let f = heading(self.me.yaw);
            let bob = (self.me.anim.phase * TAU * 2.0).sin() * 0.012 * self.me.anim.speed.min(5.0) * 0.4;
            self.cam = Xf::from_yp(yaw, pitch, self.me.pos + UP * (tall + 0.06 + bob * (1.0 - wet) - 0.2 * flat) + f * (0.13 + 0.42 * flat));
            self.cam.t.y = self.waterline(self.cam.t.y);
            self.fov *= 1.0 - a * 0.22;
            return;
        }
        let indoor = self.room.is_some();
        let dist = lerp(if indoor { 1.9 } else { 3.3 }, 1.8, a) + 0.7 * wet + if self.squared() { 0.6 } else { 0.0 };
        self.orbit = damp(self.orbit, dist, 9.0, dt);
        let side = lerp(if indoor { 0.25 } else { 0.38 }, 0.62, a.max(f32::from(self.squared())));
        let r = v3(yaw.cos(), 0.0, yaw.sin());
        self.arena.lift = damp(self.arena.lift, if self.over_seats(self.me.pos).is_some() { 0.95 } else { 0.0 }, 5.0, dt);
        let tall = tall + self.arena.lift;
        let base = self.me.pos + UP * (tall + 0.4 * flat * (1.0 - self.me.anim.under));
        let reach = self.free(base, r, side + 0.2) - 0.2;
        let pivot = base + r * reach.clamp(0.0, side);
        self.cam = self.clear(pivot, Xf::from_yp(yaw, pitch, pivot), self.orbit, dt);
        self.fov *= 1.0 - a * 0.2;
    }
    pub fn free(&self, o: V3, d: V3, max: f32) -> f32 {
        match &self.room {
            Some(r) => r.ray(o, d, max),
            None => cast(&self.streamer, o, d, max, false).map_or(max, |h| h.0),
        }
    }
    /// Keeps the eye on one side of the surface, so it never sits in the water plane.
    fn waterline(&self, y: f32) -> f32 {
        if !self.me.swim {
            y
        } else if self.me.under {
            y.min(SEA - 0.22)
        } else {
            y.max(SEA + 0.22)
        }
    }
    fn clear(&mut self, pivot: V3, mut c: Xf, dist: f32, dt: f32) -> Xf {
        let mut far = self.free(pivot, c.z, dist + 0.25);
        if self.room.is_none() {
            let within = self.bus.step.as_ref().map(|_| self.bus.id).or(self.riding);
            for u in self.cars.iter().filter(|u| Some(u.car.id) != within && u.tow.as_ref().is_none_or(|t| Some(t.by) != within) && (u.car.pos - pivot).len2() < 220.0) {
                if let Some(t) = SPECS.get(u.car.kind).and_then(|s| u.car.ray(s, pivot, c.z)) {
                    far = far.min(t.max(0.4));
                }
            }
        }
        // Walls push the eye in over a few frames; letting it back out is slower.
        let l = (far - 0.25).max(0.3);
        self.pull = damp(self.pull, l, if l < self.pull { 20.0 } else { 5.0 }, dt);
        c.t = pivot + c.z * self.pull;
        if self.room.is_none() {
            // Beside something tall, like a bus at its stop, it steps aside instead of looking through the panels.
            let eye = c.t;
            let within = self.bus.step.as_ref().map(|_| self.bus.id).or(self.riding);
            for u in self.cars.iter().filter(|u| Some(u.car.id) != within && u.tow.as_ref().is_none_or(|t| Some(t.by) != within) && (u.car.pos - eye).len2() < 80.0) {
                if let Some(out) = SPECS.get(u.car.kind).and_then(|s| u.car.contains(s, eye, 0.32)) {
                    c.t += out;
                }
            }
            let floor = self.world.height_by(c.t);
            c.t.y = if self.me.under { c.t.y.max(floor + 0.25).min(SEA - 0.22) } else { c.t.y.max(floor.max(SEA) + 0.25) };
            if let Some(low) = self.over_seats(c.t) {
                c.t.y = c.t.y.max(low);
            }
        }
        c
    }

    fn navigate(&mut self, dt: f32) {
        self.marks.clear();
        let here = self.me.pos.xz();
        if let Some(s) = &self.script {
            if let Some(t) = self.goal_at {
                self.marks.push(Mark { pos: t, kind: MarkKind::Goal });
            } else if s.car != 0
                && self.riding != Some(s.car)
                && let Some(c) = self.cars.iter().find(|c| c.car.id == s.car)
            {
                self.marks.push(Mark { pos: c.car.pos.xz(), kind: MarkKind::Goal });
            }
            self.marks.extend(self.people.iter().filter(|p| p.mind == Mind::Foe && p.alive()).map(|p| Mark { pos: p.pos.xz(), kind: MarkKind::Goal }));
        } else if let Some(j) = &self.job {
            self.marks.push(Mark { pos: j.target, kind: MarkKind::Job });
        }
        if let Some(pos) = self.round_stop() {
            self.marks.push(Mark { pos, kind: MarkKind::Job });
        }
        if let Some(w) = self.way {
            if (w - here).len() < 25.0 {
                self.way = None;
            } else {
                self.marks.push(Mark { pos: w, kind: MarkKind::Way });
            }
        }
        if self.script.is_none() {
            let next = self.next_story();
            for (i, m) in self.missions.iter().enumerate() {
                if Some(i) == next || (!m.story && !self.done.contains(&m.id)) {
                    self.marks.push(Mark { pos: m.at, kind: MarkKind::Story });
                }
            }
        }
        if self.married() {
            self.marks.push(Mark { pos: self.front_door(), kind: MarkKind::Home });
        }
        self.path_timer -= dt;
        if self.path_timer <= 0.0 {
            self.path_timer = 2.5;
            let target = self.way.or_else(|| self.goal_mark().filter(|m| m.kind != MarkKind::Story).map(|m| m.pos));
            self.path = match target {
                Some(t) if (t - here).len() > 60.0 => route_by(&self.world, road_node(&self.world, here), road_node(&self.world, t), self.riding_car().is_some_and(|u| u.car.kind == cars::RIG))
                    .iter()
                    .map(|n| self.world.node(*n))
                    .chain([t])
                    .collect(),
                _ => Vec::new(),
            };
        }
    }
    pub fn next_story(&self) -> Option<usize> {
        self.missions.iter().position(|m| m.story && !self.done.contains(&m.id))
    }

    fn add_missions(&mut self, src: &str, story: bool) -> Result<(), String> {
        let program = Rc::new(script::compile(src, &HOSTS)?);
        let mut top = Machine::new(program.clone(), None).ok_or("empty script")?;
        let mut list = Vec::new();
        let mut letters = HashMap::new();
        let state = top.run(&mut |name, a| {
            let t = |i: usize| a.get(i).map(Val::text).unwrap_or_default();
            if name == "letter" {
                letters.insert(t(0), [t(1), t(2), t(3)]);
            }
            if name == "mission" {
                let n = |i: usize| a.get(i).map_or(0.0, Val::num);
                list.push((t(0), [t(1), t(2)], t(3), n(4) as i32, n(5) as i32, n(6) as i64));
            }
            Reply::Done(Val::Nil)
        });
        if state != State::Finished {
            return Err("top level must not wait".into());
        }
        let top = Rc::new(top);
        for (id, title, entry, i, j, pay) in list {
            if Machine::new(program.clone(), Some(&entry)).is_none() {
                return Err(format!("{id}: no function {entry}"));
            }
            let at = self.spot(i, j);
            let letter = letters.remove(&id);
            self.missions.push(Mission { id, title, letter, at, pay, story, entry, program: program.clone(), top: top.clone() });
        }
        Ok(())
    }
    /// The mission whose mark he stands on.
    pub fn mission_near(&self) -> Option<(usize, [String; 2])> {
        if self.script.is_some() || self.after.is_some() || self.room.is_some() || self.riding.is_some() || self.wanted > 0 {
            return None;
        }
        let (here, next) = (self.me.pos.xz(), self.next_story());
        let open = |(i, m): &(usize, &Mission)| (Some(*i) == next || !m.story && !self.done.contains(&m.id)) && (m.at - here).len() < 2.4;
        self.missions.iter().enumerate().find(open).map(|(i, m)| (i, m.title.clone()))
    }
    pub fn begin(&mut self, index: usize) {
        self.mate.awaits = false;
        let Some(m) = self.missions.get(index) else { return };
        let mut machine = Machine::new(m.program.clone(), Some(&m.entry));
        if let Some(x) = &mut machine {
            x.share(&m.top);
        }
        self.banner = Some((m.title.clone(), 4.0));
        self.job = None;
        self.script = Some(Running { index, machine, goal: Default::default(), car: 0, timer: None, wait: None, failed: false });
        self.goal_at = None;
    }
    pub fn fail(&mut self, why: [&str; 2]) {
        if let Some(s) = &mut self.script {
            s.failed = true;
            audio::sting(Track::Failed);
            self.note(format!("{} {}", tr("Görev başarısız.", "Mission failed."), tr(why[0], why[1])));
        }
        if self.job.take().is_some() {
            self.note(tr("İş yarıda kaldı.", "Job abandoned."));
            self.people.retain(|p| p.mind != Mind::Fare);
        }
    }
    pub fn close_script(&mut self) {
        let car = self.script.take().map_or(0, |s| s.car);
        for c in &mut self.cars {
            if c.car.id == car && c.role == Role::Script {
                c.role = Role::Loose;
            }
        }
        for p in &mut self.people {
            p.script = false;
            if p.mind == Mind::Foe {
                p.mind = Mind::Flee;
                p.timer = 8.0;
            }
        }
        self.goal_at = None;
        self.line = None;
        audio::speak(None);
    }

    fn run_script(&mut self, input: &Input, set: &Settings, dt: f32) {
        if let Some(l) = &mut self.line {
            l.left -= dt;
            l.age += dt;
            if l.left <= 0.0 {
                self.line = None;
            }
        }
        if self.script.is_none() {
            if !self.folk.talking()
                && let Some((i, t)) = self.mission_near()
            {
                self.prompt = Some(format!("{}  {}", config::key_name(set.key(Act::Use)), tr(&t[0], &t[1])));
                if input.pressed(set, Act::Use) {
                    self.begin(i);
                }
            }
            return;
        }
        let Some(mut s) = self.script.take() else { return };
        if let Some(t) = &mut s.timer {
            *t -= dt;
            if *t <= 0.0 {
                s.timer = None;
                s.failed = true;
                self.note(tr("Görev başarısız. Süre doldu.", "Mission failed. Out of time."));
            }
        }
        if let Some(w) = &mut s.wait {
            *w -= dt;
        }
        if s.car != 0 && self.cars.iter().find(|c| c.car.id == s.car).is_none_or(|c| c.car.dead()) && !s.failed {
            s.failed = true;
            self.note(tr("Görev başarısız. Araç kullanılamaz halde.", "Mission failed. The vehicle is wrecked."));
        }
        let skip = input.pressed(set, Act::Use);
        let machine = s.machine.take();
        let mut state = State::Running;
        if let Some(mut m) = machine {
            if !s.failed {
                state = m.run(&mut |name, a| self.host(&mut s, name, a, skip));
            }
            s.machine = Some(m);
        }
        let (failed, index) = (s.failed, s.index);
        self.script = Some(s);
        if failed {
            self.close_script();
        } else if state == State::Finished {
            self.close_script();
            if let Some(m) = self.missions.get(index).cloned() {
                self.done.insert(m.id);
                self.banner = Some(([format!("{}: tamamlandı", m.title[0]), format!("{}: complete", m.title[1])], 5.0));
                audio::sting(Track::Done);
                self.cheer = 7.0;
                self.earn(m.pay);
                self.save_now = true;
            }
        }
    }
    pub fn speak_line(&mut self, who: String, text: [String; 2]) -> f32 {
        let words = tr(&text[0], &text[1]);
        let take = voice::find(&who, words);
        let left = take.as_ref().map_or_else(|| face::line_time(words), |t| t.secs() + 0.35);
        audio::speak(take.as_ref().map(|t| t.pcm.clone()));
        self.line = Some(Line { who, text, left, age: 0.0, take });
        left
    }
    /// Runs a scene that belongs to no mission.
    pub fn roll_script(&mut self, machine: Machine) {
        self.script = Some(Running { index: usize::MAX, machine: Some(machine), goal: Default::default(), car: 0, timer: None, wait: None, failed: false });
    }
    fn host(&mut self, s: &mut Running, name: &str, a: &[Val], skip: bool) -> Reply {
        let n = |i: usize| a.get(i).map_or(0.0, Val::num);
        let t = |i: usize| a.get(i).map(Val::text).unwrap_or_default();
        let here = self.me.pos.xz();
        let nil = Reply::Done(Val::Nil);
        #[cfg(feature = "probe")]
        if name != "say" && self.probe_last != name {
            self.probe_last = name.into();
            println!("    {name} {:?} at {here:?}", a.first().map(Val::text));
        }
        match name {
            "say" => {
                match &self.line {
                    None if s.wait.is_some() => {
                        s.wait = None;
                        return nil;
                    }
                    None => {
                        let left = self.speak_line(t(0), [t(1), t(2)]);
                        s.wait = Some(left + 1.0);
                    }
                    Some(_) if skip => {
                        self.line = None;
                        audio::speak(None);
                    }
                    Some(_) => {}
                }
                Reply::Wait
            }
            "goal" => {
                s.goal = [t(0), t(1)];
                nil
            }
            "goto" | "drive" => {
                let p = self.spot(n(0) as i32, n(1) as i32);
                self.goal_at = Some(p);
                let ready = name == "goto" || self.riding.is_some() && (s.car == 0 || self.riding == Some(s.car));
                if name == "drive" && !ready && s.car != 0 {
                    self.goal_at = None;
                }
                let slow = name == "goto" || self.riding_car().is_none_or(|c| c.car.vel.len() < 3.0);
                if ready && slow && (p - here).len() < n(2).max(4.0) && self.wanted == 0 {
                    self.goal_at = None;
                    return nil;
                }
                Reply::Wait
            }
            "car" => {
                let kind = match t(0).as_str() {
                    "van" => cars::VAN,
                    "truck" => cars::TRUCK,
                    "lorry" => cars::LIGHT,
                    "coupe" => cars::COUPE,
                    "suv" => cars::SUV,
                    "classic" => cars::CLASSIC,
                    "pickup" => cars::PICKUP,
                    "hatch" => cars::HATCH,
                    _ => cars::SEDAN,
                };
                let i = road_node(&self.world, self.world.node(crate::world::ni(n(1) as i32, n(2) as i32)));
                let c = self.world.node(i);
                let d = self.world.neighbours(i).max_by_key(|x| x.3).map_or(v2(0.0, -1.0), |x| (self.world.node(x.0) - c).norm());
                let class = self.world.neighbours(i).map(|x| x.3).max().unwrap_or(2);
                let p = c + d * 22.0 + d.perp() * (crate::world::HALF_W.at(class as usize) - crate::world::KERB);
                let k = self.add_car(kind, p.at(0.0), yaw_of(d.at(0.0)), Role::Script, n(3) as u32 + 5);
                if let Some(u) = self.cars.get_mut(k) {
                    u.touched = true;
                    s.car = u.car.id;
                }
                // A fifth number has the car described, so it can be told by its plate.
                if let Some(u) = self.cars.get(k).filter(|_| n(4) > 0.0) {
                    self.note(format!("{} {}", tr("Aranan araç:", "Looking for:"), self.describe(u)));
                }
                nil
            }
            "enter" => {
                if self.riding == Some(s.car) {
                    nil
                } else {
                    Reply::Wait
                }
            }
            "leave" => {
                if self.riding.is_none() {
                    if let Some(c) = self.cars.iter_mut().find(|c| c.car.id == s.car) {
                        c.role = Role::Loose;
                    }
                    s.car = 0;
                    nil
                } else {
                    Reply::Wait
                }
            }
            "foe" => {
                let c = self.spot(n(1) as i32, n(2) as i32);
                for k in 0..(n(3) as u32).clamp(1, 10) {
                    let q = c + v2((k as f32 * 2.4).cos(), (k as f32 * 2.4).sin()) * (2.0 + k as f32 * 1.4);
                    let q = slide(&self.streamer, q.at(self.world.ground(q).0), 0.4, 1.8);
                    let id = self.next_id();
                    let seed = self.rng.u32();
                    let mut p = Person::new(id, Dress::Civil, seed, q, self.bodies.len());
                    p.mind = Mind::Foe;
                    p.weapon = (n(0) as usize).clamp(1, ALL.len() - 1);
                    p.script = true;
                    self.people.push(p);
                }
                nil
            }
            "clear" => {
                if self.people.iter().any(|p| p.mind == Mind::Foe && p.alive()) {
                    Reply::Wait
                } else {
                    nil
                }
            }
            "wanted" => {
                let k = [0.0, 0.5, 1.7, 3.7, 7.1, 12.1].at(n(0) as usize);
                self.crime((k - self.heat).max(0.0));
                nil
            }
            "lose" => {
                if self.wanted == 0 {
                    nil
                } else {
                    Reply::Wait
                }
            }
            "pay" => {
                self.earn(n(0) as i64);
                nil
            }
            "wait" => match s.wait {
                None => {
                    s.wait = Some(n(0));
                    Reply::Wait
                }
                Some(w) if w <= 0.0 => {
                    s.wait = None;
                    nil
                }
                Some(_) => Reply::Wait,
            },
            "timer" => {
                s.timer = (n(0) > 0.0).then_some(n(0));
                nil
            }
            "hour" => {
                self.hour = n(0).rem_euclid(24.0);
                nil
            }
            "rain" => {
                self.weather.next.push_front((if n(0) > 0.0 { 1.0 } else { 0.3 }, n(0)));
                self.weather.hold = 400.0;
                nil
            }
            "give" => {
                self.give(n(0) as usize, n(1) as u32);
                nil
            }
            "fail" => {
                s.failed = true;
                let text = tr(&t(0), &t(1)).to_string();
                self.note(text);
                Reply::Wait
            }
            "random" => Reply::Done(Val::Num((self.rng.f() * n(0)).floor())),
            "money" => Reply::Done(Val::Num(self.me.money as f32)),
            "health" => {
                self.me.hp = n(0).clamp(1.0, 100.0);
                nil
            }
            "note" => {
                let text = tr(&t(0), &t(1)).to_string();
                self.note(text);
                nil
            }
            "title" => {
                if let Some(f) = &mut self.film {
                    f.caption([t(0), t(1), t(2), t(3)]);
                }
                nil
            }
            "credit" => {
                if let Some(f) = &mut self.film {
                    f.credits([t(0), t(1)]);
                }
                nil
            }
            "shot" => self.shot(&t(0)),
            // An old bulletin is heard, not printed in today's paper.
            "news" if self.film.is_some() => {
                self.speak_line(voice::READER.into(), [t(0), t(1)]);
                nil
            }
            "news" => {
                self.report(t(0), t(1), None);
                nil
            }
            "inside" => {
                let want = match t(0).as_str() {
                    "cafe" => Use::Cafe,
                    "market" => Use::Market,
                    "arms" => Use::Arms,
                    "clinic" => Use::Clinic,
                    "tailor" => Use::Clothes,
                    _ => Use::Home,
                };
                if self.room.as_ref().is_some_and(|r| r.building.usage == want) {
                    self.goal_at = None;
                    return nil;
                }
                if self.goal_at.is_none() && self.room.is_none() {
                    self.goal_at = self.nearest_of(want).map(|b| b.door_pos().xz());
                }
                Reply::Wait
            }
            "home" => {
                self.mate.awaits = true;
                let inside = self.room.as_ref().is_some_and(|r| self.homes.first() == Some(&r.building.id));
                let door = self.front_door();
                let there = if t(0) == "door" { inside || self.riding.is_none() && self.room.is_none() && (door - here).len() < 5.0 } else { self.at_home() };
                self.goal_at = (!there && self.room.is_none()).then_some(door);
                if there { nil } else { Reply::Wait }
            }
            "kill_car" => {
                s.car = 0;
                nil
            }
            _ => nil,
        }
    }

    fn run_job(&mut self, input: &Input, set: &Settings, dt: f32) {
        let ride = self.riding_car().map(|u| (u.car.kind, u.car.bed.form));
        let kind = ride.map(|r| r.0);
        let key = config::key_name(set.key(Act::Job));
        let speed = self.riding_car().map_or(0.0, |u| u.car.vel.len());
        if self.job.is_none() {
            let offer = match kind {
                Some(cars::TAXI) => Some((JobKind::Taxi, tr("Taksiye çık", "Drive a shift"))),
                Some(k) => Self::firm_for(k, ride.map_or(Form::None, |r| r.1), self.world.land_at(self.me.pos.xz())).map(|f| (JobKind::Cargo(f), tr("Kargo vardiyası", "Haulage shift"))),
                None => None,
            };
            if let Some((k, label)) = offer
                && self.script.is_none()
                && self.wanted == 0
            {
                if speed < 2.0 {
                    let bunk = self.prompt.take().filter(|_| k == JobKind::Cargo(crate::longhaul::LONG)).map(|p| format!("     {p}"));
                    let bed = bunk.or_else(|| Some(format!("     {}  {}", config::key_name(set.key(Act::Reload)), self.bed_hint()?))).unwrap_or_default();
                    self.prompt = Some(format!("{key}  {label}{bed}"));
                }
                if input.pressed(set, Act::Job) {
                    if let JobKind::Cargo(f) = k {
                        let said = self.sign_on(f);
                        self.note(tr(said[0], said[1]));
                        return;
                    }
                    let target = self.job_stop(250.0, 900.0);
                    self.job = Some(Job { kind: k, stage: 0, target, timer: 180.0, reward: 0, fare: 0, load: Load::default() });
                    self.path_timer = 0.0;
                    if k == JobKind::Taxi {
                        self.hail(target);
                    }
                }
            }
            return;
        }
        let right_car = kind == Some(cars::TAXI) || matches!(self.job.as_ref().map(|j| j.kind), Some(JobKind::Cargo(_)));
        if input.pressed(set, Act::Job) && right_car {
            self.fail(["", ""]);
            return;
        }
        if self.job.as_ref().is_some_and(|j| j.kind == JobKind::Course) {
            return self.run_course(dt);
        }
        if let Some(JobKind::Cargo(f)) = self.job.as_ref().map(|j| j.kind) {
            self.run_shift(f, input, set, dt);
            return;
        }
        let here = self.me.pos.xz();
        let Some(j) = &mut self.job else { return };
        j.timer -= dt;
        let near = (j.target - here).len() < 13.0 && speed < 1.2 && right_car;
        if !near {
            return;
        }
        match j.kind {
            JobKind::Taxi if j.stage % 2 == 0 => {
                let fare = j.fare;
                let Some(at) = self.people.iter().find(|p| p.id == fare).map(|p| (p.pos - self.me.pos).len()) else {
                    self.hail(self.job.as_ref().map_or(here, |j| j.target));
                    return;
                };
                if at < 2.9 {
                    self.people.retain(|p| p.id != fare);
                    audio::play(Snd::CarDoor, self.me.pos, 0.8);
                    let to = self.job_stop(700.0, 2600.0);
                    let d = (to - here).len();
                    if let Some(j) = &mut self.job {
                        j.stage += 1;
                        j.target = to;
                        j.timer = 40.0 + d / 7.0;
                        j.reward = 60 + (d * 0.16) as i64;
                    }
                    self.path_timer = 0.0;
                }
            }
            JobKind::Taxi => {
                let pay = j.reward + j.tip().unwrap_or(0);
                audio::play(Snd::CarDoor, self.me.pos, 0.8);
                self.stats.jobs += 1;
                self.earn(pay);
                let next = self.job_stop(250.0, 900.0);
                self.hail(next);
                if let Some(j) = &mut self.job {
                    j.stage += 1;
                    j.target = next;
                    j.timer = 180.0;
                }
                self.path_timer = 0.0;
            }
            JobKind::Cargo(_) | JobKind::Course => {}
        }
    }
    fn job_stop(&mut self, near: f32, far: f32) -> V2 {
        let here = self.me.pos.xz();
        for _ in 0..60 {
            let a = self.rng.range(0.0, TAU);
            let p = here + v2(a.cos(), a.sin()) * self.rng.range(near, far);
            let (i, j) = World::cell_of(p);
            if self.world.zone.at(ci(i, j)).paved() {
                return self.spot(i, j);
            }
        }
        let n = road_node(&self.world, here + v2(near, 0.0));
        self.world.node(n)
    }
    fn hail(&mut self, at: V2) {
        let id = self.next_id();
        let seed = self.rng.u32();
        let p = slide(&self.streamer, at.at(self.world.ground(at).0), 0.4, 1.8);
        let mut q = Person::new(id, Dress::Civil, seed, p, self.bodies.len());
        q.mind = Mind::Fare;
        q.script = true;
        self.people.retain(|p| p.mind != Mind::Fare);
        self.people.push(q);
        if let Some(j) = &mut self.job {
            j.fare = id;
        }
    }

    pub fn stock(&self, usage: Use) -> Vec<Item> {
        let item = |t: &str, e: &str, price: i64, act: Buy| Item { name: [t.into(), e.into()], price, act };
        match usage {
            Use::Market => {
                vec![item("Simit ve ayran", "Sesame ring and ayran", 12, Buy::Heal(20)), item("Tost", "Toasted sandwich", 25, Buy::Heal(40)), item("Sargı bezi", "Bandage", 60, Buy::Heal(75))]
            }
            Use::Cafe => vec![
                item("Demli çay", "Strong tea", 6, Buy::Cup(Drink::Tea)),
                item("Türk kahvesi", "Turkish coffee", 18, Buy::Cup(Drink::Coffee)),
                item("Günün çorbası", "Soup of the day", 34, Buy::Heal(50)),
            ],
            Use::Grill => vec![
                item("Köfte ekmek", "Meatball sandwich", 48, Buy::Heal(45)),
                item("Tavuk dürüm", "Chicken wrap", 55, Buy::Heal(50)),
                item("Burger menü", "Burger meal", 85, Buy::Heal(75)),
                item("Patates kızartması", "Chips", 24, Buy::Heal(20)),
            ],
            Use::Sweets => vec![
                item("Fıstıklı baklava", "Pistachio baklava", 60, Buy::Heal(45)),
                item("Künefe", "Künefe", 72, Buy::Heal(55)),
                item("Fırın sütlaç", "Baked rice pudding", 34, Buy::Heal(30)),
                item("İki top dondurma", "Two scoops of ice cream", 26, Buy::Heal(20)),
            ],
            Use::Clinic => vec![item("Muayene ve pansuman", "Examination and dressing", 140, Buy::Heal(100))],
            Use::Arms => ALL
                .iter()
                .enumerate()
                .skip(1)
                .flat_map(|(i, w)| {
                    let [t, e] = w.name;
                    let price = i64::from(w.price);
                    if self.me.owned.at(i) {
                        [Some(item(&format!("{t} mermisi ×{}", w.clip * 2), &format!("{e} rounds ×{}", w.clip * 2), price / 12, Buy::Ammo(i))), None]
                    } else {
                        [Some(item(t, e, price, Buy::Gun(i))), None]
                    }
                })
                .flatten()
                .chain([item("Çelik yelek", "Ballistic vest", 850, Buy::Vest)])
                .collect(),
            Use::Garage => [
                item("Kaporta ve motor onarımı", "Body and engine repair", self.repair_cost(), Buy::Repair),
                item("Yıkama", "Car wash", crate::plates::WASH, Buy::Wash),
                item("Özel plaka", "Your own plate", crate::plates::CUSTOM, Buy::Plate),
            ]
            .into_iter()
            .chain(
                [("Beyaz", "White", 0), ("Siyah", "Black", 1), ("Bordo", "Maroon", 4), ("Lacivert", "Navy", 5), ("Çam yeşili", "Pine green", 7), ("Toprak", "Earth", 10)]
                    .map(|(t, e, k)| item(&format!("Boya: {t}"), &format!("Respray: {e}"), 180, Buy::Paint(k))),
            )
            .collect(),
            Use::Phones => self.phone_goods(),
            Use::Computers => self.computer_goods(),
            Use::Police => vec![item("Cezayı öde, dosyayı kapat", "Pay the fine, close the file", 400, Buy::Fine)],
            _ => Vec::new(),
        }
    }
    /// Repairs scale with what the car at the door is worth and how badly it is hurt.
    fn repair_cost(&self) -> i64 {
        let near = self.cars.iter().filter(|c| c.touched && !c.car.dead()).min_by(|a, b| (a.car.pos - self.me.pos).len2().total_cmp(&(b.car.pos - self.me.pos).len2()));
        let less = 1.0 - self.edge(Skill::Repair);
        near.map_or(120, |c| 120 + (less * SPECS.get(c.car.kind).map_or(0, |s| s.price) as f32 * 0.04 * (1.0 - c.car.health.clamp(0.0, 100.0) / 100.0)) as i64)
    }
    pub fn shopkeeper(&self) -> Option<u32> {
        self.people.iter().find(|p| p.mind == Mind::Keeper && p.inside && p.alive() && (p.pos - self.me.pos).len() < 3.2).map(|p| p.id)
    }
    fn open_shop(&mut self, usage: Use) {
        let mut items = self.stock(usage);
        if !items.is_empty() {
            if usage == Use::Arms {
                items.extend(self.lane_offer());
            }
            if self.shopkeeper().is_some() {
                items.push(Item { name: ["Sohbet et".into(), "Have a chat".into()], price: 0, act: Buy::Chat });
            }
            self.shop = Some(Shop { usage, title: None, cursor: 0, items });
            audio::ui(Snd::Click);
        }
    }
    fn shopping(&mut self, input: &Input, set: &Settings) {
        if self.plates.slate.is_some() {
            return self.choosing(input);
        }
        let Some(s) = &mut self.shop else { return };
        let n = s.items.len();
        let up = input.pressed(set, Act::Forward) || input.key(0x26) || input.pad_key(1) || input.wheel > 0;
        let down = input.pressed(set, Act::Back) || input.key(0x28) || input.pad_key(2) || input.wheel < 0;
        if up || down {
            s.cursor = (s.cursor + if up { n - 1 } else { 1 }) % n;
            audio::ui(Snd::Tick);
        }
        if input.pressed(set, Act::Enter) || input.pressed(set, Act::Aim) || input.key(0x1B) || input.key(0x08) {
            self.shop = None;
            return;
        }
        if !(input.pressed(set, Act::Use) || input.key(0x0D) || input.pressed(set, Act::Fire)) {
            return;
        }
        let Some(item) = s.items.get(s.cursor).cloned() else { return };
        if self.me.money < item.price {
            self.note(tr("Paran yetmiyor.", "Not enough money."));
            return;
        }
        let near = self.me.pos;
        let ok = match item.act {
            Buy::Talk | Buy::Hug | Buy::Join | Buy::Part => return self.answer_mate(item.act),
            Buy::Errand | Buy::Estate => return self.answer_office(item.act),
            Buy::Bills | Buy::Standing | Buy::Card | Buy::Parcel => return self.answer_mail(item.act),
            Buy::Collect(_) | Buy::Browse | Buy::Track | Buy::Advice | Buy::Promote => return self.answer_hub(item.act),
            Buy::Fetch | Buy::Books => return self.answer_school(item.act),
            Buy::Floor(f) => return self.send_lift(f),
            Buy::Voyage(t) => return self.embark(t, item.price),
            Buy::Buzz(no) => return self.buzz(no),
            Buy::Lane => return self.pay_lane(),
            Buy::Lease(no, buy) => {
                self.me.money -= item.price;
                audio::ui(Snd::Cash);
                return self.sign_lease(no, buy, item.price);
            }
            Buy::Plate => return self.open_slate(),
            Buy::Chat => {
                self.shop = None;
                return if let Some(id) = self.shopkeeper() {
                    self.greet(id)
                };
            }
            Buy::Wash => self.wash_car(),
            Buy::Enrol | Buy::Lesson(_) | Buy::Exam(_) | Buy::Spar => return self.answer_club(item.act),
            Buy::Plans | Buy::Round => return self.answer_studio(item.act),
            Buy::Handset(_) | Buy::Cover(_) | Buy::Quick | Buy::Disc | Buy::Clip(_) | Buy::Renew(_) | Buy::Bank | Buy::Fill | Buy::Gear(_) | Buy::Fitting(_) => self.take_gadget(item.act),
            Buy::Heal(k) => {
                let need = self.me.hp < 100.0;
                self.me.hp = (self.me.hp + k as f32).min(100.0);
                need
            }
            Buy::Cup(d) => {
                self.brew.serve(d);
                self.shop = None;
                true
            }
            Buy::Gun(w) => {
                self.give(w, ALL.get(w).map_or(0, |x| x.clip));
                true
            }
            Buy::Ammo(w) => {
                self.give(w, ALL.get(w).map_or(0, |x| x.clip * 2));
                true
            }
            Buy::Vest => {
                let need = self.me.armor < 100.0;
                self.me.armor = 100.0;
                need
            }
            Buy::Repair | Buy::Paint(_) => {
                let car = self.cars.iter_mut().filter(|c| c.touched && (c.car.pos - near).len() < 45.0 && !c.car.dead()).min_by(|a, b| (a.car.pos - near).len2().total_cmp(&(b.car.pos - near).len2()));
                if let Some(c) = car {
                    if let Buy::Paint(k) = item.act {
                        let h = cars::COLORS.at(k as usize);
                        c.car.livery = 0;
                        c.car.mud = 0.0;
                        c.car.tint = [(h >> 16 & 255) as f32 / 255.0, (h >> 8 & 255) as f32 / 255.0, (h & 255) as f32 / 255.0, 0.86];
                    } else {
                        c.car.health = 100.0;
                        c.car.burning = 0.0;
                        c.car.damage = None;
                        c.car.bent = Default::default();
                        c.car.fuel_out = false;
                    }
                    true
                } else {
                    self.note(tr("Önce arabanı kapının önüne getir.", "Bring your car to the door first."));
                    return;
                }
            }
            Buy::Fine => {
                let need = self.wanted > 0 || self.heat > 0.0;
                self.clear_wanted(false);
                need
            }
        };
        if ok {
            self.me.money -= item.price;
            audio::ui(Snd::Cash);
            if matches!(item.act, Buy::Gun(_)) {
                self.open_shop(Use::Arms);
            }
            if let Some(u) = self.shop.as_ref().map(|s| s.usage).filter(|u| matches!(u, Use::Phones | Use::Computers)) {
                // The list again without what was just sold; it closes when nothing is left.
                self.shop = None;
                self.open_shop(u);
            }
        } else {
            self.note(tr("Buna ihtiyacın yok.", "You don't need that."));
        }
    }

    pub fn env(&mut self) -> Env {
        let w = &self.weather;
        let mut e = Env::at(self.hour, w.cloud, w.rain, w.wet, self.age);
        if w.flash > 0.0 {
            e.ambient += v3(0.7, 0.75, 0.9) * w.flash;
        }
        self.env_night = e.night;
        if self.room.is_none() && self.cam.t.y < SEA && !self.cctv {
            let deep = (-(SEA - self.cam.t.y) * 0.09).exp();
            let light = e.ambient + e.sun_col * (0.35 * e.sun.y.max(0.0));
            let tint = |c: V3, k: f32| v3(light.x * c.x, light.y * c.y, light.z * c.z) * k;
            e.under = 1.0;
            e.fog = 0.085;
            e.horizon = tint(v3(0.05, 0.3, 0.36), 0.35 + 0.65 * deep);
            e.zenith = tint(v3(0.12, 0.5, 0.55), 0.3 + 0.7 * deep);
            e.sun_col = tint(v3(0.35, 0.8, 0.8), 0.7 * deep);
            e.ambient = tint(v3(0.3, 0.75, 0.8), 0.4 + 0.5 * deep);
            e.bounce = tint(v3(0.12, 0.4, 0.42), 0.4 + 0.4 * deep);
            e.glow = V3::default();
        }
        e
    }
    /// Long hair trails behind the head: motion, turns, footfalls and wind.
    fn sway_hair(&mut self, dt: f32) {
        let ride = self.riding_car().map(|u| (u.car.vel, yaw_of(-u.car.xf().z), SPECS.get(u.car.kind).is_some_and(cars::Spec::two)));
        let (vel, yaw, open) = ride.unwrap_or((self.me.vel, self.me.yaw, true));
        let v = Xf::yaw(yaw, V3::default()).inv_dir(vel);
        let a = &self.me.anim;
        let step = (a.phase * 2.0 * TAU).sin() * a.speed.min(7.0) * if ride.is_some() { 0.0 } else { 0.016 };
        let gust = if self.room.is_some() || !open { 0.0 } else { (0.03 + 0.07 * self.weather.rain + v.len() * 0.004).min(0.12) };
        let blow = (self.age * 2.3).sin() * 0.6 + (self.age * 5.9 + 1.0).sin() * 0.4;
        let air = if open { v } else { V3::default() };
        self.hair.swing(yaw, v3(air.z * 0.05 + step + gust * (blow - 0.6), gust * 0.5 * (self.age * 1.7).sin(), -air.x * 0.05 + gust * 0.6 * (self.age * 3.1).sin()), dt);
    }
    /// Which way the wind blows and how hard, in metres a second.
    pub fn wind(&self) -> V2 {
        let from = 0.9 + (self.age * 0.021).sin() * 0.7;
        let gust = (self.age * 0.43).sin() * 0.5 + (self.age * 1.17 + 2.0).sin() * 0.3 + (self.age * 2.9).sin() * 0.2;
        v2(from.cos(), from.sin()) * ((2.6 + self.weather.cloud * 1.5 + self.weather.rain * 5.0) * (1.0 + gust * 0.7))
    }
    fn sway_waves(&mut self, dt: f32) {
        let inside = self.room.is_some() || self.mate.riding;
        let Some((yaw, vel)) = self.people.iter().find(|p| p.dress == Dress::Wife).map(|p| (p.yaw, p.vel)) else { return self.waves.blow(0.0, V3::default(), self.age, dt) };
        let air = if inside { V3::default() } else { self.wind().at(0.0) } - vel;
        self.waves.blow(yaw, Xf::yaw(yaw, V3::default()).inv_dir(air), self.age, dt);
    }
    pub fn my_body(&self) -> Option<&Body> {
        self.bodies.get(self.look_closet().body()).or(self.bodies.first())
    }
    fn helmet(&self, kind: usize) -> Shared {
        let [full, open] = &self.helmets;
        if kind == cars::BIKE { open } else { full }.clone()
    }

    /// Collects everything visible into the scene.
    pub fn draw(&mut self, s: &mut Scene, reach: f32) {
        let groom = self.look_groom();
        self.hair.follow(&groom, false);
        let helmet = self.riding_car().is_some_and(|u| SPECS.get(u.car.kind).is_some_and(cars::Spec::two));
        if helmet || self.look_closet().worn(Slot::Hat).is_some() {
            self.hair.follow(&groom, true);
        }
        s.cam = self.cam;
        s.fov = self.fov;
        s.env = self.env();
        let eye = self.cam.t;
        self.streamer.draw_scale = reach;
        let hurry = self.film.as_ref().is_some_and(Film::loading);
        self.missing = self.streamer.update(eye, s, if hurry { 12 } else { 3 });
        let night = s.env.night > 0.2;
        let mut lamps: Vec<Lamp> = Vec::new();
        for (p, t) in &self.flash {
            lamps.push(Lamp { pos: *p, color: v3(3.0, 1.9, 0.9) * (*t * 12.0).min(1.5), range: 11.0, spot: None });
        }
        self.film_lamps(&mut lamps);
        let forward = -self.cam.z;
        let visible = |p: V3, r: f32| (p - eye).dot(forward) > -r - 4.0;
        self.draw_plates(&mut s.objects, night);
        for u in &self.cars {
            let Some(m) = self.models.get(u.car.kind) else { continue };
            let d = (u.car.pos - eye).len();
            let xf = u.car.xf();
            let seen = visible(u.car.pos, m.spec.l);
            let coat = crate::plates::dusty(u.car.tint, u.car.mud);
            let near = d < if u.role == Role::Parked { 30.0 } else { 46.0 };
            if u.car.bed.form != Form::None && (seen || d < 60.0) {
                self.draw_body(s, u, near && seen);
            }
            if let Some(t) = u.tow.as_ref().filter(|_| seen || d < 60.0) {
                let front = self.cars.iter().find(|c| t.by != 0 && c.car.id == t.by).map(|c| &c.car);
                self.semi.draw(&u.car, t, near && seen, front, &self.models, &mut |m, xf, tint| {
                    s.objects.push(Object { mesh: m.clone(), xf, tint: tint.unwrap_or(coat), shadow: false, emissive: 0.0 });
                });
            }
            let mut push = |mesh: &Shared, xf: Xf, shadow: bool, emissive: f32| s.objects.push(Object { mesh: mesh.clone(), xf, tint: coat, shadow, emissive });
            if near && seen {
                let open = self.door.as_ref().filter(|o| o.id == u.car.id);
                let body = open.map(|o| o.body.clone()).or_else(|| u.car.damage.as_ref().map(|x| x.1.clone())).unwrap_or_else(|| m.body[0].clone());
                push(&body, xf, false, 0.0);
                if let Some(o) = open {
                    push(&o.leaf[0], xf.then(o.at()), true, 0.0);
                    s.glass.push(Object { mesh: o.leaf[1].clone(), xf: xf.then(o.at()), tint: [1.0; 4], shadow: false, emissive: 0.0 });
                }
                let shade = &m.body[1];
                s.shades.push(Object { mesh: shade.clone(), xf: xf.scaled(v3(0.9, 0.94, 0.95)), tint: u.car.tint, shadow: true, emissive: 0.0 });
                m.wheels(&u.car, xf, d > 22.0, &mut |mesh, xf| s.objects.push(Object { mesh: mesh.clone(), xf, tint: u.car.tint, shadow: false, emissive: 0.0 }));
                let within = self.eye() == View::First && Some(u.car.id) == self.riding && !self.cctv;
                for (k, [frame, pane]) in m.leaves.iter().enumerate() {
                    let swing = u.run.as_ref().map_or(0.0, |r| r.leaf) * 1.5;
                    let at = xf.then(Xf::yaw(if k == 0 { swing } else { -swing }, v3(cars::HINGE, 0.0, cars::DOOR.at(k))));
                    s.objects.push(Object { mesh: frame.clone(), xf: at, tint: u.car.tint, shadow: false, emissive: 0.0 });
                    s.glass.push(Object { mesh: pane.clone(), xf: at, tint: [1.0; 4], shadow: false, emissive: 0.0 });
                }
                if u.car.health > -50.0 && !within && !m.spec.two() {
                    s.glass.push(Object { mesh: open.map_or(&m.glass, |o| &o.glass).clone(), xf, tint: [1.0; 4], shadow: false, emissive: 0.0 });
                }
            } else {
                push(&m.body[1], xf, true, 0.0);
            }
            // Defne in the seat beside Selim.
            if self.mate.riding
                && Some(u.car.id) == self.riding
                && seen
                && let Some(b) = self.bodies.get(crate::spouse::BODY)
            {
                let a = Anim { sit: 1.0, lounge: 1.0, time: self.age, ..Anim::new(17) };
                let seat = if self.bus.aboard { crate::bus::SEAT + v3(0.0, 0.0, 0.86) } else { v3(-m.spec.seat.x, m.spec.seat.y, m.spec.seat.z) };
                let seat = xf.then(Xf::at(seat));
                self.draw_defne(s, b, seat, b.pose(&a).bones, crate::spouse::palette(), d + 4.0);
            }
            // Nothing hides the rider of a two-wheeler, so they are drawn from further away.
            if let Some(r) = u.rider
                && seen
                && d < if m.spec.two() { 110.0 } else { 32.0 }
                && let Some(b) = self.bodies.get(people::body_for(r.dress, r.seed, self.bodies.len()))
            {
                let mut a = Anim::new(r.seed);
                a.sit = 1.0;
                a.time = self.age;
                a.steer = -u.car.steer * 2.0;
                a.saddle = m.spec.two().then(|| u.car.saddle(&m.spec));
                let (seat, pose) = (xf.then(Xf::at(m.spec.seat)), b.pose(&a));
                if m.spec.two() && d < 60.0 {
                    let tint = cars::paint(cars::HATCH, r.seed);
                    s.objects.push(Object { mesh: self.helmet(u.car.kind), xf: seat.then(pose.crown), tint, shadow: false, emissive: 0.0 });
                }
                let pal = people::palette(r.dress, r.seed);
                self.uniform(s, (r.dress, &pal), &pose, seat, d);
                s.skins.push(b.skin(seat, pose.bones, pal, d + if m.spec.two() { 4.0 } else { 9.0 }));
            }
            if !seen || d > 260.0 {
                continue;
            }
            if let Some(b) = self.sign_of(u).filter(|_| d < 70.0) {
                // It faces forwards, over the windscreen.
                let at = Xf { x: v3(-1.0, 0.0, 0.0), z: v3(0.0, 0.0, -1.0), y: UP, t: v3(0.0, 2.62, -m.spec.l * 0.5 - 0.02) };
                s.objects.push(Object { mesh: b, xf: xf.then(at), tint: [1.0; 4], shadow: false, emissive: 1.0 });
            }
            if m.spec.l > 11.0 && d < 24.0 {
                self.draw_riders(s, u, xf, d);
            }
            if matches!(u.car.kind, cars::VAN | cars::TRUCK)
                && u.car.livery > 0
                && d < 150.0
                && let Some(b) = self.boards.get(usize::from(u.car.kind == cars::TRUCK)).and_then(|b| b.get(usize::from(u.car.livery) - 1))
            {
                s.objects.push(Object { mesh: b.clone(), xf, tint: [1.0; 4], shadow: false, emissive: 0.0 });
            }
            let nose = if m.spec.two() { xf.then(crate::bikes::fork(u.car.kind, u.car.bars(&m.spec))) } else { xf };
            let mut glow = |mesh: &Shared, xf: Xf, e: f32| s.objects.push(Object { mesh: mesh.clone(), xf, tint: [1.0; 4], shadow: false, emissive: e });
            if u.car.lights {
                glow(&m.lights[0], nose, 1.15);
            }
            if u.car.lights || u.car.braking && !u.car.dead() {
                glow(&m.lights[1], xf, if u.car.braking { 1.2 } else { 0.5 });
            }
            if u.car.siren || u.blink {
                let k = (self.age * 3.2).fract() < 0.5;
                let own = self.flasher(u.car.kind, k);
                if let Some(b) = own.as_ref().or(m.beacons.get(usize::from(k))) {
                    glow(b, xf, 1.2);
                }
                if d < 60.0 {
                    let color = match u.car.kind {
                        cars::PICKUP => v3(1.5, 0.75, 0.1) * f32::from(k),
                        cars::VAN => v3(0.1, 0.25, 1.8),
                        _ if k => v3(1.6, 0.12, 0.08),
                        _ => v3(0.1, 0.25, 1.8),
                    };
                    lamps.push(Lamp { pos: u.car.pos + UP * 2.2, color, range: 15.0, spot: None });
                }
            }
            if u.car.lights && night && d < 45.0 {
                let f = u.car.forward();
                lamps.push(Lamp {
                    pos: xf.point(v3(0.0, 0.75, -m.spec.l * 0.5 - 0.2)),
                    color: v3(1.9, 1.75, 1.45) * if u.car.kind == cars::BIKE { 0.35 } else { 1.0 },
                    range: 34.0,
                    spot: Some(((f - UP * 0.13).norm(), 0.82)),
                });
            }
        }
        let indoor = self.room.is_some();
        // Whoever sits in the room across a hallway is out of sight.
        let wing = |p: V3| {
            let r = self.room.as_ref()?;
            let ((a, b), x) = (r.hall?, r.frame.inv_point(p).x);
            Some(if x < a { -1 } else { i32::from(x > b) })
        };
        let side = wing(eye).unwrap_or(0);
        for p in &self.people {
            let d = (p.pos - eye).len();
            if side != 0 && p.inside && wing(p.pos).is_some_and(|w| w == -side) {
                continue;
            }
            if d > 110.0 || !visible(p.pos, 2.0) || p.inside && !indoor {
                continue;
            }
            // The barber steps out of the way of whoever looks round the chair.
            if self.mirror.is_some() && (p.pos - eye).xz().len() < 0.6 {
                continue;
            }
            let Some(b) = self.bodies.get(p.body) else { continue };
            let pose = b.pose(&p.anim);
            let xf = p.lie.map_or_else(|| Xf::yaw(p.yaw, p.pos), |t| t.then(crate::sleep::lying(p.anim.lay, 0.0)));
            if p.anim.hold != Hold::None
                && let Some(g) = self.guns.get(p.weapon)
            {
                s.objects.push(Object { mesh: g.clone(), xf: xf.then(pose.hand), tint: [1.0; 4], shadow: false, emissive: 0.0 });
            }
            if p.anim.phone > 0.5 && d < 20.0 {
                s.objects.push(Object { mesh: self.handset[0].clone(), xf: xf.then(pose.hand), tint: [1.0; 4], shadow: false, emissive: 0.0 });
            }
            if p.inside && p.mind == Mind::Act && p.anim.cup > 0.3 {
                s.objects.push(Object { mesh: self.fields.glass.clone(), xf: xf.then(pose.cup), tint: [1.0; 4], shadow: false, emissive: 0.0 });
            }
            if p.mind == Mind::Courier && p.anim.carry > 0.5 {
                let bag = self.visit.as_ref().and_then(|v| self.mall.orders.iter().find(|o| v.orders.contains(&o.no))).is_some_and(|o| o.store == crate::mall::MANDAL);
                if let Some(m) = self.mall.parcels.get(usize::from(bag)) {
                    s.objects.push(Object { mesh: m.clone(), xf: xf.then(Xf::at(v3(0.0, 0.9, -0.4))), tint: [1.0; 4], shadow: false, emissive: 0.0 });
                }
            }
            self.uniform(s, (p.dress, &p.palette), &pose, xf, d);
            self.draw_gear(s, p.id, &pose, xf);
            if let Some(tint) = self.satchel(p).filter(|_| d < 70.0) {
                s.objects.push(Object { mesh: self.satchels[0].clone(), xf: xf.then(pose.chest), tint, shadow: false, emissive: 0.0 });
            }
            // A small figure, or one of many at their desks, needs less detail.
            let ease = if p.dress == Dress::Pupil || p.inside && p.mind == Mind::Act { 1.8 } else { 1.0 };
            if p.dress == Dress::Wife {
                self.draw_defne(s, b, xf, pose.bones, p.palette, d);
                continue;
            }
            s.skins.push(b.skin(xf, pose.bones, p.palette, d * ease));
        }
        if !self.cctv && self.rig.ease < 0.3 && self.telly.ease < 0.3 && !self.film.as_ref().is_some_and(Film::hides) {
            self.draw_me(s);
        }
        if night && !indoor {
            for t in self.streamer.around(eye.xz(), 2) {
                for p in &t.lamps {
                    let d = (*p - eye).len();
                    if d < 70.0 && visible(*p, 12.0) {
                        lamps.push(Lamp { pos: *p, color: v3(1.5, 1.02, 0.52) * s.env.night, range: 17.0, spot: None });
                    }
                    if d < 130.0 && visible(*p, 2.0) {
                        s.puffs.push(Puff { pos: *p, size: 0.7, color: [1.0, 0.72, 0.38, 0.5 * s.env.night], stretch: V3::default(), soft: true, add: true });
                    }
                }
            }
        }
        if indoor {
            self.draw_brew(s);
            self.draw_office(s);
            self.draw_bed(s);
        } else {
            self.draw_tunnels(s);
            self.draw_track(&mut s.objects);
            self.draw_animals(s);
            self.draw_farm(s);
            self.draw_wild(s);
            self.draw_sites(s);
            self.draw_flags(s);
            self.draw_fronts(s);
            self.draw_towels(s);
            self.draw_school(s);
            self.draw_arena(s, &mut lamps);
            self.draw_patrol(&mut s.objects, night);
            self.draw_yard(s);
        }
        let score = |l: &Lamp| (l.pos - eye).len() - if l.spot.is_some() { 25.0 } else { 0.0 } - l.range * 0.5;
        lamps.sort_by(|a, b| score(a).total_cmp(&score(b)));
        lamps.truncate(if indoor { 8 } else { 6 });
        if let Some(r) = &self.room {
            lamps.clear();
            r.draw(&mut s.indoor, &mut lamps, eye, (self.age, self.hour));
            s.opening = r.opening(eye);
            self.draw_windows(s);
            self.draw_chargers(s);
            self.draw_mail(&mut s.indoor);
            self.draw_block(&mut s.indoor);
            self.draw_holes(&mut s.indoor);
            self.draw_bags(&mut s.indoor);
            self.draw_parcels(&mut s.indoor);
            if let Some(m) = &self.mirror {
                // Mirror lights, just above the eye.
                lamps.insert(0, Lamp { pos: self.cam.t + UP * 0.35 - self.cam.x * 0.25, color: v3(1.0, 0.94, 0.86) * if m.seated() { 0.55 } else { 0.8 }, range: 4.5, spot: None });
            }
            s.lamps = lamps;
            self.draw_desk(s);
            self.draw_net(s);
            lamps = std::mem::take(&mut s.lamps);
            for o in s.objects.iter().filter(|o| (o.xf.t - eye).len() < 6.0 && o.mesh.radius < 0.6) {
                s.indoor.push(Object { mesh: o.mesh.clone(), ..*o });
            }
        }
        s.lamps = lamps;
        s.puffs.extend(self.fx.iter().map(|f| {
            let mut p = f.p;
            p.color[3] *= (f.life / f.span).clamp(0.0, 1.0);
            p
        }));
        if self.weather.rain > 0.05 && !indoor {
            let n = (self.weather.rain * 420.0) as u32;
            for i in 0..n {
                let (a, b, c) = (unit(hash(i * 3 + 1)), unit(hash(i * 3 + 2)), unit(hash(i * 3 + 3)));
                let wrap = |x: f32, e: f32, l: f32| (x * l - e).rem_euclid(l) - l * 0.5;
                let p = v3(wrap(a, eye.x, 22.0), wrap(b - self.age * 0.85, eye.y, 13.0), wrap(c, eye.z, 22.0));
                s.puffs.push(Puff { pos: eye + p, size: 0.006, color: [0.72, 0.76, 0.82, 0.32], stretch: v3(0.05, -0.75, 0.02), soft: false, add: false });
            }
        }
        let dark = self.blackout.clamp(0.0, 1.0);
        s.fade = [self.me.hurt * 0.25, 0.0, 0.0, dark.max(self.me.hurt * 0.2)];
        if dark > 0.0 {
            s.fade = [0.0, 0.0, 0.0, dark];
        }
    }
    /// The player's pose as it is drawn; in first person a cup is held up where it can be seen.
    /// Cap and lettering of whoever is in uniform.
    /// Passengers in a bus close by.
    fn draw_riders(&self, s: &mut Scene, u: &Unit, xf: Xf, d: f32) {
        if u.role != Role::Traffic {
            return;
        }
        for (soul, at, a) in u.run.iter().flat_map(|r| r.souls(self.age)) {
            if let Some(b) = self.bodies.get(soul.body) {
                s.skins.push(b.skin(xf.then(at), b.pose(&a).bones, soul.palette, d + if a.sit > 0.9 { 9.0 } else { 3.0 }));
            }
        }
    }
    fn uniform(&self, s: &mut Scene, (dress, pal): (Dress, &[[f32; 4]; 16]), pose: &people::Posed, xf: Xf, d: f32) {
        if dress == Dress::Driver
            && d < 30.0
            && let Some((frame, pads)) = self.extras.glasses.get(1)
        {
            for m in [frame, pads] {
                s.objects.push(Object { mesh: m.clone(), xf: xf.then(pose.crown), tint: [0.09, 0.09, 0.1, 0.7], shadow: false, emissive: 0.0 });
            }
        }
        let (k, cloth) = match dress {
            Dress::Police => (0, [0.1, 0.13, 0.22, 0.12]),
            Dress::Gendarme => (1, [0.27, 0.31, 0.2, 0.12]),
            Dress::Tech => (2, [0.9, 0.88, 0.82, 0.2]),
            Dress::Warden => (6, [0.93, 0.93, 0.91, 0.2]),
            Dress::Ranger => (6, [0.33, 0.34, 0.22, 0.12]),
            Dress::Medic => (7, [0.0; 4]),
            Dress::Tow => (8, [0.17, 0.19, 0.22, 0.2]),
            Dress::Courier => {
                let cloth = pal.at(9);
                let firm = (0..crate::courier::CREWS).find(|k| crate::courier::cloth(*k) == cloth).unwrap_or(0);
                (firm + if firm < 3 { 3 } else { 6 }, cloth)
            }
            _ => return,
        };
        let cap = match dress {
            Dress::Medic => None,
            Dress::Courier | Dress::Tow => self.extras.hats.first(),
            _ => Some(&self.extras.duty),
        }
        .map(|m| (m, pose.crown, cloth));
        let word = self.extras.badges.get(k).filter(|_| d < 45.0).map(|m| (m, pose.chest, [1.0; 4]));
        for (mesh, at, tint) in [cap, word].into_iter().flatten() {
            s.objects.push(Object { mesh: mesh.clone(), xf: xf.then(at), tint, shadow: false, emissive: 0.0 });
        }
    }
    pub fn my_anim(&self) -> Anim {
        Anim { shown: f32::from(self.eye() == View::First && self.mirror.is_none()), ..self.me.anim }
    }
    /// Colours the player's body by clothes and hair.
    pub fn dress_me(&self, pal: &mut [[f32; 4]; 16]) {
        self.look_closet().dress(pal);
        // Days of wear leave dust on cloth and leather.
        let dust = self.utility.grime * 0.38;
        for i in [1, 2, 3, 10] {
            let c = pal.at(i);
            put(pal, i, [lerp(c[0], 0.36, dust), lerp(c[1], 0.31, dust), lerp(c[2], 0.25, dust), c[3] * (1.0 - dust)]);
        }
        let h = self.look_groom().color();
        people::tint_hair(pal, [(h >> 16 & 255) as f32 / 255.0, (h >> 8 & 255) as f32 / 255.0, (h & 255) as f32 / 255.0, 0.27]);
        let faint = std::array::from_fn(|c| lerp(pal.at(0).at(c), pal.at(14).at(c), 0.5));
        put(pal, 11, faint);
    }
    fn draw_me(&self, s: &mut Scene) {
        self.draw_dock(&mut s.objects);
        if self.sleep.on {
            return self.draw_sleeper(s);
        }
        let closet = self.look_closet();
        let Some(b) = self.my_body() else { return };
        let mut pal = people::palette(Dress::Hero, 1);
        self.dress_me(&mut pal);
        // Seen from inside the head there is no hair to draw.
        let hair = |bones: &Vec<[f32; 4]>, xf: Xf, flat: bool| {
            let mesh = if flat { &self.hair.flat } else { &self.hair.free };
            (self.eye() == View::Third && mesh.count > 0).then(|| crate::render::Skin { mesh: mesh.clone(), xf, bones: self.hair.pose(bones), palette: pal })
        };
        let hat = closet.worn(Slot::Hat).is_some();
        if let Some(m) = self.mirror.as_ref().filter(|m| m.seated()) {
            let (xf, pose) = (Xf::yaw(m.yaw, m.at), b.pose(&self.me.anim));
            self.wear(s, xf.then(pose.crown), false);
            s.skins.extend(hair(&pose.bones, xf, false));
            s.skins.push(b.skin(xf, pose.bones, pal, 1.0));
            return;
        }
        if let Some(u) = self.riding_car() {
            if let Some(m) = self.models.get(u.car.kind) {
                let (xf, mut pose) = (u.car.xf().then(Xf::at(if self.bus.aboard { crate::bus::SEAT } else { m.spec.seat })), b.pose(&self.me.anim));
                if m.spec.two() {
                    if self.eye() == View::First {
                        b.headless(&mut pose.bones);
                    } else {
                        s.objects.push(Object { mesh: self.helmet(u.car.kind), xf: xf.then(pose.crown), tint: u.car.tint, shadow: false, emissive: 0.0 });
                    }
                } else {
                    self.wear(s, xf.then(pose.crown), true);
                }
                s.skins.extend(hair(&pose.bones, xf, m.spec.two() || hat));
                s.skins.push(b.skin(xf, pose.bones, pal, if m.spec.two() { 1.0 } else { 8.0 }));
            }
            return;
        }
        if self.mirror.is_none() && self.eye() == View::Third && (self.cam.t - self.me.pos).xz().len() < 0.62 {
            return;
        }
        let mut anim = self.my_anim();
        if self.eye() == View::First && anim.hold != Hold::None {
            anim.aim = anim.aim.max(0.8 - (anim.speed * 0.05).min(0.3));
        }
        let mut pose = b.pose(&anim);
        if self.eye() == View::First && (anim.swim > 0.2 || anim.hug > 0.05 || anim.sit > 0.05 || anim.cup > 0.05 || anim.crouch > 0.05 || anim.bout.guard > 0.05 || anim.bout.tumble != 0.0) {
            b.headless(&mut pose.bones);
        }
        let mut xf = Xf::yaw(self.mirror.as_ref().map_or(self.me.yaw, |m| m.yaw), self.me.pos);
        if self.eye() == View::First {
            // A crouching body leans out ahead of the eyes, so it is drawn a little further back.
            xf.t -= heading(self.me.yaw) * (0.42 * anim.crouch);
        }
        if self.eye() == View::First && self.me.anim.hold != Hold::None {
            let k = anim.aim;
            xf.t += UP * (if anim.hold == Hold::Long { 0.17 } else { 0.13 } * k) + heading(self.me.yaw) * (0.05 * k) - xf.x * (0.06 * k);
        }
        if self.me.anim.hold != Hold::None
            && let Some(g) = self.guns.get(self.me.weapon)
        {
            s.objects.push(Object { mesh: g.clone(), xf: xf.then(pose.hand), tint: [1.0; 4], shadow: false, emissive: 0.0 });
        }
        if let Some(m) = self.my_sickle() {
            s.objects.push(Object { mesh: m, xf: xf.then(pose.hand), tint: [1.0; 4], shadow: true, emissive: 0.0 });
        }
        if anim.phone > 0.5
            && self.eye() == View::Third
            && let Some(m) = self.handset.get(if self.film.is_some() { 1 } else { 2 })
        {
            let h = xf.then(pose.hand);
            s.objects.push(Object { mesh: m.clone(), xf: h, tint: [1.0; 4], shadow: false, emissive: 0.0 });
            let body = h.then(props::held());
            self.draw_back(&mut s.objects, body);
            self.draw_held_lead(s, body.point(v3(0.0, -0.077, 0.0)), body.y);
        }
        if anim.carry > 0.5 {
            let dip = anim.crouch * 0.35;
            let thing = self.arms_full.and_then(|(goods, look)| self.rack.item(goods, look)).unwrap_or(&self.parcel);
            s.objects.push(Object { mesh: thing.clone(), xf: xf.then(Xf::at(v3(0.0, 1.12 - dip, -0.42 - dip * 0.4))), tint: [1.0; 4], shadow: false, emissive: 0.0 });
        }
        self.wear(s, xf.then(pose.crown), true);
        self.draw_gear(s, crate::fight::ME, &pose, xf);
        s.skins.extend(hair(&pose.bones, xf, hat));
        s.skins.push(b.skin(xf, pose.bones, pal, 1.0));
    }
    /// Things on the player's head; left out when looking through their eyes, and all off for the barber.
    fn wear(&self, s: &mut Scene, crown: Xf, hat: bool) {
        if self.eye() == View::First {
            return;
        }
        let closet = self.look_closet();
        let mut push = |mesh: &Shared, color: u32, shine: f32| {
            let tint = v3((color >> 16 & 255) as f32, (color >> 8 & 255) as f32, (color & 255) as f32) * (1.0 / 255.0);
            s.objects.push(Object { mesh: mesh.clone(), xf: crown, tint: tint.w(shine), shadow: false, emissive: 0.0 });
        };
        if let Some(g) = closet.worn(Slot::Hat).filter(|_| hat)
            && let Some(m) = self.extras.hats.get(g.make)
        {
            push(m, g.color, 0.12);
        }
        // Dark lenses come off indoors and after sunset.
        let bright = self.mirror.is_some() || self.room.is_none() && (6.5..19.5).contains(&self.hour);
        if let Some(g) = closet.worn(Slot::Eyes).filter(|g| hat && (g.make != 0 || bright))
            && let Some((frame, fixed)) = self.extras.glasses.get(g.make)
        {
            push(frame, g.color, 0.75);
            push(fixed, g.color, 0.9);
        }
        if !self.rig.worn || !hat {
            return;
        }
        let (body, rim) = &self.headset;
        let c = self.rig.light(6, 1);
        s.objects.push(Object { mesh: body.clone(), xf: crown, tint: [1.0; 4], shadow: false, emissive: 0.0 });
        if c.len() > 0.02 {
            s.objects.push(Object { mesh: rim.clone(), xf: crown, tint: c.w(1.0), shadow: false, emissive: 2.6 });
        }
    }

    pub fn sound(&mut self, volume: [f32; 3], menu: bool) {
        let mut f = audio::Frame { ear: self.cam, volume, ..audio::Frame::default() };
        let indoor = self.room.is_some();
        f.indoor = f32::from(indoor);
        let mut near: Vec<&Unit> = self.cars.iter().filter(|c| c.car.rpm > 0.0 || c.car.siren).collect();
        near.sort_by(|a, b| (a.car.pos - self.cam.t).len2().total_cmp(&(b.car.pos - self.cam.t).len2()));
        for u in near.iter().take(7) {
            let mass = SPECS.get(u.car.kind).map_or(1200.0, |s| s.mass);
            f.engines.push(Engine {
                id: u.car.id,
                pos: u.car.pos + UP * 0.6,
                rpm: if u.car.dead() { 0.0 } else { u.car.rpm },
                load: u.car.ctrl.throttle.abs(),
                size: if u.car.kind == cars::MOTO { -0.45 } else { smooth(900.0, 7000.0, mass) + mass / 9000.0 * 0.3 },
                siren: u.car.siren,
                horn: u.car.horn > 0.0,
                speed: u.car.vel.len(),
                own: Some(u.car.id) == self.riding && self.eye() == View::First,
            });
        }
        if let (Some([rpm, load, speed]), Some(at)) = (self.telly.motor, self.fixture_frame(Fit::Tv)) {
            let size = -0.2 + self.telly.speaker()[1] * 0.12;
            f.engines.push(Engine { id: u32::MAX - 1, pos: at.t, rpm, load, size, siren: false, horn: false, speed, own: false });
        }
        if let (Some([rpm, load, speed]), Some(at)) = (self.rig.motor, self.laptop()) {
            f.engines.push(Engine { id: u32::MAX, pos: at.t + UP * 0.15, rpm, load, size: -0.1, siren: false, horn: false, speed, own: true });
        }
        let p = self.me.pos.xz();
        let (i, j) = World::cell_of(p);
        let urban = match self.world.owner.at(ci(i, j)) {
            0 => 0.0,
            k if crate::world::is_city(k) => 1.0,
            k if crate::world::is_town(k) => 0.5,
            _ => 0.35,
        };
        let coast = 1.0 - smooth(0.0, 9.0, self.world.height(p));
        let hush = if indoor {
            0.18
        } else if self.me.under {
            0.06
        } else {
            1.0
        } * if self.rig.worn { 0.4 } else { 1.0 };
        let mut set = |l: Loop, g: f32| put(&mut f.loops, l as usize, g);
        let v = self.riding_car().map_or(0.0, |c| c.car.vel.len());
        set(Loop::Wind, (0.1 + (1.0 - urban) * 0.12 + v * 0.006 + self.weather.rain * 0.1) * hush);
        set(Loop::City, urban * 0.24 * hush * (1.0 - self.env_night * 0.4));
        set(Loop::Crowd, self.crowd_noise() * hush);
        set(Loop::Sea, coast * 0.42 * hush.max(f32::from(self.me.under) * 0.3));
        set(Loop::Rain, self.weather.rain * 0.4 * if indoor { 0.35 } else { 1.0 });
        set(Loop::Insects, (1.0 - urban) * 0.4 * hush * (1.0 - self.weather.rain) * smooth(9.0, 2.0, self.world.normal(p).y));
        let coast = self.riding_car().filter(|c| c.car.kind == cars::BIKE).map_or(0.0, |c| smooth(1.0, 5.0, c.car.vel.len()) * if c.car.ctrl.throttle > 0.05 { 0.12 } else { 0.5 });
        set(Loop::Freewheel, coast * 0.3);
        set(Loop::Reefer, self.chill() * 0.3 * hush);
        let whirr = self.fixture_frame(Fit::Tower).map_or(0.0, |f| self.rig.air / (1.0 + (f.t - self.me.pos).len().powi(2) * 0.35));
        set(Loop::Blades, whirr * 0.16);
        set(Loop::Skid, self.riding_car().map_or(0.0, |c| (c.car.slip * 0.4).min(0.5)));
        let fire = self.cars.iter().filter(|c| c.car.burning > 0.0).map(|c| 1.0 / (1.0 + (c.car.pos - self.cam.t).len() * 0.12)).fold(self.film.as_ref().map_or(0.0, Film::roar), f32::max);
        set(Loop::Fire, fire * 0.6);
        // Station, how small the speaker is, loudness.
        let mut set_at: (Option<usize>, f32, f32) = (None, 0.0, 0.0);
        f.mouth = self.mouth;
        if let Some(r) = &self.room {
            if let Some(l) = r.way.as_ref().and_then(|w| w.lift.as_ref()) {
                set(Loop::Winch, l.pace() * if r.aboard(self.me.pos) { 0.4 } else { 0.12 });
            }
            for x in r.fixtures.iter().filter(|x| x.on) {
                let d = (r.frame.point(x.pos) - self.me.pos).len();
                let g = 1.0 / (1.0 + d * d * 0.35);
                match x.kind {
                    Fit::Tap | Fit::Shower => set(Loop::Tap, g * 0.4),
                    Fit::Tea if self.brew.heating() => set(Loop::Stove, g * 0.3),
                    Fit::Stove => set(Loop::Stove, g * 0.3),
                    Fit::Boiler => set(Loop::Stove, g * 0.12),
                    Fit::Fan => set(Loop::Blades, (g * 0.35).max(whirr * 0.16)),
                    Fit::Cooler => set(Loop::Blades, (g * 0.2).max(whirr * 0.16)),
                    Fit::Washer | Fit::Dryer => set(Loop::Drum, g * 0.4),
                    Fit::Tv if (self.telly.tune.is_some() || self.telly.news) && g > set_at.2 => {
                        let [thin, gain] = self.telly.speaker();
                        // Watched from the sofa it is as loud as set, elsewhere it fades with distance.
                        set_at = (self.telly.tune, thin, lerp(g, 0.8, self.telly.ease) * gain);
                    }
                    Fit::Radio if g > set_at.2 => set_at = (Some(self.radio.max(1) - 1), 1.0, g),
                    _ => {}
                }
            }
        }
        if set_at.0.is_none() && set_at.2 <= 0.0 && self.cell.tune > 0 && self.riding.is_none() {
            // The phone's own speaker, the pair on the desk, or the headset.
            let desk = self.has_gear(crate::rig::SPEAKERS) && self.own_room() && self.laptop().is_some();
            let (thin, gain) = if self.rig.worn {
                (0.0, 1.0)
            } else if desk {
                (0.15, 0.95)
            } else {
                (0.8, 0.7)
            };
            set_at = (Some(self.cell.tune - 1), thin, gain);
        }
        let mut from = None;
        let mut dull = 0.0;
        let mut piece = None;
        if let Some((on, at)) = self.lofi() {
            let (g, wall) = if self.rig.worn { (1.0, 0.0) } else { self.through(at) };
            // It steps back for people talking and for the racing game.
            let g = g * if self.line.is_some() {
                0.35
            } else if self.rig.motor.is_some() {
                0.25
            } else {
                1.0
            };
            if g > set_at.2 {
                (from, dull, piece) = ((!self.rig.worn).then_some(at), wall, Some(on));
                set_at = (None, 0.1, g);
            }
        }
        if piece.is_none()
            && set_at.2 <= 0.0
            && let Some((at, s)) = self.through_wall()
        {
            (from, dull, set_at) = (Some(at), 0.85, (Some(s), 0.6, 0.22));
        }
        if menu {
            put(&mut f.score, Track::Theme as usize, 0.75);
        } else if self.riding.is_some() && !self.bus.aboard && self.radio > 0 {
            let tense = self.score.level.at(Track::Tense as usize) > 0.0;
            set_at = (Some(self.radio - 1), 0.15, if tense { 0.25 } else { 1.45 });
        }
        if !menu {
            f.score = self.score.level;
            let on = piece.or_else(|| set_at.0.map(|s| radio::on_air(s, self.air)));
            let news = on.is_none() && set_at.2 > 0.0;
            f.radio = audio::Radio { on, thin: set_at.1, gain: set_at.2, news, from, dull };
            if let Some(b) = self.bulletin.as_ref().filter(|_| news && !self.watching) {
                audio::flash(b.clone());
            }
            self.watching = news;
            if let Some(o) = on
                && !self.heard.is_some_and(|h| h.same(o))
            {
                audio::tune(o);
                self.dial = if o.station == radio::LOFI || dull > 0.8 { 0.0 } else { 5.0 };
            }
            self.heard = on;
        }
        audio::frame(f);
    }

    pub fn save(&self) -> BTreeMap<String, String> {
        let mut m = BTreeMap::new();
        let join = |v: &[f32]| v.iter().map(ToString::to_string).collect::<Vec<_>>().join(" ");
        let p = self.room.as_ref().map_or(self.me.pos, |r| r.building.door_pos());
        let mut put = |k: &str, v: String| m.insert(k.to_string(), v);
        put("version", "2".into());
        put("pos", join(&p.arr()));
        put("look", join(&[self.me.look.x, self.me.look.y]));
        put("money", self.me.money.to_string());
        put("body", join(&[self.me.hp, self.me.armor, 0.0, self.own_weapon() as f32]));
        let (owned, clip, ammo) = self.own_arms();
        put("groom", join(&self.me.groom.save()));
        let [clothes, on] = self.me.closet.save();
        put("closet", clothes);
        put("wearing", on);
        put("owned", join(&owned.map(f32::from)));
        put("clip", join(&clip.map(|v| v as f32)));
        put("ammo", join(&ammo.map(|v| v as f32)));
        put("time", join(&[self.day as f32, self.hour, self.weather.cloud, self.weather.rain, self.weather.wet]));
        put("sleep", join(&[self.sleep.awake, self.sleep.pose as f32, self.sleep.open.map_or(0.0, |o| if o { 1.0 } else { 2.0 })]));
        put("done", self.done.iter().cloned().collect::<Vec<_>>().join(" "));
        put("homes", self.homes.iter().map(ToString::to_string).collect::<Vec<_>>().join(" "));
        put("stats", join(&[self.stats.km, self.stats.earned as f32, self.stats.arrests as f32, self.stats.deaths as f32, self.stats.jobs as f32]));
        put("rooms", self.fixtures.iter().map(|((b, f), [a, s])| format!("{b},{f},{a},{s}")).collect::<Vec<_>>().join(" "));
        if let Some(c) = self.cars.iter().find(|c| c.car.id == self.last_car && !c.car.dead()) {
            put("car_plate", format!("{} {}", c.car.plate, c.car.mud));
            put("car_bed", c.car.bed.words());
            put("car", join(&[c.car.kind as f32, c.car.pos.x, c.car.pos.z, c.car.yaw, c.car.health, c.car.tint[0], c.car.tint[1], c.car.tint[2], f32::from(c.car.livery)]));
        }
        self.save_job(&mut m);
        self.save_tows(&mut m);
        self.save_cell(&mut m);
        self.save_rig(&mut m);
        self.save_drapes(&mut m);
        self.save_telly(&mut m);
        self.save_net(&mut m);
        self.save_modem(&mut m);
        self.save_gadgets(&mut m);
        self.save_programs(&mut m);
        self.save_rollout(&mut m);
        self.save_deck(&mut m);
        self.save_mains(&mut m);
        self.save_clips(&mut m);
        m.insert("school".into(), format!("{} {}", self.classes.gifts, self.classes.helped));
        self.save_farm(&mut m);
        self.save_mate(&mut m);
        self.save_utility(&mut m);
        self.save_towns(&mut m);
        self.save_mail(&mut m);
        self.save_mall(&mut m);
        self.save_league(&mut m);
        self.save_folk(&mut m);
        self.save_block(&mut m);
        self.save_skills(&mut m);
        self.save_club(&mut m);
        m
    }
    pub fn load(&mut self, m: &BTreeMap<String, String>) -> bool {
        let pos = config::list(m, "pos");
        if pos.len() != 3 {
            return false;
        }
        self.reset();
        let get = |k: &str| config::list(m, k);
        self.me.pos = v3(pos.at(0), pos.at(1), pos.at(2));
        self.me.pos.y = self.world.ground(self.me.pos.xz()).0;
        self.me.look = v2(get("look").at(0), get("look").at(1));
        self.me.money = m.get("money").and_then(|v| v.parse().ok()).unwrap_or(0);
        if m.get("version").is_some_and(|v| v == "1") {
            self.me.money += SAVINGS - POCKET;
            self.note(tr("Cezaevi atölyesinden kalan alacağın yatırıldı.", "Your back pay from the prison workshop has arrived."));
        }
        let b = get("body");
        self.me.hp = b.at(0).clamp(1.0, 100.0);
        self.me.armor = b.at(1).clamp(0.0, 100.0);
        self.me.groom = Groom::read(&get("groom")).unwrap_or_default();
        self.me.closet = Closet::read(&get("closet"), &get("wearing"));
        let (o, c, a) = (get("owned"), get("clip"), get("ammo"));
        for i in 1..ALL.len() {
            put(&mut self.me.owned, i, o.at(i) > 0.5);
            put(&mut self.me.clip, i, c.at(i) as u32);
            put(&mut self.me.ammo, i, a.at(i) as u32);
        }
        let w = b.at(3) as usize;
        self.me.weapon = if self.me.owned.at(w) { w } else { 0 };
        let t = get("time");
        self.day = (t.at(0) as u32).max(1);
        self.hour = t.at(1).rem_euclid(24.0);
        self.sleep.awake = get("sleep").at(0).clamp(0.0, 48.0);
        self.sleep.pose = (get("sleep").at(1) as usize).min(2);
        self.sleep.open = match get("sleep").at(2) as u32 {
            1 => Some(true),
            2 => Some(false),
            _ => None,
        };
        self.grown = self.hours();
        self.weather.cloud = t.at(2).clamp(0.0, 1.0);
        self.weather.rain = t.at(3).clamp(0.0, 1.0);
        self.weather.wet = t.at(4).clamp(0.0, 1.0);
        self.done = m.get("done").map(|v| v.split_whitespace().map(String::from).collect()).unwrap_or_default();
        self.homes = m.get("homes").map(|v| v.split_whitespace().filter_map(|x| x.parse().ok()).collect()).unwrap_or_default();
        let s = get("stats");
        self.stats = Stats { km: s.at(0), earned: s.at(1) as i64, arrests: s.at(2) as u32, deaths: s.at(3) as u32, jobs: s.at(4) as u32 };
        for e in m.get("rooms").into_iter().flat_map(|v| v.split_whitespace()) {
            let mut n = e.split(',').map(|x| x.parse::<u64>().unwrap_or(0));
            if let (Some(b), Some(f), Some(a), Some(s)) = (n.next(), n.next(), n.next(), n.next()) {
                self.fixtures.insert((b as u32, f as u32), [a, s]);
            }
        }
        let c = get("car");
        if c.len() >= 8 && (c.at(0) as usize) < cars::COUNT {
            let i = self.add_car(c.at(0) as usize, v3(c.at(1), 0.0, c.at(2)), c.at(3), Role::Loose, 1);
            if let Some(u) = self.cars.get_mut(i) {
                u.touched = true;
                u.car.health = c.at(4);
                u.car.livery = c.get(8).copied().unwrap_or(0.0) as u8;
                u.car.tint = [c.at(5), c.at(6), c.at(7), 0.86];
                u.car.bed = crate::lorry::Bed::read(&get("car_bed"));
                if let Some((p, d)) = m.get("car_plate").and_then(|v| v.split_once(' ')) {
                    (u.car.plate, u.car.mud) = (p.parse().unwrap_or(u.car.plate), d.parse().unwrap_or(0.0));
                }
                self.last_car = u.car.id;
            }
        }
        self.focus = self.me.pos;
        self.load_cell(m);
        self.load_rig(m);
        self.load_drapes(m);
        self.load_telly(m);
        self.load_net(m);
        self.load_modem(m);
        self.load_gadgets(m);
        self.load_programs(m);
        self.load_rollout(m);
        self.load_deck(m);
        self.load_mains(m);
        self.load_clips(m);
        if let [gifts, helped] = config::list(m, "school")[..] {
            (self.classes.gifts, self.classes.helped) = (gifts as u32, helped as u32);
        }
        self.load_farm(m);
        self.load_mate(m);
        self.load_utility(m);
        self.load_mail(m);
        self.load_mall(m);
        self.load_towns(m);
        self.load_league(m);
        self.load_folk(m);
        self.load_block(m);
        self.load_skills(m);
        self.load_club(m);
        self.load_job(m);
        self.load_tows(m);
        self.reroute();
        true
    }
    pub fn speed_limit(&self) -> f32 {
        let p = self.me.pos.xz();
        self.world.edges_near(p).iter().filter(|e| e.nearest(p).0 < 9.0).map(|e| limit(e.class)).fold(0.0, f32::max)
    }
}

pub fn two_wheels(kind: usize) -> bool {
    SPECS.get(kind).is_some_and(|s| s.two())
}

trait Pick<T> {
    fn at_or(&self, i: usize, or: T) -> T;
}
impl<T: Copy> Pick<T> for [T] {
    fn at_or(&self, i: usize, or: T) -> T {
        self.get(i).copied().unwrap_or(or)
    }
}
