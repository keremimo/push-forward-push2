use super::*;
use crate::lights::{Lights, dim, nearest};
use crate::power::Power;
use push_app::script::ToLive;
use serde_json::json;

const RED: u32 = 0xFF_4032;

/// 12 tracks, 10 scenes. Clips: track 0 scene 0 plays, track 1 scene 0 stands, track 2 scene 0 is queued, track 3
/// scene 0 records, track 11 scene 9 stands.
fn session(tracks: usize, scenes: usize) -> Value {
    let cell = |s: usize, t: usize| match (t, s) {
        (0, 0) => json!([RED, "x", 1, 4.0]),
        (1, 0) => json!([RED, "x", 0, 4.0]),
        (2, 0) => json!([RED, "x", 2, 4.0]),
        (3, 0) => json!([RED, "x", 3, 4.0]),
        (11, 9) => json!([RED, "y", 0, 4.0]),
        _ => json!(0),
    };
    json!({
        "tracks": vec![json!({}); tracks], "scenes": vec![json!({}); scenes],
        "grid": (0..scenes).map(|s| (0..tracks).map(|t| cell(s, t)).collect::<Vec<_>>()).collect::<Vec<_>>(),
        "total_tracks": tracks, "total_scenes": scenes
    })
}

fn mixer(v: f64, min: f64) -> Value {
    json!({"v": v, "min": min, "max": 1.0, "display": "live says"})
}

fn tracks(n: usize, sends: usize) -> Value {
    let track = |i: usize| {
        json!({"ref": i, "name": format!("{}-Track", i + 1), "color": RED, "mute": i == 2, "solo": false,
               "volume": mixer(0.85, 0.), "pan": mixer(0., -1.), "sends": vec![mixer(0.5, 0.); sends]})
    };
    json!({"tracks": (0..n).map(track).collect::<Vec<_>>(),
           "master": {"name": "Main", "color": 0, "volume": mixer(0.5, 0.), "pan": mixer(0., -1.), "sends": []}})
}

fn transport() -> Value {
    json!({"playing": false, "tempo": 120.0, "metronome": true, "session_record": false, "record_mode": true})
}

struct Bench {
    ui: Ui,
    now: Duration,
    view: Option<View>,
    lights: Option<Lights>,
    saved: Vec<Value>,
}

impl Bench {
    fn new(saved: &Value) -> Self {
        Self { ui: Ui::new(saved), now: Duration::from_secs(100), view: None, lights: None, saved: vec![] }
    }

    /// Plugged in, Live is there, and has said all.
    fn ready() -> Self {
        let mut b = Self::new(&Value::Null);
        b.live(LiveMsg::Up("0.6.3".into()));
        b.on(Msg::Plugged);
        b.set(12, 10);
        b
    }

    /// What goes to Live, without the numbers.
    fn on(&mut self, m: Msg) -> Vec<Value> {
        self.all(m).into_iter().map(|(_, v)| v).collect()
    }

    /// With the numbers.
    fn all(&mut self, m: Msg) -> Vec<(u64, Value)> {
        let mut lines = vec![];
        for o in self.ui.on(m, self.now) {
            match o {
                Out::Live(ToLive::Line(mut v)) => {
                    let id = v["id"].as_u64().unwrap();
                    v.as_object_mut().unwrap().remove("id");
                    lines.push((id, v));
                }
                Out::Live(ToLive::HangUp) => lines.push((0, json!("hang up"))),
                Out::Frame(v) => self.view = Some(v),
                Out::Lights(l) => self.lights = Some(l),
                Out::Save(v) => self.saved.push(v),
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

    fn set(&mut self, n: usize, scenes: usize) {
        self.topic("tracks", tracks(n, 2));
        self.topic("session", session(n, scenes));
        self.topic("transport", transport());
    }

    fn press(&mut self, i: Input) -> Vec<Value> {
        self.on(Msg::Input(i))
    }

    fn wait(&mut self, ms: u64) -> Vec<Value> {
        self.now += Duration::from_millis(ms);
        self.on(Msg::Tick)
    }

    fn pad(&self, track: usize, row: usize) -> u8 {
        self.lights.as_ref().unwrap().pads[(7 - row) * 8 + track]
    }

    fn button(&self, cc: u8) -> u8 {
        self.lights.as_ref().unwrap().buttons.iter().find(|b| b.0 == cc).unwrap().1
    }

    /// The place, by which scene and track a scene button and a stopped track name.
    fn place(&mut self) -> (u64, u64) {
        let scene = self.press(Input::Scene(0))[0]["scene"].as_u64().unwrap();
        self.press(Input::Stop(true));
        let track = self.press(Input::Pad { track: 0, row: 0 })[0]["track"].as_u64().unwrap();
        self.press(Input::Stop(false));
        (track, scene)
    }
}

const ALL: [&str; 3] = ["session", "tracks", "transport"];
const PAD: Input = Input::Pad { track: 0, row: 0 };

#[test]
fn topics_run_only_while_a_push_2_is_there() {
    let mut b = Bench::new(&Value::Null);
    assert_eq!(b.live(LiveMsg::Up("0.6.3".into())), [] as [Value; 0]);
    assert_eq!(b.on(Msg::Plugged), [json!({"cmd": "subscribe", "topics": ALL})]);
    assert_eq!(b.on(Msg::Tick), [] as [Value; 0]);
    assert_eq!(b.on(Msg::Unplugged), [json!({"cmd": "unsubscribe", "topics": ALL})]);
}

#[test]
fn a_pad_starts_its_clip() {
    let mut b = Bench::ready();
    assert_eq!(b.press(PAD), [json!({"ns": "session", "cmd": "fire_clip", "track": 0, "scene": 0})]);
    assert_eq!(b.press(Input::Pad { track: 5, row: 5 }), [] as [Value; 0]); // empty
    b.press(Input::Shift(true));
    b.press(Input::Arrow(Dir::Right));
    b.press(Input::Arrow(Dir::Down));
    b.press(Input::Shift(false));
    assert_eq!(b.press(Input::Pad { track: 7, row: 7 }), [json!({"ns": "session", "cmd": "fire_clip", "track": 11, "scene": 9})]);
}

#[test]
fn scenes_and_stop() {
    let mut b = Bench::ready();
    assert_eq!(b.press(Input::Scene(7)), [json!({"ns": "session", "cmd": "fire_scene", "scene": 7})]);
    assert_eq!(b.press(Input::Stop(true)), [] as [Value; 0]);
    assert_eq!(b.press(Input::Pad { track: 5, row: 5 }), [json!({"ns": "track", "cmd": "stop", "track": 5})]);
    b.press(Input::Stop(false));
    b.press(Input::Shift(true));
    assert_eq!(b.press(Input::Stop(true)), [json!({"ns": "session", "cmd": "stop_all"})]);
    b.press(Input::Stop(false));
    b.set(2, 1);
    assert_eq!(b.press(Input::Scene(1)), [] as [Value; 0]); // there is none
    b.press(Input::Shift(false));
    b.press(Input::Stop(true));
    assert_eq!(b.press(Input::Pad { track: 2, row: 0 }), [] as [Value; 0]);
}

#[test]
fn arrows_move_the_place_and_stop_at_the_end() {
    let mut b = Bench::ready();
    b.press(Input::Arrow(Dir::Right));
    b.press(Input::Arrow(Dir::Down));
    assert_eq!(b.place(), (1, 1));
    b.press(Input::Shift(true));
    b.press(Input::Arrow(Dir::Right));
    b.press(Input::Arrow(Dir::Down));
    b.press(Input::Shift(false));
    assert_eq!(b.place(), (4, 2));
    b.press(Input::Arrow(Dir::Right));
    assert_eq!(b.place(), (4, 2));
    b.press(Input::Shift(true));
    b.press(Input::Arrow(Dir::Left));
    b.press(Input::Arrow(Dir::Up));
    b.press(Input::Shift(false));
    b.press(Input::Arrow(Dir::Left));
    assert_eq!(b.place(), (0, 0));
}

#[test]
fn the_transport() {
    let mut b = Bench::ready();
    let t = |cmd: &str| json!({"ns": "transport", "cmd": cmd});
    assert_eq!(b.press(Input::Play), [t("play_toggle")]);
    assert_eq!(b.press(Input::Record), [json!({"ns": "transport", "cmd": "set", "session_record": true})]);
    assert_eq!(b.press(Input::Undo), [t("undo")]);
    assert_eq!(b.press(Input::Metronome), [json!({"ns": "transport", "cmd": "set", "metronome": false})]);
    assert_eq!(b.press(Input::Tap), [t("tap_tempo")]);
    b.press(Input::Shift(true));
    assert_eq!(b.press(Input::Record), [json!({"ns": "transport", "cmd": "set", "record_mode": false})]);
    assert_eq!(b.press(Input::Undo), [t("redo")]);
}

#[test]
fn tempo_and_master() {
    let mut b = Bench::ready();
    let tempo = |v: f64| json!({"ns": "transport", "cmd": "set_tempo", "v": v});
    let sent = b.all(Msg::Input(Input::Tempo(2)));
    assert_eq!(sent[0].1, tempo(122.));
    assert_eq!(b.view.as_ref().unwrap().tempo, 122.);
    b.answer(sent[0].0, Value::Null);
    b.press(Input::Shift(true));
    assert_eq!(b.press(Input::Tempo(-5)), [tempo(121.5)]);
    b.press(Input::Shift(false));
    b.wait(1000);
    b.topic("transport", json!({"tempo": 998.0}));
    b.wait(600);
    assert_eq!(b.press(Input::Tempo(60)), [tempo(999.)]);
    assert_eq!(b.press(Input::Master(2)), [json!({"ns": "track", "cmd": "set", "track": "master", "volume": 0.51})]);
}

#[test]
fn what_clips_do_shows_on_the_pads() {
    let mut b = Bench::ready();
    let (red, dark) = (nearest(RED), dim(nearest(RED)));
    let mut seen = vec![];
    for _ in 0..8 {
        seen.push([b.pad(0, 0), b.pad(1, 0), b.pad(2, 0), b.pad(3, 0), b.pad(4, 0)]);
        b.wait(125);
    }
    let playing: Vec<_> = seen.iter().map(|s| s[0]).collect();
    assert_eq!(playing, [red, red, red, red, dark, dark, dark, dark]);
    assert!(seen.iter().all(|s| s[1] == red && s[3] == 127 && s[4] == 0));
    assert_eq!(seen.iter().map(|s| s[2]).collect::<Vec<_>>(), [red, 0, red, 0, red, 0, red, 0]);
}

#[test]
fn a_pad_that_was_pressed_blinks_until_live_says_more() {
    let mut b = Bench::ready();
    let queued = Input::Pad { track: 1, row: 0 };
    b.press(queued);
    b.wait(125);
    assert_eq!(b.pad(1, 0), 0);
    b.topic("session", session(12, 10));
    assert_ne!(b.pad(1, 0), 0);
    // Live says nothing if nothing changed
    b.press(queued);
    assert_eq!(b.pad(1, 0), 0);
    b.wait(1000);
    assert_ne!(b.pad(1, 0), 0);
}

#[test]
fn buttons_show_what_is_on() {
    let mut b = Bench::ready();
    let (metronome, play, record, up, right) = (9, 85, 86, 46, 45);
    assert!(b.button(metronome) > b.button(3));
    assert_ne!(b.button(play), nearest(0x00_FF00));
    assert_eq!(b.button(record), 127); // arrangement record
    assert_eq!(b.button(up), 0); // no way
    assert_ne!(b.button(right), 0);
    b.topic("transport", json!({"playing": true}));
    assert_eq!(b.button(play), nearest(0x00_FF00));
    assert_ne!(b.button(record), 127);
    assert_ne!(b.button(43), 0);
    b.set(2, 1);
    assert_eq!((b.button(42), b.button(right)), (0, 0)); // no second scene
}

#[test]
fn nothing_is_held_after_a_new_plug() {
    let mut b = Bench::ready();
    for held in [Input::Shift(true), Input::Stop(true), Input::Mute(true), Input::Solo(true)] {
        b.press(held);
    }
    b.on(Msg::Unplugged);
    assert_eq!(b.press(PAD), [] as [Value; 0]);
    (b.view, b.lights) = (None, None);
    b.on(Msg::Plugged);
    assert!(b.view.is_some() && b.lights.is_some()); // it was dark
    b.set(12, 10);
    assert_eq!(b.press(PAD)[0]["cmd"], "fire_clip"); // not a stop
    b.press(Input::Arrow(Dir::Right));
    assert_eq!(b.place(), (1, 0));
}

#[test]
fn a_smaller_set_moves_the_place_back() {
    let mut b = Bench::ready();
    b.press(Input::Shift(true));
    b.press(Input::Arrow(Dir::Right));
    b.press(Input::Arrow(Dir::Down));
    b.press(Input::Shift(false));
    b.set(2, 1);
    assert_eq!(b.place(), (0, 0));
    b.topic("session", session(0, 0));
    b.press(PAD);
    b.press(Input::Arrow(Dir::Right));
    b.set(12, 10);
    assert_eq!(b.place(), (0, 0));
}

#[test]
fn live_goes_and_comes_back() {
    let mut b = Bench::ready();
    b.live(LiveMsg::Lost);
    assert_eq!(b.view.as_ref().unwrap().body, Body::Say("LIVE IS NOT THERE"));
    assert_eq!(b.lights.as_ref().unwrap().pads, [0; 64]);
    assert!(b.lights.as_ref().unwrap().buttons.iter().all(|l| l.1 == 0));
    for i in [PAD, Input::Play, Input::Tempo(1), Input::Master(1), Input::Knob { n: 0, steps: 1 }, Input::Lower(0)] {
        assert_eq!(b.press(i), [] as [Value; 0]);
    }
    b.live(LiveMsg::Up("0.5.0".into()));
    assert_eq!(b.view.as_ref().unwrap().body, Body::Say("UPDATE PUSHFORWARD, THEN RESTART LIVE"));
    assert_eq!(b.press(PAD), [] as [Value; 0]);
    assert_eq!(b.live(LiveMsg::Up("0.6.3".into())), [json!({"cmd": "subscribe", "topics": ALL})]);
    b.set(12, 10);
    assert_eq!(b.press(PAD).len(), 1);
}

#[test]
fn a_live_that_hangs_counts_as_gone() {
    let mut b = Bench::ready();
    let mut lines = vec![];
    for _ in 0..100 {
        lines.extend(b.wait(100));
    }
    assert_eq!(lines, [json!({"cmd": "hello"}), json!("hang up")]);
    assert_eq!(b.view.as_ref().unwrap().body, Body::Say("LIVE IS NOT THERE"));
}

#[test]
fn only_changes_go_out() {
    let mut b = Bench::ready();
    b.topic("session", json!({})); // no clip that blinks
    b.on(Msg::Tick);
    (b.view, b.lights) = (None, None);
    b.on(Msg::Tick);
    assert!(b.view.is_none() && b.lights.is_none());
}

#[test]
fn the_place_is_kept() {
    let mut b = Bench::ready();
    assert_eq!(b.saved, [] as [Value; 0]);
    b.press(Input::Arrow(Dir::Right));
    b.press(Input::Arrow(Dir::Down));
    b.press(Input::Device);
    assert_eq!(b.saved.len(), 3);
    let last = b.saved.pop().unwrap();
    assert_eq!(last, json!({"page": "device", "track": 1, "scene": 1, "knobs": 0}));
    let mut b = Bench::new(&last);
    b.live(LiveMsg::Up("0.6.3".into()));
    b.on(Msg::Plugged);
    b.set(12, 10);
    assert_eq!(b.place(), (1, 1));
    assert_eq!(b.saved, [] as [Value; 0]);
}

#[test]
fn odd_settings_give_the_start_values() {
    let odd = [json!(3), json!({"page": 1, "track": -1, "scene": "x", "knobs": 1.5}), json!([])];
    for v in odd {
        let mut b = Bench::new(&v);
        b.live(LiveMsg::Up("0.6.3".into()));
        b.on(Msg::Plugged);
        b.set(12, 10);
        assert_eq!(b.place(), (0, 0), "{v}");
        assert_eq!(b.saved, [] as [Value; 0], "{v}");
    }
    // far outside: no panic before the Set is there
    let mut b = Bench::new(&json!({"track": u64::MAX, "scene": u64::MAX, "knobs": u64::MAX}));
    b.live(LiveMsg::Up("0.6.3".into()));
    b.on(Msg::Plugged);
    b.topic("tracks", tracks(12, 2));
    b.press(PAD);
    b.set(12, 10);
    assert_eq!(b.place(), (4, 2));
}

fn mix(b: &Bench) -> &MixView {
    match &b.view.as_ref().unwrap().body {
        Body::Mix(m) => m,
        other => panic!("{other:?}"),
    }
}

fn set_track(track: usize, more: Value) -> Value {
    let mut v = json!({"ns": "track", "cmd": "set", "track": track});
    v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    v
}

#[test]
fn upper_buttons_choose_what_the_knobs_do() {
    let mut b = Bench::ready();
    assert_eq!((mix(&b).modes.join(" "), mix(&b).mode), ("Volume Pan Send A Send B".into(), 0));
    for _ in 0..3 {
        b.press(Input::Arrow(Dir::Right));
    }
    let k = |steps| Input::Knob { n: 3, steps };
    assert_eq!(b.press(k(2)), [set_track(6, json!({"volume": 0.86}))]);
    assert_eq!(b.press(Input::Upper(1)), [] as [Value; 0]);
    assert_eq!(b.press(k(-10)), [set_track(6, json!({"pan": -0.1}))]);
    b.press(Input::Upper(3));
    assert_eq!(b.press(k(2)), [set_track(6, json!({"send": {"index": 1, "value": 0.51}}))]);
    b.press(Input::Upper(4)); // nothing there
    assert_eq!(mix(&b).mode, 3);
    b.topic("tracks", tracks(12, 1));
    assert_eq!(mix(&b).mode, 0);
}

#[test]
fn a_turned_knob_shows_its_value_before_live_says_it() {
    let mut b = Bench::ready();
    let knob = |b: &Bench| mix(b).columns[0].knob.clone().unwrap();
    assert_eq!(knob(&b).text, "live says");
    let sent = b.all(Msg::Input(Input::Knob { n: 0, steps: 10 }));
    assert_eq!((knob(&b).at, knob(&b).text.as_str()), (0.9, "2.0 dB"));
    b.answer(sent[0].0, json!({"changed": ["volume"]}));
    b.topic("tracks", tracks(12, 2)); // still the old value
    assert_eq!(knob(&b).at, 0.9);
    b.wait(600);
    assert_eq!((knob(&b).at, knob(&b).text.as_str()), (0.85, "live says"));
    b.press(Input::Upper(1));
    b.press(Input::Knob { n: 0, steps: -20 });
    assert_eq!((knob(&b).at, knob(&b).text.as_str()), (0.4, "10L"));
    b.press(Input::Upper(2));
    b.press(Input::Knob { n: 0, steps: 20 });
    assert_eq!(knob(&b).text, "-16.0 dB");
}

#[test]
fn a_track_without_a_mixer_has_no_knob() {
    let mut b = Bench::ready();
    let mut v = tracks(3, 0);
    v["tracks"][1] = json!({"name": "2-MIDI", "color": 0});
    b.topic("tracks", v);
    b.topic("session", session(3, 8));
    assert_eq!(mix(&b).columns.len(), 3);
    assert_eq!(mix(&b).columns[1].knob, None);
    for n in [1, 3, 7] {
        assert_eq!(b.press(Input::Knob { n, steps: 1 }), [] as [Value; 0]);
    }
}

#[test]
fn lower_buttons_mute_solo_or_pick() {
    let mut b = Bench::ready();
    b.press(Input::Arrow(Dir::Right));
    b.press(Input::Mute(true));
    assert_eq!(b.press(Input::Lower(1)), [set_track(2, json!({"mute": false}))]); // is muted
    assert_eq!(b.press(Input::Lower(2)), [set_track(3, json!({"mute": true}))]);
    b.press(Input::Mute(false));
    b.press(Input::Solo(true));
    assert_eq!(b.press(Input::Lower(0)), [set_track(1, json!({"solo": true}))]);
    b.press(Input::Solo(false));
    assert_eq!(b.press(Input::Lower(2)), [] as [Value; 0]);
    let picked: Vec<_> = mix(&b).columns.iter().map(|c| c.track.picked).collect();
    assert_eq!(picked, [false, false, true, false, false, false, false, false]);
    let muted: Vec<_> = mix(&b).columns.iter().map(|c| c.track.mute).collect();
    assert_eq!(muted[..3], [false, false, true]); // at once
    b.set(2, 1);
    b.press(Input::Mute(true));
    assert_eq!(b.press(Input::Lower(5)), [] as [Value; 0]);
}

#[test]
fn the_track_of_the_push_3_is_marked_until_one_is_picked() {
    let mut b = Bench::ready();
    let mut v = tracks(12, 2);
    v["selected"] = 4.into();
    b.topic("tracks", v.clone());
    let picked = |b: &Bench| mix(b).columns.iter().position(|c| c.track.picked);
    assert_eq!(picked(&b), Some(4));
    b.press(Input::Lower(1));
    b.topic("tracks", v);
    assert_eq!(picked(&b), Some(1));
}

const DEVICES: [&str; 3] = ["Serum 2", "EQ Eight", "Reverb"];

fn param(i: usize) -> Value {
    json!({"i": i, "name": if i == 0 { "Device On".into() } else { format!("P{i}") }, "v": 0.5, "min": 0.0, "max": 1.0,
           "display": format!("{i} %"), "quantized": false, "enabled": true})
}

fn device(track: usize, device: usize, name: &str, params: usize) -> Value {
    json!({"track": track, "device": device, "name": name, "total": params,
           "params": (0..params).map(param).collect::<Vec<_>>()})
}

fn names(names: &[&str]) -> Value {
    json!({"devices": names.iter().enumerate().map(|(i, n)| json!({"i": i, "name": n})).collect::<Vec<_>>()})
}

fn page(b: &Bench) -> &DeviceView {
    match &b.view.as_ref().unwrap().body {
        Body::Device(d) => d,
        other => panic!("{other:?}"),
    }
}

fn knobs(b: &Bench) -> String {
    page(b).knobs.iter().map(|k| k.name.as_str()).collect::<Vec<_>>().join(" ")
}

fn error(id: u64, code: &str) -> LiveMsg {
    LiveMsg::Line(json!({"id": id, "ok": false, "error": code}))
}

impl Bench {
    /// The Device page, with the first device of track 0 selected on the Push 3.
    fn following() -> Self {
        let mut b = Self::ready();
        let mut v = tracks(12, 2);
        v["selected"] = 0.into();
        b.topic("tracks", v);
        let sent = b.all(Msg::Input(Input::Device));
        assert_eq!(sent[0].1, json!({"cmd": "subscribe", "topics": ["device"]}));
        assert_eq!(sent[1].1, json!({"ns": "device", "cmd": "list", "track": 0}));
        b.answer(sent[1].0, names(&DEVICES));
        b.topic("device", device(0, 0, "Serum 2", 20));
        b
    }

    /// Device 1 of track 0, picked here. The number of the open question for its parameters.
    fn locked() -> (Self, u64) {
        let mut b = Self::following();
        let sent = b.all(Msg::Input(Input::Upper(1)));
        let want = [
            json!({"cmd": "unsubscribe", "topics": ["device"]}),
            json!({"ns": "device", "cmd": "params", "track": 0, "device": 1, "offset": 0, "count": 128}),
        ];
        assert_eq!(sent.iter().map(|s| s.1.clone()).collect::<Vec<_>>(), want);
        (b, sent[1].0)
    }

    /// The numbers of these questions.
    fn asked(sent: &[(u64, Value)], cmd: &str) -> Vec<u64> {
        sent.iter().filter(|s| s.1["cmd"] == cmd).map(|s| s.0).collect()
    }

    fn wait_all(&mut self, ms: u64) -> Vec<(u64, Value)> {
        self.now += Duration::from_millis(ms);
        self.all(Msg::Tick)
    }
}

#[test]
fn the_device_page_follows_the_push_3() {
    let mut b = Bench::following();
    let p = page(&b);
    assert_eq!((p.devices.join(","), p.picked, p.locked), (DEVICES.join(","), Some(0), false));
    assert_eq!((p.bank, p.banks), (0, 3)); // 19 without "Device On"
    assert_eq!(knobs(&b), "P1 P2 P3 P4 P5 P6 P7 P8");
    assert_eq!(
        b.press(Input::Knob { n: 2, steps: 2 }),
        [json!({"ns": "device", "cmd": "set_param", "track": 0, "device": 0, "index": 3, "value": 0.51})]
    );
    b.topic("device", device(4, 1, "Drums", 3));
    assert_eq!((knobs(&b).as_str(), page(&b).banks), ("P1 P2", 1));
    // away from the page: no topic
    assert_eq!(b.press(Input::Mix), [json!({"cmd": "unsubscribe", "topics": ["device"]})]);
}

#[test]
fn the_names_of_the_devices_are_asked_once_a_second() {
    let mut b = Bench::following();
    assert!(Bench::asked(&b.wait_all(999), "list").is_empty());
    let sent = Bench::asked(&b.wait_all(1), "list");
    assert_eq!(sent.len(), 1);
    assert!(Bench::asked(&b.wait_all(1000), "list").is_empty()); // not answered yet
    let again = b.all(Msg::Live(LiveMsg::Line(json!({"id": sent[0], "ok": true, "data": names(&["Other"])}))));
    assert_eq!(page(&b).devices, ["Other"]);
    // another track: at once, and the old answer counts no more
    let old = Bench::asked(&again, "list")[0];
    let mut v = tracks(12, 2);
    v["selected"] = 3.into();
    let new = b.all(Msg::Live(LiveMsg::Line(json!({"topic": "tracks", "data": v}))));
    assert_eq!(new[0].1, json!({"ns": "device", "cmd": "list", "track": 3}));
    assert!(page(&b).devices.is_empty());
    b.answer(old, names(&DEVICES));
    assert!(page(&b).devices.is_empty());
    b.answer(new[0].0, names(&["Drums"]));
    assert_eq!(page(&b).devices, ["Drums"]);
}

#[test]
fn banks_have_eight_and_end() {
    let mut b = Bench::following();
    b.press(Input::Page(Dir::Left));
    assert_eq!(page(&b).bank, 0);
    b.press(Input::Page(Dir::Right));
    assert_eq!(knobs(&b), "P9 P10 P11 P12 P13 P14 P15 P16");
    b.press(Input::Page(Dir::Right));
    b.press(Input::Page(Dir::Right));
    assert_eq!((page(&b).bank, knobs(&b).as_str()), (2, "P17 P18 P19"));
    assert_eq!(b.press(Input::Knob { n: 3, steps: 1 }), [] as [Value; 0]);
    assert_eq!(b.press(Input::Knob { n: 0, steps: 2 })[0]["index"], 17);
    b.topic("device", device(0, 2, "Reverb", 20)); // another device: from its start
    assert_eq!(page(&b).bank, 0);
}

#[test]
fn an_upper_button_locks_a_device() {
    let (mut b, id) = Bench::locked();
    assert!(page(&b).knobs.is_empty() && page(&b).none.is_none()); // not those of the other device
    assert_eq!(b.press(Input::Knob { n: 0, steps: 2 }), [] as [Value; 0]);
    b.answer(id, device(0, 1, "EQ Eight", 5));
    let p = page(&b);
    assert_eq!((p.picked, p.locked, knobs(&b).as_str()), (Some(1), true, "P1 P2 P3 P4"));
    let sent = b.press(Input::Knob { n: 0, steps: 2 });
    let want = json!({"ns": "device", "cmd": "set_param", "track": 0, "device": 1, "index": 1, "value": 0.51});
    assert_eq!(sent, [want]);
    assert_eq!(b.press(Input::Upper(3)), [] as [Value; 0]); // there are 3
    // what the Push 3 does is not our business
    let mut v = tracks(12, 2);
    v["selected"] = 7.into();
    b.topic("tracks", v);
    assert_eq!(page(&b).picked, Some(1));
}

#[test]
fn a_locked_device_is_asked_twice_a_second_and_never_two_times_at_once() {
    let (mut b, id) = Bench::locked();
    b.wait_all(100);
    b.answer(id, device(0, 1, "EQ Eight", 5));
    assert!(Bench::asked(&b.wait_all(399), "params").is_empty());
    let id = Bench::asked(&b.wait_all(1), "params");
    assert_eq!(id.len(), 1);
    assert!(Bench::asked(&b.wait_all(600), "params").is_empty());
    b.answer(id[0], device(0, 1, "EQ Eight", 5));
    b.press(Input::Mix);
    assert!(Bench::asked(&b.wait_all(2000), "params").is_empty());
}

#[test]
fn a_lower_button_locks_the_first_device_of_a_track() {
    let mut b = Bench::following();
    b.press(Input::Arrow(Dir::Right));
    let sent = b.all(Msg::Input(Input::Lower(2)));
    let list = Bench::asked(&sent, "list");
    assert_eq!(sent.last().unwrap().1, json!({"ns": "device", "cmd": "list", "track": 3}));
    assert!(sent.iter().all(|s| s.1["cmd"] != "select"));
    let sent = b.live(LiveMsg::Line(json!({"id": list[0], "ok": true, "data": names(&["Kick"])})));
    assert_eq!(sent, [json!({"ns": "device", "cmd": "params", "track": 3, "device": 0, "offset": 0, "count": 128})]);
    assert!(page(&b).tracks[2].picked && page(&b).locked);
    // a track with nothing on it
    let list = Bench::asked(&b.all(Msg::Input(Input::Lower(4))), "list");
    b.answer(list[0], names(&[]));
    assert!(Bench::asked(&b.wait_all(600), "params").is_empty());
    assert_eq!((page(&b).knobs.len(), page(&b).picked, page(&b).locked, page(&b).none), (0, None, true, Some("NO DEVICE")));
}

#[test]
fn shift_and_device_follow_again() {
    let (mut b, id) = Bench::locked();
    b.answer(id, device(0, 1, "EQ Eight", 5));
    b.press(Input::Shift(true));
    assert_eq!(b.press(Input::Device), [json!({"cmd": "subscribe", "topics": ["device"]})]);
    assert!(page(&b).knobs.is_empty() && !page(&b).locked);
    b.topic("device", device(0, 0, "Serum 2", 20));
    assert_eq!((page(&b).locked, page(&b).picked), (false, Some(0)));
}

#[test]
fn no_device() {
    let mut b = Bench::following();
    assert!(page(&b).none.is_none());
    for (what, name, say) in [
        (json!(0), "", "NO DEVICE"),
        (json!(0), "Simpler", "NOT HERE: IN A RACK"),
        (json!("return:0"), "Reverb", "NOT HERE: RETURN OR MASTER"),
        (json!("master"), "", "NO DEVICE"),
    ] {
        b.topic("device", json!({"track": what, "device": -1, "name": name}));
        assert_eq!(page(&b).none, Some(say));
    }
    b.topic("device", json!({"track": 0, "device": -1}));
    assert_eq!((page(&b).knobs.len(), page(&b).picked, page(&b).banks), (0, None, 0));
    assert_eq!(b.press(Input::Knob { n: 0, steps: 1 }), [] as [Value; 0]);
}

/// The names in Live move with their tracks and devices: a knob must never turn the one that came in their place.
#[test]
fn a_locked_device_that_is_gone_is_let_go() {
    let let_go = |what: &str, act: &dyn Fn(&mut Bench, u64)| {
        let (mut b, id) = Bench::locked();
        b.answer(id, device(0, 1, "EQ Eight", 5));
        let id = Bench::asked(&b.wait_all(500), "params")[0];
        b.press(Input::Knob { n: 0, steps: 2 });
        b.press(Input::Knob { n: 0, steps: 2 }); // waits
        act(&mut b, id);
        assert!(!page(&b).locked, "{what}");
        assert!(page(&b).knobs.is_empty(), "{what}");
        assert!(Bench::asked(&b.wait_all(1000), "set_param").is_empty(), "{what}");
    };
    let_go("another device in its place", &|b, id| drop(b.answer(id, device(0, 1, "Reverb", 9))));
    let_go("no such device", &|b, id| drop(b.live(error(id, "bad_device"))));
    let_go("no such track", &|b, id| drop(b.live(error(id, "bad_track"))));
    let_go("another track in its place", &|b, _| {
        let mut v = tracks(12, 2);
        v["tracks"][0]["name"] = "New".into();
        b.topic("tracks", v);
    });
    let_go("fewer tracks", &|b, _| drop(b.topic("tracks", tracks(0, 0))));
    let list = |b: &mut Bench, first: &[&str], then: &[&str]| {
        let id = Bench::asked(&b.wait_all(1000), "list")[0];
        b.answer(id, names(first));
        let id = Bench::asked(&b.wait_all(1000), "list")[0];
        b.answer(id, names(then));
    };
    // Live knows devices only by their place: with twins, only the length and the order say it
    let_go("deleted, and a twin came up", &|b, _| list(b, &["Serum 2", "EQ Eight", "EQ Eight"], &["Serum 2", "EQ Eight"]));
    let_go("another order in front of it", &|b, _| {
        list(b, &["Serum 2", "EQ Eight", "EQ Eight"], &["Reverb", "EQ Eight", "EQ Eight"])
    });
    let_go("its track is deleted, and a twin came up", &|b, _| {
        let mut v = tracks(12, 2);
        v["tracks"][1]["name"] = "1-Track".into();
        b.topic("tracks", v.clone());
        v["tracks"].as_array_mut().unwrap().remove(0);
        b.topic("tracks", v);
    });
    let_go("the list has another name", &|b, _| {
        let id = Bench::asked(&b.wait_all(1000), "list")[0];
        b.answer(id, names(&["Serum 2", "Reverb"]));
    });
}

#[test]
fn the_answer_of_a_turned_knob_has_the_new_words() {
    let mut b = Bench::following();
    let id = b.all(Msg::Input(Input::Knob { n: 0, steps: 20 }))[0].0;
    let mut p = param(1);
    (p["v"], p["display"]) = (0.6.into(), "9 kHz".into());
    b.answer(id, p);
    assert_eq!((page(&b).knobs[0].text.as_str(), page(&b).knobs[0].at), ("9 kHz", 0.6));
}

#[test]
fn a_lock_outlives_a_loose_cable_but_not_live() {
    let (mut b, _) = Bench::locked();
    b.on(Msg::Unplugged);
    b.on(Msg::Plugged);
    b.set(12, 10);
    assert!(page(&b).locked && page(&b).knobs.is_empty());
    b.live(LiveMsg::Lost);
    b.live(LiveMsg::Up("0.6.3".into()));
    b.set(12, 10);
    assert!(!page(&b).locked);
}

#[test]
fn on_usb_power_the_buttons_only_glow_and_the_screen_says_why() {
    let mut b = Bench::ready();
    let (metronome, tap) = (9, 3);
    b.on(Msg::Power(Power::Own));
    assert_eq!((b.button(metronome), b.button(tap)), (127, 14));
    assert_eq!(b.view.as_ref().unwrap().note, None);
    b.on(Msg::Power(Power::Usb));
    assert_eq!((b.button(metronome), b.button(tap)), (40, 6));
    assert_eq!(b.view.as_ref().unwrap().note, Some("DIM: USB POWER ONLY"));
    b.wait(4000);
    b.on(Msg::Power(Power::Usb)); // asked again and again
    b.wait(999);
    assert!(b.view.as_ref().unwrap().note.is_some());
    b.wait(1);
    assert_eq!(b.view.as_ref().unwrap().note, None);
    // after a new plug it is said again
    b.on(Msg::Unplugged);
    b.on(Msg::Plugged);
    b.on(Msg::Power(Power::Usb));
    assert!(b.view.as_ref().unwrap().note.is_some());
}

#[test]
fn until_we_know_it_is_usb_power() {
    let b = Bench::ready();
    assert_eq!(b.button(3), 6);
    assert_eq!(b.view.as_ref().unwrap().note, None);
}

#[test]
fn the_screen_says_why_the_lights_are_off() {
    let mut b = Bench::ready();
    b.on(Msg::Dark(true));
    b.on(Msg::Power(Power::Usb));
    assert_eq!(b.view.as_ref().unwrap().note, Some("LIGHTS OFF: PLUG IN ITS POWER SUPPLY"));
    b.wait(20_000);
    assert!(b.view.as_ref().unwrap().note.is_some());
    b.on(Msg::Dark(false));
    assert_eq!(b.view.as_ref().unwrap().note, None);
}

/// Live's topic of the tracks is up to 2 s old, longer than the hand's pause.
#[test]
fn a_knob_goes_on_from_the_value_that_live_took() {
    let mut b = Bench::ready();
    let turn = |b: &mut Bench, i: Input| {
        b.on(Msg::Input(i));
        b.wait_all(1000)
    };
    for (i, key, first, second) in [
        (Input::Knob { n: 0, steps: 20 }, "volume", 0.95, 1.0),
        (Input::Master(20), "volume", 0.6, 0.7),
        (Input::Tempo(3), "v", 123., 126.),
    ] {
        let sent = b.all(Msg::Input(i));
        assert_eq!(sent[0].1[key], first);
        b.answer(sent[0].0, json!({"changed": ["volume"]}));
        turn(&mut b, Input::Shift(false));
        let sent = b.all(Msg::Input(i));
        assert_eq!(sent[0].1[key], second, "{i:?}");
        b.answer(sent[0].0, json!({"changed": ["volume"]}));
    }
    let words = &mix(&b).columns[0].knob.as_ref().unwrap().text;
    assert_eq!(words, "6.0 dB");
}

#[test]
fn a_value_that_live_refused_is_not_kept() {
    let mut b = Bench::ready();
    let sent = b.all(Msg::Input(Input::Knob { n: 0, steps: 20 }));
    b.live(error(sent[0].0, "bad_track"));
    b.wait(1000);
    assert_eq!(mix(&b).columns[0].knob.as_ref().unwrap().text, "live says");
}

#[test]
fn two_fast_presses_are_on_and_off() {
    let mut b = Bench::ready();
    b.press(Input::Mute(true));
    let on = b.all(Msg::Input(Input::Lower(0)));
    assert!(mix(&b).columns[0].track.mute); // shown before Live says it
    let off = b.all(Msg::Input(Input::Lower(0)));
    assert_eq!((&on[0].1["mute"], &off[0].1["mute"]), (&json!(true), &json!(false)));
    // what Live said before it had the press does not count
    let on = b.all(Msg::Input(Input::Lower(0)));
    b.topic("tracks", tracks(12, 2));
    assert!(mix(&b).columns[0].track.mute);
    b.answer(on[0].0, json!({"changed": ["mute"]}));
    b.topic("tracks", tracks(12, 2));
    assert!(!mix(&b).columns[0].track.mute);
    b.press(Input::Mute(false));
    b.press(Input::Solo(true));
    assert_eq!(b.press(Input::Lower(1))[0]["solo"], true);
    assert_eq!(b.press(Input::Lower(1))[0]["solo"], false);
    for (i, key, first) in [(Input::Metronome, "metronome", false), (Input::Record, "session_record", true)] {
        assert_eq!(b.press(i)[0][key], first);
        assert_eq!(b.press(i)[0][key], !first);
    }
    b.press(Input::Shift(true));
    assert_eq!(b.press(Input::Record)[0]["record_mode"], false);
    assert_eq!(b.press(Input::Record)[0]["record_mode"], true);
}

#[test]
fn a_press_that_live_refused_is_taken_back() {
    let mut b = Bench::ready();
    b.press(Input::Mute(true));
    let on = b.all(Msg::Input(Input::Lower(0)));
    b.live(error(on[0].0, "bad_track"));
    assert!(!mix(&b).columns[0].track.mute);
}

/// Much can happen to a device while the Mix page is there.
#[test]
fn back_on_the_device_page_knobs_wait_for_live() {
    let (mut b, id) = Bench::locked();
    b.answer(id, device(0, 1, "EQ Eight", 20));
    b.press(Input::Page(Dir::Right));
    b.press(Input::Mix);
    b.wait(100);
    let asked = b.all(Msg::Input(Input::Device));
    assert!(page(&b).knobs.is_empty() && page(&b).locked);
    assert!(b.press(Input::Knob { n: 0, steps: 2 }).is_empty());
    b.answer(Bench::asked(&asked, "params")[0], device(0, 1, "EQ Eight", 20));
    assert_eq!((page(&b).knobs.len(), page(&b).bank), (8, 1));
}
