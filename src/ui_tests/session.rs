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
    assert_eq!(b.press(pad(5, 5)), [] as [Value; 0]); // empty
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
