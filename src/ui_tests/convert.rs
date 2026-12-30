//! The Convert page: what Live can make of the own clip, of a drum pad and of slices.

use super::*;
use crate::pages::row::RowView;

const NONE: [Value; 0] = [];

fn row(b: &Bench) -> &RowView {
    let Body::Row(v) = &b.view.as_ref().unwrap().body else { panic!("{:?}", b.view) };
    v
}

/// Track 1 with these devices, and the page is open. The questions of the page.
fn open(midi: bool, devices: Value, drum_rack: Value) -> (Bench, Vec<(u64, Value)>) {
    let mut b = Bench::clip();
    let mut t = own_track(Some(1001));
    (t["devices"], t["drum_rack"]) = (devices, drum_rack);
    b.topic("own.track", t);
    b.topic("own.clip", own_clip(midi));
    let sent = b.press_all(Button::Convert);
    (b, sent)
}

fn yes(b: &mut Bench, sent: &[(u64, Value)], cmd: &str, data: Value) {
    let id = Bench::asked(sent, cmd)[0];
    b.answer(id, data);
}

const AUDIO: [&str; 5] = ["harmony", "melody", "drums", "simpler", "drum_rack"];

#[test]
fn an_audio_clip_becomes_a_track() {
    let (mut b, sent) = open(false, json!([]), Value::Null);
    let clip = |cmd: &str, more: Value| line("clip", cmd, more);
    assert_eq!(sent.iter().map(|s| s.1.clone()).collect::<Vec<_>>(), [clip("convert_options", json!({"clip_id": 1001}))]);
    assert_eq!((row(&b).title.as_str(), row(&b).options.len()), ("CONVERT", 0)); // we wait
    yes(&mut b, &sent, "convert_options", json!({"options": AUDIO}));
    assert_eq!(row(&b).options, ["Harmony", "Melody", "Drums", "Simpler", "Drum Rack"]);
    assert_eq!(row(&b).line, "CLIP: Bass");
    let sent = b.press_all(Button::Lower(1));
    assert_eq!(sent[0].1, clip("convert", json!({"clip_id": 1001, "kind": "melody"})));
    assert_eq!(b.said(), "LIVE MAKES A TRACK: MELODY");
    assert_eq!(b.press(Button::Lower(2)), NONE); // one after the other
    b.answer(sent[0].0, Value::Null);
    b.press(Button::Mix); // it comes later, whatever page is open
    b.wait(4000);
    let mut t = tracks(13, 2);
    t["tracks"][12]["name"] = "Melody 1".into();
    b.topic("tracks", t);
    b.wait(25);
    assert_eq!(b.said(), "NEW TRACK: MELODY 1");
    b.press(Button::Convert);
}

#[test]
fn a_conversion_that_fails_or_never_comes() {
    let (mut b, sent) = open(false, json!([]), Value::Null);
    yes(&mut b, &sent, "convert_options", json!({"options": ["simpler", "drum_rack"]}));
    let id = b.press_all(Button::Lower(0))[0].0;
    b.live(error(id, "no_clip"));
    assert_eq!(b.said(), "THE CLIP IS NOT THERE ANY MORE");
    let sent = b.press_all(Button::Lower(0));
    b.answer(sent[0].0, Value::Null);
    for _ in 0..31 {
        b.topic("transport", transport());
        b.wait(1000);
        b.topic("transport", json!({"tempo": 120.0}));
    }
    assert_eq!(b.said(), "LIVE MADE NO TRACK");
}

#[test]
fn a_drum_pad_gets_a_track() {
    let (mut b, sent) = open(true, json!([]), json!(70));
    assert_eq!(sent[1].1, line("notes", "drum_pads", json!({"device_id": 70, "filled": true})));
    yes(&mut b, &sent, "convert_options", json!({"options": []}));
    let pad = |note: u8, name: &str, selected: bool| json!({"note": note, "name": name, "mute": false, "solo": false, "chains": 1, "color": 1, "chain_id": 5, "selected": selected});
    yes(&mut b, &sent, "drum_pads", json!({"pads": [pad(36, "Kick", false), pad(38, "Snare", true)]}));
    assert_eq!((row(&b).options.clone(), row(&b).line.as_str()), (vec!["Pad to Track".to_string()], "DRUM PAD: Snare"));
    let sent = b.press_all(Button::Lower(0));
    assert_eq!(sent[0].1, line("notes", "pad_to_track", json!({"device_id": 70, "note": 38})));
    assert!(row(&b).options.is_empty()); // it is not on the rack any more
}

#[test]
fn slices_become_a_drum_rack() {
    let simpler = json!([{"id": 60, "name": "EQ", "class": "Eq8"}, {"id": 61, "name": "Break", "class": "OriginalSimpler"}]);
    let (mut b, sent) = open(true, simpler.clone(), Value::Null);
    assert_eq!(sent[1].1, line("notes", "slices", json!({"device_id": 61})));
    yes(&mut b, &sent, "slices", json!({"playback_mode": 2, "slicing_mode": 0, "slices": [0, 100], "length": 200}));
    assert_eq!((row(&b).options.clone(), row(&b).line.as_str()), (vec!["Slices to Rack".to_string()], "SIMPLER: Break"));
    let sent = b.press_all(Button::Lower(0));
    assert_eq!(sent[0].1, line("notes", "slices_to_drum_rack", json!({"device_id": 61})));
    b.answer(sent[0].0, Value::Null);
    assert_eq!(b.said(), "THE SIMPLER IS A DRUM RACK NOW");
    // not cut into slices: nothing
    let (mut b, sent) = open(true, simpler, Value::Null);
    yes(&mut b, &sent, "slices", json!({"playback_mode": 0, "slicing_mode": 0, "slices": [], "length": 200}));
    yes(&mut b, &sent, "convert_options", json!({"options": []}));
    assert_eq!((row(&b).title.as_str(), row(&b).options.len()), ("NOTHING TO CONVERT", 0));
}

#[test]
fn another_own_clip_has_other_options() {
    let (mut b, sent) = open(false, json!([]), Value::Null);
    let old = Bench::asked(&sent, "convert_options")[0];
    b.press(Button::Select);
    b.press(pad(3, 0));
    b.release(Button::Select);
    b.answer(old, json!({"options": AUDIO})); // about the one before
    assert!(row(&b).options.is_empty());
    let more = b.wait_all(25);
    assert_eq!(more[0].1, line("clip", "convert_options", json!({"clip_id": 1003})));
    // no clip at all
    let mut b = Bench::ready();
    b.press(Button::Convert);
    b.topic("own.track", own_track(None));
    b.topic("own.clip", Value::Null);
    b.wait(25);
    assert_eq!(row(&b).title, "NOTHING TO CONVERT");
    assert_eq!(b.press(Button::Lower(0)), NONE);
}

fn a_pad(note: u8, name: &str, selected: bool) -> Value {
    json!({"note": note, "name": name, "chain_id": 5, "selected": selected})
}

/// The pad that Live had selected when the page opened was another one.
#[test]
fn the_pad_is_the_one_that_is_picked_now() {
    let (mut b, sent) = open(true, json!([]), json!(70));
    yes(&mut b, &sent, "convert_options", json!({"options": []}));
    yes(&mut b, &sent, "drum_pads", json!({"pads": [a_pad(36, "Kick", true), a_pad(38, "Snare", false)]}));
    assert_eq!(row(&b).line, "DRUM PAD: Kick"); // nothing is picked here: Live's
    for (note, line, want) in [(38, "DRUM PAD: Snare", 38), (36, "DRUM PAD: Kick", 36)] {
        b.ui.ctx.drum_pad = Some((70, note));
        b.wait(25);
        assert_eq!(row(&b).line, line);
        b.press(Button::Clip);
        let sent = b.press_all(Button::Convert);
        yes(&mut b, &sent, "drum_pads", json!({"pads": [a_pad(36, "Kick", true), a_pad(38, "Snare", false)]}));
        assert_eq!(row(&b).line, line);
        assert_eq!(b.press(Button::Lower(0)), [line_of(want)]);
        b.topic("tracks", tracks(13, 2)); // it is there
        b.wait(25);
        b.topic("tracks", tracks(12, 2));
    }
    // an empty one, and one of another rack
    b.ui.ctx.drum_pad = Some((70, 50));
    b.wait(25);
    assert_eq!((b.press(Button::Lower(0)), row(&b).options.len()), (vec![], 0));
}

fn line_of(note: u8) -> Value {
    line("notes", "pad_to_track", json!({"device_id": 70, "note": note}))
}

/// Between Live's word and our next look, the screen still knew the old ones.
#[test]
fn what_is_no_longer_shown_is_not_converted() {
    let (mut b, sent) = open(false, json!([]), Value::Null);
    yes(&mut b, &sent, "convert_options", json!({"options": AUDIO}));
    assert_eq!(row(&b).options.len(), 5);
    b.topic("own.track", own_track(Some(1003)));
    assert_eq!(row(&b).options.len(), 0);
    assert_eq!(b.press(Button::Lower(1)), NONE);
}
