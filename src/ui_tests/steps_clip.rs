//! The step sequencer and the clip: a new one, one that is recorded, another one, and the Clip page.

use super::steps_live::*;
use super::*;

const NONE: [Value; 0] = [];

fn knob(n: u8, steps: i8) -> Input {
    Input::Turn(Enc::N(n), steps)
}

fn row(s: &Seq, row: usize) -> String {
    (0..8).map(|c| if s.lit(c, row) { 'x' } else { '.' }).collect()
}

fn overlay(s: &Seq) -> bool {
    matches!(s.b.view.as_ref().unwrap().body, Body::Steps(_))
}

#[test]
fn the_first_step_makes_a_clip() {
    let mut s = Seq::empty(json!({}));
    s.b.now += Duration::from_secs(1);
    let session = |cmd: &str, more: Value| line("session", cmd, more);
    let sent = s.b.press_all(pad(0, 0));
    assert_eq!(sent[0].1, session("new", json!({"track": "id:102"})));
    s.up(0, 0);
    s.tap(4, 0); // and quickly the next one
    assert!(s.lit(0, 0) && s.lit(4, 0) && s.others.is_empty());
    let sent = s.b.all(Msg::Live(LiveMsg::Line(
        json!({"id": sent[0].0, "ok": true, "data": {"scene": 3, "scene_id": 503, "track_id": 102}}),
    )));
    assert_eq!(sent[0].1, session("create_clip", json!({"track": "id:102", "scene": "id:503", "length": 4.0})));
    assert_eq!(sent.len(), 1);
    s.b.answer(sent[0].0, Value::Null);
    assert_eq!(s.said(), "NEW CLIP IN SCENE 4: START IT IN SESSION");
    let sent = s.clip_comes(3);
    assert_eq!(sent, [add(36, 0., 0.25, 100), add(36, 1., 0.25, 100)]);
    s.settle();
    assert_eq!((row(&s, 0).as_str(), s.notes.len()), ("x...x...", 2));
    assert!(s.others.iter().all(|v| v["ns"] != "session"), "{:?}", s.others); // Live stands: it does not start
}

#[test]
fn a_new_clip_starts_if_live_plays_and_the_track_is_silent() {
    let mut s = Seq::empty(json!({"fixed": 1, "fixed_length": 5}));
    let mut t = transport();
    t["playing"] = true.into();
    s.topic("transport", t);
    let id = s.b.press_all(pad(0, 0))[0].0;
    let sent = s.b.all(Msg::Live(LiveMsg::Line(json!({"id": id, "ok": true, "data": {"scene": 0, "scene_id": 500}}))));
    assert_eq!(sent[0].1["length"], 16.0); // Fixed Length: 4 bars
    let sent = s.b.answer(sent[0].0, Value::Null);
    assert_eq!(sent, [line("session", "fire_clip", json!({"track": "id:102", "scene": "id:500"}))]);
}

#[test]
fn in_a_picked_slot_it_starts_nothing() {
    let mut s = Seq::drums(vec![], 16.);
    let mut t = transport();
    t["playing"] = true.into();
    s.topic("transport", t);
    s.press(Button::Arrow(Dir::Down));
    assert_eq!(s.b.own["clip_id"], Value::Null);
    s.others.clear();
    let sent = s.b.press_all(pad(1, 0));
    assert_eq!(sent[0].1, line("session", "create_clip", json!({"track": "id:102", "scene": "id:501", "length": 4.0})));
    assert_eq!(s.b.answer(sent[0].0, Value::Null), NONE); // another clip plays
    s.up(1, 0);
    assert_eq!(s.clip_comes(1), [add(36, 0.25, 0.25, 100)]);
}

/// `session.new` would stop it.
#[test]
fn a_clip_that_is_about_to_start_is_not_stopped() {
    let mut s = Seq::empty(json!({}));
    s.track(json!({"drum_rack": 77, "clip_id": null, "fired_slot": 2}));
    s.tap(0, 0);
    assert_eq!(s.others, NONE);
    s.track(json!({"drum_rack": 77, "clip_id": CLIP}));
    s.topic("own.clip", clip(4.));
    assert_eq!(s.wait(25), [add(36, 0., 0.25, 100)]);
}

#[test]
fn no_clip_and_live_says_no() {
    let mut s = Seq::empty(json!({}));
    s.press(Button::Delete);
    assert_eq!(s.tap(0, 0), NONE);
    assert_eq!((s.said().as_str(), s.others.len()), ("NO CLIP", 0));
    s.release(Button::Delete);
    let id = s.b.press_all(pad(0, 0))[0].0;
    s.b.live(error(id, "bad_track"));
    assert_eq!((s.said().as_str(), s.lit(0, 0)), ("IT IS NOT THERE ANY MORE", false));
    s.up(0, 0);
    // it never comes
    let id = s.b.press_all(pad(0, 0))[0].0;
    s.up(0, 0);
    let id = Bench::asked(
        &s.b.all(Msg::Live(LiveMsg::Line(json!({"id": id, "ok": true, "data": {"scene": 0, "scene_id": 500}})))),
        "create_clip",
    )[0];
    s.b.answer(id, Value::Null);
    s.wait(5000);
    assert_eq!((s.said().as_str(), s.lit(0, 0)), ("LIVE DID NOT SHOW THE NOTES: TRY AGAIN", false));
}

#[test]
fn another_track_forgets_what_waits() {
    let mut s = Seq::empty(json!({}));
    s.b.press_all(pad(0, 0));
    s.up(0, 0);
    s.press(Button::Arrow(Dir::Left));
    s.press(Button::Arrow(Dir::Right));
    s.track(json!({"drum_rack": 77, "clip_id": CLIP}));
    s.topic("own.clip", clip(4.));
    s.wait(25);
    assert_eq!((s.open.len(), s.lit(0, 0)), (0, false));
}

#[test]
fn another_clip_shows_its_start_and_what_plays() {
    let mut s = Seq::drums(vec![], 16.);
    s.press(Button::Shift);
    s.press(Button::Arrow(Dir::Right));
    s.release(Button::Shift);
    s.track(json!({"drum_rack": 77, "clip_id": 1002}));
    let mut c = clip(32.);
    (c["id"], c["loop_start"]) = (1002.into(), 16.0.into());
    s.topic("own.clip", c);
    s.b.wait(25);
    assert_eq!(s.b.own["notes"], json!({"from": 8.0, "to": 32.0}));
    s.b.topic("own.play", json!({"playing": true, "beat": 1.0, "tempo": 120.0, "pos": 24.5}));
    s.b.wait(25);
    assert_eq!(s.b.own["notes"]["from"], 16.0);
}

/// A scene started: the press was for the clip before.
#[test]
fn a_press_that_waits_does_not_go_into_the_next_clip() {
    let mut s = Seq::drums(vec![], 128.);
    s.b.now += Duration::from_secs(1);
    s.b.press(pad(4, 6)); // a part whose notes are not known yet
    s.b.let_go(4, 6);
    assert_eq!(s.tap(0, 0), NONE);
    assert!(s.lit(0, 0));
    s.track(json!({"drum_rack": 77, "clip_id": 1002}));
    let mut c = clip(128.);
    c["id"] = 1002.into();
    s.topic("own.clip", c);
    s.topic("own.notes", json!({"clip_id": 1002, "from": 0.0, "to": 128.0, "more": false, "notes": []}));
    assert_eq!((s.wait(25), s.open.len()), (vec![], 0));
}

#[test]
fn another_slot_forgets_what_waits() {
    let mut s = Seq::empty(json!({}));
    s.b.press_all(pad(0, 0));
    s.up(0, 0);
    s.press(Button::Arrow(Dir::Down));
    assert!(!s.lit(0, 0));
}

/// Nobody knows its end.
#[test]
fn a_clip_that_is_recorded() {
    let mut s = Seq::drums(vec![], 16.);
    let mut c = clip(16.);
    (c["recording"], c["length"], c["loop_end"], c["end"]) = (true.into(), json!(63_072_000.0), json!(63_072_000.0), json!(4.0));
    s.topic("own.clip", c);
    s.play(21.);
    s.wait(25);
    assert!(s.b.own["notes"]["to"].as_f64().unwrap() < 64.);
    s.tell();
    assert_eq!(s.tap(0, 2), [add(36, 20., 0.25, 100)]);
    s.press(Button::Shift);
    (0..40).for_each(|_| _ = s.press(Button::Arrow(Dir::Right)));
    assert_eq!(s.said(), "SHOWS BAR 5"); // not further than it plays
}

/// Both need the notes of the clip: the page all, the steps their part.
#[test]
fn with_the_clip_page() {
    let mut s = Seq::drums(vec![note(1, 36, 0.), note(2, 36, 100.)], 128.);
    s.press(Button::Clip);
    s.wait(25);
    assert_eq!(s.b.own["notes"], json!({"from": -8.0, "to": 128.0}));
    let Body::Clip(v) = &s.b.view.as_ref().unwrap().body else { panic!() };
    assert_eq!((v.roll.as_ref().unwrap().notes.len(), v.part), (2, Some((0., 8.))));
    // too many for one answer: the steps are more important
    let few = |to: f64, more: bool| json!({"clip_id": CLIP, "from": -8.0, "to": to, "more": more, "notes": [note(1, 36, 0.)]});
    s.topic("own.notes", few(128., true));
    s.wait(25);
    assert_eq!(s.b.own["notes"], json!({"from": -8.0, "to": 16.0}));
    s.topic("own.notes", few(16., false));
    s.wait(25);
    assert_eq!(s.b.own["notes"]["to"], 16.0); // and stays so
    s.others.clear();
    s.press(knob(5, 4)); // the velocity of all notes: we do not have them all
    s.wait(25);
    assert_eq!((s.said().as_str(), s.open.len()), ("TOO MANY NOTES", 0));
}

#[test]
fn another_layout_ends_what_was_held() {
    for b in [Button::Layout, Button::Session, Button::User] {
        let mut s = Seq::drums(vec![note(1, 36, 0.)], 16.);
        s.press(pad(0, 0));
        s.wait(250);
        assert!(overlay(&s));
        s.press(b);
        assert!(!overlay(&s), "{b:?}");
        assert_eq!(s.press(knob(0, 9)), NONE, "{b:?}");
        s.up(0, 0);
        assert!(s.open.is_empty(), "{b:?}");
    }
}

/// A scene started while a step was held.
#[test]
fn a_held_step_does_nothing_in_the_next_clip() {
    let next = |s: &mut Seq| {
        s.track(json!({"drum_rack": 77, "clip_id": 1002}));
        let mut c = clip(4.);
        c["id"] = 1002.into();
        s.topic("own.clip", c);
        let notes = [[json!(9), json!(36), json!(0.0), json!(0.25), json!(100.0), json!(false), json!(1.0)]];
        s.b.topic("own.notes", json!({"clip_id": 1002, "from": -4.0, "to": 8.0, "notes": notes}));
    };
    // a short press removes nothing there
    let mut s = Seq::drums(vec![note(1, 36, 0.)], 4.);
    s.press(pad(0, 0));
    next(&mut s);
    assert_eq!(s.up(0, 0), NONE);
    // a knob is one of the page again, and a later step is a new one
    let mut s = Seq::drums(vec![note(1, 36, 0.)], 4.);
    s.press(pad(0, 0));
    s.wait(300);
    s.press(knob(0, 2));
    assert!(overlay(&s));
    s.serve();
    s.others.clear();
    next(&mut s);
    assert_eq!((s.press(knob(0, -20)), overlay(&s)), (vec![], false));
    assert_eq!(s.others.iter().filter(|v| v["cmd"] == "end").count(), 1); // the turn is over
    assert_eq!(s.press(pad(2, 0))[0]["add"][0]["length"], 0.25);
    // and it stays forgotten when the first clip is back
    s.track(json!({"drum_rack": 77, "clip_id": CLIP}));
    s.topic("own.clip", clip(4.));
    s.tell();
    assert_eq!(s.up(0, 0), NONE);
}
