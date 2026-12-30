//! Which track and device are ours: from the first word of Live on, and when they are deleted.

use super::device::{device, number, own_track as with_devices, page};
use super::notes::own_track;
use super::*;

fn own(b: &Bench) -> (Value, Value) {
    (b.own["track"].clone(), b.own["device_id"].clone())
}

/// `selected(5)` without this track.
fn without(track: usize) -> Value {
    let mut v = selected(5);
    v["tracks"].as_array_mut().unwrap().remove(track);
    v
}

#[test]
fn the_track_that_is_selected_at_first_is_ours_and_stays() {
    let mut b = Bench::ready();
    b.topic("tracks", selected(1));
    assert_eq!(own(&b), (json!("id:101"), Value::Null));
    b.topic("own.track", with_devices(1, &["Bass", "EQ"]));
    assert_eq!(own(&b), (json!("id:101"), json!(number(1, 0)))); // one of its own, whatever the Push 3 selects
    b.topic("tracks", selected(6));
    assert_eq!(own(&b), (json!("id:101"), json!(number(1, 0))));
    b.press(Button::StopClip);
    assert_eq!(b.release(Button::StopClip)[0]["track"], "id:101");
    // out of its own topic, if that is first
    let mut b = Bench::ready();
    b.topic("own.track", own_track(3, json!({})));
    b.topic("tracks", selected(6));
    assert_eq!(b.own["track"], "id:103");
}

#[test]
fn shift_and_device_frees_only_the_device() {
    let mut b = Bench::keys();
    b.press(Button::Shift);
    b.press(Button::Device);
    b.release(Button::Shift);
    assert_eq!(own(&b), (json!("id:102"), json!("selected")));
    b.topic("tracks", selected(7));
    b.topic("own.track", own_track(2, json!({})));
    assert_eq!((own(&b), b.table().owner), ((json!("id:102"), json!("selected")), Some(102)));
    b.press(Button::Lower(4)); // until something is picked
    assert_eq!(own(&b), (json!("id:104"), Value::Null));
}

#[test]
fn a_deleted_track_gives_way_to_its_neighbour() {
    // Live says it in this or that order
    for tracks_first in [true, false] {
        let mut b = Bench::keys();
        b.press(pad(0, 7));
        b.order.clear();
        b.slow = true; // both are on their way before Live hears of the next one
        let news = [("tracks", without(2)), ("own.track", Value::Null)];
        for i in if tracks_first { [0, 1] } else { [1, 0] } {
            b.topic(news[i].0, news[i].1.clone());
            assert_eq!(b.own["track"], "id:103", "not the one of the Push 3");
        }
        assert_eq!((b.said().as_str(), b.table().owner), ("YOUR TRACK IS GONE", None));
        assert_eq!(b.order[..2], ["table", "live"]); // notes end first
        b.topic("own.track", own_track(3, json!({})));
        assert_eq!(b.own["track"], "id:103");
    }
}

#[test]
fn of_the_last_track_the_one_before_takes_its_place() {
    let mut b = Bench::ready();
    b.topic("tracks", selected(11));
    b.topic("tracks", without(11));
    assert_eq!((b.own["track"].clone(), b.said().as_str()), (json!("id:110"), "YOUR TRACK IS GONE"));
    // while the cable was out
    let mut b = Bench::keys();
    b.on(Msg::Unplugged);
    b.on(Msg::Plugged);
    b.topic("own.track", Value::Null);
    b.topic("tracks", without(2));
    assert_eq!((b.own["track"].clone(), b.said().as_str()), (json!("id:103"), "YOUR TRACK IS GONE"));
}

#[test]
fn a_neighbour_that_plays_no_notes_does_not_hide_the_words() {
    let mut b = Bench::keys();
    let mut t = without(2);
    t["tracks"][2]["kind"] = "audio".into();
    b.topic("tracks", t);
    b.wait(25);
    assert_eq!(b.said(), "YOUR TRACK IS GONE");
    b.wait(3000);
    assert_eq!(b.said(), "THIS TRACK PLAYS NO NOTES");
}

#[test]
fn a_deleted_device_gives_way_to_the_next_one() {
    let mut b = Bench::locked();
    b.topic("own.device", device(0, 1, "EQ Eight", 5));
    b.topic("own.device", Value::Null);
    assert_eq!((own(&b), b.said().as_str()), ((json!("id:100"), json!(number(0, 2))), "YOUR DEVICE IS GONE"));
    assert!(page(&b).knobs.is_empty() && page(&b).locked);
    b.topic("own.track", with_devices(0, &["Serum 2"])); // and that one is gone as well
    b.topic("own.device", Value::Null);
    assert_eq!(b.own["device_id"], number(0, 0));
    b.topic("own.device", Value::Null);
    assert_eq!(
        (b.own["device_id"].clone(), page(&b).none, b.said().as_str()),
        (Value::Null, Some("NO DEVICE"), "YOUR DEVICE IS GONE")
    );
    // a new one is ours at once
    b.topic("own.track", with_devices(0, &["Serum 2", "EQ Eight"]));
    assert_eq!(b.own["device_id"], number(0, 0));
}

#[test]
fn in_a_rack_the_next_one_there_and_then_the_rack() {
    let mut b = Bench::locked();
    let inner = |beside: Value| {
        let mut d = device(0, 7, "Simpler", 5);
        d["path"] = json!([{"id": number(0, 2), "name": "Reverb"}, {"id": 9, "name": "Chain 1"}]);
        d["parent"] = json!({"device_id": number(0, 2), "chain_id": 9});
        d["siblings"] = beside;
        d
    };
    b.ui.ctx.pick_device(number(0, 7) as u64);
    b.topic("own.device", inner(json!([{"id": number(0, 7), "name": "Simpler"}, {"id": 55, "name": "Delay"}])));
    b.topic("own.device", Value::Null);
    assert_eq!(b.own["device_id"], 55);
    let mut d = inner(json!([{"id": 55, "name": "Delay"}]));
    d["id"] = 55.into();
    b.topic("own.device", d);
    b.topic("own.device", Value::Null);
    assert_eq!(b.own["device_id"], number(0, 2));
}

#[test]
fn master_and_back_when_the_track_is_gone_meanwhile() {
    let mut b = Bench::keys();
    let tap = |b: &mut Bench| {
        b.press(Button::Master);
        b.release(Button::Master);
    };
    tap(&mut b);
    assert_eq!(b.own["track"], "id:99");
    b.topic("tracks", without(2));
    assert_eq!(b.own["track"], "id:99");
    b.wait(4000);
    tap(&mut b);
    assert_eq!((b.own["track"].clone(), b.said().as_str()), (json!("id:100"), ""));
}

#[test]
fn the_picked_clip_is_known_by_its_own_word_when_it_is_out_of_sight() {
    let mut b = Bench::keys();
    b.topic("own.track", own_track(2, json!({"playing_slot": 0, "clip_id": 1002})));
    b.ui.ctx.pick_clip(Some(5555));
    b.wait(25);
    assert_eq!(b.ui.ctx.own_scene(), None); // and not where another one plays
    let mut c = own_clip(true);
    (c["id"], c["scene"]) = (5555.into(), 9.into());
    b.topic("own.clip", c);
    assert_eq!(b.ui.ctx.own_scene(), Some(9));
    b.press(Button::Arrow(Dir::Up));
    assert_eq!(b.said(), "SCENE 9: EMPTY");
}

/// Else the slot would be one of the track of the Push 3.
#[test]
fn an_arrow_to_a_slot_keeps_the_track() {
    let mut b = Bench::ready();
    b.topic("own.track", own_track(2, json!({})));
    b.press(Button::Note);
    b.press(Button::Arrow(Dir::Down));
    b.press(Button::Arrow(Dir::Down)); // an empty one
    b.topic("tracks", selected(7));
    assert_eq!(b.own["track"], "id:102");
    assert_eq!(b.press(Button::Record)[0]["track"], "id:102");
}

#[test]
fn the_word_about_the_track_before_does_not_count() {
    let mut b = Bench::keys();
    b.press(Button::Lower(6));
    b.topic("own.track", own_track(2, json!({"drum_rack": 77}))); // was on its way
    assert!(b.ui.ctx.track().is_none() && b.ui.ctx.set.track.get().is_none());
    b.topic("own.track", own_track(6, json!({})));
    assert_eq!(b.ui.ctx.track().unwrap().id, 106);
}
