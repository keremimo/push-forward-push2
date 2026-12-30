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
    assert_eq!(page(&b).knobs[0].as_ref().map(|k| (k.at, k.text.as_str())), Some((0.25, "start")));
    assert_eq!(more, NONE);
}

#[test]
fn what_has_no_start_value_says_so() {
    let mut b = with(json!({"default": null, "quantized": true}));
    b.press(Button::Delete);
    assert_eq!((b.press(KNOB), said(&b)), (vec![], "A LIST HAS NO START VALUE"));
    assert_eq!((b.press(Input::Turn(Enc::Tempo, 1)), said(&b)), (vec![], "THIS HAS NO START VALUE"));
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
    let sent = b.press_all(KNOB);
    assert_eq!((&sent[0].1, said(&b)), (&clear(44, 200_001), "")); // Live did not do it yet
    b.answer(sent[0].0, Value::Null);
    assert_eq!(said(&b), "AUTOMATION DELETED: P1");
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
    b.topic("own.clip", Value::Null); // it was deleted, not only stopped
    assert_eq!((b.press(KNOB), said(&b)), (vec![], "NO CLIP"));
}

#[test]
fn a_list_of_values_shows_their_names() {
    let list =
        json!({"quantized": true, "v": 1.0, "min": 0.0, "max": 2.0, "items": ["Low Pass", "Bänd", "High Pass"], "display": "x"});
    let mut b = with(list);
    let text = |b: &Bench| page(b).knobs[0].as_ref().unwrap().text.clone();
    assert_eq!((text(&b).as_str(), knobs(&b).split(' ').next()), ("x", Some("P1")));
    b.press(Input::Turn(Enc::N(0), 8));
    assert_eq!(text(&b), "High Pass"); // Live did not say it yet
    b.press(Input::Turn(Enc::N(0), -8));
    b.press(Input::Turn(Enc::N(0), -8));
    assert_eq!(text(&b), "Low Pass");
}

fn whole(clip: usize) -> Value {
    json!({"ns": "clip", "cmd": "clear_automation", "clip_id": clip})
}

/// Delete is down, Automate too, and then both are let go. What Live hears after the presses.
fn both(b: &mut Bench, between: &[Input], first: Button) -> Vec<Value> {
    b.press(Button::Delete);
    assert_eq!(b.press(Button::Automate), NONE);
    let mut sent: Vec<_> = between.iter().flat_map(|i| b.press(*i)).collect();
    b.wait(600);
    let second = if first == Button::Delete { Button::Automate } else { Button::Delete };
    sent.extend(b.release(first));
    sent.extend(b.release(second));
    sent
}

#[test]
fn delete_and_automate_is_the_whole_clip_or_only_the_knobs_that_followed() {
    let end = |n| Input::Touch(Enc::N(n), false);
    let turn = |n| Input::Turn(Enc::N(n), 1);
    for first in [Button::Automate, Button::Delete] {
        let mut b = automated(1);
        assert_eq!(both(&mut b, &[], first), [whole(44)]);
        assert_eq!(both(&mut b, &[KNOB, turn(0), end(0)], first), [clear(44, 200_001)]);
        assert_eq!(both(&mut b, &[turn(0), turn(0)], first), [clear(44, 200_001)]); // a turn without a finger
        let two = [KNOB, end(0), Input::Touch(Enc::N(1), true), end(1)];
        assert_eq!(both(&mut b, &two, first), [clear(44, 200_001), clear(44, 200_002)]);
        assert_eq!(both(&mut b, &[Input::Touch(Enc::Swing, true)], first), NONE); // no value: still not all
        assert_eq!(both(&mut b, &[], first), [whole(44)]);
    }
}

#[test]
fn a_finger_that_rests_on_a_knob_has_to_turn_it() {
    let mut b = automated(1);
    b.press(KNOB);
    assert_eq!(both(&mut b, &[Input::Turn(Enc::N(0), 1)], Button::Automate), [clear(44, 200_001)]);
    assert_eq!(both(&mut b, &[], Button::Automate), [whole(44)]);
}

#[test]
fn automate_alone_only_records() {
    let mut b = automated(1);
    let set = json!({"ns": "transport", "cmd": "set", "automation": true});
    assert_eq!(b.press(Button::Automate), [set]);
    assert_eq!(b.press(Input::Turn(Enc::N(0), 1))[0]["cmd"], "set_param");
    b.press(Input::Touch(Enc::N(0), false));
    assert_eq!(b.release(Button::Automate), NONE);
}

#[test]
fn user_mode_in_the_middle_leaves_nothing_behind() {
    let mut b = automated(1);
    b.press(Button::Delete);
    b.press(Button::Automate);
    b.press(KNOB);
    b.press(Button::User);
    b.press(Button::User);
    assert_eq!(both(&mut b, &[], Button::Automate), [whole(44)]);
}

#[test]
fn what_can_have_no_automation_says_so() {
    let mut b = Bench::clip();
    b.press(Button::Clip);
    for knob in [KNOB, Input::Touch(Enc::Tempo, true)] {
        assert_eq!((both(&mut b, &[knob], Button::Automate), said(&b)), (vec![], "THIS HAS NO AUTOMATION"));
    }
}

/// Live says it only with the own track, and not with all tracks.
#[test]
fn automation_of_the_mixer_goes_first_too() {
    let mut b = automated(0);
    b.press(Button::Mix);
    let auto = |id: usize, auto: u8| json!({"id": id, "v": 0.5, "min": 0.0, "max": 1.0, "display": "x", "auto": auto});
    let track = |on: u8| {
        let mut t = own_track(0, &["Serum 2"]);
        t["clip_id"] = 44.into();
        (t["volume"], t["pan"], t["sends"]) = (auto(71, on), auto(72, on), json!([auto(73, 0), auto(74, on)]));
        t
    };
    let reset = |what: &str| json!({"ns": "track", "cmd": "reset", "track": "id:100", "what": what});
    for (mode, id, what, name) in
        [(0, 71, "volume", "1-TRACK VOLUME"), (1, 72, "pan", "1-TRACK PAN"), (3, 74, "send:1", "1-TRACK SEND B")]
    {
        b.press(Button::Upper(mode));
        b.press(Button::Delete);
        b.topic("own.track", track(1));
        let sent = b.press_all(KNOB);
        assert_eq!(sent[0].1, clear(44, id), "{what}");
        b.answer(sent[0].0, Value::Null);
        assert_eq!(said(&b), format!("AUTOMATION DELETED: {name}"));
        b.topic("own.track", track(0));
        assert_eq!(b.press(KNOB), [reset(what)]);
        b.release(Button::Delete);
    }
    // the send that has none
    b.press(Button::Upper(2));
    b.press(Button::Delete);
    b.topic("own.track", track(1));
    assert_eq!(b.press(KNOB), [reset("send:0")]);
}

#[test]
fn what_was_not_there_is_not_called_deleted() {
    // not this knob
    let mut b = automated(0);
    b.press(Button::Delete);
    b.press(Button::Automate);
    let id = b.press_all(KNOB)[0].0;
    b.answer(id, Value::Null);
    assert_eq!(said(&b), "NO AUTOMATION NOW: P1");
    b.release(Button::Automate);
    b.release(Button::Delete);
    // nothing in the clip
    b.topic("own.clip", json!({"id": 44, "automation": false}));
    b.press(Button::Delete);
    b.press(Button::Automate);
    let id = b.all(Msg::Input(Input::Release(Button::Automate)))[0].0;
    b.answer(id, Value::Null);
    assert_eq!(said(&b), "THE CLIP HAD NO AUTOMATION");
    // Live said no
    let mut b = automated(1);
    b.press(Button::Delete);
    let id = b.press_all(KNOB)[0].0;
    b.live(error(id, "no_clip"));
    assert_eq!(said(&b), "THE CLIP IS NOT THERE ANY MORE");
}
