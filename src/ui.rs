//! What the add-on knows and does. No thread, no clock, no Push in here: news comes in, and what shall be shown and
//! sent comes out.

use crate::keys::{Dir, Input};
use crate::lights::{self, BLUE, GREEN, Lamp, Lights, RED, WHITE, YELLOW};
use crate::model::{self, Grid, Param, Play, Track, Transport};
use crate::power::Power;
use crate::turn::Turns;
use push_app::LiveMsg;
use push_app::script::{Heard, Refused, Script, State, ToLive};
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
/// Between two questions about the devices of a track, and about the values of a locked device.
const LIST: Duration = Duration::from_secs(1);
const VALUES: Duration = Duration::from_millis(500);
/// So long the screen says that the lights are dim.
const NOTE: Duration = Duration::from_secs(5);

pub enum Msg {
    /// Also after buttons may have been lost: all is sent again.
    Plugged,
    Unplugged,
    Input(Input),
    Live(LiveMsg),
    /// The Push 2 said where its power comes from.
    Power(Power),
    /// Its lights are off, because they took too much power.
    Dark(bool),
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
    /// About the Push 2 itself.
    pub note: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Body {
    /// Nothing else can be shown.
    Say(&'static str),
    Mix(MixView),
    Device(DeviceView),
}

#[derive(Clone, Debug, PartialEq)]
pub struct MixView {
    /// What the knobs can do, and what they do.
    pub modes: Vec<String>,
    pub mode: usize,
    /// 8 at most.
    pub columns: Vec<Column>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DeviceView {
    /// 8 at most, among them the one that is picked.
    pub devices: Vec<String>,
    pub picked: Option<usize>,
    pub bank: usize,
    pub banks: usize,
    /// There is no device. False while we wait for Live's answer.
    pub none: bool,
    pub locked: bool,
    pub knobs: Vec<Knob>,
    pub tracks: Vec<Name>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    pub track: Name,
    pub knob: Option<Knob>,
}

/// A track in the row below.
#[derive(Clone, Debug, PartialEq)]
pub struct Name {
    pub text: String,
    pub color: u32,
    pub mute: bool,
    pub solo: bool,
    pub picked: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Knob {
    pub name: String,
    pub text: String,
    /// From 0 to 1.
    pub at: f64,
    /// Starts in the middle, as pan does.
    pub middle: bool,
    /// Can be turned.
    pub on: bool,
}

/// What a knob turns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum What {
    Tempo,
    Master,
    Volume(usize),
    Pan(usize),
    Send(usize, usize),
    Param { track: usize, device: usize, index: usize },
}

/// Which device the Device page shows.
#[derive(Clone, Debug, PartialEq)]
enum Target {
    /// The one that is selected on the Push 3.
    Follow,
    /// This one. Live knows it only by its place, so the names say if another one came there.
    Locked {
        track: usize,
        track_name: String,
        device: usize,
        /// None until Live said it.
        name: Option<String>,
    },
}

/// The device on the knobs.
#[derive(Default)]
struct Shown {
    /// Track, device and name.
    at: Option<(usize, usize, String)>,
    /// Without "Device On".
    params: Vec<Param>,
    bank: usize,
    /// Live said that no device is selected.
    none: bool,
}

impl Shown {
    fn banks(&self) -> usize {
        self.params.len().div_ceil(EIGHT)
    }

    /// Another device starts at its first bank. True: it is another one.
    fn put(&mut self, at: (usize, usize, String), params: Vec<Param>) -> bool {
        let new = self.at.as_ref() != Some(&at);
        self.at = Some(at);
        self.none = false;
        self.params = params.into_iter().filter(|p| p.index != 0).collect();
        self.bank = if new { 0 } else { self.bank.min(self.banks().saturating_sub(1)) };
        new
    }
}

/// A question that Live did not answer yet.
#[derive(Clone, Copy, PartialEq)]
enum Ask {
    Turn(What),
    /// The devices of a track.
    List(usize),
    /// The values of a device: track, device.
    Values(usize, usize),
}

/// The start of the row of modes. Behind them: the sends.
const VOLUME: usize = 0;
const PAN: usize = 1;
const SENDS: usize = 2;

/// Live's own words for a value it did not tell us yet, as Live 13 writes them. None: we do not know them.
fn words(what: What, v: f64) -> Option<String> {
    let db = |zero: f64| (v >= 0.4).then(|| format!("{:.1} dB", (v - zero) * 40. + 0.)); // + 0.: no "-0.0"
    match what {
        What::Tempo | What::Param { .. } => None,
        What::Master | What::Volume(_) => db(0.85),
        What::Send(..) => db(1.),
        What::Pan(_) => Some(match (v * 50.).round() as i32 {
            0 => "C".into(),
            n if n < 0 => format!("{}L", -n),
            n => format!("{n}R"),
        }),
    }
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
    /// On the Push 3.
    selected: Option<usize>,
    grid: Grid,
    transport: Transport,
}

#[derive(Clone, Copy, PartialEq)]
struct Kept {
    page: Page,
    /// Top left pad.
    track: usize,
    scene: usize,
    /// VOLUME, PAN, SENDS + n.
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
    /// And since when.
    power: Option<(Power, Duration)>,
    dark: bool,
    target: Target,
    shown: Shown,
    /// The devices of a track, and which track.
    devices: Option<(usize, Vec<String>)>,
    /// The last questions about them: for which track, for which device of it, and when.
    listed: Option<(usize, Duration)>,
    valued: Option<(usize, usize, Duration)>,
    /// Pads that were pressed just now: track, scene, when.
    pressed: Vec<(usize, usize, Duration)>,
    turns: Turns<What>,
    asked: Vec<(u64, Ask)>,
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
            power: None,
            dark: false,
            target: Target::Follow,
            shown: Shown::default(),
            devices: None,
            listed: None,
            valued: None,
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
                self.power = None;
                self.forget();
            }
            Msg::Power(p) => {
                if self.power.is_none_or(|(old, _)| old != p) {
                    self.power = Some((p, now));
                }
            }
            Msg::Dark(on) => self.dark = on,
            Msg::Input(i) if self.plugged => self.input(i),
            Msg::Input(_) => {}
            Msg::Live(m) => self.hear(m),
            Msg::Tick => {
                if self.script.tick(now) {
                    self.away();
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
        self.shown = Shown::default();
        (self.devices, self.listed, self.valued) = (None, None, None);
    }

    /// Live went or came: another Set can be open.
    fn away(&mut self) {
        self.forget();
        self.target = Target::Follow;
    }

    fn ready(&self) -> bool {
        self.plugged && self.script.state() == State::Ready
    }

    fn hear(&mut self, m: LiveMsg) {
        match self.script.hear(m, self.now) {
            Heard::Up | Heard::Lost => self.away(),
            Heard::Answer { id, data } => {
                if let Some(i) = self.asked.iter().position(|a| a.0 == id) {
                    let (_, ask) = self.asked.swap_remove(i);
                    self.answer(ask, data);
                }
            }
            Heard::Topic { name, data } => match name.as_str() {
                "session" => {
                    self.set.grid = model::grid(&data);
                    self.pressed.clear();
                    self.go(0, 0); // the Set can be smaller now
                }
                "tracks" => {
                    (self.set.tracks, self.set.master) = model::tracks(&data);
                    self.set.selected = model::selected_track(&data);
                    if self.kept.knobs >= self.modes().len() {
                        self.kept.knobs = VOLUME; // that send is gone
                    }
                    if let Target::Locked { track, track_name, .. } = &self.target
                        && self.set.tracks.get(*track).is_none_or(|t| t.name != *track_name)
                    {
                        self.aim(Target::Follow);
                    }
                }
                "device" if self.target == Target::Follow => match model::selected(&data) {
                    Some(s) => {
                        self.set.selected = Some(s.track);
                        self.show((s.track, s.device, s.name), s.params);
                    }
                    None => {
                        self.show_nothing();
                        self.shown.none = true;
                    }
                },
                "transport" => self.set.transport = model::transport(&data),
                _ => {}
            },
            Heard::Nothing => {}
        }
    }

    fn answer(&mut self, ask: Ask, data: Result<Value, Refused>) {
        if let Ask::Turn(what) = ask {
            self.turns.answered(what);
        }
        let on = match ask {
            Ask::Turn(What::Param { track, device, .. }) | Ask::Values(track, device) => Some((track, Some(device))),
            Ask::List(track) => Some((track, None)),
            Ask::Turn(_) => None,
        };
        let mine = match &self.target {
            Target::Locked { track, device, .. } => on.is_some_and(|(t, d)| t == *track && d.is_none_or(|d| d == *device)),
            Target::Follow => false,
        };
        match (ask, data) {
            (_, Err(no)) => {
                if mine && matches!(no.code.as_str(), "bad_track" | "bad_device") {
                    self.aim(Target::Follow);
                }
            }
            (Ask::Turn(What::Param { track, device, .. }), Ok(v)) => {
                // Live's words for the new value
                if self.shown.at.as_ref().is_some_and(|a| (a.0, a.1) == (track, device))
                    && let Some(new) = model::param(&v)
                    && let Some(old) = self.shown.params.iter_mut().find(|p| p.index == new.index)
                {
                    *old = new;
                }
            }
            (Ask::Turn(_), Ok(_)) => {}
            (Ask::List(track), Ok(v)) if self.track() == Some(track) => {
                let names = model::devices(&v);
                if let Target::Locked { device, name: Some(name), .. } = &self.target
                    && names.get(*device) != Some(name)
                {
                    self.aim(Target::Follow);
                }
                self.devices = Some((track, names));
            }
            (Ask::Values(track, device), Ok(v)) if mine => {
                let (new, params) = model::params(&v);
                if let Target::Locked { name, .. } = &mut self.target
                    && *name.get_or_insert_with(|| new.clone()) == new
                {
                    self.show((track, device, new), params);
                } else {
                    self.aim(Target::Follow);
                }
            }
            (Ask::List(_) | Ask::Values(..), Ok(_)) => {} // late: we show something else now
        }
    }

    /// The track of the Device page.
    fn track(&self) -> Option<usize> {
        match self.target {
            Target::Locked { track, .. } => Some(track),
            Target::Follow => self.set.selected,
        }
    }

    fn aim(&mut self, at: Target) {
        self.target = at;
        self.show_nothing();
    }

    fn show(&mut self, at: (usize, usize, String), params: Vec<Param>) {
        if self.shown.put(at, params) {
            self.drop_turns();
        }
    }

    fn show_nothing(&mut self) {
        self.shown = Shown::default();
        self.valued = None;
        self.drop_turns();
    }

    /// Of the device that was there before.
    fn drop_turns(&mut self) {
        self.turns.retain(|what| !matches!(what, What::Param { .. }));
    }

    /// The names that the upper buttons have on the Device page, and the number of the first one.
    fn row(&self) -> (usize, &[String]) {
        let all = match &self.devices {
            Some((track, names)) if self.track() == Some(*track) => &names[..],
            _ => &[],
        };
        let first = self.device().unwrap_or(0) / EIGHT * EIGHT;
        let all = all.get(first..).unwrap_or(&[]);
        (first, &all[..all.len().min(EIGHT)])
    }

    /// Its number on the track of the Device page.
    fn device(&self) -> Option<usize> {
        match (&self.target, &self.shown.at) {
            (Target::Locked { device, .. }, _) => Some(*device),
            (Target::Follow, Some(at)) if Some(at.0) == self.set.selected => Some(at.1),
            _ => None,
        }
    }

    fn lock(&mut self, track: usize, device: usize, name: Option<String>) {
        if let Some(t) = self.set.tracks.get(track) {
            self.aim(Target::Locked { track, track_name: t.name.clone(), device, name });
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
            Input::Knob { n, steps } => {
                if let Some(what) = self.knob_of(n.into()) {
                    self.turn(what, steps);
                }
            }
            Input::Upper(n) => self.upper(n.into()),
            Input::Page(dir) if self.kept.page == Page::Device => {
                let bank = &mut self.shown.bank;
                match dir {
                    Dir::Left => *bank = bank.saturating_sub(1),
                    _ => *bank = (*bank + 1).min(self.shown.params.len().div_ceil(EIGHT).saturating_sub(1)),
                }
            }
            Input::Lower(n) => self.lower(self.kept.track + usize::from(n)),
            Input::Mix => self.kept.page = Page::Mix,
            Input::Device => {
                self.kept.page = Page::Device;
                if shift && self.target != Target::Follow {
                    self.aim(Target::Follow);
                }
            }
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

    fn upper(&mut self, n: usize) {
        match self.kept.page {
            Page::Mix => {
                if n < self.modes().len() {
                    self.kept.knobs = n;
                }
            }
            Page::Device => {
                let (first, names) = self.row();
                if let (Some(track), Some(name)) = (self.track(), names.get(n).cloned()) {
                    self.lock(track, first + n, Some(name));
                }
            }
        }
    }

    /// Mute and solo while their button is held, else picks the track.
    fn lower(&mut self, track: usize) {
        let Some(t) = self.set.tracks.get(track) else {
            return;
        };
        if self.held.mute {
            let on = !t.mute;
            self.ask("track", "set", json!({"track": track, "mute": on}));
        } else if self.held.solo {
            let on = !t.solo;
            self.ask("track", "set", json!({"track": track, "solo": on}));
        } else {
            self.lock(track, 0, None);
        }
    }

    /// As many as there are buttons.
    fn modes(&self) -> Vec<String> {
        let sends = self.set.tracks.iter().map(|t| t.sends.len()).max().unwrap_or(0);
        let sends = (b'A'..=b'Z').take(sends).map(|c| format!("Send {}", char::from(c)));
        ["Volume", "Pan"].map(String::from).into_iter().chain(sends).take(EIGHT).collect()
    }

    fn knob_of(&self, n: usize) -> Option<What> {
        let track = self.kept.track + n;
        Some(match (self.kept.page, self.kept.knobs) {
            (Page::Device, _) => {
                let (track, device, _) = *self.shown.at.as_ref()?;
                What::Param { track, device, index: self.shown.params.get(self.shown.bank * EIGHT + n)?.index }
            }
            (Page::Mix, VOLUME) => What::Volume(track),
            (Page::Mix, PAN) => What::Pan(track),
            (Page::Mix, send) => What::Send(track, send - SENDS),
        })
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
            What::Volume(t) => self.set.tracks.get(t)?.volume.clone(),
            What::Pan(t) => self.set.tracks.get(t)?.pan.clone(),
            What::Send(t, i) => self.set.tracks.get(t)?.sends.iter().find(|s| s.index == i).cloned(),
            What::Param { index, .. } => self.shown.params.iter().find(|p| p.index == index).cloned(),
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
            What::Volume(t) => self.script.ask("track", "set", json!({"track": t, "volume": v})),
            What::Pan(t) => self.script.ask("track", "set", json!({"track": t, "pan": v})),
            What::Send(t, i) => self.script.ask("track", "set", json!({"track": t, "send": {"index": i, "value": v}})),
            What::Param { track, device, index } => {
                let more = json!({"track": track, "device": device, "index": index, "value": v});
                self.script.ask("device", "set_param", more)
            }
        };
        self.asked.push((id, Ask::Turn(what)));
    }

    /// The Device page asks for what no topic tells: names of devices, and the values of a locked one.
    fn poll(&mut self) {
        let Some(track) = self.track() else {
            return;
        };
        let open = |ask: Ask| self.asked.iter().any(|a| a.1 == ask);
        if !open(Ask::List(track)) && self.listed.is_none_or(|(t, at)| t != track || self.now >= at + LIST) {
            self.listed = Some((track, self.now));
            let id = self.script.ask("device", "list", json!({"track": track}));
            self.asked.push((id, Ask::List(track)));
        }
        let Target::Locked { device, .. } = self.target else {
            return;
        };
        let there = self.devices.as_ref().is_some_and(|(t, names)| *t == track && device < names.len());
        let open = self.asked.iter().any(|a| a.1 == Ask::Values(track, device));
        let due = self.valued.is_none_or(|(t, d, at)| (t, d) != (track, device) || self.now >= at + VALUES);
        if there && !open && due {
            self.valued = Some((track, device, self.now));
            let more = json!({"track": track, "device": device, "offset": 0, "count": 128});
            let id = self.script.ask("device", "params", more);
            self.asked.push((id, Ask::Values(track, device)));
        }
    }

    fn out(&mut self) -> Vec<Out> {
        let device = self.kept.page == Page::Device;
        let all = self.plugged;
        self.script.topics(&[
            ("session", all),
            ("tracks", all),
            ("transport", all),
            ("device", all && device && self.target == Target::Follow),
        ]);
        if self.ready() {
            if device {
                self.poll();
            }
            for (what, v) in self.turns.send(self.now) {
                self.asked.retain(|a| a.1 != Ask::Turn(what)); // an answer that is late must not count for this one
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
        let text = if v == p.v { None } else { words(what, v) };
        Some(Knob {
            name: p.name,
            text: text.unwrap_or(p.text),
            at: (v - p.min) / (p.max - p.min),
            middle: p.min == -p.max,
            on: p.enabled,
        })
    }

    fn view(&self) -> View {
        let g = &self.set.grid;
        View {
            body: self.body(),
            master: self.knob(What::Master),
            tempo: self.turns.shown(What::Tempo, self.set.transport.tempo, self.now),
            scene: self.kept.scene,
            note: match self.power {
                _ if self.dark => Some("LIGHTS OFF: PLUG IN ITS POWER SUPPLY"),
                Some((Power::Usb, at)) if self.now < at + NOTE => Some("DIM: USB POWER ONLY"),
                _ => None,
            },
            more: g.more && (self.kept.track + EIGHT >= g.tracks || self.kept.scene + EIGHT >= g.scenes),
        }
    }

    fn body(&self) -> Body {
        match self.script.state() {
            State::Away => Body::Say("LIVE IS NOT THERE"),
            State::Old => Body::Say("UPDATE PUSHFORWARD, THEN RESTART LIVE"),
            State::Ready if self.kept.page == Page::Mix => Body::Mix(self.mix()),
            State::Ready => Body::Device(self.device_view()),
        }
    }

    fn mix(&self) -> MixView {
        let names = self.names().into_iter().enumerate();
        MixView {
            modes: self.modes(),
            mode: self.kept.knobs,
            columns: names.map(|(n, track)| Column { track, knob: self.knob_of(n).and_then(|what| self.knob(what)) }).collect(),
        }
    }

    fn device_view(&self) -> DeviceView {
        let (first, names) = self.row();
        let picked = self.device().map(|d| d - first).filter(|d| *d < names.len());
        let listed = self.devices.as_ref().is_some_and(|(t, _)| self.track() == Some(*t));
        DeviceView {
            devices: names.to_vec(),
            picked,
            bank: self.shown.bank,
            banks: self.shown.banks(),
            none: self.shown.none || (listed && self.target != Target::Follow && picked.is_none()),
            locked: self.target != Target::Follow,
            knobs: (0..EIGHT).map_while(|n| self.knob(self.knob_of(n)?)).collect(),
            tracks: self.names(),
        }
    }

    /// The tracks above the pads.
    fn names(&self) -> Vec<Name> {
        let picked = self.track();
        let name = |(i, t): (usize, &Track)| Name {
            text: t.name.clone(),
            color: t.color,
            mute: t.mute,
            solo: t.solo,
            picked: picked == Some(i),
        };
        self.set.tracks.iter().enumerate().skip(self.kept.track).take(EIGHT).map(name).collect()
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
        let power = self.power.map_or(Power::Usb, |p| p.0); // until we know: the careful one
        let lamp = |cc, on, color| lights::lamp(cc, on, color, power);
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
        let names = self.names();
        let (first, devices) = self.row();
        let (upper, picked) = match k.page {
            Page::Mix => (self.modes().len(), Some(k.knobs)),
            Page::Device => (devices.len(), self.device().map(|d| d - first)),
        };
        let banks = if k.page == Page::Device { self.shown.banks() } else { 0 };
        all.push(lamp(b::CC_PAGE_LEFT, can(banks > 0 && self.shown.bank > 0), WHITE));
        all.push(lamp(b::CC_PAGE_RIGHT, can(self.shown.bank + 1 < banks), WHITE));
        for n in 0..8 {
            let i = usize::from(n);
            let above = if picked == Some(i) && i < upper { Lamp::On } else { can(i < upper) };
            all.push(lamp(b::CC_SCREEN_TOP_1 + n, above, WHITE));
            let name = names.get(i);
            let track = name.map_or(Lamp::Off, |n| on(n.picked));
            all.push(lamp(b::CC_SCREEN_BOT_1 + n, track, name.map_or(0, |n| lights::clip(n.color))));
        }
        all.extend((0..8).map(|row| lamp(b::CC_SCENE_132T - row, can(k.scene + usize::from(row) < g.scenes), WHITE)));
        all
    }
}

#[cfg(test)]
#[path = "ui_tests.rs"]
mod tests;
