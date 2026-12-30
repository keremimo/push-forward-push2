//! Live stands still for so long that the line ends, and comes back. Or it is another Live, or another Set.

use super::device::{device, number, own_track as with_devices};
use super::notes::own_track;
use super::*;

/// This one is selected, in another Set. Its numbers can be the same by chance.
pub fn other_set(track: usize) -> Value {
    let mut v = selected(track);
    v["master"]["id"] = 98.into();
    v
}

/// A big plugin loads, and Live answers nothing.
fn stands(b: &mut Bench) {
    let hung_up = (0..340).any(|_| b.wait(25).contains(&json!("hang up")));
    assert!(hung_up);
    b.live(LiveMsg::Lost);
    assert_eq!(b.ui.ctx.plays(), None);
    b.live(LiveMsg::Up("0.7.0".into()));
}

fn takes(sent: &[(u64, Value)]) -> Vec<Value> {
    sent.iter().filter(|s| s.1["cmd"] == "take").map(|s| s.1["track"].clone()).collect()
}

fn tell(b: &mut Bench, topic: &str, data: Value) -> Vec<(u64, Value)> {
    b.all(Msg::Live(LiveMsg::Line(json!({"topic": topic, "data": data}))))
}

#[test]
fn the_same_live_has_our_track_still() {
    // Live says it in this or that order
    for own_first in [true, false] {
        let mut b = Bench::keys();
        stands(&mut b);
        assert_eq!(b.table().owner, None); // Live gave the track back
        let mut sent = vec![];
        if own_first {
            sent = tell(&mut b, "own.track", own_track(5, json!({})));
        }
        assert_eq!((takes(&sent), b.own["track"].clone()), (vec![], json!("selected"))); // we do not know yet
        let sent = tell(&mut b, "tracks", selected(5));
        assert_eq!((takes(&sent), b.own["track"].clone()), (vec![json!("id:102")], json!("id:102")));
        b.topic("own.track", own_track(5, json!({}))); // was on its way
        b.topic("own.track", own_track(2, json!({})));
        b.answer(Bench::asked(&sent, "take")[0], json!({"track": 2, "id": 102}));
        assert_eq!((b.table().owner, b.said().as_str()), (Some(102), ""));
    }
}

#[test]
fn device_and_clip_are_the_same_too() {
    let start = || {
        let mut b = Bench::locked();
        b.topic("own.device", device(0, 1, "EQ Eight", 5));
        b.ui.ctx.pick_clip(Some(1001));
        b.wait(25);
        b.topic("own.clip", own_clip(true));
        b.live(LiveMsg::Lost);
        b.live(LiveMsg::Up("0.7.0".into()));
        b.topic("tracks", selected(5));
        b.topic("own.track", with_devices(0, &["Serum 2", "EQ Eight"]));
        b
    };
    let mut b = start();
    b.topic("own.device", device(0, 1, "EQ Eight", 5));
    b.topic("own.clip", own_clip(true));
    assert_eq!([&b.own["track"], &b.own["device_id"], &b.own["clip_id"]], [&json!("id:100"), &json!(2001), &json!(1001)]);
    b.topic("own.device", device(0, 1, "New name", 5)); // later it is only another name
    assert_eq!(b.own["device_id"], 2001);
    // their numbers are those of others by now
    let mut b = start();
    b.topic("own.device", device(0, 1, "Reverb", 5));
    let mut c = own_clip(true);
    c["name"] = "Lead".into();
    b.topic("own.clip", c);
    assert_eq!([&b.own["device_id"], &b.own["clip_id"]], [&json!(number(0, 0)), &json!("playing")]);
}

#[test]
fn another_live_or_another_track_with_its_number_is_not_ours() {
    let mut named = selected(5);
    named["tracks"][2]["name"] = "Other".into();
    let mut kind = selected(5);
    kind["tracks"][2]["kind"] = "audio".into();
    for (what, now) in [("restart", other_set(5)), ("name", named), ("kind", kind)] {
        let mut b = Bench::keys();
        b.live(LiveMsg::Lost);
        b.live(LiveMsg::Up("0.7.0".into()));
        let sent = tell(&mut b, "tracks", now);
        assert_eq!((takes(&sent), b.said().as_str()), (vec![json!("id:105")], ""), "{what}");
        b.topic("tracks", if what == "restart" { other_set(7) } else { selected(7) });
        assert_eq!(b.own["track"], "id:105", "{what}");
    }
}

#[test]
fn a_track_that_was_deleted_meanwhile_gives_way() {
    let mut b = Bench::keys();
    b.live(LiveMsg::Lost);
    b.live(LiveMsg::Up("0.7.0".into()));
    let mut t = selected(5);
    t["tracks"].as_array_mut().unwrap().remove(2);
    b.topic("tracks", t);
    assert_eq!((b.own["track"].clone(), b.said().as_str()), (json!("id:103"), "YOUR TRACK IS GONE"));
}

/// The script runs on when another Set opens.
#[test]
fn another_set_on_the_same_line_starts_anew() {
    for own_first in [true, false] {
        let mut b = Bench::plays(&json!({}), json!({"drum_rack": 77})).0;
        b.topic("own.drums", super::steps_live::rack());
        b.press(pad(1, 7));
        b.let_go(1, 7);
        b.ui.ctx.pick_clip(Some(1001));
        b.wait(3000);
        if own_first {
            b.topic("own.track", Value::Null);
        }
        let sent = tell(&mut b, "tracks", other_set(5));
        assert_eq!((takes(&sent), b.said().as_str()), (vec![json!("id:105")], ""));
        assert_eq!((b.own["clip_id"].clone(), b.own["device_id"].clone()), (json!("playing"), Value::Null));
        // its drum rack has the same number by chance
        b.topic("own.track", own_track(5, json!({"drum_rack": 77})));
        b.topic("own.drums", super::steps_live::rack());
        assert_eq!((b.ui.ctx.drum_pad, b.ui.ctx.drum_pad_ours), (Some((77, 36)), false));
    }
}

/// Live is busy for longer than the hand rests, and still says the old value.
#[test]
fn a_value_stays_ours_until_live_has_it() {
    let first = |b: &mut Bench, e: Enc, steps: i8, key: &str| {
        let sent = b.press_all(Input::Turn(e, steps));
        (sent[0].0, sent[0].1[key].as_f64().unwrap())
    };
    for (name, e, key) in [("volume", Enc::N(0), "volume"), ("tempo", Enc::Tempo, "v"), ("device", Enc::N(0), "value")] {
        let mut b = if name == "device" { Bench::following() } else { Bench::ready() };
        if name == "device" {
            b.topic("own.device", device(0, 0, "Serum 2", 5));
        }
        let (id, low) = first(&mut b, e, -60, key);
        for ms in [700, 800, 3000] {
            b.wait(ms);
            assert_eq!(b.press(Input::Turn(e, 1)), [] as [Value; 0], "{name}"); // one open question
        }
        let sent = b.all(Msg::Live(LiveMsg::Line(json!({"id": id, "ok": true, "data": null}))));
        let next = sent[0].1[key].as_f64().unwrap();
        assert!(next > low && next < low + (low.abs() + 1.) * 0.06, "{name}: {low} then {next}");
        // the answer had no value in it: it is the one that we sent
        b.answer(sent[0].0, Value::Null);
        b.wait(700);
        let (_, last) = first(&mut b, e, -1, key);
        assert!(last < next, "{name}: {next} then {last}");
    }
}

/// It is an answer to a question that we gave up.
#[test]
fn a_late_answer_does_not_count_for_the_next_question() {
    let mut b = Bench::ready();
    let turn = |b: &mut Bench, steps| b.press_all(Input::Turn(Enc::N(0), steps));
    let old = turn(&mut b, -60)[0].0;
    for _ in 0..5 {
        b.wait(1900);
        b.topic("transport", transport()); // Live is there
    }
    assert!(turn(&mut b, -1).is_empty());
    let sent = b.wait_all(600);
    let new = Bench::asked(&sent, "set")[0];
    assert!(turn(&mut b, -1).is_empty());
    assert!(b.answer(old, Value::Null).is_empty()); // the new one is still open
    assert_eq!(b.answer(new, Value::Null).len(), 1);
}

/// The script forgets all that was ours when another Set opens.
#[test]
fn another_set_is_told_all_again() {
    let mut b = Bench::keys();
    b.slow = true;
    let sent = tell(&mut b, "tracks", other_set(5));
    let own = &sent.iter().find(|s| s.1["ns"] == "own").unwrap().1;
    assert!(own["window"].is_object() && own["track"] == "id:105", "{own}");
}
