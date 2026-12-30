//! Clips on the pads: delete, copy, pick, quantize, and the overview. And what changes between a press and Live's answer.

use super::*;

const NONE: [Value; 0] = [];

fn session(cmd: &str, more: Value) -> Value {
    line("session", cmd, more)
}

/// Held, then the pad, then let go. What went to Live in all.
fn with(b: &mut Bench, held: Button, i: impl Into<Input>) -> Vec<Value> {
    let mut sent = b.press(held);
    sent.extend(b.press(i));
    sent.extend(b.release(held));
    sent
}

#[test]
fn delete_names_the_clip_and_the_scene() {
    let mut b = Bench::ready();
    assert_eq!(with(&mut b, Button::Delete, pad(1, 0)), [session("delete_clip", json!({"clip_id": 1001}))]);
    assert_eq!(with(&mut b, Button::Delete, pad(5, 5)), NONE);
    assert_eq!(b.said(), "NO CLIP THERE");
    assert_eq!(with(&mut b, Button::Delete, Button::Scene(2)), [session("delete_scene", json!({"scene": "id:502"}))]);
    b.set(12, 1);
    assert_eq!(with(&mut b, Button::Delete, Button::Scene(0)), NONE);
    assert_eq!(b.said(), "THE LAST SCENE STAYS");
}

#[test]
fn a_clip_that_is_gone_is_said_and_nothing_else_is_deleted() {
    let mut b = Bench::ready();
    b.press(Button::Delete);
    let id = Bench::asked(&b.press_all(pad(1, 0)), "delete_clip")[0];
    assert_eq!(b.live(error(id, "no_clip")), NONE);
    assert_eq!(b.said(), "THE CLIP IS NOT THERE ANY MORE");
}

#[test]
fn duplicate_takes_a_clip_and_puts_it_on_the_next_pads() {
    let mut b = Bench::ready();
    assert_eq!(b.press(Button::Duplicate), NONE);
    assert_eq!(b.press(pad(5, 5)), NONE); // nothing to take
    assert_eq!(b.press(pad(1, 0)), NONE);
    assert_eq!(b.said(), "NOW TAP WHERE THE COPY GOES");
    assert_eq!(b.press(pad(1, 0)), NONE); // on itself
    let paste = |scene: &str| session("copy_clip", json!({"clip_id": 1001, "to_track": "id:101", "to_scene": scene}));
    assert_eq!(b.press(pad(1, 3)), [paste("id:503")]);
    assert_eq!(b.press(pad(1, 4)), [paste("id:504")]);
    assert_eq!(b.release(Button::Duplicate), NONE);
    assert_eq!(b.press(pad(1, 0))[0]["cmd"], "fire_clip");
}

#[test]
fn duplicate_let_go_puts_it_in_the_next_free_slot() {
    let mut b = Bench::ready();
    let copy = session("duplicate_clip", json!({"clip_id": 1001}));
    assert_eq!(with(&mut b, Button::Duplicate, pad(1, 0)), [copy]);
    // it was held when the pads went to the notes: that clip is forgotten
    b.press(Button::Duplicate);
    b.press(pad(1, 0));
    b.press(Button::Note);
    b.release(Button::Duplicate);
    b.press(Button::Session);
    assert_eq!(with(&mut b, Button::Duplicate, pad(1, 3)), NONE);
}

#[test]
fn why_a_copy_did_not_work() {
    for (code, words) in [
        ("wrong_track_kind", "THIS CLIP DOES NOT FIT ON THAT TRACK"),
        ("bad_target", "NO CLIPS ON A GROUP TRACK"),
        ("no_clip", "THE CLIP IS NOT THERE ANY MORE"),
        ("track_frozen", "THE TRACK IS FROZEN"),
        ("failed", "LIVE COULD NOT DO IT"),
    ] {
        let mut b = Bench::ready();
        b.press(Button::Duplicate);
        b.press(pad(1, 0));
        let id = Bench::asked(&b.press_all(pad(2, 3)), "copy_clip")[0];
        b.live(error(id, code));
        assert_eq!(b.said(), words);
    }
}

#[test]
fn duplicate_and_a_scene_button() {
    let mut b = Bench::ready();
    b.press(Button::Duplicate);
    let sent = b.press_all(Button::Scene(3));
    assert_eq!(sent[0].1, session("duplicate_scene", json!({"scene": "id:503"})));
    b.answer(sent[0].0, json!({"scene": 4, "id": 777}));
    assert_eq!(b.said(), "SCENE COPIED");
    assert_eq!(b.release(Button::Duplicate), NONE);
}

#[test]
fn select_picks_a_clip_without_starting_it() {
    let mut b = Bench::ready();
    assert_eq!(with(&mut b, Button::Select, pad(1, 0)), NONE);
    assert_eq!((&b.own["track"], &b.own["clip_id"]), (&json!("id:101"), &json!(1001)));
    // an empty slot: Record starts there
    assert_eq!(with(&mut b, Button::Select, pad(1, 3)), NONE);
    assert_eq!((&b.own["track"], &b.own["clip_id"]), (&json!("id:101"), &Value::Null));
    assert_eq!(b.ui.ctx.clip_id(), None);
    // a scene: what the own track has there
    assert_eq!(with(&mut b, Button::Select, Button::Scene(0)), NONE);
    assert_eq!((&b.own["track"], &b.own["clip_id"]), (&json!("id:101"), &json!(1001)));
}

#[test]
fn another_clip_of_the_same_track_keeps_the_device() {
    let mut b = Bench::ready();
    b.topic("tracks", selected(1));
    b.topic("own.track", json!({"id": 101, "kind": "midi", "devices": [{"id": 7}, {"id": 8}]}));
    b.ui.ctx.pick_device(8);
    with(&mut b, Button::Select, pad(1, 0));
    assert_eq!((&b.own["device_id"], &b.own["clip_id"]), (&json!(8), &json!(1001)));
    with(&mut b, Button::Select, pad(3, 0));
    assert_ne!(b.own["device_id"], 8);
}

#[test]
fn select_and_a_scene_goes_to_the_own_track_if_it_is_out_of_sight() {
    let mut b = Bench::ready();
    b.ui.ctx.pick_track(111);
    b.press(Button::Shift);
    b.press(Button::Arrow(Dir::Down));
    b.release(Button::Shift);
    assert_eq!(b.place(), (0, 2));
    with(&mut b, Button::Select, Button::Scene(7)); // scene 9
    assert_eq!(b.own["clip_id"], 1911);
    assert_eq!(b.place(), (4, 2));
}

#[test]
fn a_clip_that_is_started_on_the_own_track_is_the_own_one() {
    let mut b = Bench::ready();
    with(&mut b, Button::Select, pad(1, 3));
    b.press(pad(3, 0)); // another track
    assert_eq!(b.own["clip_id"], Value::Null);
    b.press(pad(1, 0));
    assert_eq!(b.own["clip_id"], 1001);
}

#[test]
fn quantize_and_a_clip() {
    let mut b = Bench::ready();
    let q = line("clip", "quantize", json!({"clip_id": 1001, "grid": 5, "amount": 1.0}));
    assert_eq!(with(&mut b, Button::Quantize, pad(1, 0)), [q]);
    assert_eq!(with(&mut b, Button::Quantize, pad(5, 5)), NONE);
    assert_eq!(with(&mut b, Button::Quantize, Button::Scene(0)), NONE); // starts nothing
    b.press(Button::Quantize);
    let id = Bench::asked(&b.press_all(pad(1, 0)), "quantize")[0];
    b.live(error(id, "wrong_clip_kind"));
    assert_eq!(b.said(), "ONLY FOR MIDI CLIPS");
}

#[test]
fn the_own_clip_flashes_white() {
    let mut b = Bench::ready();
    let seen = |b: &mut Bench, col, row| -> Vec<u8> { (0..8).map(|_| (b.pad(col, row), b.wait(125)).0).collect() };
    let (red, white) = (nearest(RED), WHITE);
    assert!(!seen(&mut b, 1, 0).contains(&white));
    with(&mut b, Button::Select, pad(1, 0));
    let s = seen(&mut b, 1, 0);
    assert_eq!((s.iter().filter(|c| **c == white).count(), s.iter().filter(|c| **c == red).count()), (1, 7));
    with(&mut b, Button::Select, pad(1, 3));
    let s = seen(&mut b, 1, 3);
    assert_eq!(s.iter().filter(|c| **c == white).count(), 1);
    assert!(s.iter().all(|c| *c != 0)); // an empty one can be seen too
    assert!(!seen(&mut b, 1, 0).contains(&white));
}

#[test]
fn session_held_shows_the_whole_set() {
    let mut b = Bench::ready();
    b.set(20, 30);
    b.press(Button::Session);
    b.wait(100);
    assert_eq!(b.own["window"], json!({"track": 0, "scene": 0, "tracks": 8, "scenes": 8})); // a short press
    b.wait(200);
    assert_eq!(b.own["window"], json!({"track": 0, "scene": 0, "tracks": 64, "scenes": 64}));
    assert_eq!(b.pad(0, 0), WHITE); // here we are
    assert_eq!((b.pad(3, 0), b.pad(0, 4)), (0, 0)); // the Set ends before
    assert!(b.pad(1, 1) != 0 && b.pad(1, 1) != b.pad(2, 2)); // one has a clip, the other one has none
    assert_eq!(b.press(pad(1, 2)), NONE); // starts nothing
    b.wait(25);
    assert_eq!((b.pad(1, 2), b.pad(0, 0) == WHITE), (WHITE, false));
    b.release(Button::Session);
    b.wait(25);
    assert_eq!(b.own["window"], json!({"track": 8, "scene": 16, "tracks": 8, "scenes": 8}));
    assert_eq!(b.place(), (8, 16));
}

#[test]
fn the_overview_ends_also_when_the_pads_play_notes() {
    let mut b = Bench::ready();
    b.press(Button::Session);
    b.wait(300);
    b.press(Button::Note);
    b.release(Button::Session);
    b.wait(25);
    assert_eq!(b.own["window"]["tracks"], 8);
}

#[test]
fn a_set_larger_than_the_overview_has_more_pages() {
    let mut b = Bench::ready();
    b.set(100, 10);
    b.press(Button::Session);
    b.wait(300);
    b.press(Button::Arrow(Dir::Right));
    b.wait(25);
    assert_eq!(b.own["window"]["track"], 64);
    assert_eq!(b.pad(0, 0), WHITE);
    b.press(pad(4, 0));
    b.release(Button::Session);
    b.wait(25);
    assert_eq!(b.place(), (92, 0)); // the last 8
}
