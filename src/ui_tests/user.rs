//! User mode: the controls belong to Live's own MIDI mapping.

use super::*;

const NONE: [Value; 0] = [];

fn body(b: &Bench) -> &Body {
    &b.view.as_ref().unwrap().body
}

fn lit(b: &Bench) -> Vec<u8> {
    let l = b.lights.as_ref().unwrap();
    assert_eq!(l.pads, [0; 64]);
    l.buttons.iter().filter(|b| b.1 > 0).map(|b| b.0).collect()
}

fn user(b: &Bench) -> bool {
    b.setups.last().unwrap().user
}

#[test]
fn it_starts_in_live_mode() {
    let b = Bench::ready();
    assert!(b.setups.len() == 2 && !user(&b)); // at the start of the program, and again when it is plugged in
}

#[test]
fn user_gives_the_controls_away_and_takes_them_back() {
    let mut b = Bench::ready();
    b.order.clear();
    assert_eq!(b.press(Button::User), NONE);
    assert!(user(&b));
    // first the lights go off, then the Push 2 hears only the User Port
    assert_eq!(b.order.iter().filter(|o| ["lights", "setup"].contains(o)).collect::<Vec<_>>(), [&"lights", &"setup"]);
    assert_eq!((body(&b), lit(&b)), (&Body::Say("USER MODE"), vec![Button::User.cc()]));
    b.release(Button::User);
    // a press that was on its way
    for i in [PAD, Button::Play.into(), Button::Mix.into(), Input::Turn(Enc::N(0), 3), Input::Touch(Enc::Master, true)] {
        assert_eq!(b.press(i), NONE, "{i:?}");
    }
    b.topic("tracks", tracks(3, 0));
    assert_eq!((body(&b), lit(&b).len(), b.view.as_ref().unwrap().big.clone()), (&Body::Say("USER MODE"), 1, None));
    b.press(Button::User); // comes on both ports
    assert!(!user(&b) && matches!(body(&b), Body::Mix(_)) && lit_any_pad(&b));
    b.release(Button::User);
    assert_eq!(b.press(Button::Play)[0]["cmd"], "play_toggle");
}

fn lit_any_pad(b: &Bench) -> bool {
    b.lights.as_ref().unwrap().pads.iter().any(|p| *p > 0)
}

#[test]
fn it_takes_no_notes() {
    let mut b = Bench::keys();
    assert!(b.tables.last().unwrap().owner.is_some());
    let sent = b.press(Button::User);
    assert_eq!(b.tables.last().unwrap(), &Table::silent());
    assert_eq!(sent, [json!({"ns": "play", "cmd": "give"})]);
    assert!(Bench::asked(&b.wait_all(3000), "take").is_empty());
    assert_eq!(Bench::asked(&b.press_all(Button::User), "take").len(), 1);
}

/// Shift was down: its end goes to the other port.
#[test]
fn nothing_is_held_after_it() {
    let mut b = Bench::ready();
    b.press(Button::Shift);
    b.press(Button::Mute);
    b.press(Button::User);
    b.press(Button::User);
    assert!(!b.ui.ctx.held.is(Button::Shift) && !b.ui.ctx.held.is(Button::Mute));
}

#[test]
fn it_ends_with_the_cable_and_not_with_live() {
    let mut b = Bench::ready();
    b.press(Button::User);
    b.live(LiveMsg::Lost);
    assert_eq!(body(&b), &Body::Say("USER MODE"));
    b.press(Button::User);
    assert!(!user(&b) && body(&b) == &Body::Say("LIVE IS NOT THERE"));
    let mut b = Bench::ready();
    b.press(Button::User);
    b.on(Msg::Unplugged); // also the end of the program
    assert!(!user(&b));
    b.on(Msg::Plugged);
    assert!(!user(&b));
}
