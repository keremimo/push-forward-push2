//! `Ui` with a made-up Live. Each track, scene, clip, device and parameter of it has a number, as in the real one.

mod across;
mod again;
mod alone;
mod aside;
mod banks;
mod browse;
mod browse_load;
mod clip_page;
mod clips;
mod convert;
mod device;
mod drum_pads;
mod drums;
mod edit;
mod hang;
mod held;
mod key_steps;
mod keys;
mod mix;
mod mixer;
mod modes;
mod notes;
mod ours;
mod own;
mod passing;
mod place;
mod power;
mod probe;
mod racks;
mod records;
mod repeat;
mod same_track;
mod session;
mod setup;
mod shelf;
mod steps;
mod steps_clip;
mod steps_live;
mod together;
mod unused;
mod user;
mod wipe;

use super::*;
use crate::keys::Dir;
use crate::lights::{Lights, dim, nearest};
use crate::pages::mix::MixView;
use crate::power::Power;
use push_app::script::ToLive;
use serde_json::json;

const RED: u32 = 0xFF_4032;
/// Live's number of the first one.
const TRACK: usize = 100;
const SCENE: usize = 500;

/// Clips: track 0 scene 0 plays, track 1 scene 0 stands, track 2 scene 0 is queued, track 3 scene 0 records, track 11
/// scene 9 stands. Of a Set with so many tracks and scenes: the part that is asked for.
fn window(ask: &Value, tracks: usize, scenes: usize) -> Value {
    let n = |k: &str| ask[k].as_u64().unwrap() as usize;
    let clip = |s: usize, t: usize, state: &str| {
        let mut c = json!({"id": 1000 + s * 100 + t, "name": "x", "color": RED});
        c[state] = true.into();
        c
    };
    let cell = |s: usize, t: usize| match (t, s) {
        (0, 0) => clip(s, t, "playing"),
        (1, 0) | (11, 9) => clip(s, t, "midi"),
        (2, 0) => clip(s, t, "triggered"),
        (3, 0) => clip(s, t, "recording"),
        _ => Value::Null,
    };
    let (t, s) = (n("track")..tracks.min(n("track") + n("tracks")), n("scene")..scenes.min(n("scene") + n("scenes")));
    json!({
        "track": n("track"), "scene": n("scene"), "total_tracks": tracks, "total_scenes": scenes,
        "tracks": t.clone().map(|t| json!({"id": TRACK + t})).collect::<Vec<_>>(),
        "scenes": s.clone().map(|s| json!({"id": SCENE + s})).collect::<Vec<_>>(),
        "grid": s.map(|s| t.clone().map(|t| cell(s, t)).collect::<Vec<_>>()).collect::<Vec<_>>()
    })
}

fn mixer(v: f64, min: f64) -> Value {
    json!({"v": v, "min": min, "max": 1.0, "display": "live says"})
}

fn tracks(n: usize, sends: usize) -> Value {
    let track = |i: usize| {
        json!({"ref": i, "id": TRACK + i, "name": format!("{}-Track", i + 1), "color": RED, "mute": i == 2, "solo": false,
               "volume": mixer(0.85, 0.), "pan": mixer(0., -1.), "sends": vec![mixer(0.5, 0.); sends]})
    };
    json!({"tracks": (0..n).map(track).collect::<Vec<_>>(),
           "master": {"id": 99, "name": "Main", "color": 0, "volume": mixer(0.5, 0.), "pan": mixer(0., -1.), "sends": []}})
}

/// `tracks(12, 2)`, and this one is selected on the Push 3.
fn selected(track: usize) -> Value {
    let mut v = tracks(12, 2);
    v["selected"] = track.into();
    v
}

fn transport() -> Value {
    json!({"playing": false, "tempo": 120.0, "metronome": true, "session_record": false, "record_mode": true})
}

fn line(ns: &str, cmd: &str, more: Value) -> Value {
    let mut v = json!({"ns": ns, "cmd": cmd});
    v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    v
}

/// Track 1, and this clip plays there.
fn own_track(clip: Option<u64>) -> Value {
    json!({"id": 101, "ref": 1, "kind": "midi", "name": "2-Track", "color": RED, "devices": [], "drum_rack": null,
           "playing_slot": 0, "fired_slot": -1, "clip_id": clip})
}

/// As `own.clip` says it.
fn own_clip(midi: bool) -> Value {
    let mut c = json!({"id": 1001, "track": 1, "scene": 0, "name": "Bass", "color": RED, "midi": midi, "length": 16.0,
        "looping": true, "loop_start": 0.0, "loop_end": 16.0, "start": 0.0, "end": 16.0, "signature": [4, 4],
        "launch_mode": 0, "launch_quantization": 0, "legato": false, "muted": false, "playing": true, "triggered": false,
        "recording": false, "overdub": false, "automation": false});
    if !midi {
        c["warping"] = true.into();
        c["warp_mode"] = 0.into();
        c["gain"] = 0.4.into();
        c["gain_text"] = "0.0 dB".into();
        c["pitch"] = 0.into();
        c["fine"] = 0.into();
    }
    c
}

fn error(id: u64, code: &str) -> LiveMsg {
    LiveMsg::Line(json!({"id": id, "ok": false, "error": code}))
}

/// All pages, and this one in place of the real one with its button.
fn pages_with(ctx: &mut Ctx, page: impl Page + 'static) -> Vec<Box<dyn Page>> {
    let mut all = pages::all(ctx);
    all.retain(|p| p.button() != page.button());
    all.push(Box::new(page));
    all
}

struct Bench {
    ui: Ui,
    now: Duration,
    view: Option<View>,
    lights: Option<Lights>,
    saved: Vec<Value>,
    setups: Vec<Setup>,
    /// All tables and parts, the newest at the end.
    tables: Vec<Table>,
    parts: Vec<Part>,
    /// What came out, in this order.
    order: Vec<&'static str>,
    /// What Live was told is ours. It is no line of `on`: Live answers at once, and with the window.
    own: Value,
    /// So often it was told of which notes to speak.
    looks: usize,
    /// Live does not answer that.
    slow: bool,
    /// Tracks and scenes of the Set.
    size: Option<(usize, usize)>,
}

impl Bench {
    fn new(saved: &Value) -> Self {
        Self::with(Ui::new(saved))
    }

    fn with(ui: Ui) -> Self {
        Self {
            ui,
            now: Duration::from_secs(100),
            view: None,
            lights: None,
            saved: vec![],
            setups: vec![],
            tables: vec![],
            parts: vec![],
            order: vec![],
            own: json!({}),
            looks: 0,
            slow: false,
            size: None,
        }
    }

    /// Plugged in, Live is there, and has said all.
    fn ready() -> Self {
        Self::new(&Value::Null).start()
    }

    /// Track 1 is ours, and its clip plays.
    fn clip() -> Self {
        let mut b = Self::ready();
        b.topic("tracks", selected(1));
        b.topic("own.track", own_track(Some(1001)));
        b.topic("own.clip", own_clip(true));
        b
    }

    fn said(&self) -> String {
        self.view.as_ref().unwrap().said.clone().unwrap_or_default()
    }

    fn start(mut self) -> Self {
        self.live(LiveMsg::Up("0.7.0".into()));
        self.on(Msg::Plugged);
        self.set(12, 10);
        self
    }

    /// What goes to Live, without the numbers.
    fn on(&mut self, m: Msg) -> Vec<Value> {
        self.all(m).into_iter().map(|(_, v)| v).collect()
    }

    /// With the numbers.
    fn all(&mut self, m: Msg) -> Vec<(u64, Value)> {
        let (mut lines, mut own) = (vec![], None);
        for o in self.ui.on(m, self.now) {
            self.order.push(match &o {
                Out::Live(_) => "live",
                Out::Table(_) => "table",
                Out::Part(_) => "part",
                Out::Frame(_) => "frame",
                Out::Lights(_) => "lights",
                Out::Save(_) => "save",
                Out::Setup(_) => "setup",
            });
            match o {
                Out::Live(ToLive::Line(mut v)) => {
                    let id = v["id"].as_u64().unwrap();
                    v.as_object_mut().unwrap().remove("id");
                    if v["ns"] == "own" {
                        assert!(own.is_none(), "one at a time");
                        own = Some((id, v));
                    } else {
                        lines.push((id, v));
                    }
                }
                Out::Live(ToLive::HangUp) => lines.push((0, json!("hang up"))),
                Out::Frame(v) => self.view = Some(*v),
                Out::Lights(l) => self.lights = Some(l),
                Out::Save(v) => self.saved.push(v),
                Out::Setup(s) => self.setups.push(s),
                Out::Table(t) => self.tables.push(*t),
                Out::Part(p) => self.parts.push(p),
            }
        }
        if let Some((id, set)) = own {
            // it speaks of the notes again
            self.looks += usize::from(
                ["notes", "clip_id"].iter().any(|k| !set[*k].is_null())
                    && !(set["notes"].is_null() && self.own["notes"].is_null()),
            );
            for (k, v) in set.as_object().unwrap().iter().filter(|(k, _)| !["ns", "cmd"].contains(&k.as_str())) {
                self.own[k] = v.clone();
            }
            if self.slow {
                lines.push((id, set));
                return lines;
            }
            lines.extend(self.all(Msg::Live(LiveMsg::Line(json!({"id": id, "ok": true, "data": null})))));
            if !set["window"].is_null() {
                lines.extend(self.send_window().into_iter().map(|v| (0, v)));
            }
        }
        lines
    }

    fn live(&mut self, m: LiveMsg) -> Vec<Value> {
        self.on(Msg::Live(m))
    }

    fn topic(&mut self, name: &str, data: Value) -> Vec<Value> {
        self.live(LiveMsg::Line(json!({"topic": name, "data": data})))
    }

    fn answer(&mut self, id: u64, data: Value) -> Vec<Value> {
        self.live(LiveMsg::Line(json!({"id": id, "ok": true, "data": data})))
    }

    fn send_window(&mut self) -> Vec<Value> {
        let Some((tracks, scenes)) = self.size else {
            return vec![];
        };
        let w = window(&self.own["window"], tracks, scenes);
        self.topic("own.window", w)
    }

    fn set(&mut self, n: usize, scenes: usize) {
        self.size = Some((n, scenes));
        self.topic("tracks", tracks(n, 2));
        self.send_window();
        self.topic("transport", transport());
    }

    fn press(&mut self, i: impl Into<Input>) -> Vec<Value> {
        self.on(Msg::Input(i.into()))
    }

    fn press_all(&mut self, i: impl Into<Input>) -> Vec<(u64, Value)> {
        self.all(Msg::Input(i.into()))
    }

    fn release(&mut self, b: Button) -> Vec<Value> {
        self.press(Input::Release(b))
    }

    fn wait(&mut self, ms: u64) -> Vec<Value> {
        self.wait_all(ms).into_iter().map(|(_, v)| v).collect()
    }

    fn wait_all(&mut self, ms: u64) -> Vec<(u64, Value)> {
        self.now += Duration::from_millis(ms);
        self.all(Msg::Tick)
    }

    /// The numbers of these questions.
    fn asked(sent: &[(u64, Value)], cmd: &str) -> Vec<u64> {
        sent.iter().filter(|s| s.1["cmd"] == cmd).map(|s| s.0).collect()
    }

    fn pad(&self, track: usize, row: usize) -> u8 {
        self.lights.as_ref().unwrap().pads[(7 - row) * 8 + track]
    }

    fn button(&self, cc: u8) -> u8 {
        self.lights.as_ref().unwrap().buttons.iter().find(|b| b.0 == cc).unwrap().1
    }

    /// The place, by which scene and track a scene button and a stopped track name.
    fn place(&mut self) -> (usize, usize) {
        let number = |v: &Value, first: usize| v.as_str().unwrap().strip_prefix("id:").unwrap().parse::<usize>().unwrap() - first;
        let scene = number(&self.press(Button::Scene(0))[0]["scene"], SCENE);
        self.press(Button::StopClip);
        let track = number(&self.press(pad(0, 0))[0]["track"], TRACK);
        self.release(Button::StopClip);
        (track, scene)
    }
}

const ALL: [&str; 5] = ["own.window", "own.track", "own.clip", "tracks", "transport"];
const PAD: Input = pad(0, 0);

const fn pad(col: u8, row: u8) -> Input {
    Input::Pad { col, row, velocity: 100 }
}
