//! Buttons that mean something only in Note, and what is held when the pads leave it.

use super::notes::own_track;
use super::*;

const LATCHES: [Button; 2] = [Button::Repeat, Button::Accent];

fn is_on(b: &Bench) -> bool {
    b.ui.ctx.playing.repeat.is_on() || b.ui.ctx.playing.accent.is_on()
}

#[test]
fn repeat_and_accent_end_with_the_hand_wherever_the_pads_are() {
    type Way = fn(&mut Bench, Button);
    let ways: [(&str, Way); 4] = [
        ("Session", |b, l| {
            b.press(Button::Session);
            b.release(l);
            b.press(Button::Note);
        }),
        ("User", |b, _| {
            b.press(Button::User);
            b.press(Button::User);
        }),
        ("unplugged", |b, _| {
            b.on(Msg::Unplugged);
            b.on(Msg::Plugged);
        }),
        ("Live is away", |b, l| {
            b.live(LiveMsg::Lost);
            b.release(l);
        }),
    ];
    for latch in LATCHES {
        for (name, way) in ways {
            let mut b = Bench::keys();
            b.press(latch);
            b.wait(600);
            assert!(is_on(&b));
            way(&mut b, latch);
            assert!(!is_on(&b), "{name} {latch:?}");
            // one that was switched on stays on
            let mut b = Bench::keys();
            b.press(latch);
            b.release(latch);
            way(&mut b, latch);
            assert!(is_on(&b), "{name} {latch:?}");
        }
    }
}

#[test]
fn in_session_they_say_where_they_work() {
    let mut b = Bench::ready();
    let octave = [Button::Octave(Dir::Up), Button::Octave(Dir::Down)];
    for button in LATCHES.into_iter().chain(octave).chain([Button::Layout]) {
        b.wait(3000);
        assert_eq!((b.press(button), b.said().as_str()), (vec![], "ONLY IN NOTE"), "{button:?}");
        b.release(button);
        assert_eq!(b.button(button.cc()), 0, "{button:?}");
    }
    assert!(!is_on(&b));
}

#[test]
fn a_track_without_notes_has_no_repeat_and_no_accent() {
    let mut b = Bench::ready();
    let mut t = selected(2);
    t["tracks"][2]["kind"] = "audio".into();
    b.topic("tracks", t);
    b.topic("own.track", own_track(2, json!({"kind": "audio"})));
    b.press(Button::Note);
    b.release(Button::Note);
    for button in LATCHES.into_iter().chain([Button::Octave(Dir::Up), Button::Octave(Dir::Down), Button::Layout]) {
        b.wait(3000);
        assert_eq!((b.button(button.cc()), b.said().as_str()), (0, ""), "{button:?}");
        assert_eq!((b.press(button), b.said().as_str()), (vec![], "THIS TRACK PLAYS NO NOTES"), "{button:?}");
        b.release(button);
    }
    assert!(!is_on(&b));
    b.press(Button::Arrow(Dir::Right)); // it can be left
    assert_eq!(b.own["track"], "id:103");
}

#[test]
fn with_shift_a_knob_goes_in_small_steps() {
    let step = |shift: bool, e: Enc, what: &str| {
        let mut b = Bench::ready();
        if shift {
            b.press(Button::Shift);
        }
        b.press(Input::Turn(e, 4))[0][what].as_f64().unwrap()
    };
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    assert!(near(step(false, Enc::N(1), "volume"), 0.87) && near(step(true, Enc::N(1), "volume"), 0.854));
    assert!(near(step(false, Enc::Tempo, "v"), 124.) && near(step(true, Enc::Tempo, "v"), 120.4));
    assert!(near(step(false, Enc::Swing, "swing"), 0.04) && near(step(true, Enc::Swing, "swing"), 0.004));
}
