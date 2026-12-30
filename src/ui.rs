//! What the add-on knows and does. No thread, no clock, no Push in here: news comes in, and what shall be shown and
//! sent comes out.

use crate::keys::{Dir, Input};
use crate::lights::{self, BLUE, GREEN, Lamp, Lights, RED, WHITE, YELLOW, lamp};
use crate::model::{self, Grid, Param, Play, Track, Transport};
use crate::turn::Turns;
use push_app::LiveMsg;
use push_app::script::{Heard, Script, State, ToLive};
use push_map::buttons as b;
use serde_json::{Value, json};
use std::time::Duration;

/// The first Remote Script that can do all this.
const NEEDS: [u32; 3] = [0, 6, 3];
/// Pads in a row, tracks and knobs on the screen.
const EIGHT: usize = 8;
/// A pad that was pressed blinks so long, if Live says nothing: nothing changed there.
const PRESSED: Duration = Duration::from_secs(1);
/// In one turn: lit and dim.
const PULSE: u128 = 500;
const BLINK: u128 = 125;

pub enum Msg {
    /// Also after buttons may have been lost: all is sent again.
    Plugged,
    Unplugged,
    Input(Input),
    Live(LiveMsg),
    /// Each 25 ms, only while a Push 2 is there.
    Tick,
}

pub enum Out {
    Live(ToLive),
    Frame(View),
    Lights(Lights),
    /// For the next start.
    Save(Value),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Mix,
    Device,
}

#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub body: Body,
    pub master: Option<Knob>,
    pub tempo: f64,
    /// The scene of the top row.
    pub scene: usize,
    /// The Set goes on, but Live does not tell us of it.
    pub more: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Body {
    Say(&'static str),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Knob {
    pub name: String,
    pub text: String,
    /// From 0 to 1.
    pub at: f64,
    /// Can be turned.
    pub on: bool,
}

/// What a knob turns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum What {
    Tempo,
    Master,
}

/// Buttons that are held.
#[derive(Default)]
struct Held {
    shift: bool,
    stop: bool,
    mute: bool,
    solo: bool,
}

/// What Live told us. Empty while it is away.
#[derive(Default)]
struct Set {
    tracks: Vec<Track>,
    master: Option<Track>,
    grid: Grid,
    transport: Transport,
}

#[derive(Clone, Copy, PartialEq)]
struct Kept {
    page: Page,
    /// Top left pad.
    track: usize,
    scene: usize,
    knobs: usize,
}

impl Kept {
    fn load(v: &Value) -> Self {
        // far more than a Set has, but no sum of it can go over the end
        let number = |name: &str| v[name].as_u64().map_or(0, |n| n.min(100_000) as usize);
        Self {
            page: if v["page"] == "device" { Page::Device } else { Page::Mix },
            track: number("track"),
            scene: number("scene"),
            knobs: number("knobs"),
        }
    }

    fn json(self) -> Value {
        let page = match self.page {
            Page::Mix => "mix",
            Page::Device => "device",
        };
        json!({"page": page, "track": self.track, "scene": self.scene, "knobs": self.knobs})
    }
}

pub struct Ui {
    now: Duration,
    plugged: bool,
    kept: Kept,
    saved: Kept,
    held: Held,
    script: Script,
    set: Set,
    /// Pads that were pressed just now: track, scene, when.
    pressed: Vec<(usize, usize, Duration)>,
    turns: Turns<What>,
    /// Questions about turned knobs that Live did not answer yet.
    asked: Vec<(u64, What)>,
    /// What went out last.
    view: Option<View>,
    lights: Option<Lights>,
}

impl Ui {
    pub fn new(saved: &Value) -> Self {
        let kept = Kept::load(saved);
        Self {
            now: Duration::ZERO,
            plugged: false,
            kept,
            saved: kept,
            held: Held::default(),
            script: Script::new(NEEDS),
            set: Set::default(),
            pressed: vec![],
            turns: Turns::default(),
            asked: vec![],
            view: None,
            lights: None,
        }
    }

    pub fn on(&mut self, m: Msg, now: Duration) -> Vec<Out> {
        self.now = now;
        match m {
            Msg::Plugged => {
                self.plugged = true;
                (self.view, self.lights) = (None, None);
            }
            Msg::Unplugged => {
                self.plugged = false;
                self.held = Held::default();
                self.forget();
            }
            Msg::Input(i) if self.plugged => self.input(i),
            Msg::Input(_) => {}
            Msg::Live(m) => self.hear(m),
            Msg::Tick => {
                if self.script.tick(now) {
                    self.forget();
                }
                self.pressed.retain(|p| now < p.2 + PRESSED);
            }
        }
        self.out()
    }

    /// What Live said counts no more.
    fn forget(&mut self) {
        self.set = Set::default();
        self.pressed.clear();
        self.turns.clear();
        self.asked.clear();
    }

    fn ready(&self) -> bool {
        self.plugged && self.script.state() == State::Ready
    }

    fn hear(&mut self, m: LiveMsg) {
        match self.script.hear(m, self.now) {
            Heard::Up | Heard::Lost => self.forget(),
            Heard::Answer { id, .. } => {
                if let Some(i) = self.asked.iter().position(|a| a.0 == id) {
                    let (_, what) = self.asked.swap_remove(i);
                    self.turns.answered(what);
                }
            }
            Heard::Topic { name, data } => match name.as_str() {
                "session" => {
                    self.set.grid = model::grid(&data);
                    self.pressed.clear();
                    self.go(0, 0); // the Set can be smaller now
                }
                "tracks" => (self.set.tracks, self.set.master) = model::tracks(&data),
                "transport" => self.set.transport = model::transport(&data),
                _ => {}
            },
            Heard::Nothing => {}
        }
    }

    fn input(&mut self, i: Input) {
        match i {
            Input::Shift(on) => self.held.shift = on,
            Input::Stop(on) => self.held.stop = on,
            Input::Mute(on) => self.held.mute = on,
            Input::Solo(on) => self.held.solo = on,
            _ => {}
        }
        if !self.ready() {
            return;
        }
        let shift = self.held.shift;
        let now = &self.set.transport;
        match i {
            Input::Pad { track, row } => self.pad(self.kept.track + usize::from(track), self.kept.scene + usize::from(row)),
            Input::Scene(row) => {
                let scene = self.kept.scene + usize::from(row);
                if scene < self.set.grid.scenes {
                    self.ask("session", "fire_scene", json!({"scene": scene}));
                }
            }
            Input::Stop(true) if shift => self.ask("session", "stop_all", json!({})),
            Input::Arrow(dir) => {
                let far = if shift { EIGHT as isize } else { 1 };
                match dir {
                    Dir::Left => self.go(-far, 0),
                    Dir::Right => self.go(far, 0),
                    Dir::Up => self.go(0, -far),
                    Dir::Down => self.go(0, far),
                }
            }
            Input::Play => self.ask("transport", "play_toggle", json!({})),
            Input::Record if shift => {
                let on = !now.record_mode;
                self.ask("transport", "set", json!({"record_mode": on}));
            }
            Input::Record => {
                let on = !now.session_record;
                self.ask("transport", "set", json!({"session_record": on}));
            }
            Input::Undo => self.ask("transport", if shift { "redo" } else { "undo" }, json!({})),
            Input::Metronome => {
                let on = !now.metronome;
                self.ask("transport", "set", json!({"metronome": on}));
            }
            Input::Tap => self.ask("transport", "tap_tempo", json!({})),
            Input::Tempo(steps) => {
                if let Some(p) = self.param(What::Tempo) {
                    let by = f64::from(steps) * if shift { 0.1 } else { 1. };
                    self.turns.add(What::Tempo, &p, by, self.now);
                }
            }
            Input::Master(steps) => self.turn(What::Master, steps),
            Input::Mix => self.kept.page = Page::Mix,
            Input::Device => self.kept.page = Page::Device,
            _ => {}
        }
    }

    /// The answer does not matter.
    fn ask(&mut self, ns: &str, cmd: &str, more: Value) {
        self.script.ask(ns, cmd, more);
    }

    fn pad(&mut self, track: usize, scene: usize) {
        if self.held.stop {
            if track < self.set.grid.tracks {
                self.ask("track", "stop", json!({"track": track}));
            }
        } else if self.clip(track, scene).is_some() {
            self.ask("session", "fire_clip", json!({"track": track, "scene": scene}));
            self.pressed.push((track, scene, self.now));
        }
    }

    fn clip(&self, track: usize, scene: usize) -> Option<model::Clip> {
        *self.set.grid.cells.get(scene)?.get(track)?
    }

    /// Moves the place, but not out of the Set. Before Live told us of the Set: stays.
    fn go(&mut self, tracks: isize, scenes: isize) {
        let g = &self.set.grid;
        if g.tracks == 0 {
            return;
        }
        self.kept.track = self.kept.track.saturating_add_signed(tracks).min(g.tracks.saturating_sub(EIGHT));
        self.kept.scene = self.kept.scene.saturating_add_signed(scenes).min(g.scenes.saturating_sub(EIGHT));
    }

    /// What Live says of it. None: not there.
    fn param(&self, what: What) -> Option<Param> {
        match what {
            What::Tempo => Some(Param {
                index: 0,
                name: String::new(),
                v: Some(self.set.transport.tempo).filter(|t| *t > 0.)?,
                min: 20.,
                max: 999.,
                text: String::new(),
                whole: false,
                enabled: true,
            }),
            What::Master => self.set.master.as_ref()?.volume.clone(),
        }
    }

    fn turn(&mut self, what: What, steps: i8) {
        if let Some(p) = self.param(what) {
            self.turns.turn(what, &p, steps, self.held.shift, self.now);
        }
    }

    fn send(&mut self, what: What, v: f64) {
        let v = (v * 1e5).round() / 1e5;
        let id = match what {
            What::Tempo => self.script.ask("transport", "set_tempo", json!({"v": v})),
            What::Master => self.script.ask("track", "set", json!({"track": "master", "volume": v})),
        };
        self.asked.push((id, what));
    }

    fn out(&mut self) -> Vec<Out> {
        self.script.topics(&["session", "tracks", "transport"].map(|t| (t, self.plugged)));
        if self.ready() {
            for (what, v) in self.turns.send(self.now) {
                self.asked.retain(|a| a.1 != what); // an answer that is late must not count for this one
                self.send(what, v);
            }
        }
        let mut out: Vec<_> = self.script.take().into_iter().map(Out::Live).collect();
        if self.plugged {
            let view = Some(self.view());
            if view != self.view {
                self.view = view;
                out.extend(self.view.clone().map(Out::Frame));
            }
            let lights = Some(self.lights());
            if lights != self.lights {
                self.lights = lights;
                out.extend(self.lights.clone().map(Out::Lights));
            }
        }
        if self.kept != self.saved {
            self.saved = self.kept;
            out.push(Out::Save(self.kept.json()));
        }
        out
    }

    fn knob(&self, what: What) -> Option<Knob> {
        let p = self.param(what)?;
        let v = self.turns.shown(what, p.v, self.now);
        Some(Knob { name: p.name, text: p.text, at: (v - p.min) / (p.max - p.min), on: p.enabled })
    }

    fn view(&self) -> View {
        let g = &self.set.grid;
        View {
            body: self.body(),
            master: self.knob(What::Master),
            tempo: self.turns.shown(What::Tempo, self.set.transport.tempo, self.now),
            scene: self.kept.scene,
            more: g.more && (self.kept.track + EIGHT >= g.tracks || self.kept.scene + EIGHT >= g.scenes),
        }
    }

    fn body(&self) -> Body {
        match self.script.state() {
            State::Away => Body::Say("LIVE IS NOT THERE"),
            State::Old => Body::Say("UPDATE PUSHFORWARD, THEN RESTART LIVE"),
            State::Ready => Body::Say(""),
        }
    }

    fn lights(&self) -> Lights {
        let ready = self.ready();
        let mut pads = [0; 64];
        if ready {
            for (i, light) in pads.iter_mut().enumerate() {
                *light = self.pad_light(self.kept.track + i % EIGHT, self.kept.scene + EIGHT - 1 - i / EIGHT);
            }
        }
        let mut buttons = self.buttons();
        if !ready {
            buttons.iter_mut().for_each(|l| l.1 = 0);
        }
        Lights { pads, buttons }
    }

    fn pad_light(&self, track: usize, scene: usize) -> u8 {
        let Some(clip) = self.clip(track, scene) else {
            return 0;
        };
        let first_half = |half: u128| (self.now.as_millis() / half).is_multiple_of(2);
        let color = lights::clip(clip.color);
        let pressed = self.pressed.iter().any(|p| (p.0, p.1) == (track, scene));
        match clip.play {
            _ if pressed && !first_half(BLINK) => 0,
            Play::Queued if !first_half(BLINK) => 0,
            _ if pressed => color,
            Play::Recording => RED,
            Play::Playing if !first_half(PULSE) => lights::dim(color),
            _ => color,
        }
    }

    /// The same buttons each time, also those that are off.
    fn buttons(&self) -> Vec<(u8, u8)> {
        let (g, t, k, held) = (&self.set.grid, &self.set.transport, &self.kept, &self.held);
        let on = |on: bool| if on { Lamp::On } else { Lamp::Low };
        let can = |can: bool| if can { Lamp::Low } else { Lamp::Off };
        let mut all = vec![
            lamp(b::CC_SHIFT, on(held.shift), WHITE),
            lamp(b::CC_STOP_CLIPS, on(held.stop), RED),
            lamp(b::CC_MUTE, on(held.mute), YELLOW),
            lamp(b::CC_SOLO, on(held.solo), BLUE),
            lamp(b::CC_PLAY, on(t.playing), GREEN),
            lamp(b::CC_RECORD, on(t.session_record || t.record_mode), RED),
            lamp(b::CC_UNDO, Lamp::Low, WHITE),
            lamp(b::CC_METRONOME, on(t.metronome), WHITE),
            lamp(b::CC_TAP_TEMPO, Lamp::Low, WHITE),
            lamp(b::CC_MIXER_VIEW, on(k.page == Page::Mix), WHITE),
            lamp(b::CC_DEVICE_VIEW, on(k.page == Page::Device), WHITE),
            lamp(b::CC_DPAD_LEFT, can(k.track > 0), WHITE),
            lamp(b::CC_DPAD_RIGHT, can(k.track + EIGHT < g.tracks), WHITE),
            lamp(b::CC_DPAD_UP, can(k.scene > 0), WHITE),
            lamp(b::CC_DPAD_DOWN, can(k.scene + EIGHT < g.scenes), WHITE),
        ];
        all.extend((0..8).map(|row| lamp(b::CC_SCENE_132T - row, can(k.scene + usize::from(row) < g.scenes), WHITE)));
        all
    }
}

#[cfg(test)]
#[path = "ui_tests.rs"]
mod tests;
