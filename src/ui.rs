//! Puts page and pads together: who gets an input, the buttons that always do the same, and what goes out. No thread, no
//! clock, no Push in here: news comes in, and what shall be shown and sent comes out.

use crate::alone;
use crate::ctx::{Ctx, Held, News, Pad, Switch, What};
use crate::edit;
use crate::keys::{Button, Enc, Input};
use crate::lights::{BLUE, GREEN, Lamp, Lamps, Lights, RED, WHITE, YELLOW};
use crate::pads::{self, Pads, steps};
use crate::pages::{self, Page};
use crate::player::Part;
use crate::power::{Power, Setup, Stage};
use crate::view::{Body, View};
use crate::ways::Table;
use push_app::LiveMsg;
use push_app::script::{State, ToLive};
use serde_json::{Value, json};
use std::time::Duration;

/// So long the screen says that the lights are dim.
const NOTE: Duration = Duration::from_secs(5);

pub enum Msg {
    /// Also after buttons may have been lost: all is sent again.
    Plugged,
    /// Also at the end of the program.
    Unplugged,
    Input(Input),
    Live(LiveMsg),
    /// The Push 2 said where its power comes from.
    Power(Power),
    /// How much it may show, after it fell off USB.
    Stage(Stage),
    /// Each 25 ms, only while a Push 2 is there.
    Tick,
}

/// Do it in this order: notes end before Live takes the track away.
pub enum Out {
    /// What the pads play from now on.
    Table(Box<Table>),
    /// What plays by itself from now on.
    Part(Part),
    Live(ToLive),
    Frame(Box<View>),
    Lights(Lights),
    /// Of the Push 2 itself. In User mode the lights are not ours: the last ones before it are the right ones for it.
    Setup(Setup),
    /// For the next start.
    Save(Value),
}

pub struct Ui {
    ctx: Ctx,
    plugged: bool,
    pages: Vec<Box<dyn Page>>,
    page: usize,
    /// Comes back after a passing one.
    before: usize,
    /// The last one that is not `aside`.
    home: usize,
    pads: Vec<Box<dyn Pads>>,
    /// The button of the mode that is on, and which one that is.
    mode: Button,
    pad: usize,
    /// And since when.
    power: Option<(Power, Duration)>,
    /// All controls go to Live's own MIDI mapping, but for the User button.
    user: bool,
    /// The page of Quantize opened because its button is held: the page before, and how often the button was used then.
    looked: Option<(usize, u32)>,
    /// A finger is on this one.
    finger: Option<Enc>,
    /// Knobs that did their part since Delete is down.
    wiped: Vec<Enc>,
    /// What went out last.
    saved: Value,
    table: Table,
    part: Part,
    view: Option<View>,
    lights: Option<Lights>,
    setup: Option<Setup>,
}

impl Ui {
    pub fn new(saved: &Value) -> Self {
        let mut ctx = Ctx::new(saved);
        let (pages, pads) = (pages::all(&mut ctx), pads::all(&mut ctx));
        Self::with(ctx, pages, pads)
    }

    fn with(mut ctx: Ctx, pages: Vec<Box<dyn Page>>, pads: Vec<Box<dyn Pads>>) -> Self {
        let page = pages.iter().position(|p| p.name() == ctx.kept.text("page")).unwrap_or(0);
        ctx.kept.set("page", pages[page].name());
        let home = if pages[page].aside() { 0 } else { page };
        let mode = if ctx.kept.text("pads") == "note" { Button::Note } else { Button::Session };
        Self {
            saved: ctx.kept.json(),
            ctx,
            plugged: false,
            pages,
            page,
            before: page,
            home,
            pads,
            mode,
            pad: 0,
            power: None,
            user: false,
            looked: None,
            finger: None,
            wiped: vec![],
            table: Table::silent(),
            part: Part::default(),
            view: None,
            lights: None,
            setup: None,
        }
    }

    pub fn on(&mut self, m: Msg, now: Duration) -> Vec<Out> {
        self.ctx.now = now;
        match m {
            Msg::Plugged => {
                self.plugged = true;
                (self.view, self.lights, self.setup) = (None, None, None);
            }
            Msg::Unplugged => {
                self.plugged = false;
                (self.power, self.finger, self.user) = (None, None, false);
                self.ctx.power = None;
                self.pages[self.page].close(&mut self.ctx);
                self.ctx.unplugged();
            }
            Msg::Power(p) => {
                if self.power.is_none_or(|(old, _)| old != p) {
                    self.power = Some((p, now));
                    self.ctx.power = Some(p);
                }
            }
            Msg::Stage(s) => self.ctx.stage = s,
            Msg::Input(i) if self.plugged => self.input(i),
            Msg::Input(_) => {}
            Msg::Live(m) => self.hear(m),
            Msg::Tick => {
                self.ctx.tick();
                if self.ready() {
                    self.ctx.look_anew();
                    self.pages[self.page].tick(&mut self.ctx);
                    self.pads[self.pad].tick(&mut self.ctx);
                    edit::tick(&mut self.ctx);
                    if let Some(i) = self.ctx.open.take().and_then(|b| self.pages.iter().position(|p| p.button() == b)) {
                        self.looked = (i != self.page).then_some((self.page, self.ctx.held.uses(self.pages[i].button())));
                        self.open(i);
                    }
                }
            }
        }
        self.out()
    }

    fn ready(&self) -> bool {
        self.plugged && !self.user && self.ctx.state() == State::Ready
    }

    fn hear(&mut self, m: LiveMsg) {
        let Some(news) = self.ctx.hear(m) else {
            return;
        };
        let mut page = self.pages[self.page].news(&mut self.ctx, &news);
        if matches!(news, News::Answer(_)) && !page {
            // it can be for one that was left since
            let others = self.pages.iter_mut().enumerate().filter(|(i, _)| *i != self.page);
            page = others.into_iter().any(|(_, p)| p.news(&mut self.ctx, &news));
        }
        let taken = self.pads[self.pad].news(&mut self.ctx, &news) || page;
        if let (News::Answer(a), false) = (&news, taken)
            && let Err(no) = &a.data
        {
            self.ctx.say_no(no);
        }
    }

    fn input(&mut self, i: Input) {
        if self.user {
            self.user = i != Input::Press(Button::User);
            return;
        }
        let now = self.ctx.now;
        let mut short = None;
        match i {
            Input::Press(b) => {
                self.ctx.held.press(b, now);
                self.wiped.clear();
            }
            Input::Release(Button::Quantize) if self.looked.is_some() => self.look_back(),
            Input::Release(b) => short = self.ctx.held.release(b, now).then_some(Input::Short(b)),
            Input::Pad { col, row, velocity } => self.ctx.held.pad(Pad { col, row, velocity }),
            Input::Touch(e, true) => self.finger = Some(e),
            Input::Touch(e, false) if self.finger == Some(e) => self.finger = None,
            _ => {}
        }
        if self.ready() {
            self.pass(i);
            short.map(|i| self.pass(i));
        }
    }

    /// The page of Quantize was only there because the hand looked for a pad.
    fn look_back(&mut self) {
        let uses = self.ctx.held.uses(Button::Quantize);
        self.ctx.held.release(Button::Quantize, self.ctx.now);
        if let Some((page, before)) = self.looked.take()
            && uses > before
            && self.pages[self.page].button() == Button::Quantize
        {
            self.show(page);
        }
    }

    /// Page, pads, and then the rest. True: somebody took it.
    fn pass(&mut self, i: Input) -> bool {
        let of_pads =
            matches!(i, Input::Pad { .. } | Input::Pressure { .. } | Input::PressureAll(_) | Input::Press(Button::Scene(_)));
        edit::first(&mut self.ctx, i)
            || (!of_pads && self.pages[self.page].input(&mut self.ctx, i))
            || self.pads[self.pad].input(&mut self.ctx, i)
            || edit::input(&mut self.ctx, i)
            || self.rest(i)
    }

    fn rest(&mut self, i: Input) -> bool {
        match i {
            Input::Turn(e, _) | Input::Touch(e, true) if self.wipe(e, matches!(i, Input::Touch(..))) => true,
            Input::Turn(e, steps) => {
                if let Some(what) = self.knob(e) {
                    self.ctx.turn(what, steps);
                }
                true
            }
            Input::Touch(..) => true,
            Input::Pedal(1, v) => {
                self.ctx.pedal(v);
                true
            }
            Input::Press(b) => self.press(b),
            Input::Short(b) => alone::short(&mut self.ctx, b),
            _ => false,
        }
    }

    /// Delete is down: a finger on a knob does it, or a turn if the finger was there before.
    fn wipe(&mut self, e: Enc, touch: bool) -> bool {
        let Some(what) = self.knob(e).filter(|_| self.ctx.held.with(Button::Delete)) else {
            return false;
        };
        if touch || !self.wiped.contains(&e) {
            self.ctx.wipe(what);
            self.wiped.push(e);
        }
        true
    }

    fn knob(&self, e: Enc) -> Option<What> {
        match e {
            Enc::Tempo => Some(What::Tempo),
            Enc::Master => Some(What::Master),
            Enc::Swing => Some(What::Swing),
            Enc::N(n) => self.pages[self.page].knob(&self.ctx, n.into()),
        }
    }

    fn press(&mut self, b: Button) -> bool {
        let ctx = &mut self.ctx;
        let shift = ctx.held.is(Button::Shift);
        match b {
            Button::Shift => {}
            Button::User => {
                self.user = true;
                (ctx.held, self.finger) = (Held::default(), None); // their end goes to the other port
            }
            Button::Play if shift => _ = ctx.ask("transport", "play", json!({"from": 0.0})),
            Button::Play => _ = ctx.ask("transport", "play_toggle", json!({})),
            Button::Record if ctx.held.with(Button::Master) => ctx.switch(Switch::RecordMode), // of the whole song
            Button::Record if shift => alone::arm(ctx),
            Button::Record => ctx.record(),
            Button::Undo => _ = ctx.ask("transport", if shift { "redo" } else { "undo" }, json!({})),
            Button::Metronome => ctx.switch(Switch::Metronome),
            Button::TapTempo => _ = ctx.ask("transport", "tap_tempo", json!({})),
            Button::StopClip if shift => {
                ctx.held.with(Button::StopClip);
                alone::stop_all(ctx);
            }
            Button::Layout | Button::Octave(_) | Button::Repeat | Button::Accent if self.mode == Button::Session => {
                ctx.say("ONLY IN NOTE");
            }
            _ => {
                if let Some(i) = self.pages.iter().position(|p| p.button() == b) {
                    self.open(i);
                } else if self.pads.iter().any(|p| p.button() == b) {
                    self.mode = b;
                    self.fit();
                    self.pads[self.pad].open(&mut self.ctx);
                    self.ctx.kept.set("pads", if b == Button::Note { json!("note") } else { Value::Null });
                } else {
                    return false;
                }
            }
        }
        true
    }

    fn open(&mut self, page: usize) {
        if page == self.page && self.pages[page].aside() {
            return self.show(self.home);
        }
        self.ctx.again = page == self.page;
        self.show(page);
        self.pages[page].open(&mut self.ctx);
    }

    fn show(&mut self, page: usize) {
        if page != self.page {
            self.pages[self.page].close(&mut self.ctx);
            self.page = page;
        }
        if !self.pages[page].passing() {
            if !self.pages[page].aside() {
                self.home = page;
            }
            self.before = page;
            self.ctx.kept.set("page", self.pages[page].name());
        }
    }

    /// The pads that are on now.
    fn fit(&mut self) {
        let fits = |p: &dyn Pads| p.button() == self.mode && p.fits(&self.ctx);
        let now = self.pads.iter().position(|p| fits(&**p)).unwrap_or(0);
        if now != self.pad {
            self.pad = now;
            self.ctx.steps.let_go();
        }
    }

    fn out(&mut self) -> Vec<Out> {
        if self.ctx.left() && self.pages[self.page].passing() {
            self.show(self.before);
        }
        self.fit();
        self.ctx.playing.look_at(&self.ctx.held);
        let (page, pads) = (&self.pages[self.page], &self.pads[self.pad]);
        let topics = [page.topics(), pads.topics()].concat();
        let notes = pads.notes(&self.ctx).filter(|_| self.ready());
        let track = self.ctx.track_id().filter(|_| notes.is_some());
        let live = self.ctx.send(self.plugged, &topics, track);

        let mut out = vec![];
        let owner = self.ctx.plays().filter(|_| self.ready());
        let table = notes.filter(|_| owner.is_some()).map_or(Table::silent(), |t| Table { owner, ..t });
        if table != self.table {
            self.table = table;
            out.push(Out::Table(Box::new(table)));
        }
        let score = pads.score(&self.ctx);
        let part = match owner.filter(|_| !score.cues.is_empty()) {
            Some(_) => Part { owner, channel: table.channel, score, line: self.ctx.line() },
            None => Part::default(),
        };
        if part != self.part {
            self.part = part.clone();
            out.push(Out::Part(part));
        }
        out.extend(live.into_iter().map(Out::Live));
        if self.plugged {
            let view = Some(self.view());
            if view != self.view {
                self.view = view;
                out.extend(self.view.clone().map(|v| Out::Frame(Box::new(v))));
            }
            let lights = Some(self.lights());
            if lights != self.lights {
                self.lights = lights;
                out.extend(self.lights.clone().map(Out::Lights));
            }
        }
        let setup = Some(pages::setup::setup(&self.ctx.kept, self.user));
        if setup != self.setup {
            self.setup = setup;
            out.extend(setup.map(Out::Setup));
        }
        let kept = self.ctx.kept.json();
        if kept != self.saved {
            self.saved = kept.clone();
            out.push(Out::Save(kept));
        }
        out
    }

    fn view(&self) -> View {
        let ctx = &self.ctx;
        let big = |e: Enc| {
            let column = if let Enc::N(n) = e { Some(usize::from(n)) } else { None };
            Some((ctx.big_knob(self.knob(e)?)?, column))
        };
        View {
            body: match ctx.state() {
                _ if self.user => Body::Say("USER MODE"),
                State::Away => Body::Say("LIVE IS NOT THERE"),
                State::Old => Body::Say("UPDATE PUSHFORWARD, THEN RESTART LIVE"),
                State::Ready => edit::body(ctx).unwrap_or_else(|| self.pages[self.page].body(ctx)),
            },
            // the knobs are those of a held step, not of the page
            big: self.finger.filter(|e| !matches!(e, Enc::N(_)) || steps::held(ctx).next().is_none()).and_then(big),
            master: ctx.knob(What::Master),
            tempo: ctx.shown(What::Tempo, ctx.set.transport.tempo),
            scene: ctx.place().1,
            note: match self.power {
                // it can stay for hours: what just happened goes first
                p if ctx.stage >= Stage::Dark => Some(match p {
                    Some((Power::Own, _)) => "LIGHTS OFF: CHECK THE USB CABLE AND ITS PLUGS",
                    _ => "LIGHTS OFF: PLUG IN ITS POWER SUPPLY",
                })
                .filter(|_| ctx.said().is_none()),
                Some((Power::Own, at)) if ctx.now < at + NOTE && ctx.stage == Stage::Low => {
                    Some("LOW LIGHT: CHECK THE USB CABLE AND ITS PLUGS")
                }
                Some((Power::Usb, at)) if ctx.now < at + NOTE && ctx.stage == Stage::Low => Some("LOW: USB POWER ONLY"),
                Some((Power::Usb, at)) if ctx.now < at + NOTE => Some("DIM: USB POWER ONLY"),
                _ => None,
            },
            said: ctx.said().map(String::from),
        }
    }

    fn lights(&self) -> Lights {
        let mut l = Lamps::new(self.power.map_or(Power::Usb, |p| p.0)); // until we know: the careful one
        if self.ready() {
            self.buttons(&mut l);
            edit::lamps(&self.ctx, &mut l);
            self.pads[self.pad].lamps(&self.ctx, &mut l);
            self.pages[self.page].lamps(&self.ctx, &mut l);
            edit::over(&self.ctx, &mut l);
            l.set(Button::User, Lamp::Low, WHITE);
        } else if self.user {
            l.set(Button::User, Lamp::On, WHITE);
        }
        l.done()
    }

    /// Those that `press` takes, and those that others look at while they are held.
    fn buttons(&self, l: &mut Lamps) {
        let (t, held) = (&self.ctx.set.transport, &self.ctx.held);
        let own = self.ctx.track_id().and_then(|id| self.ctx.find_track(id));
        for (b, on, color) in [
            (Button::Shift, false, WHITE),
            (Button::Delete, false, WHITE),
            (Button::Master, self.ctx.on_master(), WHITE),
            (Button::StopClip, false, RED),
            (Button::Mute, own.is_some_and(|t| t.mute), YELLOW),
            (Button::Solo, own.is_some_and(|t| t.solo), BLUE),
        ] {
            l.on(b, on || held.is(b), color);
        }
        l.on(Button::Play, t.playing, GREEN);
        let armed = held.is(Button::Shift).then(|| own.is_some_and(|t| t.arm));
        l.on(Button::Record, armed.unwrap_or(t.session_record || t.record_mode), RED);
        l.on(Button::Metronome, t.metronome, WHITE);
        l.set(Button::Undo, Lamp::Low, WHITE);
        l.set(Button::TapTempo, Lamp::Low, WHITE);
        for (i, p) in self.pages.iter().enumerate() {
            l.on(p.button(), i == self.page, WHITE);
        }
        for p in &self.pads {
            l.on(p.button(), p.button() == self.mode, WHITE);
        }
    }
}

#[cfg(test)]
#[path = "ui_tests/mod.rs"]
mod tests;
