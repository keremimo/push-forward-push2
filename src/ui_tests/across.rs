//! Playing together with the pages and buttons of the other parts.

use super::notes::major;
use super::shelf::Shelf;
use super::*;
use crate::ways::{Pressure, Strip};

const RACK: u64 = 77;

/// Track 2 plays, and its clip.
fn on_two(saved: Value, more: Value) -> Bench {
    let mut b = Bench::plays(&saved, more).0;
    b.topic("scale", major(0));
    let mut c = own_clip(true);
    c["track"] = 2.into();
    b.topic("own.clip", c);
    b
}

fn drums() -> Bench {
    let mut b = on_two(
        json!({}),
        json!({"drum_rack": RACK, "clip_id": 1001, "devices": [{"id": RACK, "name": "Kit", "type": 1, "on": true, "drums": true}]}),
    );
    let id = b.ui.ctx.playing.rack.asked.unwrap();
    let pad = |note: u8| json!({"note": note, "name": format!("P{note}"), "chains": 1, "color": RED, "chain_id": 900 + u32::from(note)});
    b.answer(id, json!({"pads": [pad(36), pad(37)]}));
    b
}

fn cmds(sent: &[Value]) -> Vec<&str> {
    sent.iter().filter_map(|v| v["cmd"].as_str()).filter(|c| *c != "drum_pads").collect()
}

fn fits(b: &Bench) -> &'static str {
    let t = b.table();
    if t.owner.is_none() { "silent" } else { "plays" }
}

#[test]
fn pads_play_with_every_page() {
    let mut b = on_two(json!({}), json!({}));
    for page in [Button::Browse, Button::Device, Button::Clip, Button::Setup, Button::Convert, Button::Scale, Button::Mix] {
        let before = b.tables.len();
        b.press(page);
        b.release(page);
        b.wait(600);
        assert_eq!((b.tables.len(), fits(&b)), (before, "plays"), "{page:?}");
        b.press(pad(0, 7));
        assert_eq!(b.pad(0, 7), GREEN, "{page:?}");
        b.let_go(0, 7);
    }
}

#[test]
fn setup_reaches_the_pads() {
    let mut b = on_two(json!({}), json!({"clip_id": 1001}));
    b.press(Button::Setup);
    let t = *b.table();
    assert_eq!((t.pressure, t.strip, t.curve[64]), (Pressure::Poly, Strip::Bend, 64));
    b.press(Button::Lower(2));
    b.press(Button::Lower(4));
    b.press(Button::Lower(5));
    let t = *b.table();
    assert_eq!((t.pressure, t.strip), (Pressure::Channel, Strip::Mod));
    assert!(t.curve[64] < 64);
    assert_eq!(cmds(&b.press(Input::Pedal(1, 127))), ["record"]);
    b.press(Input::Pedal(1, 0));
    b.press(Button::Lower(6));
    assert_eq!(b.press(Input::Pedal(1, 127)), [] as [Value; 0]);
}

#[test]
fn the_browser_loads_onto_the_pad_that_was_hit() {
    let mut s = Shelf::new();
    let t = json!({"id": TRACK, "kind": "midi", "name": "x", "drum_rack": 7, "devices": [{"id": 7, "name": "Kit", "type": 1}]});
    s.b.topic("own.track", t);
    let take = Bench::asked(&s.b.press_all(Button::Note), "take")[0];
    s.b.answer(take, json!({"track": 0, "id": TRACK}));
    s.press(pad(1, 7));
    s.press(Input::Pad { col: 1, row: 7, velocity: 0 });
    s.run(200);
    assert!(s.log.contains(&line("notes", "select_drum_pad", json!({"device_id": 7, "note": 37}))));
    s.walk(&["Samples", "s0.wav"]);
    assert_eq!(s.page().place.text, "ON PAD C#1");
    s.log.clear();
    s.press(Button::Lower(7));
    let load = s.log.iter().find(|v| v["cmd"] == "load_on").unwrap();
    assert_eq!((&load["pad"], &load["track"]), (&json!(37), &json!(format!("id:{TRACK}"))));
}

#[test]
fn the_device_page_opens_the_chain_of_the_pad_that_was_hit() {
    let mut b = drums();
    b.press(Button::Device);
    let chain = |n: u64| json!({"id": 900 + n, "name": format!("P{n}"), "color": RED, "devices": [{"id": n, "name": "Simpler", "on": true}]});
    let rack = json!({"id": RACK, "name": "Kit", "class": "DrumGroupDevice", "params": [], "path": [], "drums": true,
                                 "siblings": [{"id": RACK, "name": "Kit", "on": true}], "chains": [chain(36), chain(37)]});
    b.topic("own.device", rack.clone());
    b.press(pad(1, 7));
    b.let_go(1, 7);
    b.press(Button::Upper(0));
    b.topic("own.device", rack);
    let sent = b.press_all(Button::Upper(0)); // it is ours already: into it
    let id = Bench::asked(&sent, "drum_pads")[0];
    // Live did not hear of the pad yet
    let pad = |n: u64, on: bool| json!({"note": n, "name": "x", "chains": 1, "chain_id": 900 + n, "selected": on});
    b.answer(id, json!({"pads": [pad(36, true), pad(37, false)]}));
    assert_eq!(b.own["device_id"], 37);
}

/// Each does what the drum pads say, and nothing when it is let go.
#[test]
fn held_buttons_with_a_drum_pad_do_one_thing() {
    for (button, does) in [
        (Button::Delete, vec!["remove_notes"]),
        (Button::Quantize, vec!["quantize"]),
        (Button::Mute, vec!["set_drum_pad"]),
        (Button::Solo, vec!["set_drum_pad"]),
        (Button::Duplicate, vec![]),
        (Button::Select, vec![]),
    ] {
        let mut b = drums();
        assert_eq!(b.press(button), [] as [Value; 0], "{button:?}");
        assert_eq!(cmds(&b.press(pad(1, 7))), does, "{button:?}");
        b.let_go(1, 7);
        assert_eq!(cmds(&b.release(button)), [] as [&str; 0], "{button:?}");
        // and the page of Quantize does not open for it
        let page = b.ui.page;
        b.press(button);
        b.press(pad(1, 7));
        b.wait(700);
        assert_eq!(b.ui.page, page, "{button:?}");
    }
}

/// Without a pad they do what they do with Session.
#[test]
fn short_presses_act_on_the_clip_and_the_track() {
    for (button, does) in
        [(Button::Quantize, "quantize"), (Button::Duplicate, "duplicate_clip"), (Button::Mute, "set"), (Button::Solo, "set")]
    {
        for mut b in [drums(), on_two(json!({}), json!({"clip_id": 1001}))] {
            b.press(button);
            assert_eq!(cmds(&b.release(button)), [does], "{button:?}");
        }
    }
}

/// With keys these buttons have nothing to do with the pads: they play on.
#[test]
fn held_buttons_leave_the_keys_alone() {
    for button in
        [Button::Delete, Button::Quantize, Button::Mute, Button::Solo, Button::Duplicate, Button::Select, Button::FixedLength]
    {
        let mut b = on_two(json!({}), json!({"clip_id": 1001}));
        let before = b.tables.len();
        b.press(button);
        assert_eq!(cmds(&b.press(pad(1, 7))), [] as [&str; 0], "{button:?}");
        b.let_go(1, 7);
        assert_eq!(b.tables.len(), before, "{button:?}");
    }
}

#[test]
fn an_arrow_to_an_empty_slot_and_record() {
    let mut b = on_two(json!({}), json!({}));
    b.press(Button::Arrow(Dir::Down));
    b.press(Button::Arrow(Dir::Down));
    assert_eq!(b.said(), "SCENE 2: EMPTY");
    let want = line(
        "session",
        "record",
        json!({"track": "id:102", "scene": format!("id:{}", SCENE + 1), "length": 0.0, "only_empty": true}),
    );
    assert_eq!(b.press(Button::Record), std::slice::from_ref(&want));
    // the pedal is the same
    let mut b = on_two(json!({}), json!({}));
    b.press(Button::Arrow(Dir::Down));
    b.press(Button::Arrow(Dir::Down));
    assert_eq!(b.press(Input::Pedal(1, 127)), [want]);
}

#[test]
fn shift_and_record_arms_while_the_pads_play() {
    let mut b = on_two(json!({}), json!({}));
    b.press(Button::Shift);
    let sent = b.press(Button::Record);
    assert!(sent.iter().all(|v| v["ns"] == "track"), "{sent:?}");
    assert_eq!(fits(&b), "plays");
}

#[test]
fn fixed_length_takes_the_lower_buttons_while_pads_play() {
    let mut b = on_two(json!({}), json!({}));
    let own = b.own["track"].clone();
    b.press(Button::FixedLength);
    b.wait(300);
    b.press(pad(0, 7));
    b.press(Button::Lower(4));
    b.let_go(0, 7);
    b.release(Button::FixedLength);
    assert_eq!((b.own["track"].clone(), b.ui.ctx.fixed(), b.ui.ctx.length()), (own, true, 4));
    assert_eq!(fits(&b), "plays");
}

/// The swing knob, a scene button and Accent with Delete held, or on the page of the browser.
#[test]
fn repeat_works_with_every_page() {
    let mut b = on_two(json!({}), json!({}));
    b.press(Button::Repeat);
    b.release(Button::Repeat);
    for page in [Button::Browse, Button::Clip, Button::Scale, Button::Setup] {
        b.press(page);
        b.press(Button::Scene(7));
        assert_eq!(b.said(), "REPEAT 1/4", "{page:?}");
        b.press(Button::Scene(1));
    }
}
