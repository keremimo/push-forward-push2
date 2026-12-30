//! The step sequencer, with keys.

use super::notes::{major, own_track};
use super::steps_live::*;
use super::*;

const NONE: [Value; 0] = [];

fn starts(s: &Seq) -> Vec<(u64, f64)> {
    let mut all: Vec<_> = s.notes.iter().map(|n| (n[1].as_u64().unwrap(), n[2].as_f64().unwrap())).collect();
    all.sort_by(|a, b| a.partial_cmp(b).unwrap());
    all
}

#[test]
fn the_layouts_of_keys() {
    let mut b = Bench::keys();
    for words in ["KEYS AND STEPS", "STEPS", "CHORDS", "KEYS"] {
        b.press(Button::Layout);
        assert_eq!(b.said(), format!("LAYOUT: {words}"));
    }
}

#[test]
fn keys_below_and_steps_of_the_last_ones_above() {
    let mut s = Seq::keys("both", vec![note(1, 40, 0.), note(2, 36, 1.)]);
    let t = s.b.table().notes;
    assert_eq!((t[0], t[8], t[31].is_some(), t[32..].iter().flatten().count()), (Some(36), Some(41), true, 0));
    // nothing was played: the lowest one
    assert!(!s.lit(0, 0) && s.lit(4, 0));
    s.press(pad(2, 7)); // E
    s.up(2, 7);
    assert!(s.lit(0, 0) && !s.lit(4, 0));
    assert_eq!(s.tap(1, 0), [add(40, 0.25, 0.25, 100)]);
    s.settle();
    // a chord
    [0, 2, 4].into_iter().for_each(|c| _ = s.press(pad(c, 7)));
    let sent = s.press(pad(2, 0));
    let pitches: Vec<_> = sent[0]["add"].as_array().unwrap().iter().map(|n| n["pitch"].clone()).collect();
    assert_eq!(pitches, [36, 40, 43]);
    s.up(2, 0);
    [0, 2, 4].into_iter().for_each(|c| _ = s.up(c, 7));
    s.settle();
    assert_eq!(s.tap(2, 0)[0]["remove"].as_array().unwrap().len(), 3); // they stay picked
    s.settle();
    s.press(pad(1, 7)); // and now only D
    s.up(1, 7);
    assert!((0..8).all(|c| !s.lit(c, 0)));
}

#[test]
fn keys_still_play_and_move() {
    let mut s = Seq::keys("both", vec![]);
    s.press(pad(0, 7));
    assert_eq!(s.b.pad(0, 7), GREEN);
    s.press(Button::Octave(Dir::Up));
    assert_eq!(s.b.table().notes[0], Some(48));
}

#[test]
fn a_row_for_each_note_of_the_scale() {
    let mut s = Seq::keys("steps", vec![note(1, 36, 0.), note(2, 38, 0.25), note(3, 37, 0.5), note(4, 48, 1.75)]);
    assert!(s.b.table().notes.iter().all(Option::is_none));
    assert!(s.lit(0, 7) && s.lit(1, 6) && s.lit(7, 0) && !s.lit(2, 7) && !s.lit(2, 6));
    assert_eq!(s.tap(3, 5), [add(40, 0.75, 0.25, 100)]);
    s.settle();
    s.tap(1, 6); // D, away
    s.settle();
    assert_eq!(starts(&s), [(36, 0.), (37, 0.5), (40, 0.75), (48, 1.75)]);
    // one page is 8 steps
    s.press(Button::Shift);
    s.press(Button::Arrow(Dir::Right));
    s.release(Button::Shift);
    assert_eq!(s.said(), "SHOWS BAR 1.3");
    assert_eq!(s.tap(0, 7), [add(36, 2., 0.25, 100)]);
}

#[test]
fn octave_moves_the_rows() {
    let mut s = Seq::keys("steps", vec![note(1, 48, 0.)]);
    assert!(s.lit(0, 0));
    s.press(Button::Octave(Dir::Up));
    assert!(s.lit(0, 7) && !s.lit(0, 0));
    assert_eq!(s.tap(1, 6), [add(50, 0.25, 0.25, 100)]);
}

#[test]
fn longer_only_in_the_same_row() {
    let mut s = Seq::keys("steps", vec![note(1, 36, 0.)]);
    s.press(pad(0, 7));
    s.wait(300);
    assert_eq!(s.press(pad(2, 6)), [add(38, 0.5, 0.25, 100)]);
    assert_eq!(s.press(pad(3, 7)), [edits(json!({"change": [{"id": 1, "length": 1.0}]}))]);
}

#[test]
fn rows_without_a_note_and_a_scale_that_is_not_there_yet() {
    let mut s = Seq::keys("steps", vec![]);
    s.topic("scale", major(11));
    (0..9).for_each(|_| _ = s.press(Button::Octave(Dir::Up)));
    assert_eq!(s.b.table().notes.iter().flatten().count(), 0);
    let top = (0..8).find(|r| s.b.pad(0, *r) > 0).unwrap_or(8); // over 127 it is dark
    assert!(top > 0);
    assert_eq!(s.tap(0, 0), NONE);
}

/// The own track is a drum rack now.
#[test]
fn from_keys_to_drums() {
    let mut s = Seq::keys("steps", vec![note(1, 36, 0.)]);
    s.track(json!({"drum_rack": 77, "clip_id": CLIP}));
    s.topic("own.drums", rack());
    s.wait(25);
    s.tell();
    assert!(s.lit(0, 0) && s.b.table().notes[0] == Some(36));
    let mut b = Bench::plays(&json!({"keys": "steps"}), json!({})).0;
    b.topic("scale", major(0));
    b.topic("own.track", own_track(2, json!({"kind": "audio"})));
    b.wait(25);
    assert_eq!(b.said(), "THIS TRACK PLAYS NO NOTES");
}
