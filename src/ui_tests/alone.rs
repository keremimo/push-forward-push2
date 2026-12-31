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
fn from_the_master_back_to_the_track_of_the_start() {
    let mut b = bench(json!(1));
    tap(&mut b, Button::Master);
    assert_eq!(b.own["track"], "id:99");
    tap(&mut b, Button::Master);
    assert_eq!((b.own["track"].clone(), b.own["device_id"].clone()), (json!("id:101"), Value::Null));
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

/// Track 2 and 3 can be armed, track 4 is a group.
fn arms() -> Bench {
    let mut b = Bench::ready();
    let mut v = tracks(12, 2);
    v["selected"] = 1.into();
    for (n, more) in
        [(1, json!({"can_arm": true, "arm": false})), (2, json!({"can_arm": true, "arm": false})), (3, json!({"can_arm": false}))]
    {
        v["tracks"][n].as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    }
    b.topic("tracks", v);
    b
}

fn arm(track: usize, on: bool) -> Vec<Value> {
    vec![set_track(track, json!({"arm": on}))]
}

/// As on the Push 3.
#[test]
fn two_presses_of_a_track_arm_it() {
    for page in [Button::Mix, Button::Device, Button::Clip] {
        let mut b = arms();
        if page != Button::Mix {
            b.press(page);
        }
        let tap = |b: &mut Bench| {
            let sent = b.press(Button::Lower(2));
            b.release(Button::Lower(2));
            sent.into_iter().filter(|v| v["cmd"] == "set").collect::<Vec<_>>()
        };
        assert_eq!(tap(&mut b), NONE);
        b.wait(200);
        assert_eq!((tap(&mut b), said(&b)), (arm(2, true), "ARMED: 3-TRACK"));
        assert_eq!(b.own["track"], "id:102");
        b.wait(100);
        assert_eq!(tap(&mut b), NONE); // the third one is a first one again
        assert_eq!((tap(&mut b), said(&b)), (arm(2, false), "NOT ARMED: 3-TRACK"));
    }
}

#[test]
fn two_presses_that_are_not_one_act_arm_nothing() {
    let mut b = arms();
    b.press(Button::Lower(1));
    b.wait(400);
    assert_eq!(b.press(Button::Lower(1)), NONE); // too late
    b.wait(1000);
    for n in [1, 2, 1] {
        assert_eq!(b.press(Button::Lower(n)).iter().filter(|v| v["cmd"] == "set").count(), 0); // another one between
    }
    b.wait(1000);
    b.press(Button::Lower(1));
    b.press(Button::Mute);
    b.press(Button::Lower(1));
    b.release(Button::Mute);
    assert_eq!(b.press(Button::Lower(1)), NONE); // it was muted between
}

#[test]
fn two_presses_of_a_track_that_cannot_be_armed_only_pick_it() {
    let mut b = arms();
    for _ in 0..2 {
        assert_eq!(b.press(Button::Lower(3)).iter().filter(|v| v["cmd"] == "set").count(), 0);
    }
    assert_eq!((b.own["track"].clone(), said(&b)), (json!("id:103"), ""));
}
