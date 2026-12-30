//! What all layouts of Note have: Accent, Repeat, swing, strip, pressure, pedals, arrows.

use super::notes::{major, own_track};
use super::*;
use crate::clock::Line;
use crate::player::Cue;
use crate::ways::{Pressure, Strip};

fn keys(saved: Value) -> Bench {
    let mut b = Bench::plays(&saved, json!({})).0;
    b.topic("scale", major(0));
    b
}

fn part(b: &Bench) -> Part {
    b.parts.last().cloned().unwrap_or_default()
}

fn cues(b: &Bench) -> Vec<Cue> {
    part(b).score.cues
}

/// Live plays: beat 4 is now.
fn playing(b: &mut Bench) {
    b.topic("own.play", json!({"playing": true, "beat": 4.0, "tempo": 120.0, "pos": null}));
}

fn hit(b: &mut Bench, col: u8, row: u8, velocity: u8) {
    b.press(Input::Pad { col, row, velocity });
}

#[test]
fn accent() {
    let mut b = keys(json!({}));
    b.press(Button::Accent);
    b.release(Button::Accent);
    assert!(b.table().accent && b.button(Button::Accent.cc()) == 40);
    b.press(Button::Accent);
    b.release(Button::Accent);
    assert!(!b.table().accent);
    // held for long: only so long
    b.press(Button::Accent);
    b.wait(900);
    b.release(Button::Accent);
    assert!(!b.table().accent);
}

#[test]
fn held_notes_repeat_on_the_beat_of_live() {
    let mut b = keys(json!({}));
    playing(&mut b);
    b.press(Button::Repeat);
    b.release(Button::Repeat);
    assert!(b.table().quiet && b.table().tell_pressure);
    assert_eq!(b.button(Button::Repeat.cc()), 40);
    assert!(cues(&b).is_empty());
    hit(&mut b, 0, 7, 90);
    let p = part(&b);
    assert_eq!((p.owner, p.score.every, p.line.unwrap().tempo), (Some(102), Some(0.25), 120.));
    let c = &p.score.cues[0];
    assert_eq!((c.beat, c.note, c.velocity, c.slot, p.score.cues.len()), (0., 36, 90, Some(0), 1));
    assert!(c.length > 0.1 && c.length < 0.25);
    hit(&mut b, 2, 7, 50);
    assert_eq!(cues(&b).iter().map(|c| (c.note, c.velocity)).collect::<Vec<_>>(), [(36, 90), (40, 50)]);
    b.let_go(0, 7);
    assert_eq!(cues(&b).iter().map(|c| c.note).collect::<Vec<_>>(), [40]);
    b.let_go(2, 7);
    assert_eq!(part(&b), Part::default());
}

/// Same note on two pads: once. In fourths that is so all the time.
#[test]
fn a_note_that_is_held_twice_repeats_once() {
    let mut b = keys(json!({}));
    playing(&mut b);
    b.press(Button::Repeat);
    hit(&mut b, 3, 7, 90); // F
    hit(&mut b, 0, 6, 70); // F
    assert_eq!(cues(&b).iter().map(|c| (c.note, c.slot)).collect::<Vec<_>>(), [(41, Some(8))]);
    b.let_go(0, 6);
    assert_eq!(cues(&b).iter().map(|c| (c.note, c.slot)).collect::<Vec<_>>(), [(41, Some(3))]);
}

#[test]
fn notes_that_are_held_already_begin_to_repeat() {
    let mut b = keys(json!({}));
    playing(&mut b);
    hit(&mut b, 0, 7, 90);
    b.press(Button::Repeat);
    assert_eq!(cues(&b).len(), 1);
    // another octave is for the next hit
    b.press(Button::Octave(Dir::Up));
    assert_eq!(cues(&b)[0].note, 36);
}

/// The other track does not hear a pad that was hit for the first one.
#[test]
fn a_held_pad_does_not_go_on_to_another_track() {
    let mut b = keys(json!({}));
    playing(&mut b);
    b.press(Button::Repeat);
    hit(&mut b, 0, 7, 90);
    let sent = b.press_all(Button::Lower(6));
    b.answer(Bench::asked(&sent, "take")[0], json!({"track": 6, "id": 106}));
    b.topic("own.track", own_track(6, json!({})));
    assert_eq!(b.table().owner, Some(106));
    assert!(cues(&b).is_empty());
    hit(&mut b, 1, 7, 90);
    assert_eq!(cues(&b).len(), 1);
}

#[test]
fn scene_buttons_pick_the_grid() {
    let mut b = keys(json!({}));
    playing(&mut b);
    b.press(Button::Scene(0)); // Repeat is off: nothing
    b.press(Button::Repeat);
    b.release(Button::Repeat);
    hit(&mut b, 0, 7, 90);
    assert_eq!(part(&b).score.every, Some(0.25));
    let grids = [1. / 12., 1. / 8., 1. / 6., 1. / 4., 1. / 3., 1. / 2., 2. / 3., 1.]; // from the top: 1/32t to 1/4
    for (n, grid) in (0..8).zip(grids) {
        assert_eq!(b.press(Button::Scene(n)), [] as [Value; 0]);
        assert_eq!(part(&b).score.every, Some(grid));
        assert_eq!((b.button(Button::Scene(n).cc()), b.button(Button::Scene((n + 1) % 8).cc())), (WHITE, dim(WHITE)));
    }
    assert_eq!(b.said(), "REPEAT 1/4");
    let mut b = keys(b.saved.last().unwrap().clone()); // the grid is kept, that it is on is not
    assert!(!b.table().quiet);
    playing(&mut b);
    b.press(Button::Repeat);
    hit(&mut b, 0, 7, 90);
    assert_eq!(part(&b).score.every, Some(1.));
}

#[test]
fn repeat_only_while_it_is_held() {
    let mut b = keys(json!({}));
    b.press(Button::Repeat);
    b.press(Button::Scene(7)); // used
    assert!(b.table().quiet);
    b.release(Button::Repeat);
    assert!(!b.table().quiet);
}

#[test]
fn pressure_is_the_velocity_while_it_repeats() {
    let mut b = keys(json!({}));
    playing(&mut b);
    b.press(Button::Repeat);
    b.release(Button::Repeat);
    hit(&mut b, 0, 7, 90);
    b.press(Input::Pressure { col: 0, row: 7, value: 30 });
    b.press(Input::Pressure { col: 1, row: 7, value: 77 }); // not down
    assert_eq!(cues(&b)[0].velocity, 30);
    b.press(Input::Pressure { col: 0, row: 7, value: 0 }); // still down, as light as can be
    assert_eq!(cues(&b)[0].velocity, 30);
    b.press(Button::Accent);
    assert_eq!(cues(&b)[0].velocity, 127);
    let mut b = keys(json!({"pressure": "channel"}));
    playing(&mut b);
    b.press(Button::Repeat);
    hit(&mut b, 0, 7, 90);
    hit(&mut b, 1, 7, 90);
    b.press(Input::PressureAll(40));
    assert_eq!(cues(&b).iter().map(|c| c.velocity).collect::<Vec<_>>(), [40, 40]);
}

/// As on a Push: it repeats also when Live stands, from the first hit on.
#[test]
fn it_repeats_when_live_stands() {
    let mut b = keys(json!({}));
    b.topic("own.play", json!({"playing": false, "beat": 0.0, "tempo": 120.0, "pos": null}));
    b.press(Button::Repeat);
    b.now += Duration::from_millis(300);
    let first = b.now;
    hit(&mut b, 0, 7, 90);
    assert_eq!(part(&b).line, Some(Line { at: first, beat: 0., tempo: 120. }));
    b.now += Duration::from_millis(300);
    hit(&mut b, 1, 7, 90); // goes with the first one
    assert_eq!(part(&b).line.unwrap().at, first);
    playing(&mut b);
    assert_eq!(part(&b).line.unwrap().beat, 4.);
    b.let_go(0, 7);
    b.let_go(1, 7);
    b.topic("own.play", json!({"playing": false, "beat": 5.0, "tempo": 120.0, "pos": null}));
    b.now += Duration::from_millis(300);
    hit(&mut b, 1, 7, 90);
    assert_eq!(part(&b).line.unwrap().at, b.now);
}

#[test]
fn swing_moves_every_second_note() {
    let mut b = keys(json!({}));
    playing(&mut b);
    let mut t = transport();
    t["swing"] = 0.6.into();
    b.topic("transport", t);
    b.press(Button::Repeat);
    hit(&mut b, 0, 7, 90);
    let p = part(&b);
    assert_eq!((p.score.every, p.score.cues.len(), p.score.cues[0].beat), (Some(0.5), 2, 0.));
    assert!((p.score.cues[1].beat - 0.3).abs() < 1e-9); // 1 would be a triplet: 0.333
    assert!(p.score.cues[0].length < 0.2);
    for n in [6, 7] {
        b.press(Button::Scene(n)); // triplets and quarters have none
        assert_eq!(cues(&b).len(), 1);
    }
}

#[test]
fn the_swing_knob() {
    let mut b = keys(json!({}));
    b.press(Input::Touch(Enc::Swing, true));
    let big = |b: &Bench| b.view.as_ref().unwrap().big.clone().map(|(k, c)| (k.name, k.text, c));
    assert_eq!(big(&b), Some(("SWING".into(), "0 %".into(), None)));
    assert_eq!(b.press(Input::Turn(Enc::Swing, 5)), [json!({"ns": "transport", "cmd": "set", "swing": 0.05})]);
    assert_eq!(big(&b).unwrap().1, "5 %");
    b.press(Button::Session); // it is there in each mode
    assert_eq!(big(&b).unwrap().1, "5 %");
}

#[test]
fn chords_repeat_too() {
    let mut b = keys(json!({"keys": "chords"}));
    playing(&mut b);
    b.press(Button::Repeat);
    hit(&mut b, 0, 7, 90);
    let slots = [0, 1, 2].map(|n| crate::ways::slot(0, n));
    assert_eq!(
        cues(&b).iter().map(|c| (c.note, c.slot.unwrap())).collect::<Vec<_>>(),
        [(48, slots[0]), (52, slots[1]), (55, slots[2])]
    );
}

#[test]
fn the_strip_bends_and_with_shift_it_modulates() {
    let mut b = keys(json!({}));
    assert_eq!(b.table().strip, Strip::Bend);
    b.press(Button::Shift);
    assert_eq!(b.table().strip, Strip::Mod);
    b.release(Button::Shift);
    assert_eq!(b.table().strip, Strip::Bend);
    let mut b = keys(json!({"strip": "mod"}));
    assert_eq!(b.table().strip, Strip::Mod);
    b.press(Button::Shift);
    assert_eq!(b.table().strip, Strip::Bend);
}

#[test]
fn pressure_and_curve_as_the_settings_say() {
    let table = |saved| *keys(saved).table();
    let t = table(json!({}));
    assert_eq!((t.pressure, t.curve[64], t.tell_pressure), (Pressure::Poly, 64, false));
    assert_eq!(table(json!({"pressure": "channel"})).pressure, Pressure::Channel);
    assert_eq!(table(json!({"pressure": "off"})).pressure, Pressure::Off);
    assert_eq!(table(json!({"pressure": "poly", "curve": "x"})), t);
    assert!(table(json!({"curve": "soft"})).curve[64] > 64 && table(json!({"curve": "hard"})).curve[64] < 64);
}

/// The second pedal is Record, with all pads.
#[test]
fn pedals() {
    let mut b = keys(json!({}));
    assert!(b.table().sustain);
    let record = |on: bool| [json!({"ns": "transport", "cmd": "set", "session_record": on})];
    assert_eq!(b.press(Input::Pedal(1, 127)), record(true));
    assert_eq!(b.press(Input::Pedal(1, 100)), [] as [Value; 0]); // still down
    assert_eq!(b.press(Input::Pedal(1, 0)), [] as [Value; 0]);
    b.press(Button::Session);
    assert_eq!(b.press(Input::Pedal(1, 127)), record(false));
    let mut b = keys(json!({"pedal": "nothing"}));
    assert_eq!(b.press(Input::Pedal(1, 127)), [] as [Value; 0]);
}

#[test]
fn left_and_right_pick_the_track() {
    let mut b = keys(json!({}));
    let sent = b.press(Button::Arrow(Dir::Right));
    assert_eq!(sent[0]["track"], "id:103");
    assert_eq!((b.own["track"].as_str(), b.said().as_str()), (Some("id:103"), "4-TRACK"));
    (0..20).for_each(|_| _ = b.press(Button::Arrow(Dir::Right)));
    assert_eq!(b.own["track"], "id:111");
    assert_eq!(b.own["window"]["track"], 4); // it can be seen
    (0..20).for_each(|_| _ = b.press(Button::Arrow(Dir::Left)));
    assert_eq!((b.own["track"].as_str(), b.own["window"]["track"].as_u64()), (Some("id:100"), Some(0)));
}

/// Track 1 has a clip in the first scene, track 11 in the tenth one.
#[test]
fn up_and_down_pick_the_clip_and_never_start_it() {
    let mut b = keys(json!({}));
    b.press(Button::Arrow(Dir::Left));
    b.topic("own.track", own_track(1, json!({})));
    let quiet = |sent: &[Value]| sent.iter().all(|v| v["ns"] != "session");
    assert!(quiet(&b.press(Button::Arrow(Dir::Down))));
    assert_eq!((b.own["clip_id"].clone(), b.said().as_str()), (json!(1001), "SCENE 1: X"));
    b.press(Button::Arrow(Dir::Down));
    assert_eq!((b.own["clip_id"].clone(), b.said().as_str()), (Value::Null, "SCENE 2: EMPTY"));
    b.press(Button::Arrow(Dir::Up));
    b.press(Button::Arrow(Dir::Up)); // the top
    assert_eq!(b.own["clip_id"], 1001);
    (0..20).for_each(|_| _ = b.press(Button::Arrow(Dir::Down)));
    assert_eq!((b.own["window"]["scene"].clone(), b.said().as_str()), (json!(2), "SCENE 10: EMPTY"));
    // from the clip that plays
    b.press(Button::Arrow(Dir::Left));
    b.topic("own.track", own_track(0, json!({"clip_id": 1000, "playing_slot": 0})));
    b.press(Button::Arrow(Dir::Down));
    assert_eq!(b.said(), "SCENE 2: EMPTY");
}

/// Picked with the pads of Session: the arrows go on from there.
#[test]
fn up_and_down_go_on_from_a_clip_that_was_picked_elsewhere() {
    let mut b = keys(json!({}));
    b.press(Button::Arrow(Dir::Left));
    b.topic("own.track", own_track(1, json!({})));
    (0..3).for_each(|_| _ = b.press(Button::Arrow(Dir::Down)));
    assert_eq!(b.said(), "SCENE 3: EMPTY");
    b.ui.ctx.pick_clip(Some(1001));
    b.press(Button::Arrow(Dir::Down));
    assert_eq!(b.said(), "SCENE 2: EMPTY");
}

/// Live tells of another part of the Set a moment later.
#[test]
fn a_clip_out_of_sight_is_picked_when_live_told_of_it() {
    let mut b = keys(json!({}));
    b.press(Button::Lower(7));
    (0..4).for_each(|_| _ = b.press(Button::Arrow(Dir::Right)));
    b.topic("own.track", own_track(11, json!({})));
    (0..9).for_each(|_| _ = b.press(Button::Arrow(Dir::Down)));
    b.slow = true;
    b.press(Button::Arrow(Dir::Down));
    b.slow = false;
    b.send_window();
    assert_eq!((b.own["clip_id"].clone(), b.said().as_str()), (json!(1911), "SCENE 10: X"));
}
