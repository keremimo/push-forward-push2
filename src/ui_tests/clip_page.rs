//! The Clip page and the Quantize page.

use super::*;
use crate::pages::clip::{ClipView, Tab};

const NONE: [Value; 0] = [];

fn page(midi: bool) -> Bench {
    let mut b = Bench::clip();
    b.press(Button::Clip);
    b.topic("own.clip", own_clip(midi));
    b
}

fn view(b: &Bench) -> &ClipView {
    let Body::Clip(v) = &b.view.as_ref().unwrap().body else { panic!("{:?}", b.view) };
    v
}

fn set(more: Value) -> Value {
    let mut v = line("clip", "set", json!({"clip_id": 1001}));
    v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    v
}

fn turn(b: &mut Bench, n: u8, steps: i8) -> Vec<Value> {
    b.press(Input::Turn(Enc::N(n), steps))
}

/// Turns, and Live says yes.
fn turned(b: &mut Bench, n: u8, steps: i8) -> Vec<Value> {
    let sent = b.press_all(Input::Turn(Enc::N(n), steps));
    for s in &sent {
        b.answer(s.0, Value::Null);
    }
    sent.into_iter().map(|s| s.1).collect()
}

fn texts(b: &Bench) -> Vec<String> {
    view(b).knobs.iter().map(|k| k.as_ref().map_or(String::new(), |k| k.text.clone())).collect()
}

#[test]
fn the_page_asks_for_the_notes_of_the_whole_clip() {
    let mut b = Bench::clip();
    let sent = b.press(Button::Clip);
    assert_eq!(sent, [json!({"cmd": "subscribe", "topics": ["own.play", "own.notes"]})]);
    b.wait(25);
    assert_eq!(b.own["notes"], json!({"from": 0.0, "to": 16.0}));
    let mut c = own_clip(true);
    (c["start"], c["loop_end"]) = (json!(-4.0), json!(32.0));
    b.topic("own.clip", c);
    b.wait(25);
    assert_eq!(b.own["notes"], json!({"from": -4.0, "to": 32.0}));
    b.topic("own.notes", json!({"clip_id": 1001, "from": -4.0, "to": 32.0, "notes": [[7, 60, 0.5, 0.25, 100.0, false, 1.0]]}));
    b.topic("own.play", json!({"playing": true, "beat": 4.0, "tempo": 120.0, "pos": 2.5}));
    let v = view(&b);
    let r = v.roll.as_ref().unwrap();
    assert_eq!((r.from, r.to, r.notes.len(), r.looped, r.at, r.bar), (-4., 32., 1, Some((0., 32.)), Some(2.5), 4.));
    assert_eq!((v.name.as_str(), v.state, v.marks), ("Bass", "PLAYS", (-4., 16.)));
    // notes of another clip are not shown
    b.topic("own.notes", json!({"clip_id": 9, "from": 0.0, "to": 1.0, "notes": [[7, 60, 0.5, 0.25, 100.0, false, 1.0]]}));
    assert!(view(&b).roll.as_ref().unwrap().notes.is_empty());
}

/// Nobody knows how long it will be, and Live must not be asked again with each beat.
#[test]
fn a_clip_that_is_recorded_grows_by_four_bars() {
    let mut b = page(true);
    let mut c = own_clip(true);
    (c["recording"], c["loop_end"], c["end"]) = (true.into(), json!(63_072_000.0), json!(4.0));
    b.topic("own.clip", c);
    for (pos, to) in [(0.0, 16.0), (15.9, 16.0), (16.0, 32.0)] {
        b.topic("own.play", json!({"playing": true, "beat": 4.0, "tempo": 120.0, "pos": pos}));
        b.wait(25);
        assert_eq!((b.own["notes"]["to"].clone(), view(&b).roll.as_ref().unwrap().to), (json!(to), to));
        assert_eq!(view(&b).roll.as_ref().unwrap().looped, None);
        assert_eq!((texts(&b)[1].as_str(), texts(&b)[3].as_str()), ("-", "-"));
        assert_eq!(turned(&mut b, 1, 4), NONE); // nobody can turn an end that is not there
        assert_eq!(turned(&mut b, 3, 4), NONE);
    }
}

#[test]
fn values_as_bars_and_beats() {
    let mut b = page(true);
    assert_eq!(texts(&b)[..4], ["1.1.1", "5.1.1", "1.1.1", "4.0.0"]);
    let mut c = own_clip(true);
    (c["start"], c["loop_start"], c["loop_end"], c["signature"]) = (json!(-1.0), json!(3.75), json!(8.0), json!([3, 4]));
    b.topic("own.clip", c);
    assert_eq!(texts(&b)[..4], ["-1.3.1", "6.2.1", "2.1.4", "1.1.1"]);
}

#[test]
fn a_beat_a_step_and_with_shift_a_sixteenth() {
    let mut b = page(true);
    assert_eq!(turned(&mut b, 0, 3), NONE); // not yet
    assert_eq!(turned(&mut b, 0, 1), [set(json!({"start": 1.0}))]);
    b.press(Button::Shift);
    assert_eq!(turned(&mut b, 0, 8), [set(json!({"start": 1.5}))]);
    b.release(Button::Shift);
    // onto the beat
    assert_eq!(turned(&mut b, 0, -4), [set(json!({"start": 1.0}))]);
    assert_eq!(turned(&mut b, 0, 4), [set(json!({"start": 2.0}))]);
}

#[test]
fn never_an_end_before_a_start() {
    let mut b = page(true);
    assert_eq!(turned(&mut b, 0, 127), [set(json!({"start": 15.75}))]);
    assert_eq!(turned(&mut b, 1, -127), NONE); // it is there already
    let mut b = page(true);
    assert_eq!(turned(&mut b, 1, -127), [set(json!({"end": 0.25}))]);
    assert_eq!(turned(&mut b, 0, 127), NONE);
    assert_eq!(turned(&mut b, 3, -127), [set(json!({"loop_end": 0.25}))]);
}

#[test]
fn the_loop_moves_with_its_length() {
    let mut b = page(true);
    assert_eq!(turned(&mut b, 2, 16), [set(json!({"loop_start": 4.0, "loop_end": 20.0}))]);
    assert_eq!(turned(&mut b, 3, -32), [set(json!({"loop_end": 12.0}))]);
    assert_eq!(texts(&b)[2..4], ["2.1.1", "2.0.0"]);
    assert_eq!(turned(&mut b, 2, -127), [set(json!({"loop_start": 0.0, "loop_end": 8.0}))]);
    // off: there is nothing to turn
    assert_eq!(b.press(Button::Upper(2)), [set(json!({"looping": false}))]);
    assert_eq!(turn(&mut b, 2, 16), NONE);
    assert_eq!(view(&b).tabs[2], Some(Tab::Switch("Loop", false)));
    assert!(view(&b).roll.as_ref().unwrap().looped.is_none());
}

#[test]
fn what_live_refuses_goes_back() {
    let mut b = page(true);
    let sent = b.press_all(Input::Turn(Enc::N(1), 4));
    assert_eq!(texts(&b)[1], "5.2.1");
    b.live(LiveMsg::Line(json!({"id": sent[0].0, "ok": false, "error": "refused", "data": {"name": "end", "changed": []}})));
    assert_eq!((b.said(), texts(&b)[1].clone()), ("LIVE DOES NOT ALLOW THAT".into(), "5.1.1".into()));
    let sent = b.press_all(Input::Turn(Enc::N(1), 4));
    b.live(error(sent[0].0, "no_clip"));
    assert_eq!(b.said(), "NO CLIP");
}

#[test]
fn launch() {
    let mut b = page(true);
    b.press(Button::Upper(1));
    assert_eq!(texts(&b)[2..5], ["Trigger", "Global", "Off"]);
    assert_eq!(turned(&mut b, 2, 8), [set(json!({"launch_mode": 1}))]);
    assert_eq!(turned(&mut b, 3, 40), [set(json!({"launch_quantization": 5}))]);
    assert_eq!(b.press(Button::Upper(4)), [set(json!({"legato": true}))]);
    assert_eq!(texts(&b)[2..5], ["Gate", "1 Bar", "On"]);
    let color = turned(&mut b, 5, 127)[0]["color"].as_u64().unwrap();
    assert_eq!(color, 0xFF_FFFF); // the last one
}

#[test]
fn audio_has_gain_pitch_and_warp() {
    let mut b = page(false);
    assert_eq!(texts(&b)[4..], ["0.0 dB", "0 st", "0 ct", "Beats"]);
    assert!(view(&b).roll.as_ref().unwrap().notes.is_empty());
    assert_eq!(turned(&mut b, 4, 20), [set(json!({"gain": 0.5}))]);
    assert_eq!(turned(&mut b, 5, -16), [set(json!({"pitch": -2}))]);
    assert_eq!(turned(&mut b, 6, 127), [set(json!({"fine": 15}))]);
    assert_eq!(turned(&mut b, 7, 127), [set(json!({"warp_mode": 6}))]); // not REX
    assert_eq!(texts(&b)[5..], ["-2 st", "+15 ct", "Complex Pro"]);
    assert_eq!(b.press(Button::Upper(7)), [set(json!({"warping": false}))]);
    // now the times are seconds, and there is no loop
    let mut c = own_clip(false);
    (c["warping"], c["looping"], c["end"]) = (false.into(), false.into(), json!(2.5));
    b.wait(1000);
    b.topic("own.clip", c);
    assert_eq!(texts(&b)[1], "2.50 s");
    assert_eq!(turned(&mut b, 1, 4), [set(json!({"end": 2.6}))]);
    assert_eq!(b.press(Button::Upper(2)), NONE);
    assert_eq!(b.said(), "A LOOP NEEDS WARP");
    // a REX file has a mode of its own
    let mut c = own_clip(false);
    c["warp_mode"] = 5.into();
    b.wait(1000);
    b.topic("own.clip", c);
    assert_eq!(texts(&b)[7], "REX");
    assert_eq!(turned(&mut b, 7, 8), NONE);
}

#[test]
fn all_notes_up_and_down_is_one_undo() {
    let mut b = page(true);
    let by = |n: i32| line("clip", "transpose", json!({"clip_id": 1001, "by": n, "turn": true}));
    let first = b.press_all(Input::Turn(Enc::N(4), 8));
    assert_eq!(first[0].1, by(1));
    assert_eq!(turn(&mut b, 4, 16), NONE); // one question at a time
    assert_eq!(texts(&b)[4], "+3 st");
    let more = b.all(Msg::Live(LiveMsg::Line(json!({"id": first[0].0, "ok": true}))));
    assert_eq!(more[0].1, by(2));
    b.answer(more[0].0, Value::Null);
    b.wait(1100);
    assert_eq!(texts(&b)[4], "0 st"); // the next turn starts here
    let id = b.press_all(Input::Turn(Enc::N(4), -8))[0].0;
    b.live(error(id, "bad_arg"));
    assert_eq!((b.said(), texts(&b)[4].clone()), ("A NOTE WOULD BE TOO HIGH OR TOO LOW".into(), "0 st".into()));
}

#[test]
fn velocity_of_all_notes() {
    let mut b = page(true);
    assert_eq!((turn(&mut b, 5, 8), texts(&b)[5].as_str()), (vec![], "-")); // we do not know the notes
    let notes = |more: bool| {
        let notes = json!([[7, 60, 0.5, 0.25, 100.0, false, 1.0], [8, 62, 1.0, 0.25, 126.0, false, 1.0]]);
        json!({"clip_id": 1001, "from": 0.0, "to": 16.0, "notes": notes, "more": more})
    };
    b.topic("own.notes", notes(false));
    assert_eq!(texts(&b)[5], "113");
    let change = |a: f64, c: f64| {
        let change = json!([{"id": 7, "velocity": a}, {"id": 8, "velocity": c}]);
        line("clip", "edit_notes", json!({"clip_id": 1001, "change": change, "turn": true}))
    };
    assert_eq!(turned(&mut b, 5, 10), [change(105., 127.)]);
    assert_eq!(turned(&mut b, 5, -10), [change(100., 126.)]); // how they were
    let id = b.press_all(Input::Turn(Enc::N(5), 4))[0].0;
    b.live(LiveMsg::Line(json!({"id": id, "ok": false, "error": "bad_note", "data": {"ids": [8]}})));
    assert_eq!(b.said(), "OTHER NOTES BY NOW: TURN AGAIN");
    b.topic("own.notes", notes(true));
    assert_eq!(turn(&mut b, 5, 8), NONE);
    assert_eq!(b.said(), "TOO MANY NOTES");
}

#[test]
fn without_a_clip_the_page_says_so() {
    let mut b = Bench::clip();
    b.press(Button::Clip);
    b.topic("own.clip", Value::Null);
    assert_eq!(view(&b).none.unwrap().0, "NO CLIP");
    assert_eq!((turn(&mut b, 0, 8), b.press(Button::Upper(2))), (vec![], vec![]));
    b.press(Button::Select);
    b.press(pad(1, 3));
    b.release(Button::Select);
    assert_eq!(view(&b).none.unwrap().0, "EMPTY SLOT");
    // not known yet is another thing
    b.press(Button::Select);
    b.press(pad(1, 0));
    assert_eq!(view(&b).none, None);
    b.press(Button::Lower(3));
    assert_eq!(b.own["track"], "id:103");
}

#[test]
fn a_finger_shows_it_large() {
    let mut b = page(true);
    b.press(Input::Touch(Enc::N(3), true));
    let (knob, column) = b.view.as_ref().unwrap().big.clone().unwrap();
    assert_eq!((knob.name.as_str(), knob.text.as_str(), column), ("Loop Length", "4.0.0", Some(3)));
}

fn lists(b: &Bench) -> Vec<(String, String)> {
    let Body::Choices(v) = &b.view.as_ref().unwrap().body else { panic!("{:?}", b.view) };
    v.lists.iter().map(|c| (c.name.clone(), c.options[c.picked].clone())).collect()
}

#[test]
fn quantize_held_opens_its_page() {
    let mut b = Bench::clip();
    b.press(Button::Quantize);
    b.wait(450);
    assert!(!matches!(b.view.as_ref().unwrap().body, Body::Choices(_)));
    b.wait(50);
    assert_eq!(b.release(Button::Quantize), NONE);
    let want = [("Grid", "1/16"), ("Amount", "100 %"), ("Recording", "Off"), ("Count-In", "None")];
    assert_eq!(lists(&b), want.map(|(a, b)| (a.to_string(), b.to_string())));
    b.press(Button::Upper(0));
    b.press(Button::Upper(1));
    b.press(Button::Quantize);
    let q = line("clip", "quantize", json!({"clip_id": 1001, "grid": 4, "amount": 0.9}));
    assert_eq!(b.release(Button::Quantize), [q]);
    let saved = b.saved.last().unwrap().clone();
    assert_eq!((&saved["quantize_grid"], &saved["quantize_amount"]), (&json!(4), &json!(9)));
}

#[test]
fn a_held_quantize_that_was_used_opens_nothing() {
    let mut b = Bench::clip();
    b.press(Button::Quantize);
    b.press(pad(1, 0));
    b.wait(600);
    assert!(!matches!(b.view.as_ref().unwrap().body, Body::Choices(_)));
}

#[test]
fn quantize_while_recording_and_the_count_in() {
    let mut b = Bench::clip();
    b.press(Button::Quantize);
    b.wait(500);
    b.release(Button::Quantize);
    let t = |more: Value| line("transport", "set", more);
    let sent = b.press_all(Button::Lower(2));
    assert_eq!(sent[0].1, t(json!({"record_quantize": 1})));
    b.press(Button::Lower(2)); // counts from what we see, not from what Live said last
    assert_eq!(lists(&b)[2].1, "1/8");
    let next = b.all(Msg::Live(LiveMsg::Line(json!({"id": sent[0].0, "ok": true}))));
    assert_eq!(next[0].1, t(json!({"record_quantize": 2})));
    // Live lets nobody set it
    assert_eq!(b.press(Button::Lower(3)), [] as [Value; 0]);
    assert_eq!((b.said(), lists(&b)[3].1.clone()), ("SET THE COUNT-IN ON THE PUSH 3".into(), "None".into()));
}

/// A turn can wait for the answer to the one before. The loop of that clip is not known any more then.
#[test]
fn a_loop_that_is_not_known_is_not_guessed() {
    for knob in [2, 3] {
        let mut b = page(true);
        let id = b.press_all(Input::Turn(Enc::N(knob), 8))[0].0;
        b.press(Input::Turn(Enc::N(knob), 8)); // waits
        b.ui.ctx.pick_clip(Some(1003));
        let mut sent = b.answer(id, Value::Null);
        sent.extend((0..20).flat_map(|_| b.wait(100)));
        assert!(sent.iter().all(|v| v["cmd"] != "set"), "{knob}: {sent:?}");
    }
}
