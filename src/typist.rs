//! Office workers typing with ten fingers on Turkish F keyboards, and what they do between two spells at the desk.
use crate::agents::Person;
use crate::audio::{self, Snd};
use crate::city::Use;
use crate::coders::{self, Act, Job, Sheet, Way};
use crate::ffi;
use crate::game::Game;
use crate::interior::soft;
use crate::math::*;
use crate::mesh::{Mesh, Shared};

use crate::render::{Object, Renderer, Scene};
use crate::tex;
use crate::ui::Ui;
use crate::wear;
use std::collections::VecDeque;
use std::rc::Rc;

/// Letters by row, from the left; the home row lies in the middle.
const ROWS: [&str; 3] = ["FGĞIODRNHPQW", "UİEAÜTKMLYŞX", "JÖVCÇZSB.,"];
/// The row above them, and what its keys give with shift.
const FIGURES: [&str; 2] = ["+1234567890/-", "*!\"^$%&'()=?_"];
/// Distance between two keys.
const PITCH: f32 = 0.019;
/// The top of a key above the desk, and how far it goes down.
const TOP: f32 = 0.0185;
const TRAVEL: f32 = 0.0035;
/// The board from the seat of whoever sits at it.
pub const BOARD: V3 = v3(0.0, 0.2215, -0.42);
/// The middle of the monitor's glass from the same place.
const GLASS: V3 = v3(0.0, 0.48, -0.7275);
const SEAT: f32 = 0.53;
/// Thumbs have no letter, only the space bar.
const THUMB: usize = 4;
const SPACE: usize = 34;
const FIGURE: usize = 35;
const ENTER: usize = 48;
const BACK: usize = 49;
const TAB: usize = 50;
const KEYS: usize = 51;
/// Rows of keys on the board, one of them only for the space bar.
const LINES: usize = 5;

/// Pixels of the picture that holds all the screens, and how it is shared out: four live ones, then a still of each kind.
pub const PICTURE: [u32; 2] = [1024, 912];
const CELLS: [usize; 2] = [2, 3];
const LIVE: usize = 4;
/// Tells the renderer that a mesh shows that picture.
pub const SHOWS: f32 = 40.0;

/// Where a key is on the board: x and z from the point between both hands.
fn place(k: usize) -> V2 {
    let (x, row) = match k {
        0..12 => (k as f32 - 4.75, -1.0),
        12..24 => (k as f32 - 16.5, 0.0),
        24..SPACE => (k as f32 - 28.0, 1.0),
        SPACE => (0.0, 2.0),
        ENTER => (7.88, 0.0),
        BACK => (7.75, -2.0),
        TAB => (-6.0, -1.0),
        _ => (k as f32 - FIGURE as f32 - 5.75, -2.0),
    };
    v2(x, row) * PITCH
}
fn line_of(k: usize) -> usize {
    match k {
        0..12 | TAB => 0,
        12..24 | ENTER => 1,
        24..SPACE => 2,
        SPACE => 3,
        _ => 4,
    }
}
/// The hand and the finger for a key; 0 is the index finger and 3 the little one.
fn finger(k: usize) -> (usize, usize) {
    let col = match k {
        SPACE => return (1, THUMB),
        TAB => return (0, 3),
        ENTER | BACK => return (1, 3),
        0..24 => k % 12,
        24..SPACE => k - 24,
        // The figures stand one place to the left of the letters.
        _ => (k - FIGURE).saturating_sub(1),
    };
    match col {
        0 => (0, 3),
        1 => (0, 2),
        2 => (0, 1),
        3 | 4 => (0, 0),
        5 | 6 => (1, 0),
        7 => (1, 1),
        8 => (1, 2),
        _ => (1, 3),
    }
}
fn key_of(c: char) -> Option<usize> {
    let up = match c {
        ' ' => return Some(SPACE),
        '\n' => return Some(ENTER),
        '\u{8}' => return Some(BACK),
        '\t' => return Some(TAB),
        'i' => 'İ',
        'ı' => 'I',
        ':' => '.',
        ';' => ',',
        c => c.to_uppercase().next()?,
    };
    let row = |r: &str| r.chars().position(|x| x == up);
    ROWS.iter().flat_map(|r| r.chars()).position(|x| x == up).or_else(|| FIGURES.into_iter().find_map(row).map(|i| i + FIGURE))
}
/// Where the index finger of a hand rests: A on the left, K on the right.
fn home(side: usize) -> V2 {
    place([15, 18].at(side))
}

/// What the hands of somebody typing do at this moment, from the seat.
#[derive(Clone, Copy, Default)]
pub struct Touch {
    /// How far the hands are on the keys at all.
    pub on: f32,
    /// Where the index fingers rest.
    pub rest: [V3; 2],
    /// The striking hand and finger, the key it goes to, how far it has gone there and how far it presses.
    pub hand: usize,
    pub finger: usize,
    pub goal: V3,
    pub go: f32,
    pub press: f32,
}
/// Up from the desk for a while.
struct Trip {
    /// The way there from the seat, kept for the way back.
    way: Vec<V2>,
    next: usize,
    errand: Errand,
    face: f32,
    stay: f32,
    home: bool,
    /// How far out of the chair, 0..1.
    up: f32,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Errand {
    /// The left or the right half of the whiteboard.
    Board(usize),
    Coffee,
    /// A look at the screen of whoever has this id.
    Over(u32),
}
struct Typist {
    id: u32,
    /// The hips when seated, in the room.
    seat: V3,
    yaw: f32,
    way: Way,
    job: usize,
    sheet: Sheet,
    acts: VecDeque<Act>,
    /// Share of the present stroke gone by, and seconds still spent thinking.
    t: f32,
    wait: f32,
    /// Strokes in a second.
    pace: f32,
    key: Option<usize>,
    struck: bool,
    /// Seconds until the next break.
    rest: f32,
    trip: Option<Trip>,
    rng: Rng,
}
impl Typist {
    fn new(id: u32, seed: u32, way: Way, job: usize, jobs: &[Job]) -> Self {
        let mut rng = Rng::new(seed);
        let (sheet, acts) = coders::plan(jobs, job, way, &mut rng);
        let (wait, pace, rest) = (rng.range(0.0, 3.0), rng.range(3.6, 7.2), rng.range(6.0, 190.0));
        Self { id, seat: V3::default(), yaw: 0.0, way, job, sheet, acts, t: 0.0, wait, pace, key: None, struck: false, rest, trip: None, rng }
    }
    /// True at the moment a key reaches the bottom.
    fn step(&mut self, dt: f32, jobs: &[Job]) -> bool {
        if self.wait > 0.0 {
            self.wait -= dt;
            return false;
        }
        if self.key.is_none() {
            match self.acts.front().map(Act::key) {
                Some(Some(c)) => (self.key, self.t, self.struck) = (key_of(c).or(Some(SPACE)), 0.0, false),
                Some(None) => match self.acts.pop_front() {
                    Some(Act::Wait(s)) => self.wait = s,
                    Some(Act::Fresh(k)) => {
                        // Done; the next letter, or another piece of the same program.
                        let mine = jobs.get(k).map(|j| j.product);
                        let same: Vec<usize> = jobs.iter().enumerate().filter(|(_, j)| Some(j.product) == mine).map(|(i, _)| i).collect();
                        self.job = if self.way == Way::Clerk { k } else { same.get(self.rng.below(same.len().max(1))).copied().unwrap_or(k) };
                        (self.sheet, self.acts) = coders::plan(jobs, self.job, self.way, &mut self.rng);
                    }
                    Some(a) => self.sheet.play(a),
                    None => {}
                },
                None => {}
            }
            return false;
        }
        self.t += dt * self.pace * self.rng.range(0.85, 1.15);
        let hit = self.t > 0.45 && !self.struck;
        self.struck |= hit;
        if hit && let Some(a) = self.acts.pop_front() {
            self.sheet.play(a);
        }
        if self.t >= 1.0 {
            self.key = None;
        }
        hit
    }
    fn touch(&self) -> Touch {
        let at = |p: V2, up: f32| BOARD + v3(p.x, TOP + up, p.y);
        let mut t = Touch { on: 1.0, rest: [0, 1].map(|s| at(home(s), 0.004)), ..Touch::default() };
        if let Some(k) = self.key {
            (t.hand, t.finger) = finger(k);
            t.press = smooth(0.32, 0.45, self.t) * (1.0 - smooth(0.52, 0.66, self.t));
            t.go = smooth(0.0, 0.32, self.t) * (1.0 - smooth(0.62, 1.0, self.t));
            let p = if k == SPACE { place(k) + v2(PITCH * 0.6, -0.004) } else { place(k) };
            t.goal = at(p, lerp(0.005, -TRAVEL, t.press));
        }
        t
    }
    /// Gets up, walks, stands about and comes back; false once seated again.
    fn stroll(&mut self, p: &mut Person, frame: &Xf, dt: f32) -> bool {
        let Some(t) = &mut self.trip else { return false };
        let ease = 1.0 - (-7.0 * dt).exp();
        let turn = |p: &mut Person, yaw: f32| p.yaw = wrap_angle(p.yaw + wrap_angle(yaw - p.yaw) * ease);
        p.vel = V3::default();
        let there = t.next >= t.way.len();
        if t.home && t.next == 0 {
            // Down into the chair.
            turn(p, self.yaw);
            t.up -= dt * 1.3;
            p.pos = p.pos.lerp(self.seat, ease);
        } else if t.up < 1.0 {
            t.up = (t.up + dt * 1.3).min(1.0);
        } else if there && !t.home {
            turn(p, t.face);
            t.stay -= dt;
            if t.stay <= 0.0 {
                (t.home, t.next) = (true, t.way.len());
            }
        } else {
            let goal = if t.home { t.next.checked_sub(2).and_then(|i| t.way.get(i)).copied() } else { t.way.get(t.next).copied() };
            let goal = goal.map_or(self.seat, |g| frame.point(g.at(0.0)));
            let to = (goal - p.pos).xz();
            if to.len() < 0.12 {
                t.next = if t.home { t.next - 1 } else { t.next + 1 };
            } else {
                p.vel = (to.norm() * 1.15).at(0.0);
                p.pos += p.vel * dt;
                turn(p, yaw_of(p.vel));
            }
        }
        let up = smooth(0.0, 1.0, t.up);
        p.pos.y = self.seat.y - SEAT * up;
        p.anim.sit = 1.0 - up;
        p.anim.touch.on = 0.0;
        let stands = t.next >= t.way.len() && !t.home;
        let (cup, writes) = (stands && t.errand == Errand::Coffee, stands && matches!(t.errand, Errand::Board(k) if ((t.stay / 6.0) as usize + k).is_multiple_of(2)));
        p.anim.cup = approach(p.anim.cup, f32::from(cup), dt * 1.7);
        let sip = t.stay.rem_euclid(7.0);
        p.anim.sip = if cup { smooth(0.0, 0.75, sip) * (1.0 - smooth(1.45, 2.25, sip)) } else { 0.0 };
        p.anim.pull = approach(p.anim.pull, f32::from(writes), dt * 2.0);
        p.anim.reach = v3(0.12 + (t.stay * 2.3).sin() * 0.09, 1.42 + (t.stay * 5.1).sin() * 0.05, -0.47);
        p.anim.pitch = match t.errand {
            Errand::Over(_) if stands => -0.42,
            _ => -0.08,
        };
        if t.home && t.up <= 0.0 {
            (p.pos, p.yaw, p.anim.pitch) = (self.seat, self.yaw, GAZE);
            (self.trip, self.rest) = (None, self.rng.range(70.0, 260.0));
            return false;
        }
        true
    }
}
/// Eyes on the screen.
const GAZE: f32 = -0.16;

/// The way from a seat to a spot in the room, along the free strips between the desks.
fn route(seat: V2, spot: V2, over: bool, widest: f32) -> Vec<V2> {
    let aisle = seat.y + 0.85;
    let goal = if over { spot.y + 0.85 } else { spot.y };
    let mut way = vec![v2(seat.x + 0.62, seat.y), v2(seat.x + 0.62, aisle)];
    if (goal - aisle).abs() > 0.5 {
        let col = if seat.x > widest - 0.1 { seat.x - 1.25 } else { seat.x + 1.25 };
        way.extend([v2(col, aisle), v2(col, goal)]);
    }
    if over {
        way.extend([v2(spot.x + 0.66, goal), v2(spot.x + 0.66, spot.y + 0.3)]);
    } else {
        way.push(spot);
    }
    way
}

/// Boards, screens and everybody who works at one.
pub struct Office {
    /// The whole board, the board without each row, each row without one of its keys, and those keys alone.
    whole: Shared,
    but: Vec<Shared>,
    less: Vec<Shared>,
    keys: Vec<Shared>,
    glass: Vec<Shared>,
    crew: Vec<Typist>,
    jobs: Vec<Job>,
    /// Who the live screens belong to, and the seconds until they are drawn again.
    live: [u32; LIVE],
    wait: f32,
}
impl Office {
    pub fn new() -> Self {
        let caps: Vec<Mesh> = (0..KEYS).map(cap).collect();
        let case = frame();
        let some = |with: &dyn Fn(usize) -> bool, base: bool| {
            let mut m = Mesh::default();
            if base {
                m.append(&case, Xf::ID, None);
            }
            for (_, c) in caps.iter().enumerate().filter(|(k, _)| with(*k)) {
                m.append(c, Xf::ID, None);
            }
            Rc::new(m.upload())
        };
        let glass = (0..CELLS.at(0) * CELLS.at(1)).map(|k| {
            let (w, h) = (1.0 / CELLS.at(0) as f32, 1.0 / CELLS.at(1) as f32);
            let (u, v) = ((k % CELLS.at(0)) as f32 * w, (k / CELLS.at(0)) as f32 * h);
            // Half a pixel in, so a neighbour never shows at the edge.
            let (a, b) = (0.5 / PICTURE[0] as f32, 0.5 / PICTURE[1] as f32);
            let half = v2(0.262, 0.262 * coders::WIDE.y / coders::WIDE.x);
            let mut m = Mesh::default();
            let corners = [v3(-half.x, -half.y, 0.0), v3(half.x, -half.y, 0.0), v3(half.x, half.y, 0.0), v3(-half.x, half.y, 0.0)].map(|p| p + GLASS);
            m.quad(tex::FLAT, corners, [[u + a, v + h - b], [u + w - a, v + h - b], [u + w - a, v + b], [u + a, v + b]], [255; 4]);
            Rc::new(m.upload())
        });
        Self {
            whole: some(&|_| true, true),
            but: (0..LINES).map(|r| some(&|k| line_of(k) != r, true)).collect(),
            less: (0..KEYS).map(|out| some(&|k| k != out && line_of(k) == line_of(out), false)).collect(),
            keys: caps.iter().map(|m| Rc::new(m.upload())).collect(),
            glass: glass.collect(),
            crew: Vec::new(),
            jobs: coders::jobs(),
            live: [0; LIVE],
            wait: 0.0,
        }
    }
    pub fn empty(&mut self) {
        self.crew.clear();
    }
    /// How fast somebody up from the desk walks; nobody else has a trip.
    pub fn walks(&self, p: &Person) -> f32 {
        if self.crew.iter().any(|t| t.id == p.id && t.trip.is_some()) { p.vel.xz().len() } else { 0.0 }
    }
}
/// Half the width of a key.
fn girth(k: usize) -> f32 {
    let units = match k {
        SPACE => 2.9,
        ENTER => 0.88,
        BACK => 1.0,
        TAB => 0.75,
        _ => 0.5,
    };
    units * PITCH - 0.0012
}
/// A key cap with its letter, in its place on the board.
fn cap(k: usize) -> Mesh {
    let mut m = Mesh::default();
    let p = place(k);
    let col = if k <= SPACE { [206, 202, 190, 70] } else { [150, 148, 142, 70] };
    m.boxed(tex::FLAT, Xf::at(v3(p.x, TOP - 0.004, p.y)), v3(girth(k), 0.004, 0.0083), 1.0, col);
    let sign = ROWS.iter().flat_map(|r| r.chars()).nth(k).or_else(|| FIGURES[0].chars().nth(k.checked_sub(FIGURE)?));
    if let Some(c) = sign {
        m.append(&wear::script(&c.to_string(), 0.0075, [38, 40, 44, 40], |q| v3(p.x + q.x, TOP + 0.0002, p.y + 0.0032 - q.y)), Xf::ID, None);
    }
    m
}
/// The case with the plain keys round the letters.
fn frame() -> Mesh {
    let mut m = Mesh::default();
    soft(&mut m, tex::FLAT, Xf::at(v3(PITCH, 0.0055, 0.0)), v3(PITCH * 7.6, 0.0055, 0.056), 0.004, [58, 60, 64, 80]);
    // Lock, shifts and the keys beside the space bar.
    let plain = [(7.75, -1.0, 1.0), (-5.88, 0.0, 0.88), (-5.63, 1.0, 1.13), (7.4, 1.0, 1.4), (-5.9, 2.0, 0.85), (-4.1, 2.0, 0.9), (4.1, 2.0, 0.9), (6.0, 2.0, 0.9), (7.9, 2.0, 0.9)];
    for (x, row, wide) in plain {
        m.boxed(tex::FLAT, Xf::at(v3(x * PITCH, TOP - 0.004, row * PITCH)), v3(wide * PITCH - 0.0012, 0.004, 0.0083), 1.0, [150, 148, 142, 70]);
    }
    m
}

impl Game {
    /// Puts the hands of somebody just seated on the keys.
    pub fn seat_typist(&mut self, p: &mut Person, seed: u32) {
        let studio = self.room.as_ref().is_some_and(|r| r.building.usage == Use::Studio);
        let pick = hash(seed ^ 0x5c1e);
        let (way, job) = if studio {
            let product = pick as usize / 7 % 4;
            let step = self.work_on(product);
            ([Way::Hand, Way::Hints, Way::Tasks].at(pick as usize % 3), self.office.jobs.iter().position(|j| (j.product, j.step) == (product, step)).unwrap_or(0))
        } else {
            (Way::Clerk, pick as usize)
        };
        let mut t = Typist::new(p.id, seed, way, job, &self.office.jobs);
        if let Some(news) = studio.then(|| self.due_today(self.office.jobs.get(job)?.product)).flatten() {
            t.sheet.play(Act::Say(coders::Tone::Good, news));
        }
        (t.seat, t.yaw) = (p.pos, p.yaw);
        p.anim.touch = t.touch();
        p.anim.pitch = GAZE;
        self.office.crew.push(t);
    }
    pub fn run_office(&mut self, dt: f32) {
        let Some(r) = &self.room else { return self.office.empty() };
        let (me, frame) = (self.me.pos, r.frame);
        self.office.crew.retain(|t| self.people.iter().any(|p| p.id == t.id && p.alive()));
        // The first whose time has come gets up, if there is somewhere free to go.
        if let Some(k) = self.office.crew.iter().position(|t| t.trip.is_none() && t.rest <= 0.0 && t.key.is_none()) {
            let busy: Vec<Errand> = self.office.crew.iter().filter_map(|t| Some(t.trip.as_ref()?.errand)).collect();
            let away: Vec<u32> = self.office.crew.iter().filter(|t| t.trip.is_some()).map(|t| t.id).collect();
            let from = self.office.crew.get(k).map_or(V3::default(), |t| frame.inv_point(t.seat)).xz();
            let widest = r.desks.iter().map(|d| d.0.x).fold(f32::MIN, f32::max);
            let mut open: Vec<(Errand, Vec<V2>, f32)> = Vec::new();
            for (i, (at, yaw)) in r.spots.iter().enumerate() {
                let e = if i < 2 { Errand::Board(i) } else { Errand::Coffee };
                open.push((e, route(from, at.xz(), false, widest), *yaw));
            }
            for t in self.office.crew.iter().filter(|t| t.trip.is_none()) {
                let at = frame.inv_point(t.seat).xz();
                if (at - from).len() > 0.5 && (at - from).len() < 6.0 {
                    open.push((Errand::Over(t.id), route(from, at, true, widest), -0.55));
                }
            }
            open.retain(|o| !busy.contains(&o.0) && busy.len() < 4);
            if let Some(t) = self.office.crew.get_mut(k) {
                t.rest = 20.0;
                // Nobody leaves while a colleague looks over the shoulder.
                let watched = busy.contains(&Errand::Over(t.id)) || away.contains(&t.id);
                if !open.is_empty() && !watched {
                    let (errand, way, face) = open.swap_remove(t.rng.below(open.len()));
                    let face = wrap_angle(yaw_of(frame.dir(heading(face))));
                    t.trip = Some(Trip { way, next: 0, errand, face, stay: t.rng.range(14.0, 32.0), home: false, up: 0.0 });
                }
            }
        }
        for t in &mut self.office.crew {
            let Some(p) = self.people.iter_mut().find(|p| p.id == t.id) else { continue };
            t.rest -= dt;
            if t.trip.is_some() && t.stroll(p, &frame, dt) {
                continue;
            }
            let d = (p.pos - me).len();
            // Farther away nobody sees single fingers.
            if d > 9.0 || p.anim.fear > 0.1 {
                p.anim.touch.on = 1.0 - p.anim.fear.min(1.0);
                continue;
            }
            if t.step(dt, &self.office.jobs) && d < 6.0 {
                audio::play(Snd::Tick, p.pos + UP * BOARD.y + heading(p.yaw) * 0.42, if t.key == Some(SPACE) { 0.3 } else { 0.2 });
            }
            p.anim.touch = t.touch();
        }
    }
    /// What somebody at a desk answers when asked what they are doing.
    pub fn desk_line(&self, id: u32, pick: u32) -> Option<[String; 2]> {
        let t = self.office.crew.iter().find(|t| t.id == id)?;
        let jokes: &[[&str; 2]] = match t.way {
            Way::Clerk => return None,
            Way::Hand => &HAND,
            Way::Hints => &HINTS,
            Way::Tasks => &TASKS,
        };
        let job = self.office.jobs.get(t.job)?;
        let said = if pick.is_multiple_of(3) { jokes.at(pick as usize / 3 % jokes.len()) } else { job.tell };
        Some(said.map(String::from))
    }
    /// Draws the screens of the nearest four, a dozen times a second.
    pub fn paint_office(&mut self, u: &mut Ui, r: &mut Renderer, dt: f32) {
        self.office.wait -= dt;
        if self.office.wait > 0.0 || self.office.crew.is_empty() {
            return;
        }
        self.office.wait = 0.08;
        if r.office == 0 {
            r.office = ffi::target(PICTURE[0], PICTURE[1], 0);
        }
        let me = self.me.pos;
        let mut near: Vec<(f32, u32)> = self.office.crew.iter().map(|t| ((t.seat - me).len(), t.id)).filter(|n| n.0 < 9.0).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.truncate(LIVE);
        // Whoever keeps a screen keeps the same one.
        for l in &mut self.office.live {
            if !near.iter().any(|n| n.1 == *l) {
                *l = 0;
            }
        }
        for (_, id) in near {
            if !self.office.live.contains(&id)
                && let Some(l) = self.office.live.iter_mut().find(|l| **l == 0)
            {
                *l = id;
            }
        }
        u.begin(PICTURE, coders::WIDE.y * CELLS.at(1) as f32);
        let still = |code: bool| self.office.crew.iter().find(|t| (t.way != Way::Clerk) == code);
        for k in 0..CELLS.at(0) * CELLS.at(1) {
            let who = match k {
                0..LIVE => self.office.live.get(k).and_then(|id| self.office.crew.iter().find(|t| t.id == *id)),
                LIVE => still(true),
                _ => still(false),
            };
            if let Some(t) = who {
                u.origin = v2((k % CELLS.at(0)) as f32 * coders::WIDE.x, (k / CELLS.at(0)) as f32 * coders::WIDE.y);
                u.clip(Some([0.0, 0.0, coders::WIDE.x, coders::WIDE.y]));
                coders::paint(u, &t.sheet, k >= LIVE || self.age.fract() < 0.6 || t.key.is_some());
            }
        }
        u.clip(None);
        u.origin = V2::default();
        r.ui(r.office, PICTURE.map(|v| v as f32), &u.batch, u.atlas);
    }
    /// Stands beside the k-th person typing, `off` metres from the seat, looking at the hands or, from behind, at the screen.
    #[cfg(feature = "probe")]
    pub fn probe_typist(&mut self, k: usize, off: V2) {
        let list: Vec<String> = self.office.crew.iter().map(|t| format!("{:?}{}", t.way, t.trip.as_ref().map_or(String::new(), |t| format!(" {:?}", t.errand)))).collect();
        println!("  {} here: {}", list.len(), list.join(", "));
        let Some(t) = self.office.crew.get(k) else { return };
        let seat = Xf::yaw(t.yaw, t.seat);
        self.me.pos = seat.point(v3(off.x, -SEAT, off.y));
        let to = seat.point(if off.y > 0.2 { GLASS } else { BOARD }) - self.me.pos - UP * crate::game::EYES;
        self.me.look = v2(yaw_of(to), (to.y / to.xz().len()).atan());
    }
    /// Sends the k-th one off at once.
    #[cfg(feature = "probe")]
    pub fn probe_break(&mut self, k: usize) {
        if let Some(t) = self.office.crew.get_mut(k) {
            (t.rest, t.key) = (0.0, None);
        }
    }
    /// The boards on the desks, with the key that is down drawn on its own, the lit screens and the glasses in people's hands.
    pub fn draw_office(&self, s: &mut Scene) {
        let Some(r) = self.room.as_ref().filter(|r| r.building.usage != Use::School) else { return };
        for (p, yaw, _) in r.desks.iter().filter(|d| !d.2) {
            let seat = r.frame.then(Xf::yaw(*yaw, *p + UP * SEAT));
            let at = seat.then(Xf::at(BOARD));
            let mut add = |m: Option<&Shared>, xf: Xf, emissive: f32| {
                if let Some(m) = m {
                    s.objects.push(Object { mesh: m.clone(), xf, tint: [1.0; 4], shadow: false, emissive });
                }
            };
            let owner = self.office.crew.iter().find(|t| (t.seat - seat.t).len2() < 0.04);
            if let Some(t) = owner {
                let cell = self.office.live.iter().position(|id| *id == t.id).unwrap_or(LIVE + usize::from(t.way == Way::Clerk));
                add(self.office.glass.get(cell), seat, SHOWS);
            }
            let touch = owner.map(|t| t.touch()).filter(|t| t.press > 0.01);
            if let (Some(k), Some(t)) = (owner.and_then(|t| t.key), touch) {
                add(self.office.but.get(line_of(k)), at, 0.0);
                add(self.office.less.get(k), at, 0.0);
                add(self.office.keys.get(k), at.then(Xf::at(UP * (-TRAVEL * t.press))), 0.0);
            } else {
                add(Some(&self.office.whole), at, 0.0);
            }
        }
    }
}
const HAND: [[&str; 2]; 3] = [
    ["Her satırı kendim yazarım. Hata çıkarsa suçlayacak kimse kalmıyor.", "I write every line myself. It leaves nobody else to blame."],
    ["Yandaki masa kodunu Yakamoz'a yazdırıyor. Ben de çayı kendim demliyorum, herkesin bir huyu var.", "The next desk has Yakamoz write their code. I brew my own tea. We all have our ways."],
    ["Klavyem eskidi, ben eskimedim.", "The keyboard has worn out. I haven't."],
];
const HINTS: [[&str; 2]; 3] = [
    [
        "Yakamoz satırın sonunu getiriyor, ben de doğru mu diye bakıyorum. Bazen satır doğru, yeri yanlış oluyor.",
        "Yakamoz finishes the line and I check it. Sometimes the line is right and the place is wrong.",
    ],
    ["Öneriyi kabul etmek bir tuş. Geri almak bir öğleden sonra.", "Taking a suggestion is one key. Taking it back is an afternoon."],
    ["Elle yazanlar beni tembel sanıyor, görev verenler de eski kafalı. Ortada duruyorum.", "Those who type it all think I'm lazy, those who hand it over think I'm old-fashioned. I'm in the middle."],
];
const TASKS: [[&str; 2]; 3] = [
    ["Ne istediğimi yazıyorum, gelen değişikliği satır satır okuyorum. Yazmaktan çok okuyorum artık.", "I write what I want and read the change line by line. These days I read more than I write."],
    ["Yakamoz kendinden çok emin yazıyor. Yanlışken de öyle.", "Yakamoz writes with great confidence. Also when it's wrong."],
    ["Son sözü ben söylüyorum. Sınama kırmızı yanınca o da bana soruyor.", "I have the last word. When the test goes red, it asks me anyway."],
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::people::{self, Anim};

    #[test]
    fn everything_on_the_screens_can_be_typed_and_hands_keep_to_their_side() {
        let jobs = coders::jobs();
        let mut rng = Rng::new(9);
        for (way, n) in [(Way::Clerk, 8), (Way::Hand, 12), (Way::Hints, 12), (Way::Tasks, 12)] {
            for c in (0..n).flat_map(|k| coders::plan(&jobs, k, way, &mut rng).1).filter_map(|a| a.key()) {
                assert!(key_of(c).is_some(), "{c}");
            }
        }
        assert_eq!([12, 15, 18, 21].map(finger), [(0, 3), (0, 0), (1, 0), (1, 3)]);
        assert_eq!(['(', '7', 'q', ':'].map(key_of), [Some(FIGURE + 8), Some(FIGURE + 7), Some(10), key_of('.')]);
    }
    #[test]
    fn the_right_finger_lands_on_the_right_key() {
        let jobs = coders::jobs();
        for b in people::load_plain().iter().filter(|b| b.hip().y > 0.75) {
            let tips = |key: Option<usize>, t: f32| {
                let t = Typist { key, wait: 0.0, t, ..Typist::new(1, 3, Way::Hand, 0, &jobs) }.touch();
                (b.tips(&b.pose(&Anim { sit: 1.0, lounge: 0.3, touch: t, ..Anim::new(4) }).bones), t)
            };
            // At rest every finger is over its own key of the home row.
            for (side, hand) in tips(None, 0.0).0.iter().enumerate() {
                for (i, tip) in hand.iter().take(4).enumerate() {
                    let gap = tip.xz() - BOARD.xz() - place([15 - i.min(3), 18 + i].at(side));
                    assert!(gap.len() < 0.002, "hand {side} finger {i}: {gap:?}");
                }
            }
            for k in 0..KEYS {
                let ((side, f), (tips, touch)) = (finger(k), tips(Some(k), 0.48));
                let gap = tips.at(side).at(f) - touch.goal;
                assert!(gap.len() < 0.004, "key {k}: {gap:?}");
                assert!(tips.iter().flatten().all(|t| t.y > BOARD.y + TOP - 0.006), "a finger goes through the board at key {k}");
            }
        }
    }
    #[test]
    fn nobody_walks_through_a_desk() {
        let desks: Vec<V2> = (0..9).map(|i| v2((i % 3) as f32 * 2.5, (i / 3) as f32 * 2.4)).collect();
        let seat = |d: V2| d + v2(0.0, 0.62);
        for a in &desks {
            let spots = [v2(-0.65, 1.47), v2(-0.65, 3.87)].map(|p| (p, false));
            for (to, over) in desks.iter().filter(|b| (**b - *a).len() > 0.1).map(|b| (seat(*b), true)).chain(spots) {
                let mut at = seat(*a);
                for p in route(seat(*a), to, over, 5.0) {
                    for q in (0..=20).map(|i| at.lerp(p, i as f32 / 20.0)) {
                        assert!(desks.iter().all(|d| (q.x - d.x).abs() > 0.7 || (q.y - d.y).abs() > 0.36), "{a:?} to {to:?}: {q:?}");
                    }
                    at = p;
                }
            }
        }
    }
}
