//! Pusula, the laptop's browser: upright tabs, spaces, side by side pages and a peek at links.
use crate::apps::Field;
use crate::audio::{self, Snd};
use crate::desk::{App, Desk, H, HEAD, Pen, Site, Tap, W, WHITE, badge, within};
use crate::frost::{Look, ROOM};
use crate::game::Game;
use crate::math::*;
use crate::suite::{SITES, entry};
use crate::ui::{Col, Font, Ui, fade, icon, tr, upper};

const SIDE: f32 = 206.0;
pub const SPACES: usize = 3;
const NAMES: [([&str; 2], char); SPACES] = [(["Ev", "Home"], icon::HOME), (["Çarşı", "Market"], icon::CART), (["İş", "Work"], icon::NOTE)];
/// Sites always at hand above the tabs of every space.
const ESSENTIALS: [Site; 4] = [Site::Post, Site::Bank, Site::Sky, Site::Guide];
/// Marks a tab that belongs to no space.
const EVERYWHERE: usize = usize::MAX;
pub const TINTS: [[Col; 2]; 8] = [
    [[70, 156, 178, 255], [168, 142, 206, 255]],
    [[226, 128, 104, 255], [240, 196, 116, 255]],
    [[86, 148, 104, 255], [196, 202, 118, 255]],
    [[96, 108, 206, 255], [204, 126, 192, 255]],
    [[196, 84, 116, 255], [236, 160, 160, 255]],
    [[70, 134, 210, 255], [140, 214, 208, 255]],
    [[156, 122, 92, 255], [214, 190, 148, 255]],
    [[92, 100, 114, 255], [150, 156, 166, 255]],
];

pub struct Tab {
    id: u32,
    pub site: Site,
    past: Vec<Site>,
    future: Vec<Site>,
    /// Megabytes of the page still to come, out of how many.
    pub fetch: [f32; 2],
    space: usize,
    scroll: f32,
    aim: f32,
    limit: f32,
}
impl Tab {
    fn go(&mut self, s: Site) {
        if self.site != s {
            self.past.push(self.site);
            self.future.clear();
            self.site = s;
        }
        self.reload();
    }
    fn reload(&mut self) {
        self.fetch = [entry(self.site).map_or(0.6, |s| s.5); 2];
        (self.scroll, self.aim) = (0.0, 0.0);
    }
    /// Steps through the pages seen in this tab.
    fn step(&mut self, back: bool) {
        let (from, to) = if back { (&mut self.past, &mut self.future) } else { (&mut self.future, &mut self.past) };
        if let Some(s) = from.pop() {
            to.push(self.site);
            self.site = s;
            self.reload();
        }
    }
    fn title(&self) -> &'static str {
        match self.site {
            Site::Start => tr("Yeni sekme", "New tab"),
            s => entry(s).map_or(tr("Sayfa bulunamadı", "Page not found"), |e| tr(e.2[0], e.2[1])),
        }
    }
}

/// The address box floating over the page.
struct Ask {
    text: Field,
    /// Whether the answer opens in a tab of its own.
    fresh: bool,
    pick: usize,
}
#[derive(Default)]
pub struct Web {
    pub tabs: Vec<Tab>,
    next: u32,
    pub live: u32,
    space: usize,
    /// The tab last used in each space.
    last: [u32; SPACES],
    /// Two tabs shown side by side.
    pair: Option<[u32; 2]>,
    ask: Option<Ask>,
    /// A page opened over the others, and for how long.
    peek: Option<(Tab, f32)>,
    palette: bool,
    /// How far the sidebar is out, 0..1.
    side: f32,
    /// Where each page is drawn.
    panes: Vec<([f32; 4], u32)>,
}
impl Web {
    fn tab(&mut self, id: u32) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }
    fn make(&mut self, s: Site, space: usize) -> Tab {
        self.next += 1;
        let mut t = Tab { id: self.next, site: s, past: Vec::new(), future: Vec::new(), fetch: [0.0; 2], space, scroll: 0.0, aim: 0.0, limit: 0.0 };
        if s != Site::Start {
            t.reload();
        }
        t
    }
    fn open(&mut self, s: Site, space: usize) {
        let t = self.make(s, space);
        self.live = t.id;
        // A new tab goes above the older ones.
        self.tabs.insert(0, t);
        self.settle();
    }
    /// Keeps a live tab in every situation and remembers it for its space.
    fn settle(&mut self) {
        let (live, space) = (self.live, self.space);
        if !self.tabs.iter().any(|t| t.id == live) {
            let kept = self.last.at(space);
            let next = self.tabs.iter().filter(|t| t.space == space).max_by_key(|t| t.id == kept).map(|t| t.id);
            match next {
                Some(id) => self.live = id,
                None => return self.open(Site::Start, space),
            }
        }
        let live = self.live;
        if let Some(s) = self.tab(live).map(|t| t.space).filter(|s| *s < SPACES) {
            self.space = s;
            put(&mut self.last, s, live);
        }
        self.pair.take_if(|p| !p.iter().all(|id| self.tabs.iter().any(|t| t.id == *id)));
    }
    pub fn visit(&mut self, s: Site) {
        self.settle();
        let live = self.live;
        if let Some(t) = self.tab(live) {
            t.go(s);
        }
        self.ask = None;
    }
    fn close(&mut self, id: u32) {
        let at = self.tabs.iter().position(|t| t.id == id);
        self.tabs.retain(|t| t.id != id);
        if self.live == id {
            // The neighbour in the pair, or the next tab down, takes over.
            let mate = self.pair.and_then(|p| p.into_iter().find(|x| *x != id));
            let space = self.space;
            let near = at.and_then(|i| self.tabs.iter().skip(i).chain(self.tabs.iter().take(i).rev()).find(|t| t.space == space)).map(|t| t.id);
            self.live = mate.or(near).unwrap_or(0);
        }
        self.settle();
    }
    /// Sites the open pages show, for the shops' photographer.
    pub fn shows(&self, s: Site) -> bool {
        self.peek.as_ref().is_some_and(|p| p.0.site == s) || self.tabs.iter().any(|t| t.site == s && self.shown().contains(&t.id))
    }
    fn shown(&self) -> Vec<u32> {
        self.pair.filter(|p| p.contains(&self.live)).map_or(vec![self.live], |p| p.to_vec())
    }
    pub fn typing(&mut self) -> Option<&mut Field> {
        self.ask.as_mut().map(|a| &mut a.text)
    }
    /// The address box is open.
    pub fn asking(&self) -> bool {
        self.ask.is_some()
    }
    /// Closes whatever floats over the pages; false if nothing did.
    pub fn back_out(&mut self) -> bool {
        self.ask.take().is_some() || self.peek.take().is_some() || std::mem::take(&mut self.palette)
    }
    pub fn wheel(&mut self, p: V2, step: f32) {
        let t = match &mut self.peek {
            Some((t, _)) => Some(t),
            None => {
                let id = self.panes.iter().find(|x| within(p, x.0)).map(|x| x.1);
                id.and_then(|id| self.tabs.iter_mut().find(|t| t.id == id))
            }
        };
        if let Some(t) = t {
            t.aim = (t.aim - step * 84.0).clamp(0.0, t.limit.max(0.0));
        }
    }
    /// A press anywhere: the page under it becomes the live one, and loose boxes close.
    pub fn press(&mut self, p: V2, under: Option<Tap>) {
        if self.peek.is_none()
            && let Some(x) = self.panes.iter().find(|x| within(p, x.0) && !matches!(under, Some(Tap::Jump(_) | Tap::Show(_) | Tap::Solid)))
        {
            self.live = x.1;
        }
        if !matches!(under, Some(Tap::Address | Tap::NewTab | Tap::Jump(_) | Tap::Solid)) {
            self.ask = None;
        }
        if !matches!(under, Some(Tap::Palette | Tap::Tint(_) | Tap::Solid)) {
            self.palette = false;
        }
    }
    /// Back to the top of the page.
    pub fn rewind(&mut self) {
        let live = self.live;
        if let Some(t) = self.tabs.iter_mut().find(|t| t.id == live) {
            (t.scroll, t.aim) = (0.0, 0.0);
        }
    }
    pub fn look_at(&mut self, s: Site) {
        let mut t = self.make(s, self.space);
        t.reload();
        (self.ask, self.palette) = (None, false);
        self.peek = Some((t, 0.0));
        audio::ui(Snd::Tick);
    }
    pub fn step(&mut self, g: &mut Game, dt: f32) {
        self.settle();
        let peek = self.peek.as_mut().map(|(t, age)| {
            *age += dt;
            t
        });
        // Pages on their way share the line.
        let mut all: Vec<&mut Tab> = self.tabs.iter_mut().chain(peek).collect();
        let n = all.iter().filter(|t| t.fetch.at(0) > 0.0).count().max(1) as f32;
        for t in &mut all {
            t.aim = t.aim.clamp(0.0, t.limit.max(0.0));
            t.scroll = damp(t.scroll, t.aim, 18.0, dt);
            let left = t.fetch.at(0);
            if left > 0.0 {
                // What answers without a paid line still comes at a crawl, the modem's pages at once.
                let rate = match t.site {
                    s if !g.reaches(s) => 0.0,
                    Site::Modem => 40.0,
                    Site::Fiber => g.speed().max(16.0),
                    _ => g.speed(),
                } * (1.0 + 0.3 * g.runs(crate::rollout::LAPTOP));
                let got = (rate / 8.0 * dt / n).min(left);
                put(&mut t.fetch, 0, left - got);
                g.transfer(got);
            }
        }
    }
    pub fn slide(&mut self, out: bool, dt: f32) {
        self.side = approach(self.side, f32::from(out), dt * 6.0);
    }
    /// Sites and names matching what was typed.
    fn found(&self) -> Vec<Site> {
        let q = self.ask.as_ref().map_or(String::new(), |a| upper(a.text.text.trim()));
        let hit = |s: &&crate::suite::Entry| q.is_empty() || [s.1, s.2[0], s.2[1]].iter().any(|n| upper(n).contains(&q));
        SITES.iter().filter(hit).map(|s| s.0).take(6).collect()
    }
    pub fn choose(&mut self, up: bool) {
        let n = self.found().len();
        if let Some(a) = &mut self.ask {
            a.pick = if up { a.pick.saturating_sub(1) } else { (a.pick + 1).min(n.saturating_sub(1)) };
        }
    }
    /// Goes where the address box says.
    pub fn answer(&mut self) {
        let found = self.found();
        let Some(a) = &self.ask else { return };
        if a.text.text.trim().is_empty() && a.pick == 0 && !a.fresh {
            self.ask = None;
            return;
        }
        let s = found.get(a.pick.min(found.len().saturating_sub(1))).copied().unwrap_or(Site::Lost);
        self.jump(s);
    }
    fn jump(&mut self, s: Site) {
        let fresh = self.ask.take().is_some_and(|a| a.fresh);
        let space = self.space;
        if fresh { self.open(s, space) } else { self.visit(s) }
    }
    pub fn act(&mut self, g: &mut Game, t: Tap) {
        let (live, space) = (self.live, self.space);
        match t {
            Tap::Go(s) if self.peek.is_some() => {
                if let Some((t, _)) = &mut self.peek {
                    t.go(s);
                }
            }
            Tap::Go(s) => self.visit(s),
            Tap::Back | Tap::Ahead => {
                if let Some(x) = self.tab(live) {
                    x.step(t == Tap::Back);
                }
            }
            Tap::Reload => {
                if let Some(t) = self.tab(live) {
                    t.reload();
                }
            }
            Tap::Address => self.ask = Some(Ask { text: Field::default(), fresh: false, pick: 0 }),
            Tap::NewTab => self.ask = Some(Ask { text: Field::default(), fresh: true, pick: 0 }),
            Tap::Jump(s) => self.jump(s),
            Tap::Show(id) => {
                self.live = id;
                self.settle();
            }
            Tap::Shoo(id) => self.close(id),
            Tap::Essential(k) => {
                let site = ESSENTIALS.at(k);
                let old = self.tabs.iter().filter(|t| t.space == EVERYWHERE).find(|t| t.site == site || t.past.first() == Some(&site)).map(|t| t.id);
                match old {
                    Some(id) => self.live = id,
                    None => self.open(site, EVERYWHERE),
                }
            }
            Tap::Clear => {
                let keep = self.shown();
                self.tabs.retain(|t| t.space != space || keep.contains(&t.id));
                self.settle();
            }
            Tap::Space(k) => {
                self.space = k % SPACES;
                self.live = self.last.at(self.space);
                if !self.tabs.iter().any(|t| t.id == self.live && t.space == k) {
                    self.live = 0;
                }
                self.settle();
            }
            Tap::Split => {
                if self.pair.take_if(|p| p.contains(&live)).is_none() {
                    let mate = self.tabs.iter().find(|t| t.id != live && t.space == space).map(|t| t.id);
                    let mate = mate.unwrap_or_else(|| {
                        let t = self.make(Site::Start, space);
                        let id = t.id;
                        self.tabs.push(t);
                        id
                    });
                    self.pair = Some([live, mate]);
                }
            }
            Tap::Palette => self.palette = !self.palette,
            Tap::Tint(k) => put(&mut g.rig.tints, space, k),
            Tap::Compact => g.rig.compact = !g.rig.compact,
            Tap::Unpeek => self.peek = None,
            Tap::Expand(beside) => {
                if let Some((mut t, _)) = self.peek.take() {
                    t.space = space;
                    let id = t.id;
                    self.tabs.insert(0, t);
                    if beside {
                        self.pair = Some([live, id]);
                    } else {
                        self.live = id;
                    }
                    self.settle();
                }
            }
            _ => {}
        }
    }
    /// Keys held with Ctrl.
    pub fn chord(&mut self, g: &mut Game, k: i32) {
        match k {
            0x54 => self.act(g, Tap::NewTab),
            0x57 if self.peek.take().is_none() => self.close(self.live),
            0x4C => self.act(g, Tap::Address),
            0x53 => self.act(g, Tap::Compact),
            0x52 => self.act(g, Tap::Reload),
            0x09 => {
                let space = self.space;
                let own: Vec<u32> = self.tabs.iter().filter(|t| t.space == space).map(|t| t.id).collect();
                let at = own.iter().position(|id| *id == self.live).map_or(0, |i| i + 1);
                if let Some(id) = own.get(at % own.len().max(1)) {
                    self.act(g, Tap::Show(*id));
                }
            }
            0x31..=0x33 => self.act(g, Tap::Space((k - 0x31) as usize)),
            _ => {}
        }
    }
}

/// Colour of a space at a point of its window.
struct Tint {
    r: [f32; 4],
    cols: [Col; 2],
    look: Look,
}
impl Tint {
    fn new(g: &Game, space: usize, r: [f32; 4], look: Look) -> Self {
        let k = if look.dark { 0.46 } else { 1.0 };
        let cols = TINTS.at(g.rig.tints.at(space) % TINTS.len()).map(|c| {
            let [r, g, b] = [0, 1, 2].map(|i| (f32::from(c.at(i)) * k) as u8);
            [r, g, b, if look.dark { 132 } else { 118 }]
        });
        Self { r, cols, look }
    }
    fn at(&self, p: V2) -> Col {
        let [x, y, w, h] = self.r;
        let t = ((p.x - x) / w * 0.55 + (p.y - y) / h * 0.45).clamp(0.0, 1.0);
        let [a, b] = self.cols;
        [0, 1, 2, 3].map(|i| lerp(f32::from(a.at(i)), f32::from(b.at(i)), t) as u8)
    }
    /// The window's own ground: glass, a veil and the space's two colours.
    fn paint(&self, u: &mut Ui, shapes: &[[V2; 4]]) {
        let l = &self.look;
        if l.mica > 0 {
            u.glass(shapes, l.mica);
        }
        let veil = l.veil(l.mica, l.page, if l.dark { 150 } else { 132 });
        for q in shapes {
            u.shape(*q, veil);
        }
        for q in shapes {
            u.blend(*q, q.map(|p| self.at(p)));
        }
    }
}

impl Desk {
    pub fn browser_ground(&self, u: &mut Ui, g: &Game, r: [f32; 4], edge: f32, look: Look) {
        Tint::new(g, self.web.space, r, look).paint(u, &Ui::strips(r, edge));
    }
    pub fn web(&mut self, p: &mut Pen, r: [f32; 4], g: &Game) {
        let mut web = std::mem::take(&mut self.web);
        self.browser(p, r, g, &mut web);
        self.web = web;
        // Pages scroll by themselves, not with the window.
        p.view(r);
        p.y = r[1];
    }
    fn browser(&self, p: &mut Pen, r: [f32; 4], g: &Game, web: &mut Web) {
        let [x, y, w, h] = r;
        let whole = [x - 1.0, y - HEAD, w + 2.0, h + HEAD + 4.0];
        let look = p.look;
        let ground = Tint::new(g, web.space, whole, look);
        let side = if g.rig.compact { 0.0 } else { SIDE };
        self.tools(p, r, g, web);
        let area = [x + side + 7.0, y + 1.0, w - side - 14.0, h - 4.0];
        web.panes.clear();
        let shown = web.shown();
        let each = (area[2] - (shown.len() as f32 - 1.0) * 7.0) / shown.len() as f32;
        for (i, id) in shown.iter().enumerate() {
            let c = [area[0] + i as f32 * (each + 7.0), area[1], each, area[3]];
            let live = shown.len() > 1 && *id == web.live;
            if let Some(t) = web.tabs.iter_mut().find(|t| t.id == *id) {
                self.sheet(p, c, g, t, Some(&ground), live);
            }
            web.panes.push((c, *id));
        }
        p.view(whole);
        // In the compact look the sidebar slides over the page.
        let slid = smooth(0.0, 1.0, web.side);
        if !g.rig.compact {
            self.sidebar(p, [x, y, SIDE, h], g, web);
        } else if slid > 0.0 {
            let s = [x + 6.0 - (SIDE + 14.0) * (1.0 - slid), y + 6.0, SIDE + 4.0, h - 14.0];
            p.panel(s);
            ground.paint(p.u, &Ui::strips(s, 9.0));
            self.sidebar(p, [s[0], s[1] + 4.0, s[2], s[3] - 4.0], g, web);
        }
        if web.palette {
            Self::palette(p, [x + 10.0, y + h - 172.0], g, web.space);
        }
        if let Some((t, age)) = &mut web.peek {
            let k = 1.0 - (1.0 - (*age * 5.0).min(1.0)).powi(3);
            p.view(whole);
            p.tap([x, y, w, h], Tap::Unpeek);
            for s in Ui::strips([x, y, w, h], 8.0) {
                p.u.shape(s, [8, 10, 14, (120.0 * k) as u8]);
            }
            let (cw, ch) = ((w * 0.72).min(720.0), h - 44.0);
            let c = [x + (w - cw) * 0.5, y + 20.0 + (1.0 - k) * 34.0, cw, ch];
            p.panel(c);
            self.sheet(p, c, g, t, None, false);
            p.view(whole);
            for (i, (s, tap)) in [(icon::CROSS, Tap::Unpeek), (icon::WIDE, Tap::Expand(false)), (icon::PAIR, Tap::Expand(true))].into_iter().enumerate() {
                let b = [c[0] + cw + 10.0, c[1] + 4.0 + i as f32 * 42.0, 34.0, 34.0];
                let over = p.tap(b, tap);
                p.u.round(b, 17.0, if over { look.tone } else { look.card });
                p.u.icon(v2(b[0] + 17.0, b[1] + 17.0), s, 0.5, if over { WHITE } else { look.ink });
            }
        }
        if web.ask.is_some() {
            self.asking(p, r, web);
        }
    }

    /// One page on its rounded sheet.
    fn sheet(&self, p: &mut Pen, c: [f32; 4], g: &Game, t: &mut Tab, ground: Option<&Tint>, live: bool) {
        let [x, y, w, h] = c;
        let Look { ink, tone, page, dark, .. } = p.look;
        p.view(ROOM);
        for k in 0..3 {
            let s = k as f32 * 2.0;
            p.u.round([x - s, y - s + 1.5, w + s * 2.0, h + s * 2.0], 9.0 + s, [0, 0, 0, 16]);
        }
        p.u.round([x - 1.0, y - 1.0, w + 2.0, h + 2.0], 10.0, if live { tone } else { fade(ink, if dark { 0.16 } else { 0.1 }) });
        p.u.round(c, 9.0, page);
        p.view([x, y, w, h.min(H - crate::desk::BAR - y)]);
        p.area = c;
        p.y = y - t.scroll;
        let [left, all] = t.fetch;
        if left > 0.0 {
            if !g.reaches(t.site) {
                Self::offline(p, g, x + w * 0.5);
            } else {
                p.u.rect(x, y, w * (0.06 + 0.94 * (1.0 - left / all.max(0.01))), 3.0, tone);
            }
            t.limit = 0.0;
        } else {
            self.page(p, c, g, t.site);
            t.limit = (p.y + t.scroll + 14.0 - y - h).max(0.0);
            if t.limit > 1.0 {
                let tall = h * h / (h + t.limit);
                p.u.round([x + w - 7.0, y + (h - tall) * (t.scroll / t.limit).min(1.0), 4.0, tall], 2.0, fade(ink, 0.3));
            }
        }
        // Banners reach the edge of the sheet, so its corners are painted back.
        if let Some(g) = ground {
            g.paint(p.u, &Ui::nooks(c, 8.5));
        }
    }

    /// Buttons in the window's head.
    fn tools(&self, p: &mut Pen, [x, y, w, _]: [f32; 4], g: &Game, web: &Web) {
        p.view([x, y - HEAD, w - 140.0, HEAD]);
        let ink = p.look.ink;
        let t = web.tabs.iter().find(|t| t.id == web.live);
        let (past, future) = t.map_or((false, false), |t| (!t.past.is_empty(), !t.future.is_empty()));
        for (k, (s, tap, on)) in [(icon::PANEL, Tap::Compact, true), (icon::BACK, Tap::Back, past), (icon::NEXT, Tap::Ahead, future), (icon::AGAIN, Tap::Reload, true)].into_iter().enumerate() {
            let b = [x + 8.0 + k as f32 * 34.0, y - HEAD + 3.0, 32.0, 28.0];
            if on && p.tap(b, tap) {
                p.u.round(b, 6.0, fade(ink, 0.1));
            }
            p.u.icon(v2(b[0] + 16.0, b[1] + 14.0), s, 0.52, if on { ink } else { fade(ink, 0.3) });
        }
        if g.rig.compact
            && let Some(t) = t
        {
            let s = entry(t.site).map_or_else(|| t.title().to_string(), |e| format!("{}   {}", t.title(), e.1));
            p.u.mid(Font::Small, x + w * 0.5, y - HEAD + 8.0, &s, fade(ink, 0.75));
        }
    }

    fn sidebar(&self, p: &mut Pen, [x, y, w, h]: [f32; 4], g: &Game, web: &Web) {
        let Look { ink, dark, tone, .. } = p.look;
        let soft = fade(if dark { WHITE } else { ink }, 0.08);
        let lit: Col = if dark { [255, 255, 255, 44] } else { [255, 255, 255, 190] };
        p.view([x, y, w, h.min(H - crate::desk::BAR - y)]);
        let (l, room) = (x + 8.0, w - 14.0);
        let live = web.tabs.iter().find(|t| t.id == web.live);
        let b = [l, y + 2.0, room, 32.0];
        let over = p.tap(b, Tap::Address);
        p.u.round(b, 8.0, if over { fade(ink, 0.13) } else { soft });
        let url = live.and_then(|t| entry(t.site)).map(|e| e.1);
        p.u.icon(v2(l + 16.0, y + 18.0), if url.is_some() { icon::LOCK } else { icon::SEARCH }, 0.44, fade(ink, 0.7));
        let s = p.cut(Font::Small, url.unwrap_or(tr("Ara ya da adres yaz", "Search or type an address")), room - 40.0);
        p.u.text(Font::Small, l + 30.0, y + 9.0, &s, if url.is_some() { ink } else { fade(ink, 0.6) });
        let cell = (room - 18.0) / 4.0;
        for (k, s) in ESSENTIALS.into_iter().enumerate() {
            let Some(e) = entry(s) else { continue };
            let b = [l + k as f32 * (cell + 6.0), y + 42.0, cell, 38.0];
            let over = p.tap(b, Tap::Essential(k));
            let on = live.is_some_and(|t| t.space == EVERYWHERE && t.site == s);
            p.u.round(
                b,
                8.0,
                if on {
                    lit
                } else if over {
                    fade(ink, 0.13)
                } else {
                    soft
                },
            );
            badge(p.u, v2(b[0] + cell * 0.5, b[1] + 19.0), 21.0, e.3, e.4);
        }
        let ([a, b], sign) = NAMES.at(web.space);
        p.u.icon(v2(l + 13.0, y + 102.0), sign, 0.48, fade(ink, 0.8));
        p.u.text(Font::Label, l + 27.0, y + 91.0, tr(a, b), ink);
        let shown = web.shown();
        let own: Vec<&Tab> = web.tabs.iter().filter(|t| t.space == web.space).collect();
        if own.iter().any(|t| !shown.contains(&t.id)) {
            let s = tr("Temizle", "Clear");
            let e = p.u.measure(Font::Small, s);
            let over = p.tap([l + room - e - 12.0, y + 90.0, e + 12.0, 24.0], Tap::Clear);
            p.u.text(Font::Small, l + room - e - 6.0, y + 93.0, s, fade(ink, if over { 1.0 } else { 0.55 }));
        }
        p.u.rect(l + 2.0, y + 118.0, room - 4.0, 1.0, fade(ink, 0.14));
        let mut at = y + 125.0;
        let b = [l, at, room, 32.0];
        if p.tap(b, Tap::NewTab) {
            p.u.round(b, 8.0, soft);
        }
        p.u.icon(v2(l + 16.0, at + 16.0), icon::PLUS, 0.46, fade(ink, 0.7));
        p.u.text(Font::Small, l + 34.0, at + 7.0, tr("Yeni sekme", "New tab"), fade(ink, 0.7));
        at += 36.0;
        let floor = y + h - 44.0;
        for t in own {
            if at + 34.0 > floor {
                break;
            }
            let b = [l, at, room, 34.0];
            let over = p.tap(b, Tap::Show(t.id));
            let on = shown.contains(&t.id);
            if on {
                p.u.round([b[0], b[1] + 1.0, b[2], b[3]], 8.0, [0, 0, 0, 18]);
                p.u.round(b, 8.0, lit);
            } else if over {
                p.u.round(b, 8.0, soft);
            }
            if shown.len() > 1 && t.id == web.live {
                p.u.round([l + 2.0, at + 9.0, 3.0, 16.0], 1.5, tone);
            }
            let (sign, col) = entry(t.site).map_or((icon::GLOBE, [22, 128, 172, 255]), |e| (e.3, e.4));
            badge(p.u, v2(l + 18.0, at + 17.0), 18.0, sign, col);
            let s = p.cut(Font::Small, t.title(), room - if over || on { 66.0 } else { 44.0 });
            p.u.text(Font::Small, l + 34.0, at + 8.0, &s, ink);
            if over || on {
                let c = [l + room - 28.0, at + 5.0, 24.0, 24.0];
                if p.tap(c, Tap::Shoo(t.id)) {
                    p.u.round(c, 6.0, fade(ink, 0.13));
                }
                p.u.icon(v2(c[0] + 12.0, c[1] + 12.0), icon::CROSS, 0.36, fade(ink, 0.75));
            }
            at += 37.0;
        }
        let y = y + h - 38.0;
        for (at, s, t, on) in [(l, icon::COLOUR, Tap::Palette, web.palette), (l + room - 30.0, icon::PAIR, Tap::Split, shown.len() > 1)] {
            let b = [at, y, 30.0, 30.0];
            if p.tap(b, t) || on {
                p.u.round(b, 8.0, soft);
            }
            p.u.icon(v2(at + 15.0, y + 15.0), s, 0.54, if on { tone } else { fade(ink, 0.8) });
        }
        for (k, (_, s)) in NAMES.into_iter().enumerate() {
            let c = v2(l + room * 0.5 + (k as f32 - 1.0) * 32.0, y + 15.0);
            let b = [c.x - 15.0, y, 30.0, 30.0];
            let (over, on) = (p.tap(b, Tap::Space(k)), web.space == k);
            if over || on {
                p.u.round(b, 8.0, soft);
            }
            let [a, _] = TINTS.at(g.rig.tints.at(k) % TINTS.len());
            p.u.icon(c, s, 0.5, if on { ink } else { fade(ink, 0.45) });
            if on {
                p.u.round([c.x - 6.0, y + 27.0, 12.0, 2.5], 1.2, a);
            }
        }
    }

    fn palette(p: &mut Pen, [x, y]: [f32; 2], g: &Game, space: usize) {
        p.view(ROOM);
        let r = [x, y, 214.0, 128.0];
        p.panel(r);
        let ink = p.look.ink;
        let ([a, b], _) = NAMES.at(space);
        p.u.text(Font::Small, x + 16.0, y + 10.0, &format!("{}: {}", tr("Alanın renkleri", "Colours of the space"), tr(a, b)), ink);
        for (k, [a, b]) in TINTS.into_iter().enumerate() {
            let c = v2(x + 34.0 + (k % 4) as f32 * 48.0, y + 54.0 + (k / 4) as f32 * 42.0);
            p.tap([c.x - 21.0, c.y - 20.0, 42.0, 40.0], Tap::Tint(k));
            if g.rig.tints.at(space) % TINTS.len() == k {
                p.u.round([c.x - 18.0, c.y - 18.0, 36.0, 36.0], 18.0, ink);
            }
            p.u.round([c.x - 16.0, c.y - 16.0, 32.0, 32.0], 16.0, a);
            for q in Ui::strips([c.x - 15.0, c.y - 15.0, 30.0, 30.0], 15.0) {
                p.u.blend(q, q.map(|v| if v.x > c.x { b } else { a }));
            }
        }
    }

    /// The address box with what it would open.
    fn asking(&self, p: &mut Pen, [x, y, w, h]: [f32; 4], web: &Web) {
        let Some(a) = &web.ask else { return };
        let found = web.found();
        p.view(ROOM);
        let (bw, bh) = ((w - 60.0).min(540.0), 66.0 + found.len().max(1) as f32 * 42.0);
        let b = [x + (w - bw) * 0.5, y + (h * 0.4 - bh * 0.5).max(10.0), bw, bh];
        p.panel(b);
        let Look { ink, dim, tone, dark, .. } = p.look;
        p.u.icon(v2(b[0] + 28.0, b[1] + 28.0), icon::SEARCH, 0.62, dim);
        let hint = if a.fresh { tr("Yeni sekmede ne açılsın?", "Open what in a new tab?") } else { tr("Site adı ya da adres yaz", "Type a site or an address") };
        let (tx, ty) = (b[0] + 50.0, b[1] + 15.0);
        let s = if a.text.text.is_empty() { hint } else { a.text.text.as_str() };
        p.u.text(Font::Text, tx, ty, s, if a.text.text.is_empty() { fade(dim, 0.8) } else { ink });
        if (self.time * 1.8).fract() < 0.55 {
            let left: String = a.text.text.chars().take(a.text.caret).collect();
            let k = p.u.measure(Font::Text, &left);
            p.u.rect(tx + k, ty + 1.0, 1.5, 24.0, tone);
        }
        p.u.rect(b[0] + 12.0, b[1] + 54.0, bw - 24.0, 1.0, fade(ink, 0.14));
        let top = b[1] + 60.0;
        for (i, s) in found.iter().enumerate() {
            let Some(e) = entry(*s) else { continue };
            let c = [b[0] + 8.0, top + i as f32 * 42.0, bw - 16.0, 40.0];
            let (over, on) = (p.tap(c, Tap::Jump(*s)), a.pick.min(found.len() - 1) == i);
            if over || on {
                p.u.round(c, 7.0, if on { tone } else { fade(ink, 0.08) });
            }
            let main = if !on {
                ink
            } else if dark {
                [14, 16, 18, 255]
            } else {
                WHITE
            };
            badge(p.u, v2(c[0] + 24.0, c[1] + 20.0), 24.0, e.3, e.4);
            let k = p.u.text(Font::Label, c[0] + 46.0, c[1] + 9.0, tr(e.2[0], e.2[1]), main);
            p.u.text(Font::Small, c[0] + 58.0 + k, c[1] + 11.0, e.1, fade(main, 0.65));
            p.u.icon(v2(c[0] + c[2] - 22.0, c[1] + 20.0), icon::NEXT, 0.4, fade(main, 0.6));
        }
        if found.is_empty() {
            p.u.text(Font::Label, b[0] + 20.0, top + 9.0, tr("Eşleşen site yok.", "No matching site."), dim);
        }
    }

    #[cfg(feature = "probe")]
    pub fn probe_web(&mut self, g: &mut Game, k: usize) {
        let set: &[Tap] = [
            &[Tap::Essential(1), Tap::Space(1), Tap::Go(Site::Cars), Tap::Space(0), Tap::NewTab, Tap::Jump(Site::Store), Tap::Split][..],
            &[Tap::NewTab],
            &[Tap::Unpeek, Tap::Split, Tap::Compact],
            &[Tap::Palette],
            &[Tap::Space(1)],
            &[],
            &[Tap::Go(Site::Cars)],
        ]
        .get(k)
        .copied()
        .unwrap_or_default();
        for t in set {
            self.web.act(g, *t);
        }
        if k == 5 {
            self.web.look_at(Site::Farm);
        }
    }

    /// Lets the sidebar out while the pointer is at the left edge of a compact window.
    pub fn browse(&mut self, dt: f32, compact: bool) {
        let p = self.pointer;
        let r = self.wins.iter().find(|w| w.app == App::Web).map_or([W, 0.0, 0.0, 0.0], |w| w.r);
        let reach = if self.web.side > 0.0 { SIDE + 22.0 } else { 12.0 };
        let near = within(p, [r[0] - 2.0, r[1] + HEAD, reach, r[3] - HEAD]);
        self.web.slide(compact && (near || self.web.palette) && self.top() == Some(App::Web), dt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tab_is_always_open() {
        let mut w = Web::default();
        w.visit(Site::Bank);
        w.open(Site::Sky, 0);
        assert_eq!(w.tabs.len(), 2);
        w.pair = Some([w.live, 1]);
        for _ in 0..4 {
            w.close(w.live);
            assert!(w.tabs.iter().any(|t| t.id == w.live));
            assert!(w.pair.is_none());
        }
        assert_eq!(w.tabs.first().map(|t| t.site), Some(Site::Start));
    }
    #[test]
    fn a_tab_walks_back_and_forth() {
        let mut w = Web::default();
        let mut t = w.make(Site::Start, 0);
        t.go(Site::Bank);
        t.go(Site::Sky);
        t.step(true);
        assert_eq!(t.site, Site::Bank);
        t.step(false);
        assert_eq!((t.site, t.past.len()), (Site::Sky, 2));
        t.step(false);
        assert_eq!(t.site, Site::Sky);
    }
}
