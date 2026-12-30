//! What is ours: Live's word about it counts only when Live knows of it.

use super::*;
use crate::ctx::Told;

/// Picks one of ours while Live is slow. Live says "none", about the one before. The number of the open question.
fn pick(b: &mut Bench, topic: &str, pick: impl Fn(&mut Ctx)) -> u64 {
    b.slow = true;
    pick(&mut b.ui.ctx);
    let id = Bench::asked(&b.all(Msg::Tick), "set")[0];
    b.topic(topic, Value::Null);
    id
}

#[test]
fn none_before_the_answer_is_about_the_one_before() {
    let mut b = Bench::ready();
    let id = pick(&mut b, "own.track", |c| c.pick_track(105));
    assert_eq!(b.own["track"], "id:105");
    b.answer(id, Value::Null);
    b.topic("own.track", Value::Null); // now it is about ours
    assert_eq!((&b.own["track"], &b.own["device_id"]), (&json!("selected"), &json!("selected")));

    let mut b = Bench::ready();
    b.press(Button::Device);
    b.topic("own.track", json!({"id": 100}));
    let id = pick(&mut b, "own.device", |c| c.pick_device(7));
    assert_eq!(b.own["device_id"], 7);
    b.answer(id, Value::Null);
    b.topic("own.device", Value::Null);
    assert_eq!(b.own["device_id"], "selected");

    let mut b = Bench::ready();
    let id = pick(&mut b, "own.clip", |c| c.pick_clip(Some(1000)));
    assert_eq!(b.own["clip_id"], 1000);
    b.answer(id, Value::Null);
    b.topic("own.clip", Value::Null);
    assert_eq!(b.own["clip_id"], "playing");
}

#[test]
fn the_own_clip_is_the_one_that_plays_until_one_is_picked() {
    let mut b = Bench::ready();
    b.topic("tracks", selected(1));
    b.topic("own.track", json!({"id": 101, "clip_id": 44}));
    b.topic("own.clip", json!({"id": 44}));
    let clip = |b: &Bench| (b.ui.ctx.clip_id(), b.ui.ctx.set.clip.get().map(|c| c.id));
    assert_eq!(clip(&b), (Some(44), Some(44)));
    b.ui.ctx.pick_clip(Some(1001));
    b.on(Msg::Tick);
    b.topic("own.clip", json!({"id": 44})); // was on its way
    assert_eq!((clip(&b), b.own["clip_id"].clone()), ((Some(1001), None), json!(1001)));
    b.topic("own.clip", json!({"id": 1001}));
    assert_eq!(clip(&b), (Some(1001), Some(1001)));
    // it belongs to its track
    b.ui.ctx.pick_track(103);
    b.on(Msg::Tick);
    assert_eq!((clip(&b), b.own["clip_id"].clone()), ((None, None), json!("playing")));
    assert_eq!(b.ui.ctx.set.clip, Told::Waiting);
}

#[test]
fn a_page_can_ask_for_notes_and_for_a_larger_part_of_the_set() {
    let mut b = Bench::ready();
    assert_eq!(b.own["notes"], Value::Null);
    b.ui.ctx.look_at_notes(Some((0., 16.)));
    b.ui.ctx.look_at_set(Some((64, 64)));
    b.topic("tracks", tracks(12, 2));
    assert_eq!(b.own["notes"], json!({"from": 0.0, "to": 16.0}));
    assert_eq!(b.own["window"], json!({"track": 0, "scene": 0, "tracks": 64, "scenes": 64}));
    b.on(Msg::Tick); // nobody asked again
    assert_eq!(b.own["notes"], Value::Null);
    assert!(b.ui.ctx.set.window.slot(11, 9).unwrap().clip().is_some());
}
