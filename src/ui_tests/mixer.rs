//! The Mix page with one track alone and with the return tracks, and what else the buttons below the screen do.

use super::device::own_track;
use super::mix::{mix, set_track};
use super::*;

const NONE: [Value; 0] = [];

/// 12 tracks, `returns` return tracks with numbers from 80, and as many sends. Track 3 is a group.
fn set(returns: usize) -> Value {
    let mut v = tracks(12, returns);
    let one = |i: usize| {
        json!({"id": 80 + i, "name": format!("{}-Return", char::from(b'A' + i as u8)), "kind": "return", "color": RED,
               "volume": mixer(0.7, 0.), "pan": mixer(0., -1.), "sends": vec![mixer(0.1, 0.); returns]})
    };
    v["returns"] = (0..returns).map(one).collect();
    v["master"]["kind"] = "master".into();
    (v["tracks"][3]["foldable"], v["tracks"][3]["folded"]) = (true.into(), false.into());
    v["selected"] = 1.into();
    v
}

fn bench(returns: usize) -> Bench {
    let mut b = Bench::ready();
    b.topic("tracks", set(returns));
    b
}

fn names(b: &Bench) -> String {
    mix(b).tracks.iter().map(|t| if t.picked { format!("[{}]", t.text) } else { t.text.clone() }).collect::<Vec<_>>().join(" ")
}

fn labels(b: &Bench) -> String {
    mix(b).knobs.iter().flatten().map(|k| k.name.as_str()).collect::<Vec<_>>().join(" ")
}

fn said(b: &Bench) -> &str {
    b.view.as_ref().unwrap().said.as_deref().unwrap_or("")
}

fn track_of(sent: &[Value]) -> &Value {
    &sent[0]["track"]
}

#[test]
fn mix_again_is_the_own_track_alone() {
    let mut b = bench(7);
    b.press(Button::Mix);
    let m = mix(&b);
    assert_eq!((m.alone.as_deref(), m.mode, m.more), (Some("2-Track"), None, (false, true)));
    assert_eq!(labels(&b), "Volume Pan A-Return B-Return C-Return D-Return E-Return F-Return");
    let k = |n, steps| Input::Turn(Enc::N(n), steps);
    assert_eq!(b.press(k(0, 2)), [set_track(1, json!({"turn": true, "volume": 0.86}))]);
    assert_eq!(b.press(k(7, 2)), [set_track(1, json!({"turn": true, "send": {"index": 5, "value": 0.51}}))]);
    b.press(Button::Page(Dir::Right));
    assert_eq!((labels(&b).as_str(), mix(&b).more), ("G-Return", (true, false)));
    assert_eq!(b.press(k(0, 2)), [set_track(1, json!({"turn": true, "send": {"index": 6, "value": 0.51}}))]);
    assert_eq!(b.press(k(1, 2)), NONE);
    // another track, from its start
    b.press(Button::Lower(4));
    assert_eq!((mix(&b).alone.as_deref(), labels(&b).starts_with("Volume")), (Some("5-Track"), true));
    // and back to 8 tracks, two ways
    b.press(Button::Mix);
    assert_eq!((mix(&b).alone.clone(), mix(&b).mode), (None, Some(0)));
    b.press(Button::Mix);
    b.press(Button::Upper(1));
    assert_eq!((mix(&b).alone.clone(), mix(&b).mode), (None, Some(1)));
}

#[test]
fn back_from_the_browser_it_is_as_before() {
    let mut b = bench(1);
    for alone in [None, Some("2-Track")] {
        assert_eq!(mix(&b).alone.as_deref(), alone);
        b.press(Button::Browse);
        b.press(Button::Mix); // the browser was over it
        assert_eq!(mix(&b).alone.as_deref(), alone);
        b.press(Button::Mix);
    }
}

#[test]
fn one_track_alone_is_kept() {
    let mut b = bench(1);
    b.press(Button::Device);
    b.press(Button::Mix); // from another page it only opens
    assert_eq!(mix(&b).alone, None);
    b.press(Button::Mix);
    let saved = b.saved.last().unwrap().clone();
    let mut b = Bench::new(&saved).start();
    b.topic("tracks", set(1));
    assert_eq!(mix(&b).alone.as_deref(), Some("2-Track"));
}

#[test]
fn the_last_upper_button_shows_the_return_tracks() {
    let mut b = bench(12);
    assert_eq!(mix(&b).returns, Some(false));
    b.press(Button::Upper(7));
    assert_eq!((mix(&b).returns, mix(&b).tracks.len(), mix(&b).more), (Some(true), 8, (false, true)));
    assert_eq!(track_of(&b.press(Input::Turn(Enc::N(1), 1))), "id:81");
    b.press(Button::Page(Dir::Right));
    assert_eq!(names(&b), "I-Return J-Return K-Return L-Return");
    b.press(Button::Lower(3));
    assert_eq!((b.own["track"].clone(), names(&b).ends_with("[L-Return]")), (json!("id:91"), true));
    b.press(Button::Mute);
    assert_eq!(b.press(Button::Lower(0)), [json!({"ns": "track", "cmd": "set", "track": "id:88", "mute": true})]);
    b.release(Button::Mute);
    b.press(Button::Upper(7));
    assert!(names(&b).starts_with("1-Track"));
    // a Set without them
    let mut b = bench(0);
    assert_eq!(mix(&b).returns, None);
    b.press(Button::Upper(7));
    assert!(names(&b).starts_with("1-Track"));
}

#[test]
fn return_tracks_that_are_gone_make_room() {
    let mut b = bench(12);
    b.press(Button::Upper(7));
    b.press(Button::Page(Dir::Right));
    b.topic("tracks", set(2));
    assert_eq!(names(&b), "A-Return B-Return");
    b.topic("tracks", set(0));
    assert!(names(&b).starts_with("1-Track"));
}

#[test]
fn more_sends_than_buttons() {
    let mut b = bench(7);
    assert_eq!(
        (mix(&b).modes.join(" ").as_str(), mix(&b).more),
        ("Volume Pan Send A Send B Send C Send D Send E", (false, true))
    );
    b.press(Button::Page(Dir::Right));
    assert_eq!((mix(&b).modes.join(" ").as_str(), mix(&b).mode), ("Volume Pan Send F Send G", Some(0)));
    b.press(Button::Upper(3));
    assert_eq!(mix(&b).mode, Some(3));
    assert_eq!(b.press(Input::Turn(Enc::N(0), 2))[0]["send"]["index"], 6);
    b.press(Button::Page(Dir::Left));
    assert_eq!(mix(&b).mode, None); // it is on, but not shown
    // at the next start its page is there
    let saved = b.saved.last().unwrap().clone();
    let mut b = Bench::new(&saved);
    b.live(LiveMsg::Up("0.7.0".into()));
    b.on(Msg::Plugged);
    b.topic("tracks", set(7));
    assert_eq!(mix(&b).mode, Some(3));
}

#[test]
fn while_master_is_held_the_return_tracks_are_there() {
    for page in [Button::Mix, Button::Device] {
        let mut b = bench(2);
        b.press(Button::Device);
        b.press(page);
        b.press(Button::Master);
        let shown = match &b.view.as_ref().unwrap().body {
            Body::Mix(m) => &m.tracks,
            Body::Device(d) => &d.tracks,
            other => panic!("{other:?}"),
        };
        assert_eq!(shown.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(), ["A-Return", "B-Return"]);
        b.press(Button::Lower(1));
        b.release(Button::Master);
        assert_eq!(b.own["track"], "id:81"); // and not the master
        b.press(Button::Master);
        assert_eq!(b.press(Button::Lower(5)), NONE);
        assert_eq!(b.own["track"], "id:81");
    }
}

#[test]
fn shift_folds_a_group() {
    let mut b = bench(2);
    assert_eq!(mix(&b).tracks[3].text, "- 4-Track");
    b.press(Button::Shift);
    let sent = b.press_all(Button::Lower(3));
    assert_eq!(sent[0].1, set_track(3, json!({"fold": true})));
    assert_eq!((mix(&b).tracks[3].text.as_str(), b.own["track"].clone()), ("+ 4-Track", json!("selected")));
    b.live(error(sent[0].0, "bad_arg"));
    assert_eq!(mix(&b).tracks[3].text, "- 4-Track");
    b.press(Button::Lower(4)); // no group: it is picked
    assert_eq!(b.own["track"], "id:104");
}

#[test]
fn tracks_are_not_deleted_here() {
    let mut b = bench(2);
    b.topic("own.track", own_track(1, &[]));
    b.press(Button::Delete);
    assert_eq!((b.press(Button::Lower(3)), said(&b)), (vec![], "DELETE TRACKS ON THE PUSH 3"));
    assert_eq!(b.own["track"], "selected");
}
