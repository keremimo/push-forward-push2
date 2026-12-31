//! Clips, the place, transport, and what is kept.

use super::*;

#[test]
fn topics_run_only_while_a_push_2_is_there() {
    let mut b = Bench::new(&Value::Null);
    assert_eq!(b.live(LiveMsg::Up("0.7.0".into())), [] as [Value; 0]);
    assert_eq!(b.on(Msg::Plugged), [json!({"cmd": "subscribe", "topics": ALL})]);
    assert_eq!(b.on(Msg::Tick), [] as [Value; 0]);
    assert_eq!(b.on(Msg::Unplugged), [json!({"cmd": "unsubscribe", "topics": ALL})]);
}

#[test]
fn a_pad_starts_its_clip() {
    let mut b = Bench::ready();
    assert_eq!(b.press(PAD), [json!({"ns": "session", "cmd": "fire_clip", "track": "id:100", "scene": "id:500"})]);
    let mut v = selected(0);
    v["tracks"][5]["can_arm"] = false.into();
    b.topic("tracks", v);
    assert_eq!(b.press(pad(5, 5)), [] as [Value; 0]); // empty, and nothing can record there
    b.press(Button::Shift);
    b.press(Button::Arrow(Dir::Right));
    b.press(Button::Arrow(Dir::Down));
    b.release(Button::Shift);
    assert_eq!(b.press(pad(7, 7)), [json!({"ns": "session", "cmd": "fire_clip", "track": "id:111", "scene": "id:509"})]);
}

#[test]
fn scenes_and_stop() {
    let mut b = Bench::ready();
    assert_eq!(b.press(Button::Scene(7)), [json!({"ns": "session", "cmd": "fire_scene", "scene": "id:507"})]);
    assert_eq!(b.press(Button::StopClip), [] as [Value; 0]);
    assert_eq!(b.press(pad(5, 5)), [json!({"ns": "track", "cmd": "stop", "track": "id:105"})]);
    b.release(Button::StopClip);
    b.press(Button::Shift);
    assert_eq!(b.press(Button::StopClip), [json!({"ns": "session", "cmd": "stop_all"})]);
    b.release(Button::StopClip);
    b.set(2, 1);
    assert_eq!(b.press(Button::Scene(1)), [] as [Value; 0]); // there is none
    b.release(Button::Shift);
    b.press(Button::StopClip);
    assert_eq!(b.press(pad(2, 0)), [] as [Value; 0]);
}

#[test]
fn arrows_move_the_place_and_stop_at_the_end() {
    let mut b = Bench::ready();
    b.press(Button::Arrow(Dir::Right));
    b.press(Button::Arrow(Dir::Down));
    assert_eq!(b.place(), (1, 1));
    b.press(Button::Shift);
    b.press(Button::Arrow(Dir::Right));
    b.press(Button::Arrow(Dir::Down));
    b.release(Button::Shift);
    assert_eq!(b.place(), (4, 2));
    b.press(Button::Arrow(Dir::Right));
    assert_eq!(b.place(), (4, 2));
    b.press(Button::Shift);
    b.press(Button::Arrow(Dir::Left));
    b.press(Button::Arrow(Dir::Up));
    b.release(Button::Shift);
    b.press(Button::Arrow(Dir::Left));
    assert_eq!(b.place(), (0, 0));
}

#[test]
fn the_transport() {
    let mut b = Bench::ready();
    let t = |cmd: &str| json!({"ns": "transport", "cmd": cmd});
    assert_eq!(b.press(Button::Play), [t("play_toggle")]);
    assert_eq!(b.press(Button::Record), [json!({"ns": "transport", "cmd": "set", "session_record": true})]);
    assert_eq!(b.press(Button::Undo), [t("undo")]);
    assert_eq!(b.press(Button::Metronome), [json!({"ns": "transport", "cmd": "set", "metronome": false})]);
    assert_eq!(b.press(Button::TapTempo), [t("tap_tempo")]);
    b.press(Button::Master);
    assert_eq!(b.press(Button::Record), [json!({"ns": "transport", "cmd": "set", "record_mode": false})]);
    assert_eq!(b.release(Button::Master), [] as [Value; 0]);
    assert_eq!(b.ui.ctx.track_id(), None); // and nobody picked the master
    b.press(Button::Shift);
    assert_eq!(b.press(Button::Undo), [t("redo")]);
}

#[test]
fn tempo_and_master() {
    let mut b = Bench::ready();
    let tempo = |v: f64| json!({"ns": "transport", "cmd": "set_tempo", "v": v});
    let sent = b.press_all(Input::Turn(Enc::Tempo, 2));
    assert_eq!(sent[0].1, tempo(122.));
    assert_eq!(b.view.as_ref().unwrap().tempo, 122.);
    b.answer(sent[0].0, Value::Null);
    b.press(Button::Shift);
    let sent = b.press_all(Input::Turn(Enc::Tempo, -5));
    assert_eq!(sent[0].1, tempo(121.5));
    b.answer(sent[0].0, Value::Null);
    b.release(Button::Shift);
    b.wait(1000);
    b.topic("transport", json!({"tempo": 998.0}));
    b.wait(600);
    assert_eq!(b.press(Input::Turn(Enc::Tempo, 60)), [tempo(999.)]);
    assert_eq!(
        b.press(Input::Turn(Enc::Master, 2)),
        [json!({"ns": "track", "cmd": "set", "track": "master", "turn": true, "volume": 0.51})]
    );
}

#[test]
fn what_clips_do_shows_on_the_pads() {
    let mut b = Bench::ready();
    let (red, dark) = (nearest(RED), dim(nearest(RED)));
    let mut seen = vec![];
    for _ in 0..8 {
        seen.push([b.pad(0, 0), b.pad(1, 0), b.pad(2, 0), b.pad(3, 0), b.pad(4, 0)]);
        b.wait(125);
    }
    let playing: Vec<_> = seen.iter().map(|s| s[0]).collect();
    assert_eq!(playing, [red, red, red, red, dark, dark, dark, dark]);
    assert!(seen.iter().all(|s| s[1] == red && s[3] == 127 && s[4] == 0));
    assert_eq!(seen.iter().map(|s| s[2]).collect::<Vec<_>>(), [red, 0, red, 0, red, 0, red, 0]);
}

#[test]
fn a_pad_that_was_pressed_blinks_until_live_says_more() {
    let mut b = Bench::ready();
    let queued = pad(1, 0);
    b.press(queued);
    b.wait(125);
    assert_eq!(b.pad(1, 0), 0);
    b.send_window();
    assert_ne!(b.pad(1, 0), 0);
    // Live says nothing if nothing changed
    b.press(queued);
    assert_eq!(b.pad(1, 0), 0);
    b.wait(1000);
    assert_ne!(b.pad(1, 0), 0);
}

#[test]
fn buttons_show_what_is_on() {
    let mut b = Bench::ready();
    let (metronome, play, record, up, right) = (9, 85, 86, 46, 45);
    assert!(b.button(metronome) > b.button(3));
    assert_ne!(b.button(play), nearest(0x00_FF00));
    assert_eq!(b.button(record), 127); // arrangement record
    assert_eq!(b.button(up), 0); // no way
    assert_ne!(b.button(right), 0);
    b.topic("transport", json!({"playing": true}));
    assert_eq!(b.button(play), nearest(0x00_FF00));
    assert_ne!(b.button(record), 127);
    assert_ne!(b.button(43), 0);
    b.set(2, 1);
    assert_eq!((b.button(42), b.button(right)), (0, 0)); // no second scene
}

#[test]
fn nothing_is_held_after_a_new_plug() {
    let mut b = Bench::ready();
    for held in [Button::Shift, Button::StopClip, Button::Mute, Button::Solo] {
        b.press(held);
    }
    b.on(Msg::Unplugged);
    assert_eq!(b.press(PAD), [] as [Value; 0]);
    (b.view, b.lights) = (None, None);
    b.on(Msg::Plugged);
    assert!(b.view.is_some() && b.lights.is_some()); // it was dark
    b.set(12, 10);
    assert_eq!(b.press(PAD)[0]["cmd"], "fire_clip"); // not a stop
    b.press(Button::Arrow(Dir::Right));
    assert_eq!(b.place(), (1, 0));
}

#[test]
fn a_smaller_set_moves_the_place_back() {
    let mut b = Bench::ready();
    b.press(Button::Shift);
    b.press(Button::Arrow(Dir::Right));
    b.press(Button::Arrow(Dir::Down));
    b.release(Button::Shift);
    b.set(2, 1);
    assert_eq!(b.place(), (0, 0));
    b.set(0, 0);
    b.press(PAD);
    b.press(Button::Arrow(Dir::Right));
    b.set(12, 10);
    assert_eq!(b.place(), (0, 0));
}

#[test]
fn live_goes_and_comes_back() {
    let mut b = Bench::ready();
    b.live(LiveMsg::Lost);
    assert_eq!(b.view.as_ref().unwrap().body, Body::Say("LIVE IS NOT THERE"));
    assert_eq!(b.lights.as_ref().unwrap().pads, [0; 64]);
    assert!(b.lights.as_ref().unwrap().buttons.iter().all(|l| l.1 == 0));
    for i in [
        PAD,
        Button::Play.into(),
        Input::Turn(Enc::Tempo, 1),
        Input::Turn(Enc::Master, 1),
        Input::Turn(Enc::N(0), 1),
        Button::Lower(0).into(),
    ] {
        assert_eq!(b.press(i), [] as [Value; 0]);
    }
    b.live(LiveMsg::Up("0.6.4".into()));
    assert_eq!(b.view.as_ref().unwrap().body, Body::Say("UPDATE PUSHFORWARD, THEN RESTART LIVE"));
    assert_eq!(b.press(PAD), [] as [Value; 0]);
    assert_eq!(b.live(LiveMsg::Up("0.7.0".into())), [json!({"cmd": "subscribe", "topics": ALL})]);
    b.set(12, 10);
    assert_eq!(b.press(PAD).len(), 1);
}

#[test]
fn a_live_that_hangs_counts_as_gone() {
    let mut b = Bench::ready();
    let mut lines = vec![];
    for _ in 0..100 {
        lines.extend(b.wait(100));
    }
    assert_eq!(lines, [json!({"cmd": "hello"}), json!("hang up")]);
    assert_eq!(b.view.as_ref().unwrap().body, Body::Say("LIVE IS NOT THERE"));
}

#[test]
fn only_changes_go_out() {
    let mut b = Bench::ready();
    b.topic("own.window", json!({})); // no clip that blinks
    b.on(Msg::Tick);
    (b.view, b.lights) = (None, None);
    b.on(Msg::Tick);
    assert!(b.view.is_none() && b.lights.is_none());
}

#[test]
fn the_place_is_kept() {
    let mut b = Bench::ready();
    assert_eq!(b.saved, [] as [Value; 0]);
    b.press(Button::Arrow(Dir::Right));
    b.press(Button::Arrow(Dir::Down));
    b.press(Button::Device);
    assert_eq!(b.saved.len(), 3);
    let last = b.saved.pop().unwrap();
    assert_eq!(last, json!({"page": "device", "track": 1, "scene": 1, "knobs": 0}));
    let mut b = Bench::new(&last);
    b.live(LiveMsg::Up("0.7.0".into()));
    b.on(Msg::Plugged);
    b.set(12, 10);
    assert_eq!(b.place(), (1, 1));
    assert_eq!(b.saved, [] as [Value; 0]);
}

#[test]
fn odd_settings_give_the_start_values() {
    let odd = [json!(3), json!({"page": 1, "track": -1, "scene": "x", "knobs": 1.5}), json!([])];
    for v in odd {
        let mut b = Bench::new(&v);
        b.live(LiveMsg::Up("0.7.0".into()));
        b.on(Msg::Plugged);
        b.set(12, 10);
        assert_eq!(b.place(), (0, 0), "{v}");
        assert_eq!(b.saved, [] as [Value; 0], "{v}");
    }
    // far outside: no panic before the Set is there
    let mut b = Bench::new(&json!({"track": u64::MAX, "scene": u64::MAX, "knobs": u64::MAX}));
    b.live(LiveMsg::Up("0.7.0".into()));
    b.on(Msg::Plugged);
    b.topic("tracks", tracks(12, 2));
    b.press(PAD);
    b.set(12, 10);
    assert_eq!(b.place(), (4, 2));
}

/// As on the Push 3: a clip can be recorded there.
#[test]
fn the_empty_pads_of_an_armed_track_are_red() {
    let mut b = Bench::ready();
    let mut v = tracks(12, 2);
    v["tracks"][5].as_object_mut().unwrap().extend(json!({"can_arm": true, "arm": false}).as_object().unwrap().clone());
    b.topic("tracks", v);
    let column = |b: &Bench, col: usize| (0..8).map(|row| b.pad(col, row)).collect::<Vec<_>>();
    assert_eq!(column(&b, 5), [0; 8]);
    let clips: Vec<_> = (0..4).map(|col| b.pad(col, 0)).collect();
    for _ in 0..2 {
        b.press(Button::Lower(5));
        b.release(Button::Lower(5));
    }
    // at once, before Live says it
    assert_eq!(column(&b, 5), [crate::lights::RED_SHADE; 8]);
    assert_eq!((column(&b, 6), b.pad(5, 7)), (vec![0; 8], crate::lights::RED_SHADE));
    assert_eq!((0..4).map(|col| b.pad(col, 0)).collect::<Vec<_>>(), clips);
    for _ in 0..2 {
        b.press(Button::Lower(5));
        b.release(Button::Lower(5));
    }
    assert_eq!(column(&b, 5), [0; 8]);
}

#[test]
fn an_armed_track_keeps_its_clips_and_is_dark_where_no_clip_can_start() {
    let mut b = Bench::ready();
    let mut v = tracks(12, 2);
    v["tracks"][0].as_object_mut().unwrap().extend(json!({"can_arm": true, "arm": true}).as_object().unwrap().clone());
    b.topic("tracks", v);
    let red = crate::lights::RED_SHADE;
    assert_eq!((b.pad(0, 0), b.pad(0, 1)), (nearest(RED), red));
    let mut w = window(&b.own["window"], 12, 10);
    w["grid"][1][0] = false.into(); // its stop button was taken away
    b.topic("own.window", w);
    assert_eq!((b.pad(0, 1), b.pad(0, 2)), (0, red));
}

/// Tracks 2 and 6 are armed, track 2 is ours.
fn armed() -> Bench {
    let mut b = Bench::ready();
    let mut v = selected(1);
    for t in [1, 5] {
        v["tracks"][t].as_object_mut().unwrap().extend(json!({"can_arm": true, "arm": true}).as_object().unwrap().clone());
    }
    b.topic("tracks", v);
    b.topic("own.track", own_track(None));
    b
}

fn records(track: usize, scene: usize, length: f64) -> Value {
    let (track, scene) = (format!("id:{}", TRACK + track), format!("id:{}", SCENE + scene));
    line("session", "record", json!({"track": track, "scene": scene, "length": length, "only_empty": true}))
}

#[test]
fn a_red_pad_of_the_own_track_records_the_own_clip() {
    let mut b = armed();
    let sent = b.press_all(pad(1, 3));
    assert_eq!(sent.iter().map(|s| s.1.clone()).collect::<Vec<_>>(), [records(1, 3, 0.)]);
    b.answer(sent[0].0, json!({"does": "record"}));
    assert_eq!(b.said(), "RECORDS UNTIL YOU PRESS AGAIN");
    let mut w = window(&b.own["window"], 12, 10);
    w["grid"][3][1] = json!({"id": 4711, "name": "", "color": 1, "recording": true, "midi": true});
    b.topic("own.window", w);
    assert_eq!(b.own["clip_id"], 4711);
    // the same pad ends it: the clip plays. To start it would leave overdub on
    let sent = b.press_all(pad(1, 3));
    assert_eq!(sent[0].1, line("session", "record", json!({"clip_id": 4711, "only_end": true})));
    b.answer(sent[0].0, json!({"does": "end"}));
    assert_eq!(b.said(), "RECORDED");
}

#[test]
fn a_pad_ends_the_recording_of_any_track() {
    let mut b = Bench::ready();
    let mut w = window(&b.own["window"], 12, 10);
    w["grid"][3][5] = json!({"id": 4711, "name": "", "color": 1, "recording": true, "midi": false});
    b.topic("own.window", w);
    assert_eq!(b.press(pad(5, 3)), [line("session", "record", json!({"clip_id": 4711, "only_end": true}))]);
}

/// Tracks 2 to 6 can be armed, none is. Track 2 is ours.
fn can_arm() -> Bench {
    let mut b = Bench::ready();
    let mut v = selected(1);
    (1..6).for_each(|t| v["tracks"][t]["can_arm"] = true.into());
    b.topic("tracks", v);
    b.topic("own.track", own_track(None));
    b
}

fn arm(track: usize, on: bool) -> Value {
    line("track", "set", json!({"track": format!("id:{}", TRACK + track), "arm": on}))
}

#[test]
fn an_empty_pad_goes_to_its_track_arms_it_and_records() {
    let mut b = can_arm();
    b.press(Button::FixedLength);
    b.release(Button::FixedLength);
    let sent = b.press_all(pad(5, 2));
    assert_eq!(
        sent.iter().map(|s| s.1.clone()).filter(|v| v["ns"] != "own").collect::<Vec<_>>(),
        [arm(5, true), records(5, 2, 8.)]
    );
    b.answer(sent.last().unwrap().0, json!({"does": "record"}));
    assert_eq!((b.said().as_str(), &b.own["track"]), ("RECORDS 2 BARS", &json!("id:105")));
    // another clip plays there: it is not the new one
    b.topic("own.track", json!({"id": 105, "kind": "midi", "name": "x", "color": RED, "devices": [], "clip_id": 1005}));
    assert_eq!(b.own["clip_id"], Value::Null);
    let mut w = window(&b.own["window"], 12, 10);
    w["grid"][2][5] = json!({"id": 4711, "name": "", "color": 1, "recording": true, "midi": true});
    b.topic("own.window", w);
    assert_eq!(b.own["clip_id"], 4711);
    // ours too, when it is not armed
    let mut b = can_arm();
    assert_eq!(b.press(pad(1, 3)), [arm(1, true), records(1, 3, 0.)]);
}

/// Overdub is for all armed tracks.
#[test]
fn a_pad_takes_off_the_arm_of_the_pad_before() {
    let mut b = can_arm();
    b.press(pad(4, 2));
    let sent = b.press(pad(2, 2)); // the first one waits for its bar: it shall record too
    assert!(!sent.contains(&arm(4, false)) && sent.contains(&arm(2, true)), "{sent:?}");
    let mut b = can_arm();
    let id = Bench::asked(&b.press_all(pad(4, 2)), "record")[0];
    b.answer(id, json!({"does": "record"}));
    let state = |b: &mut Bench, track: usize, state: &str| {
        let mut w = window(&b.own["window"], 12, 10);
        w["grid"][2][track] = json!({"id": 4710, "name": "", "color": 1, "midi": true});
        w["grid"][2][track][state] = true.into();
        b.topic("own.window", w);
    };
    state(&mut b, 4, "playing");
    let sent = b.press(pad(5, 2));
    assert!(sent.contains(&arm(4, false)) && sent.contains(&arm(5, true)), "{sent:?}");
    // one that records goes on
    state(&mut b, 5, "recording");
    let sent = b.press(pad(2, 2));
    assert!(!sent.contains(&arm(5, false)) && sent.contains(&arm(2, true)), "{sent:?}");
    // and one that the user armed
    let mut b = armed();
    b.press(pad(1, 3));
    assert!(b.press(pad(5, 2)).iter().all(|v| v["cmd"] != "set" || v["ns"] == "own"));
}

#[test]
fn a_quick_second_tap_ends_the_recording() {
    let mut b = can_arm();
    b.press(pad(1, 3));
    let sent = b.press(pad(1, 3)); // Live did not show the clip yet
    assert_eq!(sent, [line("session", "record", json!({"track": "id:101", "scene": "id:503", "length": 0.0}))]);
}

#[test]
fn a_red_pad_blinks_until_its_clip_records() {
    let mut b = armed();
    let red = crate::lights::RED;
    let blinks = |b: &mut Bench| {
        let mut seen: Vec<_> = (0..16).map(|_| (b.wait(125), b.pad(5, 2)).1).filter(|c| *c != WHITE).collect(); // it is ours too
        seen.sort_unstable();
        seen.dedup();
        seen == [0, red]
    };
    assert!(!blinks(&mut b));
    b.press(pad(5, 2));
    let mut w = window(&b.own["window"], 12, 10);
    w["tracks"][5]["fired"] = 2.into(); // Live waits for the next bar
    b.topic("own.window", w);
    b.wait(2000);
    assert!(blinks(&mut b));
    assert_eq!(b.pad(5, 3), crate::lights::RED_SHADE);
    b.send_window(); // it was stopped before
    assert!(!blinks(&mut b));
}

#[test]
fn held_buttons_do_their_own_thing_with_a_red_pad() {
    for held in
        [Button::Select, Button::Delete, Button::Duplicate, Button::Quantize, Button::Mute, Button::Solo, Button::StopClip]
    {
        let mut b = armed();
        b.press(held);
        assert!(b.press(pad(1, 3)).iter().all(|v| v["cmd"] != "record"), "{held:?}");
    }
    let mut b = armed(); // its stop button was taken away: dark, and nothing starts
    let mut w = window(&b.own["window"], 12, 10);
    w["grid"][3][1] = false.into();
    b.topic("own.window", w);
    assert_eq!(b.press(pad(1, 3)), [] as [Value; 0]);
}
