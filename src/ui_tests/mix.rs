//! The Mix page.

use super::*;

fn mix(b: &Bench) -> &MixView {
    match &b.view.as_ref().unwrap().body {
        Body::Mix(m) => m,
        other => panic!("{other:?}"),
    }
}

fn set_track(track: usize, more: Value) -> Value {
    let mut v = json!({"ns": "track", "cmd": "set", "track": format!("id:{}", TRACK + track)});
    v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    v
}

#[test]
fn upper_buttons_choose_what_the_knobs_do() {
    let mut b = Bench::ready();
    assert_eq!((mix(&b).modes.join(" "), mix(&b).mode), ("Volume Pan Send A Send B".into(), 0));
    for _ in 0..3 {
        b.press(Button::Arrow(Dir::Right));
    }
    let k = |steps| Input::Turn(Enc::N(3), steps);
    assert_eq!(b.press(k(2)), [set_track(6, json!({"turn": true, "volume": 0.86}))]);
    assert_eq!(b.press(Button::Upper(1)), [] as [Value; 0]);
    assert_eq!(b.press(k(-10)), [set_track(6, json!({"turn": true, "pan": -0.1}))]);
    b.press(Button::Upper(3));
    assert_eq!(b.press(k(2)), [set_track(6, json!({"turn": true, "send": {"index": 1, "value": 0.51}}))]);
    b.press(Button::Upper(4)); // nothing there
    assert_eq!(mix(&b).mode, 3);
    b.topic("tracks", tracks(12, 1));
    assert_eq!(mix(&b).mode, 0);
}

#[test]
fn a_turned_knob_shows_its_value_before_live_says_it() {
    let mut b = Bench::ready();
    let knob = |b: &Bench| mix(b).columns[0].knob.clone().unwrap();
    assert_eq!(knob(&b).text, "live says");
    let sent = b.press_all(Input::Turn(Enc::N(0), 10));
    assert_eq!((knob(&b).at, knob(&b).text.as_str()), (0.9, "2.0 dB"));
    b.answer(sent[0].0, json!({"changed": ["volume"]}));
    b.topic("tracks", tracks(12, 2)); // still the old value
    assert_eq!(knob(&b).at, 0.9);
    b.wait(600);
    assert_eq!((knob(&b).at, knob(&b).text.as_str()), (0.85, "live says"));
    b.press(Button::Upper(1));
    b.press(Input::Turn(Enc::N(0), -20));
    assert_eq!((knob(&b).at, knob(&b).text.as_str()), (0.4, "10L"));
    b.press(Button::Upper(2));
    b.press(Input::Turn(Enc::N(0), 20));
    assert_eq!(knob(&b).text, "-16.0 dB");
}

#[test]
fn a_track_without_a_mixer_has_no_knob() {
    let mut b = Bench::ready();
    let mut v = tracks(3, 0);
    v["tracks"][1] = json!({"id": 101, "name": "2-MIDI", "color": 0});
    b.topic("tracks", v);
    b.size = Some((3, 8));
    b.send_window();
    assert_eq!(mix(&b).columns.len(), 3);
    assert_eq!(mix(&b).columns[1].knob, None);
    for n in [1, 3, 7] {
        assert_eq!(b.press(Input::Turn(Enc::N(n), 1)), [] as [Value; 0]);
    }
}

#[test]
fn lower_buttons_mute_solo_or_pick() {
    let mut b = Bench::ready();
    b.press(Button::Arrow(Dir::Right));
    b.press(Button::Mute);
    assert_eq!(b.press(Button::Lower(1)), [set_track(2, json!({"mute": false}))]); // is muted
    assert_eq!(b.press(Button::Lower(2)), [set_track(3, json!({"mute": true}))]);
    b.release(Button::Mute);
    b.press(Button::Solo);
    assert_eq!(b.press(Button::Lower(0)), [set_track(1, json!({"solo": true}))]);
    b.release(Button::Solo);
    assert_eq!(b.press(Button::Lower(2)), [] as [Value; 0]);
    let picked: Vec<_> = mix(&b).columns.iter().map(|c| c.track.picked).collect();
    assert_eq!(picked, [false, false, true, false, false, false, false, false]);
    let muted: Vec<_> = mix(&b).columns.iter().map(|c| c.track.mute).collect();
    assert_eq!(muted[..3], [false, false, true]); // at once
    b.set(2, 1);
    b.press(Button::Mute);
    assert_eq!(b.press(Button::Lower(5)), [] as [Value; 0]);
}

#[test]
fn the_track_of_the_push_3_is_marked_until_one_is_picked() {
    let mut b = Bench::ready();
    b.topic("tracks", selected(4));
    let picked = |b: &Bench| mix(b).columns.iter().position(|c| c.track.picked);
    assert_eq!(picked(&b), Some(4));
    b.press(Button::Lower(1));
    b.topic("tracks", selected(4));
    assert_eq!(picked(&b), Some(1));
}

/// Live's topic of the tracks is up to 2 s old, longer than the hand's pause.
#[test]
fn a_knob_goes_on_from_the_value_that_live_took() {
    let mut b = Bench::ready();
    for (i, key, first, second) in [
        (Input::Turn(Enc::N(0), 20), "volume", 0.95, 1.0),
        (Input::Turn(Enc::Master, 20), "volume", 0.6, 0.7),
        (Input::Turn(Enc::Tempo, 3), "v", 123., 126.),
    ] {
        let sent = b.press_all(i);
        assert_eq!(sent[0].1[key], first);
        b.answer(sent[0].0, json!({"changed": ["volume"]}));
        b.press(Button::Shift);
        b.wait(1000);
        b.release(Button::Shift);
        let sent = b.press_all(i);
        assert_eq!(sent[0].1[key], second, "{i:?}");
        b.answer(sent[0].0, json!({"changed": ["volume"]}));
    }
    let words = &mix(&b).columns[0].knob.as_ref().unwrap().text;
    assert_eq!(words, "6.0 dB");
}

#[test]
fn a_value_that_live_refused_is_not_kept() {
    let mut b = Bench::ready();
    let sent = b.press_all(Input::Turn(Enc::N(0), 20));
    b.live(error(sent[0].0, "bad_track"));
    b.wait(1000);
    assert_eq!(mix(&b).columns[0].knob.as_ref().unwrap().text, "live says");
}

#[test]
fn two_fast_presses_are_on_and_off() {
    let mut b = Bench::ready();
    b.press(Button::Mute);
    let on = b.press_all(Button::Lower(0));
    assert!(mix(&b).columns[0].track.mute); // shown before Live says it
    let off = b.press_all(Button::Lower(0));
    assert_eq!((&on[0].1["mute"], &off[0].1["mute"]), (&json!(true), &json!(false)));
    // what Live said before it had the press does not count
    let on = b.press_all(Button::Lower(0));
    b.topic("tracks", tracks(12, 2));
    assert!(mix(&b).columns[0].track.mute);
    b.answer(on[0].0, json!({"changed": ["mute"]}));
    b.topic("tracks", tracks(12, 2));
    assert!(!mix(&b).columns[0].track.mute);
    b.release(Button::Mute);
    b.press(Button::Solo);
    assert_eq!(b.press(Button::Lower(1))[0]["solo"], true);
    assert_eq!(b.press(Button::Lower(1))[0]["solo"], false);
    for (i, key, first) in [(Button::Metronome, "metronome", false), (Button::Record, "session_record", true)] {
        assert_eq!(b.press(i)[0][key], first);
        assert_eq!(b.press(i)[0][key], !first);
    }
    b.press(Button::Shift);
    assert_eq!(b.press(Button::Record)[0]["record_mode"], false);
    assert_eq!(b.press(Button::Record)[0]["record_mode"], true);
}

#[test]
fn a_press_that_live_refused_is_taken_back() {
    let mut b = Bench::ready();
    b.press(Button::Mute);
    let on = b.press_all(Button::Lower(0));
    b.live(error(on[0].0, "bad_track"));
    assert!(!mix(&b).columns[0].track.mute);
}
