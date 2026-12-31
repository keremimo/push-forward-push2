//! Keep apart is off: both Pushes are on the same track.

use super::*;

/// Keep apart is off, and track 2 is selected on the Push 3.
fn both() -> Bench {
    let mut b = Bench::new(&json!({"apart": "off"})).start();
    b.set(12, 10);
    push_3_picks(&mut b, 1);
    b
}

/// What went to the Push 3 with it.
fn push_3_picks(b: &mut Bench, track: usize) -> Vec<Value> {
    let mut sent = b.topic("tracks", selected(track));
    sent.extend(b.wait(50));
    sent.retain(|v| v["cmd"] == "select");
    sent
}

/// The same.
fn push_2_picks(b: &mut Bench, button: u8) -> Vec<Value> {
    let mut sent = b.press(Button::Lower(button));
    sent.extend(b.release(Button::Lower(button)));
    sent.extend(b.wait(50));
    sent.retain(|v| v["cmd"] == "select");
    sent
}

fn select(track: usize) -> [Value; 1] {
    [line("track", "select", json!({"track": format!("id:{}", TRACK + track)}))]
}

#[test]
fn not_apart_the_push_2_goes_to_the_track_of_the_push_3() {
    let mut b = both();
    assert_eq!(b.own["track"], "id:101");
    push_3_picks(&mut b, 4);
    assert_eq!((&b.own["track"], &b.own["window"]["track"]), (&json!("id:104"), &json!(0)));
    push_3_picks(&mut b, 10); // the pads go along
    assert_eq!((&b.own["track"], &b.own["window"]["track"]), (&json!("id:110"), &json!(3)));
    // and after one that was picked here
    push_2_picks(&mut b, 2);
    push_3_picks(&mut b, 5);
    assert_eq!(b.own["track"], "id:105");
    push_3_picks(&mut b, 0);
    assert_eq!(b.own["track"], "id:100");
}

#[test]
fn apart_the_track_stays_until_that_is_turned_off() {
    let mut b = Bench::ready();
    push_3_picks(&mut b, 1);
    push_3_picks(&mut b, 4);
    assert_eq!(b.own["track"], "id:101");
    b.ui.ctx.kept.set("apart", "off");
    b.wait(50);
    assert_eq!(b.own["track"], "id:104");
}

/// It would get no more notes.
#[test]
fn a_track_that_records_stays_ours() {
    let mut b = both();
    let mut c = own_clip(true);
    c["recording"] = true.into();
    b.topic("own.track", own_track(Some(1001)));
    b.topic("own.clip", c.clone());
    push_3_picks(&mut b, 4);
    assert_eq!((b.own["track"].clone(), b.said().as_str()), (json!("id:101"), "YOUR TRACK RECORDS: IT STAYS"));
    c["recording"] = false.into();
    b.topic("own.clip", c);
    b.wait(50);
    assert_eq!(b.own["track"], "id:101"); // no jump out of the new clip
    push_3_picks(&mut b, 5);
    assert_eq!(b.own["track"], "id:105");
}

#[test]
fn a_device_that_follows_goes_on_to_do_so_on_the_next_track() {
    let mut b = both();
    b.ui.ctx.follow();
    push_3_picks(&mut b, 4);
    assert_eq!((&b.own["track"], &b.own["device_id"]), (&json!("id:104"), &json!("selected")));
}

#[test]
fn not_apart_the_push_3_goes_to_the_track_of_the_push_2() {
    let mut b = both();
    assert_eq!(push_2_picks(&mut b, 4), select(4));
    assert!(b.wait(100).iter().all(|v| v["cmd"] != "select")); // once
    assert_eq!(push_3_picks(&mut b, 4).len(), 0); // Live says that it did
    // the Push 3 went there itself: it is not told
    assert_eq!(push_3_picks(&mut b, 6).len(), 0);
    assert_eq!(b.own["track"], "id:106");
    // Main too, and back
    let master = |b: &mut Bench| {
        let mut sent = b.press(Button::Master);
        sent.extend(b.release(Button::Master));
        sent.extend(b.wait(50));
        sent.retain(|v| v["cmd"] == "select");
        sent
    };
    assert_eq!(master(&mut b), [line("track", "select", json!({"track": "id:99"}))]);
    let mut v = selected(6);
    v["selected"] = "master".into();
    b.topic("tracks", v);
    b.wait(2000);
    assert_eq!(b.own["track"], "id:99");
    assert_eq!(master(&mut b), select(6));
}

/// Live tells of its selection each half a second.
#[test]
fn old_news_of_live_does_not_take_the_track_back() {
    let mut b = both();
    push_2_picks(&mut b, 4);
    push_3_picks(&mut b, 1); // from before
    assert_eq!(b.own["track"], "id:104");
    push_2_picks(&mut b, 5);
    push_3_picks(&mut b, 4); // the first of the two
    assert_eq!(b.own["track"], "id:105");
    push_3_picks(&mut b, 5);
    push_3_picks(&mut b, 4); // now it is the Push 3
    assert_eq!(b.own["track"], "id:104");
    // both at the same time: the Push 3 was the last one, and Live never says ours
    push_2_picks(&mut b, 2);
    push_3_picks(&mut b, 6);
    assert_eq!(b.own["track"], "id:102");
    b.wait(2000);
    assert_eq!(b.own["track"], "id:106");
}

#[test]
fn a_select_that_live_does_not_do_is_not_tried_again() {
    let mut b = both();
    push_2_picks(&mut b, 4);
    assert!(b.wait(2000).iter().all(|v| v["cmd"] != "select"));
    assert_eq!(b.own["track"], "id:104");
}

#[test]
fn apart_the_push_3_is_left_alone() {
    let mut b = Bench::ready();
    push_3_picks(&mut b, 1);
    assert_eq!(push_2_picks(&mut b, 4).len(), 0);
    // turned off: the Push 2 goes to the other one, not the other way round
    b.ui.ctx.kept.set("apart", "off");
    assert!(b.wait(50).iter().all(|v| v["cmd"] != "select"));
    assert_eq!(b.own["track"], "id:101");
}

#[test]
fn at_the_start_and_after_live_was_away_nothing_is_selected() {
    let mut b = Bench::new(&json!({"apart": "off"})).start();
    assert_eq!(push_3_picks(&mut b, 3).len(), 0);
    assert_eq!(b.own["track"], "id:103");
    let mut v = selected(2);
    v["master"]["id"] = 77.into(); // another Set
    let mut sent = b.topic("tracks", v);
    sent.extend(b.wait(50));
    assert!(sent.iter().all(|v| v["cmd"] != "select"));
    assert_eq!(b.own["track"], "id:102");
}

/// Live ends a recording on the selected track of the Push 3 when another one is selected.
#[test]
fn a_recording_of_the_push_3_is_not_ended() {
    let mut b = both();
    let mut c = own_clip(true);
    c["recording"] = true.into();
    b.topic("own.track", own_track(Some(1001)));
    b.topic("own.clip", c.clone());
    push_3_picks(&mut b, 4); // ours stays
    let mut w = window(&b.own["window"], 12, 10);
    w["grid"][2][4] = json!({"id": 4711, "name": "", "color": 1, "recording": true, "midi": true});
    b.topic("own.window", w);
    assert_eq!(push_2_picks(&mut b, 6).len(), 0);
    assert_eq!((b.own["track"].clone(), b.said().as_str()), (json!("id:106"), "THE PUSH 3 RECORDS: IT STAYS"));
}

/// With an arm of the user the recording goes on.
#[test]
fn an_armed_track_that_records_does_not_hold_the_push_3() {
    let mut b = both();
    let mut v = selected(1);
    v["tracks"][1]["arm"] = true.into();
    b.topic("tracks", v);
    let mut w = window(&b.own["window"], 12, 10);
    w["grid"][2][1] = json!({"id": 4711, "name": "", "color": 1, "recording": true, "midi": true});
    b.topic("own.window", w);
    assert_eq!(push_2_picks(&mut b, 4), select(4));
}
