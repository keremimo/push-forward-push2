//! A held button with a pad, a scene button, an arrow or a button at the screen: it does its own thing, and starts nothing.

use super::device::{device, own_track as on_track, page};
use super::*;

const NONE: [Value; 0] = [];

fn stop(track: usize) -> Value {
    line("track", "stop", json!({"track": format!("id:{}", TRACK + track)}))
}

fn set(track: usize, more: Value) -> Value {
    let mut v = line("track", "set", json!({"track": format!("id:{}", TRACK + track)}));
    v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    v
}

/// Let go so soon that it would count as pressed alone.
fn let_go(b: &mut Bench, button: Button) -> Vec<Value> {
    b.now += Duration::from_millis(200);
    b.release(button)
}

fn on_devices() -> Bench {
    let mut b = Bench::locked();
    b.topic("own.device", device(0, 1, "EQ Eight", 5));
    b
}

#[test]
fn an_arrow_with_a_taken_clip_moves_the_pads_and_no_device() {
    let mut b = on_devices();
    b.press(Button::Duplicate);
    b.press(pad(1, 0));
    assert_eq!(b.press(Button::Arrow(Dir::Right)), NONE);
    assert_eq!(b.ui.ctx.place(), (1, 0));
    let paste = line("session", "copy_clip", json!({"clip_id": 1001, "to_track": "id:101", "to_scene": "id:505"}));
    assert_eq!(b.press(pad(0, 5)), [paste]);
    assert_eq!(let_go(&mut b, Button::Duplicate), NONE);
    // looked for a place, and thought better of it
    b.press(Button::Duplicate);
    b.press(pad(0, 0));
    b.press(Button::Arrow(Dir::Left));
    assert_eq!(let_go(&mut b, Button::Duplicate), NONE);
    // without a clip it is the device, also when another clip was taken before
    b.press(Button::Duplicate);
    assert_eq!(b.press(Button::Arrow(Dir::Right)), [line("device", "move", json!({"device_id": 2001, "by": 1}))]);
    assert_eq!(let_go(&mut b, Button::Duplicate), NONE);
}

#[test]
fn a_clip_that_was_taken_before_the_notes_is_forgotten() {
    let mut b = on_devices();
    b.press(Button::Duplicate);
    b.press(pad(1, 0));
    b.press(Button::Note);
    b.release(Button::Duplicate);
    b.press(Button::Duplicate);
    assert_eq!(b.press(Button::Arrow(Dir::Left)), [line("device", "move", json!({"device_id": 2001, "by": -1}))]);
}

#[test]
fn duplicate_and_an_arrow_copies_nothing() {
    for dir in [Dir::Down, Dir::Right] {
        let mut b = Bench::clip();
        b.press(Button::Duplicate);
        assert_eq!(b.press(Button::Arrow(dir)), NONE);
        assert_eq!(let_go(&mut b, Button::Duplicate), NONE, "{dir:?}");
    }
}

#[test]
fn stop_clip_with_a_pad_a_scene_and_a_track_button() {
    let mut b = Bench::clip();
    let own = b.own["track"].clone();
    b.press(Button::StopClip);
    assert_eq!(b.press(pad(3, 0)), [stop(3)]);
    assert_eq!(b.press(Button::Scene(2)), [line("session", "stop_all", json!({}))]);
    assert_eq!(b.press(Button::Lower(4)), [stop(4)]);
    assert_eq!(b.own["track"], own); // and picks none
    assert_eq!(let_go(&mut b, Button::StopClip), NONE);
}

#[test]
fn mute_and_solo_with_a_pad_are_for_its_track() {
    for (button, what, word) in [(Button::Mute, "mute", "MUTE"), (Button::Solo, "solo", "SOLO")] {
        let mut b = Bench::clip();
        b.press(button);
        assert_eq!(b.press(pad(3, 0)), [set(3, json!({what: true}))]);
        assert_eq!(b.said(), format!("{word}: 4-TRACK"));
        assert_eq!(b.press(pad(5, 5)), [set(5, json!({what: true}))]); // an empty one too
        assert_eq!(b.press(pad(3, 1)), [set(3, json!({what: false}))]);
        assert_eq!(b.said(), format!("{word} OFF: 4-TRACK"));
        assert_eq!(let_go(&mut b, button), NONE);
    }
}

#[test]
fn mute_and_solo_start_no_scene_and_say_so() {
    for (button, word) in [(Button::Mute, "MUTE"), (Button::Solo, "SOLO")] {
        let mut b = Bench::clip();
        b.press(button);
        assert_eq!((b.press(Button::Scene(1)), b.said()), (vec![], format!("{word} DOES NOTHING WITH A SCENE")));
        assert_eq!(let_go(&mut b, button), NONE);
    }
}

#[test]
fn mute_and_solo_above_a_device_say_that_they_do_nothing() {
    for (button, word) in [(Button::Mute, "MUTE"), (Button::Solo, "SOLO")] {
        let mut b = on_devices();
        b.press(button);
        assert_eq!((b.press(Button::Upper(0)), b.said()), (vec![], format!("{word} DOES NOTHING WITH A DEVICE")));
        assert_eq!((let_go(&mut b, button), b.own["device_id"].clone()), (vec![], json!(2001)));
    }
}

/// Another mode of Mix, and the track was mute too.
#[test]
fn a_button_above_the_screen_uses_up_what_is_held() {
    for held in [Button::Mute, Button::Solo, Button::StopClip] {
        let mut b = Bench::clip();
        b.press(held);
        b.press(Button::Upper(1));
        assert_eq!(let_go(&mut b, held), NONE, "{held:?}");
    }
}

#[test]
fn delete_and_automate_with_a_clip_pad_is_only_that_clip() {
    for first in [Button::Automate, Button::Delete] {
        let second = if first == Button::Delete { Button::Automate } else { Button::Delete };
        for (i, cmd) in [(pad(3, 0), "delete_clip"), (Button::Scene(1).into(), "delete_scene")] {
            let mut b = Bench::clip();
            b.press(Button::Delete);
            b.press(Button::Automate);
            assert_eq!(b.press(i)[0]["cmd"], cmd);
            assert_eq!((b.release(first), b.release(second)), (vec![], vec![]), "{first:?}");
        }
    }
}

fn name(b: &Bench) -> &'static str {
    b.ui.pages[b.ui.page].name()
}

#[test]
fn quantize_held_longer_goes_back_if_it_was_for_a_pad() {
    for from in [Button::Mix, Button::Device, Button::Browse] {
        let mut b = Bench::clip();
        b.press(from);
        let before = name(&b);
        b.press(Button::Quantize);
        b.wait(600);
        assert_eq!(name(&b), "quantize");
        assert_eq!(b.press(pad(1, 0))[0]["cmd"], "quantize");
        assert_eq!(name(&b), "quantize"); // grid and amount can be seen
        b.release(Button::Quantize);
        assert_eq!(name(&b), before);
        // held for the page
        b.press(Button::Quantize);
        b.wait(600);
        b.release(Button::Quantize);
        assert_eq!(name(&b), "quantize");
        // it was open: it stays
        b.press(Button::Quantize);
        b.wait(600);
        b.press(pad(1, 0));
        b.release(Button::Quantize);
        assert_eq!(name(&b), "quantize");
    }
    // another page was opened meanwhile
    let mut b = Bench::clip();
    b.press(Button::Quantize);
    b.wait(600);
    b.press(pad(1, 0));
    b.press(Button::Clip);
    b.release(Button::Quantize);
    assert_eq!(name(&b), "clip");
}

/// The track is one that was picked here: then the device is no matter of the Push 3 either.
#[test]
fn it_says_that_it_follows_only_when_it_does() {
    let mut b = Bench::following();
    assert!(!page(&b).locked);
    b.press(Button::Note);
    b.topic("own.track", {
        let mut t = on_track(0, &["Bass"]);
        t["kind"] = "midi".into();
        t
    });
    b.topic("own.device", device(0, 0, "Bass", 4));
    b.topic("tracks", selected(7));
    assert_eq!((b.own["track"].clone(), page(&b).locked), (json!("id:100"), true));
}
