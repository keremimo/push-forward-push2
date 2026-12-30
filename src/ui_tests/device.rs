//! The Device page.

use super::*;
use crate::pages::device::DeviceView;

pub(super) const DEVICES: [&str; 3] = ["Serum 2", "EQ Eight", "Reverb"];

/// Live's number of a device, and of its parameters.
pub(super) const fn number(track: usize, device: usize) -> usize {
    2000 + track * 10 + device
}

pub(super) fn param(device: usize, i: usize) -> Value {
    json!({"id": device * 100 + i, "i": i, "name": if i == 0 { "Device On".into() } else { format!("P{i}") }, "v": 0.5,
           "min": 0.0, "max": 1.0, "display": format!("{i} %"), "quantized": false, "enabled": true})
}

pub(super) fn device(track: usize, device: usize, name: &str, params: usize) -> Value {
    let id = number(track, device);
    json!({"id": id, "track": track, "index": device, "name": name, "path": [],
           "params": (0..params).map(|i| param(id, i)).collect::<Vec<_>>()})
}

pub(super) fn own_track(track: usize, names: &[&str]) -> Value {
    let device = |(i, n): (usize, &&str)| json!({"id": number(track, i), "name": n, "on": true});
    json!({"id": TRACK + track, "name": "x", "color": RED, "devices": names.iter().enumerate().map(device).collect::<Vec<_>>()})
}

pub(super) fn page(b: &Bench) -> &DeviceView {
    match &b.view.as_ref().unwrap().body {
        Body::Device(d) => d,
        other => panic!("{other:?}"),
    }
}

fn names(p: &DeviceView) -> String {
    p.row.iter().map(|t| t.name.as_str()).collect::<Vec<_>>().join(",")
}

pub(super) fn knobs(b: &Bench) -> String {
    page(b).knobs.iter().flatten().map(|k| k.name.as_str()).collect::<Vec<_>>().join(" ")
}

pub(super) fn turn(device: usize, i: usize, v: f64) -> Value {
    json!({"ns": "device", "cmd": "set_param", "param_id": device * 100 + i, "value": v, "turn": true})
}

impl Bench {
    /// The Device page, with the first device of track 0: this track was selected on the Push 3 at the start.
    pub(super) fn following() -> Self {
        let mut b = Self::ready();
        b.topic("tracks", selected(0));
        assert_eq!(b.press(Button::Device), [json!({"cmd": "subscribe", "topics": ["own.device"]})]);
        assert_eq!((&b.own["track"], &b.own["device_id"]), (&json!("id:100"), &Value::Null));
        b.topic("own.track", own_track(0, &DEVICES));
        assert_eq!(b.own["device_id"], number(0, 0));
        b.topic("own.device", device(0, 0, "Serum 2", 20));
        b
    }

    /// The device is the one that is selected on the Push 3: the first one.
    pub(super) fn free() -> Self {
        let mut b = Self::following();
        b.press(Button::Shift);
        b.press(Button::Device);
        b.release(Button::Device);
        b.release(Button::Shift);
        assert_eq!((&b.own["track"], &b.own["device_id"]), (&json!("id:100"), &json!("selected")));
        b.topic("own.device", device(0, 0, "Serum 2", 20));
        b
    }

    /// Device 1 of track 0, picked here. Live did not tell us of it yet.
    pub(super) fn locked() -> Self {
        let mut b = Self::following();
        assert_eq!(b.press(Button::Upper(1)), [] as [Value; 0]);
        assert_eq!((&b.own["track"], &b.own["device_id"]), (&json!("id:100"), &json!(2001)));
        b
    }
}

#[test]
fn freed_the_device_page_follows_the_push_3() {
    let mut b = Bench::free();
    let p = page(&b);
    assert_eq!((names(p), p.picked, p.locked), (DEVICES.join(","), Some(0), false));
    assert_eq!((p.bank, p.banks), (0, 3)); // 19 without "Device On"
    assert_eq!(knobs(&b), "P1 P2 P3 P4 P5 P6 P7 P8");
    assert_eq!(b.press(Input::Turn(Enc::N(2), 2)), [turn(2000, 3, 0.51)]);
    b.topic("own.device", device(0, 1, "Drums", 3));
    assert_eq!((knobs(&b).as_str(), page(&b).banks), ("P1 P2", 1));
    // away from the page: no topic
    assert_eq!(b.press(Button::Mix), [json!({"cmd": "unsubscribe", "topics": ["own.device"]})]);
}

#[test]
fn the_names_of_the_devices_come_with_the_track() {
    let mut b = Bench::following();
    b.topic("own.track", own_track(0, &["Other"]));
    assert_eq!(names(page(&b)), "Other");
    // picked here: not those of the track before, also when Live says them late
    b.press(Button::Lower(1));
    assert!(page(&b).row.is_empty());
    b.topic("own.track", own_track(0, &["Drums"]));
    assert!(page(&b).row.is_empty());
    b.topic("own.track", own_track(1, &["Bass"]));
    assert_eq!(names(page(&b)), "Bass");
}

#[test]
fn banks_have_eight_and_end() {
    let mut b = Bench::following();
    b.press(Button::Page(Dir::Left));
    assert_eq!(page(&b).bank, 0);
    b.press(Button::Page(Dir::Right));
    assert_eq!(knobs(&b), "P9 P10 P11 P12 P13 P14 P15 P16");
    b.press(Button::Page(Dir::Right));
    b.press(Button::Page(Dir::Right));
    assert_eq!((page(&b).bank, knobs(&b).as_str()), (2, "P17 P18 P19"));
    assert_eq!(b.press(Input::Turn(Enc::N(3), 1)), [] as [Value; 0]);
    assert_eq!(b.press(Input::Turn(Enc::N(0), 2)), [turn(2000, 17, 0.51)]);
    b.press(Button::Upper(2));
    b.topic("own.device", device(0, 2, "Reverb", 20)); // another device: from its start
    assert_eq!(page(&b).bank, 0);
}

#[test]
fn an_upper_button_locks_a_device() {
    let mut b = Bench::locked();
    assert!(page(&b).knobs.is_empty() && page(&b).none.is_none()); // not those of the other device
    assert_eq!(b.press(Input::Turn(Enc::N(0), 2)), [] as [Value; 0]);
    b.topic("own.device", device(0, 0, "Serum 2", 20)); // was on its way
    assert!(page(&b).knobs.is_empty());
    b.topic("own.device", device(0, 1, "EQ Eight", 5));
    let p = page(&b);
    assert_eq!((p.picked, p.locked, knobs(&b).as_str()), (Some(1), true, "P1 P2 P3 P4"));
    assert_eq!(b.press(Input::Turn(Enc::N(0), 2)), [turn(2001, 1, 0.51)]);
    assert_eq!(b.press(Button::Upper(3)), [] as [Value; 0]); // there are 3
    assert_eq!(b.own["device_id"], 2001);
    // what the Push 3 does is not our business
    b.topic("tracks", selected(7));
    assert_eq!(page(&b).picked, Some(1));
}

#[test]
fn a_locked_device_needs_no_questions() {
    let mut b = Bench::locked();
    b.topic("own.device", device(0, 1, "EQ Eight", 5));
    let lines: Vec<_> = (0..20).flat_map(|_| b.wait(100)).filter(|l| l["cmd"] != "hello").collect();
    assert_eq!(lines, [] as [Value; 0]);
}

#[test]
fn a_lower_button_locks_the_first_device_of_a_track() {
    let mut b = Bench::following();
    b.press(Button::Arrow(Dir::Right));
    let sent = b.press(Button::Lower(2));
    assert!(sent.iter().all(|s| s["cmd"] != "select"));
    assert_eq!((&b.own["track"], &b.own["device_id"]), (&json!("id:103"), &Value::Null));
    b.topic("own.track", own_track(3, &["Kick"]));
    assert_eq!(b.own["device_id"], number(3, 0));
    assert!(page(&b).tracks[2].picked && page(&b).locked);
    // a track with nothing on it
    b.press(Button::Lower(4));
    b.topic("own.track", own_track(5, &[]));
    assert_eq!(b.own["device_id"], Value::Null);
    assert_eq!((page(&b).knobs.len(), page(&b).picked, page(&b).locked, page(&b).none), (0, None, true, Some("NO DEVICE")));
}

#[test]
fn shift_and_device_follow_again() {
    let mut b = Bench::locked();
    b.topic("own.device", device(0, 1, "EQ Eight", 5));
    b.press(Button::Shift);
    b.press(Button::Device);
    assert_eq!((&b.own["track"], &b.own["device_id"]), (&json!("id:100"), &json!("selected")));
    assert!(page(&b).knobs.is_empty() && !page(&b).locked);
    b.topic("own.track", own_track(0, &DEVICES));
    b.topic("own.device", device(0, 0, "Serum 2", 20));
    assert_eq!((page(&b).locked, page(&b).picked), (false, Some(0)));
}

#[test]
fn no_device() {
    let mut b = Bench::free();
    assert!(page(&b).none.is_none());
    b.topic("own.device", Value::Null);
    assert_eq!(page(&b).none, Some("NO DEVICE"));
    assert_eq!((page(&b).knobs.len(), page(&b).picked, page(&b).banks), (0, None, 0));
    assert_eq!(b.press(Input::Turn(Enc::N(0), 1)), [] as [Value; 0]);
}

/// The first version could not show them.
#[test]
fn devices_in_racks_and_on_returns_are_there() {
    let mut b = Bench::free();
    let mut inner = device(0, 7, "Simpler", 5);
    inner["path"] = json!([{"id": number(0, 2), "name": "Reverb"}, {"id": 9, "name": "Chain 1"}]);
    inner["parent"] = json!({"device_id": number(0, 2), "chain_id": 9});
    b.topic("own.device", inner);
    let p = page(&b);
    assert_eq!((p.none, names(p).as_str(), knobs(&b).as_str()), (None, "< BACK", "P1 P2 P3 P4"));
    assert_eq!(p.path, ["x", "Reverb", "Chain 1", "Simpler"]);
    assert_eq!(b.press(Input::Turn(Enc::N(0), 2)), [turn(number(0, 7), 1, 0.51)]);
    b.topic("own.device", device(30, 0, "Reverb", 3)); // a return track
    assert_eq!((page(&b).none, knobs(&b).as_str()), (None, "P1 P2"));
}

/// A knob must never turn the one that came in its place.
#[test]
fn a_locked_device_that_is_gone_is_let_go() {
    let let_go = |what: &str, act: &dyn Fn(&mut Bench, u64)| {
        let mut b = Bench::locked();
        b.topic("own.device", device(0, 1, "EQ Eight", 5));
        let id = b.press_all(Input::Turn(Enc::N(0), 2))[0].0;
        b.press(Input::Turn(Enc::N(0), 2)); // waits
        act(&mut b, id);
        assert_ne!(b.own["device_id"], 2001, "{what}");
        assert!(page(&b).knobs.is_empty(), "{what}");
        assert!(Bench::asked(&b.wait_all(1000), "set_param").is_empty(), "{what}");
    };
    let_go("deleted", &|b, _| drop(b.topic("own.device", Value::Null)));
    let_go("its track is deleted", &|b, _| drop(b.topic("own.track", Value::Null)));
    let_go("no such parameter", &|b, id| drop(b.live(error(id, "bad_param"))));
    let_go("no such device", &|b, id| drop(b.live(error(id, "bad_device"))));
}

/// By name and place it was another one after that. By its number it is not.
#[test]
fn a_lock_outlives_new_names_and_new_places() {
    let mut b = Bench::locked();
    b.topic("own.device", device(0, 1, "EQ Eight", 5));
    let mut t = own_track(0, &["EQ Eight", "EQ Eight"]); // one in front of it is gone, and there is a twin
    (t["name"], t["devices"][0]["id"], t["devices"][1]["id"]) = ("New".into(), number(0, 1).into(), number(0, 5).into());
    b.topic("own.track", t);
    let mut v = selected(3);
    v["tracks"].as_array_mut().unwrap().swap(0, 5);
    b.topic("tracks", v);
    let p = page(&b);
    assert_eq!((p.locked, p.picked, p.knobs.len()), (true, Some(0), 4));
    assert!(p.tracks[5].picked);
    assert_eq!(b.press(Input::Turn(Enc::N(0), 2)), [turn(2001, 1, 0.51)]);
}

#[test]
fn the_answer_of_a_turned_knob_has_the_new_words() {
    let mut b = Bench::following();
    let id = b.press_all(Input::Turn(Enc::N(0), 20))[0].0;
    let mut p = param(2000, 1);
    (p["v"], p["display"]) = (0.6.into(), "9 kHz".into());
    p.as_object_mut().unwrap().remove("i"); // asked by its number, Live does not say its place
    b.answer(id, p);
    assert_eq!(page(&b).knobs[0].as_ref().map(|k| (k.text.as_str(), k.at)), Some(("9 kHz", 0.6)));
}

#[test]
fn a_lock_outlives_a_loose_cable_and_a_line_that_ends() {
    let mut b = Bench::locked();
    b.on(Msg::Unplugged);
    b.on(Msg::Plugged);
    b.set(12, 10);
    assert!(page(&b).locked && page(&b).knobs.is_empty());
    assert_eq!(b.own["device_id"], 2001);
    b.live(LiveMsg::Lost);
    b.live(LiveMsg::Up("0.7.0".into()));
    b.set(12, 10);
    assert!(page(&b).locked && page(&b).knobs.is_empty());
    assert_eq!(b.own["device_id"], 2001);
}

/// Much can happen to a device while the Mix page is there.
#[test]
fn back_on_the_device_page_knobs_wait_for_live() {
    let mut b = Bench::locked();
    b.topic("own.device", device(0, 1, "EQ Eight", 20));
    b.press(Button::Page(Dir::Right));
    b.press(Button::Mix);
    b.wait(100);
    b.press(Button::Device);
    assert!(page(&b).knobs.is_empty() && page(&b).locked);
    assert!(b.press(Input::Turn(Enc::N(0), 2)).is_empty());
    b.topic("own.device", device(0, 1, "EQ Eight", 20));
    assert_eq!((page(&b).knobs.len(), page(&b).bank), (8, 1));
}
