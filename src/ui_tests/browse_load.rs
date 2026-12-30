//! The browser: what is loaded, where to, its preview, and a new track.

use super::shelf::{Shelf, own};
use super::*;
use crate::pages::browse::Tone;

const LOAD: Button = Button::Lower(6);
const STAY: Button = Button::Lower(7);
const PREVIEW: Button = Button::Lower(0);

impl Shelf {
    fn place(&self) -> &str {
        &self.page().place.text
    }

    /// What went to Live since the last look, with the name of the item.
    fn sent(&mut self) -> Vec<Value> {
        let mut log = std::mem::take(&mut self.log);
        log.retain(|v| v["ns"] == "browser" || v["cmd"] == "create");
        for v in log.iter_mut().filter(|v| !v["item"].is_null()) {
            v["item"] = self.shop.name(&v["item"]).into();
        }
        log
    }

    /// Live's answer to the last question of this name.
    fn done(&mut self, cmd: &str, data: Result<Value, &str>) {
        let i = self.open.iter().rposition(|(_, v)| v["cmd"] == cmd).unwrap_or_else(|| panic!("no {cmd}: {:?}", self.open));
        let id = self.open.remove(i).0;
        self.answer(id, data);
    }

    fn said(&self) -> Option<&str> {
        self.b.view.as_ref().unwrap().said.as_deref()
    }

    /// What Live says when the own device is this one.
    fn device(&mut self, id: u64, name: &str) {
        self.b.topic("own.device", json!({"id": id, "name": name, "path": [], "params": []}));
    }

    fn lit(&self, b: Button) -> bool {
        self.b.button(b.cc()) > 0
    }
}

fn load_on(name: &str, more: Value) -> Value {
    let mut v = json!({"ns": "browser", "cmd": "load_on", "item": name, "track": "id:100"});
    v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    v
}

fn loaded(id: u64) -> Result<Value, &'static str> {
    Ok(json!({"device_id": id, "track_id": TRACK}))
}

#[test]
fn browse_puts_it_in_place_of_the_picked_device() {
    let mut s = Shelf::new();
    s.walk(&["Instruments", "Analog"]);
    assert_eq!((s.place(), s.page().place.tone), ("REPLACE Operator", Tone::Care));
    s.press(LOAD);
    assert_eq!(s.sent(), [load_on("Analog", json!({"replace": 7}))]);
    assert_eq!((s.place(), s.page().place.tone), ("LOADING Analog", Tone::Busy));
    assert!(!s.lit(LOAD) && !s.lit(STAY));
    s.press(LOAD); // no second one
    s.press(STAY);
    assert_eq!(s.sent(), [] as [Value; 0]);
    s.done("load_on", loaded(20));
    assert!(!s.is_open());
    assert_eq!(s.said(), Some("LOADED ANALOG"));
    assert_eq!((&s.b.own["device_id"], &s.b.own["track"]), (&json!(20), &json!("id:100")));
}

#[test]
fn an_effect_never_goes_in_place_of_an_instrument() {
    let mut s = Shelf::new();
    s.walk(&["Audio Effects", "Reverb"]);
    assert_eq!((s.place(), s.page().place.tone), ("ON 1-Track", Tone::Plain));
    s.press(LOAD);
    assert_eq!(s.sent(), [load_on("Reverb", json!({}))]);
    // what Live does not say what it is: as picked
    let mut s = Shelf::new();
    s.walk(&["Packs"]);
    s.shop.roots.push(s.shop.roots[0].clone());
    s.b.ui.ctx.pick_device(8);
    s.b.on(Msg::Tick);
    s.device(8, "EQ Eight");
    s.press(Button::Arrow(Dir::Up));
    for _ in 0..3 {
        s.arrow(Dir::Up);
    }
    s.arrow(Dir::Right);
    s.run(300);
    assert_eq!((s.picked().as_str(), s.place()), ("Audio Effects > [Echo]", "REPLACE EQ Eight"));
}

#[test]
fn without_a_device_it_goes_on_the_track() {
    let mut s = Shelf::with(Button::Browse, "midi", &[]);
    s.walk(&["Sounds", "Bass", "Warm"]);
    assert_eq!(s.place(), "ON 1-Track");
    s.press(LOAD);
    assert_eq!(s.sent(), [load_on("Warm.adg", json!({}))]);
}

#[test]
fn nothing_is_loaded_before_live_said_where() {
    let mut s = Shelf::new();
    s.walk(&["Instruments", "Analog"]);
    s.b.ui.ctx.pick_track(105);
    s.run(25);
    assert_eq!(s.place(), "...");
    s.press(LOAD);
    assert_eq!((s.sent().len(), s.place()), (0, "LOADING Analog"));
    s.b.topic("own.track", json!({"id": 105, "kind": "midi", "name": "6-Track", "devices": []}));
    s.run(25);
    let mut want = load_on("Analog", json!({}));
    want["track"] = "id:105".into();
    assert_eq!(s.sent(), [want]);
}

#[test]
fn add_device_goes_beside_the_picked_one() {
    let two: &[(u64, &str, u8)] = &[(7, "Operator", 1), (8, "EQ Eight", 2)];
    let mut s = Shelf::with(Button::AddDevice, "midi", two);
    s.walk(&["Audio Effects", "Echo"]);
    assert_eq!(s.place(), "AFTER Operator");
    s.press(LOAD);
    assert_eq!(s.sent(), [load_on("Echo", json!({"after": 7}))]);
    s.done("load_on", loaded(20));
    assert!(!s.is_open());
    // with Shift: before it
    s.device(20, "Echo");
    s.press(Button::Shift);
    s.press(Button::AddDevice);
    s.b.release(Button::Shift);
    s.device(20, "Echo");
    s.run(100);
    assert_eq!(s.place(), "BEFORE Echo");
    s.press(LOAD);
    assert_eq!(s.sent(), [load_on("Echo", json!({"before": 20}))]);
    // Shift in an open one turns it round, and closes nothing
    s.done("load_on", Err("failed"));
    s.press(Button::AddDevice);
    assert_eq!((s.is_open(), s.place()), (true, "AFTER Echo"));

    let mut s = Shelf::with(Button::AddDevice, "midi", &[]);
    s.walk(&["Audio Effects", "Echo"]);
    assert_eq!(s.place(), "ON 1-Track");
}

#[test]
fn a_drum_pad_gets_it() {
    let own = |s: &mut Shelf, rack: u64| {
        s.b.topic(
            "own.track",
            json!({"id": TRACK, "kind": "midi", "name": "x", "drum_rack": rack,
                                      "devices": [{"id": 7, "name": "Kit", "type": 1}, {"id": 8, "name": "EQ", "type": 2}]}),
        );
    };
    let mut s = Shelf::new();
    own(&mut s, 7);
    s.b.ui.ctx.drum_pad = Some((7, 36));
    s.walk(&["Samples", "s0.wav"]);
    assert_eq!(s.place(), "ON PAD C1");
    s.press(STAY);
    assert_eq!(s.sent(), [load_on("s0.wav", json!({"pad": 36}))]);
    s.done("load_on", loaded(30));
    s.run(25);
    s.b.topic(
        "own.device",
        json!({"id": 30, "name": "s0", "params": [], "path": [{"id": 7, "name": "Kit"}, {"id": 9, "name": "s0"}]}),
    );
    assert_eq!(s.place(), "ON PAD C1"); // again there
    // another device is picked, or the pad is of another rack: not the pad
    s.b.ui.ctx.pick_device(8);
    s.run(25);
    s.device(8, "EQ");
    assert_ne!(s.place(), "ON PAD C1");
    s.b.ui.ctx.pick_device(7);
    s.run(25);
    s.device(7, "Kit");
    assert_eq!(s.place(), "ON PAD C1");
    // Shift + Browse: the whole kit
    s.press(Button::Shift);
    s.press(Button::Browse);
    s.b.release(Button::Shift);
    s.run(25);
    assert_eq!(s.place(), "REPLACE Kit");
    s.press(Button::Browse);
    own(&mut s, 77);
    assert_ne!(s.place(), "ON PAD C1");
}

/// The script tried, and Live put it somewhere else. Then nothing was deleted.
#[test]
fn it_says_when_live_put_it_elsewhere() {
    let mut s = Shelf::new();
    s.walk(&["Instruments", "Analog"]);
    assert_eq!(s.place(), "REPLACE Operator");
    s.press(LOAD);
    s.sent();
    s.done("load_on", Ok(json!({"device_id": 30, "track_id": TRACK, "placed": false})));
    assert_eq!(s.said(), Some("LOADED ANALOG, BUT AT ANOTHER PLACE. OPERATOR STAYS"));
    let mut s = Shelf::with(Button::AddDevice, "midi", &[(7, "Operator", 1)]);
    s.walk(&["Audio Effects", "Echo"]);
    s.press(LOAD);
    s.done("load_on", Ok(json!({"device_id": 30, "track_id": TRACK, "placed": false})));
    assert_eq!(s.said(), Some("LOADED ECHO, BUT AT ANOTHER PLACE"));
}

#[test]
fn load_and_stay_is_for_trying_sounds() {
    let mut s = Shelf::with(Button::AddDevice, "midi", &[(7, "Operator", 1)]);
    s.walk(&["Audio Effects", "Echo"]);
    s.press(STAY);
    assert_eq!(s.sent(), [load_on("Echo", json!({"after": 7}))]);
    s.done("load_on", loaded(20));
    s.run(25);
    s.device(20, "Echo");
    assert_eq!((s.is_open(), s.said()), (true, Some("LOADED ECHO")));
    assert_eq!(s.picked(), "Audio Effects > [Reverb]"); // the next one
    assert_eq!(s.place(), "REPLACE Echo"); // what came from here goes again
    s.press(STAY);
    assert_eq!(s.sent(), [load_on("Reverb", json!({"replace": 20}))]);
    s.arrow(Dir::Up); // the hand went on meanwhile: it stays where it is
    s.done("load_on", loaded(21));
    s.run(25);
    s.device(21, "Reverb");
    assert_eq!(s.picked(), "Audio Effects > [Echo]");
    // of another kind: beside it
    s.arrow(Dir::Left);
    s.arrow(Dir::Up);
    s.run(300);
    s.arrow(Dir::Right);
    assert_eq!((s.picked().as_str(), s.place()), ("Instruments > [Analog]", "AFTER Reverb"));
    // opened once more: what came before stays
    s.press(Button::AddDevice);
    s.press(Button::AddDevice);
    s.device(21, "Reverb");
    s.arrow(Dir::Left);
    s.arrow(Dir::Down);
    s.arrow(Dir::Right);
    s.run(200);
    s.arrow(Dir::Right);
    assert_eq!((s.picked().as_str(), s.place()), ("Audio Effects > [Echo]", "AFTER Reverb"));
}

#[test]
fn an_audio_track_takes_no_instruments_and_the_screen_says_why() {
    let mut s = Shelf::with(Button::Browse, "audio", &[(8, "EQ Eight", 2)]);
    s.run(300);
    let dim: Vec<_> = s.page().lists[0].lines.iter().filter(|l| l.dim).map(|l| l.text.as_str()).collect();
    assert_eq!(dim, ["Sounds", "Drums", "Instruments", "MIDI Effects"]);
    s.walk(&["Instruments", "Analog"]);
    assert_eq!((s.place(), s.page().place.tone), ("NO INSTRUMENTS ON AN AUDIO TRACK", Tone::No));
    assert!(!s.lit(LOAD) && !s.lit(STAY));
    s.press(LOAD);
    assert_eq!((s.sent().len(), s.said()), (0, Some("NO INSTRUMENTS ON AN AUDIO TRACK")));
    s.arrow(Dir::Left);
    s.arrow(Dir::Down);
    s.arrow(Dir::Down);
    s.arrow(Dir::Down);
    s.arrow(Dir::Right);
    s.run(300);
    s.arrow(Dir::Down);
    assert_eq!((s.picked().as_str(), s.place()), ("Max for Live > [Max Instrument]", "NO INSTRUMENTS ON AN AUDIO TRACK"));
    // a sample is a clip there, no device goes for it
    s.arrow(Dir::Left);
    s.arrow(Dir::Down);
    s.arrow(Dir::Right);
    s.run(300);
    assert_eq!((s.picked().as_str(), s.place()), ("Samples > [s0.wav]", "CLIP ON 1-Track"));
    s.press(LOAD);
    assert_eq!(s.sent(), [load_on("s0.wav", json!({}))]);
    s.done("load_on", Ok(json!({"device_id": null, "track_id": TRACK})));
    assert_eq!((s.said(), &s.b.own["device_id"]), (Some("LOADED S0.WAV"), &json!(8)));

    for (kind, why) in
        [("return", "NO CLIPS ON A RETURN TRACK"), ("master", "NO CLIPS ON THE MASTER"), ("group", "NO CLIPS ON A GROUP")]
    {
        let mut s = Shelf::with(Button::Browse, kind, &[]);
        s.walk(&["Samples", "s0.wav"]);
        assert_eq!(s.place(), why);
    }
}

/// Live makes one that fits, if we did not know what it is.
#[test]
fn what_live_puts_on_a_new_track_makes_that_one_ours() {
    let mut s = Shelf::with(Button::Browse, "audio", &[]);
    s.walk(&["Packs", "A", "B", "C", "D", "E"]);
    s.press(LOAD);
    s.done("load_on", Ok(json!({"device_id": 40, "track_id": 300})));
    assert_eq!((&s.b.own["track"], &s.b.own["device_id"]), (&json!("id:300"), &json!(40)));
    assert_eq!(s.said(), Some("LOADED E ON A NEW TRACK"));
}

#[test]
fn a_plugin_that_comes_later_takes_no_device_away() {
    let mut s = Shelf::new();
    s.walk(&["Instruments", "Analog"]);
    s.press(LOAD);
    s.done("load_on", Ok(json!({"device_id": null, "track_id": TRACK})));
    assert_eq!(s.said(), Some("LOADED ANALOG, OPERATOR STAYS"));
}

#[test]
fn what_live_refuses_is_said_and_the_page_stays() {
    for (code, line) in [("track_frozen", "THE TRACK IS FROZEN"), ("bad_device", "IT IS NOT THERE ANY MORE")] {
        let mut s = Shelf::new();
        s.walk(&["Instruments", "Analog"]);
        s.press(LOAD);
        s.done("load_on", Err(code));
        assert_eq!((s.is_open(), s.said(), s.place()), (true, Some(line), "REPLACE Operator"));
    }
}

#[test]
fn a_load_of_what_live_forgot_finds_it_first() {
    let mut s = Shelf::new();
    s.walk(&["Instruments", "Analog"]);
    s.press(LOAD);
    s.sent();
    s.shop.forget();
    s.done("load_on", Err("gone"));
    assert_eq!((s.said(), s.place()), (None, "LOADING Analog"));
    s.run(300);
    assert_eq!(s.sent(), [load_on("Analog", json!({"replace": 7}))]);
    s.done("load_on", Err("gone")); // once is enough
    assert_eq!(s.said(), Some("LIVE SAYS NO: GONE"));
    // it is not there any more: nothing else is loaded
    s.press(LOAD);
    s.sent();
    s.shop.forget();
    s.shop.roots.retain(|r| r.name != "Instruments");
    s.done("load_on", Err("gone"));
    s.run(500);
    assert_eq!((s.sent().len(), s.said()), (0, Some("IT IS NOT THERE ANY MORE")));
}

#[test]
fn a_load_ends_well_on_another_page_too() {
    let mut s = Shelf::new();
    s.walk(&["Instruments", "Analog"]);
    s.press(LOAD);
    s.press(Button::Device);
    s.done("load_on", loaded(20));
    assert!(matches!(s.b.view.as_ref().unwrap().body, Body::Device(_)));
    assert_eq!((s.said(), &s.b.own["device_id"]), (Some("LOADED ANALOG"), &json!(20)));
    // but not when another track is ours by now
    let mut s = Shelf::new();
    s.walk(&["Instruments", "Analog"]);
    s.press(LOAD);
    s.b.ui.ctx.pick_track(105);
    s.done("load_on", loaded(20));
    assert_eq!(s.b.own["track"], "id:105");
    assert_ne!(s.b.own["device_id"], 20);
}

#[test]
fn a_lost_live_ends_the_loading() {
    let mut s = Shelf::new();
    s.walk(&["Instruments", "Analog"]);
    s.press(LOAD);
    s.b.live(LiveMsg::Lost);
    s.open.clear();
    s.b.live(LiveMsg::Up("0.7.0".into()));
    s.b.set(12, 10);
    s.b.topic("own.track", own("midi", &[(7, "Operator", 1)]));
    s.device(7, "Operator");
    s.run(500);
    assert_eq!(s.place(), "REPLACE Operator");
}

fn preview(name: &str) -> Value {
    json!({"ns": "browser", "cmd": "preview", "item": name})
}

fn stop() -> Value {
    json!({"ns": "browser", "cmd": "preview_stop"})
}

#[test]
fn a_preview_plays_when_the_hand_rests() {
    let mut s = Shelf::new();
    s.walk(&["Samples", "s0.wav"]);
    assert_eq!((s.sent().len(), s.page().preview), (0, false)); // off at first
    s.press(PREVIEW);
    s.run(25);
    assert_eq!((s.sent(), s.page().preview), (vec![preview("s0.wav")], true));
    assert_eq!(s.b.saved.last().unwrap()["preview"], true);
    for _ in 0..4 {
        s.arrow(Dir::Down);
        s.run(200);
    }
    assert_eq!(s.sent(), [] as [Value; 0]);
    s.run(150);
    assert_eq!(s.sent(), [preview("s4.wav")]);
    s.run(1000);
    assert_eq!(s.sent(), [] as [Value; 0]); // once
    // nothing to hear there
    s.arrow(Dir::Left);
    s.run(350);
    assert_eq!(s.sent(), [stop()]);
    s.arrow(Dir::Right);
    s.run(350);
    s.sent();
    s.press(PREVIEW);
    assert_eq!(s.sent(), [stop()]);
    s.run(500);
    assert_eq!((s.sent().len(), &s.b.saved.last().unwrap()["preview"]), (0, &Value::Null));
}

#[test]
fn a_preview_ends_with_the_page_the_cable_and_a_load() {
    let playing = || {
        let mut s = Shelf::new();
        s.walk(&["Samples", "s0.wav"]);
        s.press(PREVIEW);
        s.run(25);
        assert_eq!(s.sent(), [preview("s0.wav")]);
        s
    };
    let mut s = playing();
    s.press(Button::Mix);
    assert_eq!(s.sent(), [stop()]);
    s.press(Button::Browse); // does not start by itself again
    s.run(500);
    assert_eq!(s.sent(), [] as [Value; 0]);

    let mut s = playing();
    let sent = s.b.all(Msg::Unplugged);
    s.hear(sent);
    assert_eq!(s.sent(), [stop()]);

    let mut s = playing();
    s.press(STAY);
    assert_eq!(s.sent(), [stop(), load_on("s0.wav", json!({"replace": 7}))]);
    s.done("load_on", loaded(20));
    s.run(1000);
    assert_eq!((s.picked().as_str(), s.sent().len()), ("Samples > [s1.wav]", 0)); // that would sound over the new one
}

#[test]
fn a_preview_of_what_live_forgot_comes_quietly_after_all() {
    let mut s = Shelf::new();
    s.walk(&["Samples", "s0.wav"]);
    s.press(PREVIEW);
    s.run(25);
    s.sent();
    s.shop.forget();
    s.done("preview", Err("gone"));
    s.run(500);
    assert_eq!((s.sent(), s.said()), (vec![preview("s0.wav")], None));
    s.done("preview", Err("failed")); // not worth a word
    assert_eq!(s.said(), None);
}

#[test]
fn a_device_has_no_preview() {
    let mut s = Shelf::new();
    s.walk(&["Instruments", "Analog"]);
    s.press(PREVIEW);
    s.run(500);
    assert_eq!(s.sent(), [] as [Value; 0]);
}

#[test]
fn add_track_asks_which_kind_then_browses_for_it() {
    for (n, kind) in [(0, "midi"), (1, "audio"), (2, "return")] {
        let mut s = Shelf::with(Button::AddTrack, "midi", &[(7, "Operator", 1)]);
        s.run(200);
        assert!(s.page().choose);
        assert_eq!([0, 1, 2, 3, 4, 6, 7].map(|n| s.lit(Button::Lower(n))), [true, true, true, true, false, false, false]);
        s.press(Button::Lower(n));
        assert_eq!(s.sent(), [json!({"ns": "track", "cmd": "create", "kind": kind, "after": "id:100"})]);
        assert_eq!(s.place(), "MAKING THE TRACK");
        s.press(Button::Lower(1)); // one at a time
        assert_eq!(s.sent(), [] as [Value; 0]);
        s.done("create", Ok(json!({"tracks": 13, "returns": 1, "id": 300})));
        assert_eq!((&s.b.own["track"], s.page().choose), (&json!("id:300"), false));
        s.b.topic("own.track", json!({"id": 300, "kind": kind, "name": "New", "devices": []}));
        s.run(300);
        assert_eq!(s.picked(), "[Sounds] > Bass");
        s.press(Button::Lower(3)); // it stays
        assert_eq!((s.is_open(), s.sent().len(), &s.b.own["track"]), (false, 0, &json!("id:300")));
        s.press(Button::AddTrack);
        assert!(s.page().choose); // another one
    }
}

#[test]
fn a_track_that_live_does_not_make() {
    let mut s = Shelf::with(Button::AddTrack, "midi", &[]);
    s.press(Button::Lower(2));
    s.done("create", Err("failed"));
    assert_eq!((s.page().choose, s.place(), s.said()), (true, "", Some("LIVE SAYS NO: FAILED")));
    assert!(s.lit(Button::Lower(0)));
}

#[test]
fn knobs_and_arrows_do_nothing_before_the_kind_is_chosen() {
    let mut s = Shelf::with(Button::AddTrack, "midi", &[]);
    s.turn(0, 3);
    s.arrow(Dir::Down);
    s.press(LOAD);
    s.run(300);
    assert_eq!(s.sent(), [] as [Value; 0]);
    s.press(Button::Lower(0));
    s.done("create", Ok(json!({"id": 300})));
    s.run(300);
    assert!(s.picked().starts_with("[Sounds]"));
}
