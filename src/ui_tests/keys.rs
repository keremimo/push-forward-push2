//! Keys and chords, their layouts, and the page SCALE.

use super::notes::{major, own_track};
use super::*;
use crate::pages::choices::ChoicesView;

fn keys(saved: Value, root: u8) -> Bench {
    let mut b = Bench::plays(&saved, json!({})).0;
    b.topic("scale", major(root));
    b
}

/// The first notes of the lowest rows.
fn row(b: &Bench, row: usize) -> [u8; 8] {
    std::array::from_fn(|i| b.table().notes[row * 8 + i].unwrap())
}

#[test]
fn in_key_each_pad_is_a_note_of_the_scale() {
    let b = keys(json!({}), 0);
    assert_eq!(row(&b, 0), [36, 38, 40, 41, 43, 45, 47, 48]);
    assert_eq!(row(&b, 1), [41, 43, 45, 47, 48, 50, 52, 53]);
    // it starts with the root
    assert_eq!(row(&keys(json!({}), 2), 0)[..3], [38, 40, 42]);
}

#[test]
fn layouts_as_on_a_push_2() {
    let first = |saved: Value, root| {
        let b = keys(saved, root);
        (row(&b, 0)[0], row(&b, 0)[1], row(&b, 1)[0])
    };
    assert_eq!(first(json!({"rows": "thirds"}), 0), (36, 38, 40));
    assert_eq!(first(json!({"rows": "sequent"}), 0), (36, 38, 50));
    assert_eq!(first(json!({"in_key": "off"}), 0), (36, 37, 41));
    assert_eq!(first(json!({"in_key": "off", "rows": "thirds"}), 0), (36, 37, 40));
    assert_eq!(first(json!({"in_key": "off", "rows": "sequent"}), 0), (36, 37, 44));
    // fixed: C is where it always is, or the next note of the scale
    assert_eq!(first(json!({"in_key": "off"}), 2), (38, 39, 43));
    assert_eq!(first(json!({"in_key": "off", "fixed": "on"}), 2), (36, 37, 41));
    assert_eq!(first(json!({"fixed": "on"}), 2), (37, 38, 42)); // C# D F#
    // what nobody wrote there
    assert_eq!(first(json!({"rows": 7, "in_key": 3}), 0), (36, 38, 41));
}

#[test]
fn shift_and_octave_go_by_one_note() {
    let mut b = keys(json!({}), 0);
    b.press(Button::Shift);
    b.press(Button::Octave(Dir::Up));
    assert_eq!(row(&b, 0)[..2], [38, 40]);
    (0..6).for_each(|_| _ = b.press(Button::Octave(Dir::Up)));
    assert_eq!(row(&b, 0)[0], 48);
    b.press(Button::Octave(Dir::Down));
    assert_eq!(row(&b, 0)[0], 47);
    let saved = b.saved.last().unwrap().clone();
    assert_eq!(row(&keys(saved, 0), 0)[0], 47);
}

#[test]
fn chords_of_the_scale() {
    let mut b = keys(json!({}), 0);
    (0..3).for_each(|_| _ = b.press(Button::Layout));
    assert_eq!(b.said(), "LAYOUT: CHORDS");
    let chord = |b: &Bench, row: usize, col: usize| b.table().all(row * 8 + col).map(|n| n.1).collect::<Vec<_>>();
    assert_eq!(chord(&b, 0, 0), [48, 52, 55]);
    assert_eq!(chord(&b, 0, 1), [50, 53, 57]);
    assert_eq!(chord(&b, 1, 0), [52, 55, 60]);
    assert_eq!(chord(&b, 2, 0), [55, 60, 64]);
    assert_eq!(chord(&b, 3, 4), [55, 59, 62, 65]);
    // above them the notes of the scale, each over its chord
    assert_eq!((chord(&b, 4, 0), chord(&b, 4, 7), chord(&b, 5, 0)), (vec![60], vec![72], vec![72]));
    // it is kept, and the next press is the first layout again
    let again = keys(b.saved.last().unwrap().clone(), 0);
    assert_eq!(chord(&again, 0, 0), [48, 52, 55]);
    b.press(Button::Layout);
    assert_eq!((b.said().as_str(), chord(&b, 0, 0)), ("LAYOUT: KEYS", vec![36]));
    assert!(b.saved.last().unwrap()["keys"].is_null());
}

fn lists(b: &Bench) -> ChoicesView {
    match &b.view.as_ref().unwrap().body {
        Body::Choices(c) => c.clone(),
        other => panic!("{other:?}"),
    }
}

fn picked(b: &Bench) -> Vec<String> {
    lists(b).lists.iter().map(|c| c.options[c.picked].clone()).collect()
}

#[test]
fn the_page_changes_the_scale_of_the_set() {
    let mut b = keys(json!({}), 0);
    b.press(Button::Scale);
    assert_eq!(lists(&b).lists.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Root", "Scale", "In Key", "Fixed", "Rows"]);
    assert_eq!(picked(&b), ["C", "Major", "On", "Off", "Fourths"]);
    let sent = b.press_all(Button::Lower(0));
    assert_eq!(sent[0].1, json!({"ns": "notes", "cmd": "set_scale", "root": 1}));
    // it counts at once, also if Live still says the old one
    b.topic("scale", major(0));
    assert_eq!((row(&b, 0)[0], picked(&b)[0].as_str()), (37, "C#"));
    // and when Live did it, we look what it is now
    let look = b.live(LiveMsg::Line(json!({"id": sent[0].0, "ok": true, "data": {"changed": ["root"]}})));
    assert_eq!(look, [json!({"ns": "notes", "cmd": "scale"})]);
    let sent = b.press_all(Button::Lower(1));
    assert_eq!(sent[0].1, json!({"ns": "notes", "cmd": "set_scale", "name": "Minor"}));
    assert_eq!(row(&b, 0)[..3], [37, 39, 40]);
    b.live(error(sent[0].0, "failed"));
    assert_eq!((b.said().as_str(), picked(&b)[1].as_str()), ("LIVE SAYS NO: FAILED", "Major"));
}

#[test]
fn what_live_says_after_a_change_counts() {
    let mut b = keys(json!({}), 0);
    b.press(Button::Scale);
    let id = b.press_all(Button::Lower(0))[0].0;
    let look = b.all(Msg::Live(LiveMsg::Line(json!({"id": id, "ok": true, "data": null}))));
    b.answer(look[0].0, major(7));
    assert_eq!(picked(&b)[0], "G");
}

#[test]
fn the_rest_of_the_page_is_ours() {
    let mut b = keys(json!({}), 0);
    b.press(Button::Scale);
    for n in 2..5 {
        assert_eq!(b.press(Button::Lower(n)), [] as [Value; 0]);
    }
    assert_eq!(picked(&b)[2..], ["Off", "On", "Thirds"]);
    let kept = b.saved.last().unwrap();
    assert_eq!((&kept["in_key"], &kept["fixed"], &kept["rows"]), (&json!("off"), &json!("on"), &json!("thirds")));
    for n in 2..5 {
        b.press(Button::Upper(n));
    }
    let kept = b.saved.last().unwrap();
    assert!(["in_key", "fixed", "rows"].iter().all(|k| kept[k].is_null()), "{kept}");
}

/// A scale of the Set that is in none of our lists stays what it is.
#[test]
fn a_scale_that_we_do_not_know() {
    let mut b = keys(json!({}), 0);
    b.press(Button::Scale);
    b.topic("scale", json!({"supported": true, "root": 0, "name": "My Own", "intervals": [0, 1, 6], "mode": true}));
    assert_eq!((picked(&b)[1].as_str(), &row(&b, 0)[..4]), ("My Own", &[36, 37, 42, 48][..]));
    // odd ones
    for steps in [json!([]), json!([99]), json!("x")] {
        b.topic("scale", json!({"supported": true, "root": 0, "name": "", "intervals": steps, "mode": true}));
        assert_eq!(row(&b, 0)[..2], [36, 37]);
    }
    b.topic("scale", json!({"supported": false}));
    assert_eq!(picked(&b)[..2], ["-", "-"]);
    assert_eq!(b.press(Button::Lower(0)), [] as [Value; 0]);
}

#[test]
fn a_track_without_notes_says_so_and_is_dark() {
    for kind in ["audio", "return", "master", "group"] {
        let mut b = Bench::ready();
        b.topic("tracks", selected(1));
        b.topic("own.track", own_track(1, json!({"kind": kind})));
        let sent = b.press(Button::Note);
        assert!(sent.iter().all(|v| v["cmd"] != "take"), "{sent:?}"); // Live would only say no
        assert_eq!(b.said(), "THIS TRACK PLAYS NO NOTES", "{kind}");
        assert_eq!(b.lights.as_ref().unwrap().pads, [0; 64]);
        b.wait(4000);
        assert_eq!(b.said(), "");
        assert_eq!(b.press(PAD), [] as [Value; 0]);
        assert_eq!(b.said(), "THIS TRACK PLAYS NO NOTES");
    }
}

#[test]
fn it_says_so_too_when_the_track_becomes_the_own_one() {
    let mut b = keys(json!({}), 0);
    b.press(Button::Lower(3));
    let sent = b.topic("own.track", own_track(3, json!({"kind": "audio"})));
    assert_eq!(sent.last(), Some(&json!({"ns": "play", "cmd": "give"})));
    b.wait(25);
    assert_eq!(b.said(), "THIS TRACK PLAYS NO NOTES");
    assert_eq!(b.table(), &Table::silent());
}
