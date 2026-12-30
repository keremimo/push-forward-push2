//! Delete and a knob, automation, and values with names.

use super::device::{device, knobs, own_track, page, param};
use super::*;

const NONE: [Value; 0] = [];
const KNOB: Input = Input::Touch(Enc::N(0), true);

fn reset(id: usize) -> Value {
    json!({"ns": "device", "cmd": "reset_param", "param_id": id})
}

fn clear(clip: usize, id: usize) -> Value {
    json!({"ns": "clip", "cmd": "clear_automation", "clip_id": clip, "param_id": id})
}

fn said(b: &Bench) -> &str {
    b.view.as_ref().unwrap().said.as_deref().unwrap_or("")
}

/// The first parameter with these, on the Device page.
fn with(more: Value) -> Bench {
    let mut b = Bench::following();
    let mut d = device(0, 0, "Serum 2", 20);
    d["params"][1]["default"] = 0.25.into();
    d["params"][1].as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    b.topic("own.device", d);
    b
}

/// Clip 44 plays on the own track, and has automation.
fn automated(auto: u8) -> Bench {
    let mut b = with(json!({"auto": auto}));
    let mut t = own_track(0, &["Serum 2"]);
    t["clip_id"] = 44.into();
    t["volume"] = json!({"id": 71, "v": 0.85, "min": 0.0, "max": 1.0, "display": "0.0 dB"});
    b.topic("own.track", t);
    b.topic("own.clip", json!({"id": 44, "automation": true}));
    b
}

#[test]
fn delete_and_a_finger_on_a_knob_is_the_start_value() {
    let mut b = with(json!({}));
    b.press(Button::Delete);
    assert_eq!(b.press(KNOB), [reset(200_001)]);
    assert_eq!(b.press(Input::Turn(Enc::N(0), 3)), NONE); // the hand goes on: not once more
    b.press(Input::Touch(Enc::N(0), false));
    assert_eq!(b.press(KNOB), [reset(200_001)]);
    b.release(Button::Delete);
    assert_eq!(b.press(Input::Turn(Enc::N(0), 2))[0]["cmd"], "set_param");
}

#[test]
fn a_finger_that_was_there_before_only_has_to_turn() {
    let mut b = with(json!({}));
    b.press(KNOB);
    b.press(Button::Delete);
    assert_eq!(b.press(Input::Turn(Enc::N(0), 1)), [reset(200_001)]);
    assert_eq!(b.press(Input::Turn(Enc::N(0), 1)), NONE);
    b.release(Button::Delete);
    b.press(Button::Delete);
    assert_eq!(b.press(Input::Turn(Enc::N(0), 1)), [reset(200_001)]);
}

#[test]
fn the_start_value_shows_at_once() {
    let mut b = with(json!({}));
    let id = b.press_all(Input::Turn(Enc::N(0), 20))[0].0;
    b.press(Input::Turn(Enc::N(0), 20)); // waits, and must not go out after the reset
    b.press(Button::Delete);
    let sent = b.press_all(KNOB);
    b.answer(id, param(2000, 1));
    let mut p = param(2000, 1);
    (p["v"], p["display"]) = (0.25.into(), "start".into());
    let more = b.answer(sent[0].0, p);
    assert_eq!((page(&b).knobs[0].at, page(&b).knobs[0].text.as_str()), (0.25, "start"));
    assert_eq!(more, NONE);
}

#[test]
fn what_has_no_start_value_says_so() {
    let mut b = with(json!({"default": null, "quantized": true}));
    b.press(Button::Delete);
    assert_eq!((b.press(KNOB), said(&b)), (vec![], "A LIST HAS NO START VALUE"));
    assert_eq!((b.press(Input::Turn(Enc::Tempo, 1)), said(&b)), (vec![], "THE TEMPO HAS NO START VALUE"));
    let mut b = Bench::following();
    b.topic("own.device", Value::Null);
    b.press(Button::Delete);
    assert_eq!(b.press(KNOB), NONE);
}

#[test]
fn delete_and_a_knob_of_the_mixer() {
    let mut b = Bench::ready();
    let reset = |track: &str, what: &str| [json!({"ns": "track", "cmd": "reset", "track": track, "what": what})];
    b.press(Button::Delete);
    assert_eq!(b.press(Input::Touch(Enc::N(3), true)), reset("id:103", "volume"));
    assert_eq!(b.press(Input::Touch(Enc::Master, true)), reset("master", "volume"));
    b.press(Button::Upper(1));
    assert_eq!(b.press(Input::Touch(Enc::N(3), true)), reset("id:103", "pan"));
    b.press(Button::Upper(3));
    assert_eq!(b.press(Input::Touch(Enc::N(3), true)), reset("id:103", "send:1"));
}

#[test]
fn automation_goes_first_then_the_value() {
    let mut b = automated(1);
    assert_eq!(page(&b).autos[..2], [1, 0]);
    b.press(Button::Delete);
    assert_eq!((b.press(KNOB), said(&b)), (vec![clear(44, 200_001)], "AUTOMATION DELETED: P1"));
    let mut d = device(0, 0, "Serum 2", 20);
    d["params"][1]["default"] = 0.25.into();
    b.topic("own.device", d);
    assert_eq!(b.press(KNOB), [reset(200_001)]);
    // one that is overridden is there too
    let mut b = automated(2);
    b.press(Button::Delete);
    assert_eq!(b.press(KNOB), [clear(44, 200_001)]);
}

/// What plays is not in the clip that is picked.
#[test]
fn automation_of_another_clip_stays() {
    let mut b = automated(1);
    b.ui.ctx.pick_clip(Some(55));
    b.on(Msg::Tick);
    b.topic("own.clip", json!({"id": 55, "automation": true}));
    b.press(Button::Delete);
    assert_eq!(b.press(KNOB), [reset(200_001)]);
    b.press(Button::Automate);
    assert_eq!(b.press(KNOB), [clear(55, 200_001)]); // said clearly
}

#[test]
fn with_automate_it_is_always_the_automation() {
    let mut b = automated(0);
    b.press(Button::Delete);
    b.press(Button::Automate);
    assert_eq!(b.press(KNOB), [clear(44, 200_001)]);
    // the mixer of the own track has numbers too, that of others has none
    b.press(Button::Mix);
    assert_eq!(b.press(KNOB), [clear(44, 71)]);
    assert_eq!((b.press(Input::Touch(Enc::N(1), true)), said(&b)), (vec![], "PICK ITS TRACK FIRST"));
    b.topic("own.clip", Value::Null);
    b.topic("own.track", own_track(0, &[]));
    assert_eq!((b.press(KNOB), said(&b)), (vec![], "NO CLIP"));
}

#[test]
fn a_list_of_values_shows_their_names() {
    let list =
        json!({"quantized": true, "v": 1.0, "min": 0.0, "max": 2.0, "items": ["Low Pass", "Bänd", "High Pass"], "display": "x"});
    let mut b = with(list);
    let text = |b: &Bench| page(b).knobs[0].text.clone();
    assert_eq!((text(&b).as_str(), knobs(&b).split(' ').next()), ("x", Some("P1")));
    b.press(Input::Turn(Enc::N(0), 8));
    assert_eq!(text(&b), "High Pass"); // Live did not say it yet
    b.press(Input::Turn(Enc::N(0), -8));
    b.press(Input::Turn(Enc::N(0), -8));
    assert_eq!(text(&b), "Low Pass");
}
