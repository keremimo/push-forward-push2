//! Buttons that act on the own track when they are pressed alone: Mute, Solo, Stop Clip, Master.

use super::device::{device, own_track, page};
use super::mix::{mix, set_track};
use super::*;

const NONE: [Value; 0] = [];

fn tap(b: &mut Bench, button: Button) -> Vec<Value> {
    assert_eq!(b.press(button), NONE);
    b.release(button)
}

fn said(b: &Bench) -> &str {
    b.view.as_ref().unwrap().said.as_deref().unwrap_or("")
}

/// The own track is track 1, or the master.
fn bench(selected: Value) -> Bench {
    let mut b = Bench::ready();
    let mut v = tracks(12, 2);
    v["selected"] = selected;
    v["master"]["kind"] = "master".into();
    b.topic("tracks", v);
    b
}

#[test]
fn a_short_press_is_about_the_own_track() {
    let mut b = bench(json!(1));
    assert_eq!(tap(&mut b, Button::Mute), [set_track(1, json!({"mute": true}))]);
    assert_eq!((mix(&b).tracks[1].mute, said(&b)), (true, "MUTE: 2-TRACK"));
    assert_eq!(tap(&mut b, Button::Mute), [set_track(1, json!({"mute": false}))]);
    assert_eq!(said(&b), "MUTE OFF: 2-TRACK");
    assert_eq!(tap(&mut b, Button::Solo), [set_track(1, json!({"solo": true}))]);
    assert_eq!(tap(&mut b, Button::StopClip), [json!({"ns": "track", "cmd": "stop", "track": "id:101"})]);
}

#[test]
fn a_long_press_or_one_with_another_button_is_not() {
    let mut b = bench(json!(1));
    b.press(Button::Mute);
    b.wait(400);
    assert_eq!(b.release(Button::Mute), NONE);
    b.press(Button::Mute);
    b.press(Button::Lower(3));
    assert_eq!(b.release(Button::Mute), NONE);
    b.press(Button::StopClip);
    b.press(PAD);
    assert_eq!(b.release(Button::StopClip), NONE);
    b.press(Button::Shift);
    b.press(Button::StopClip);
    assert_eq!(b.release(Button::StopClip), NONE); // all clips were stopped
}

#[test]
fn what_a_track_does_not_have_is_said() {
    let mut b = bench(json!("master"));
    for button in [Button::Mute, Button::Solo] {
        assert_eq!((tap(&mut b, button), said(&b)), (vec![], "THE MASTER HAS NO MUTE AND NO SOLO"));
    }
    assert_eq!((tap(&mut b, Button::StopClip), said(&b)), (vec![], "THIS TRACK HAS NO CLIPS"));
    let mut b = Bench::ready(); // nothing is selected, nothing picked
    assert_eq!(tap(&mut b, Button::Mute), NONE);
}

#[test]
fn master_and_back() {
    let mut b = bench(json!(1));
    b.press(Button::Device);
    b.topic("own.track", own_track(1, &["Bass", "EQ"]));
    b.press(Button::Upper(1));
    assert_eq!((b.own["track"].clone(), b.own["device_id"].clone()), (json!("id:101"), json!(2011)));
    tap(&mut b, Button::Master);
    assert_eq!((b.own["track"].clone(), b.own["device_id"].clone()), (json!("id:99"), Value::Null));
    b.topic(
        "own.track",
        json!({"id": 99, "kind": "master", "name": "Main", "devices": [{"id": 7, "name": "Limiter", "on": true}]}),
    );
    assert_eq!(b.own["device_id"], 7); // its first device
    let mut limiter = device(0, 0, "Limiter", 3);
    limiter["id"] = 7.into();
    b.topic("own.device", limiter);
    assert_eq!(page(&b).path, ["Main", "Limiter"]);
    tap(&mut b, Button::Master);
    assert_eq!((b.own["track"].clone(), b.own["device_id"].clone()), (json!("id:101"), json!(2011)));
}

#[test]
fn from_the_master_back_to_the_push_3_if_it_was_followed() {
    let mut b = bench(json!(1));
    tap(&mut b, Button::Master);
    assert_eq!(b.own["track"], "id:99");
    tap(&mut b, Button::Master);
    assert_eq!((b.own["track"].clone(), b.own["device_id"].clone()), (json!("selected"), json!("selected")));
    // the Push 3 has it itself: there is none before
    let mut b = bench(json!("master"));
    tap(&mut b, Button::Master);
    assert_eq!(b.own["track"], "id:100");
}

#[test]
fn on_the_mix_page_the_master_is_alone() {
    let mut b = bench(json!(1));
    tap(&mut b, Button::Master);
    assert_eq!((mix(&b).alone.as_deref(), mix(&b).knobs.iter().flatten().count()), (Some("Main"), 2));
    assert_eq!(b.press(Input::Turn(Enc::N(0), 2))[0]["track"], "id:99");
    tap(&mut b, Button::Master);
    assert_eq!(mix(&b).alone, None);
    // from another page too
    b.press(Button::Device);
    tap(&mut b, Button::Master);
    b.press(Button::Mix);
    assert_eq!(mix(&b).alone.as_deref(), Some("Main"));
    b.press(Button::Upper(0));
    assert_eq!(mix(&b).alone, None);
    assert!(b.saved.iter().all(|s| s["alone"].is_null())); // nobody asked for it
}
