//! The Setup page, what comes of it, and tracks that sound along.

use super::*;
use crate::pages::setup::SetupView;
use crate::power::{Level, Stage};

fn page(b: &Bench) -> &SetupView {
    match &b.view.as_ref().unwrap().body {
        Body::Setup(s) => s,
        other => panic!("{other:?}"),
    }
}

fn picked(b: &Bench) -> String {
    page(b).lists.lists.iter().map(|c| format!("{}: {}", c.name, c.options[c.picked])).collect::<Vec<_>>().join(", ")
}

fn bench() -> Bench {
    let mut b = Bench::ready();
    b.press(Button::Setup);
    b
}

fn list(b: &Bench, name: &str) -> u8 {
    page(b).lists.lists.iter().position(|c| c.name == name).unwrap() as u8
}

const START: &str = "Lights: Full, Screen: Full, Curve: Even, Sensitivity: Normal, Pressure: Each pad, Strip: Bend, Pedal 2: Record, Keep apart: On";

#[test]
fn all_start_values() {
    assert_eq!(picked(&bench()), START);
}

#[test]
fn only_what_was_changed_is_kept() {
    let mut b = bench();
    for (name, button) in [
        ("Curve", Button::Lower as fn(u8) -> Button),
        ("Pressure", Button::Lower),
        ("Strip", Button::Lower),
        ("Pedal 2", Button::Lower),
        ("Keep apart", Button::Upper),
    ] {
        let n = list(&b, name);
        b.press(button(n));
    }
    let kept = |b: &Bench, k: &str| b.ui.ctx.kept.text(k).to_string();
    let words = ["curve", "pressure", "strip", "pedal", "apart", "lights"].map(|k| kept(&b, k));
    assert_eq!(words, ["hard", "channel", "mod", "nothing", "off", ""]);
    let mut b = Bench::new(b.saved.last().unwrap()).start();
    assert!(
        picked(&b).contains("Curve: Hard, Sensitivity: Normal, Pressure: One, Strip: Mod, Pedal 2: Nothing, Keep apart: Off")
    );
    let n = list(&b, "Curve");
    b.press(Button::Upper(n));
    assert!(b.saved.last().unwrap()["curve"].is_null()); // as at the start
    let mut b = Bench::new(&json!({"curve": "odd", "lights": 3, "page": "setup"})).start();
    assert_eq!(picked(&b), START);
    assert_eq!(b.press(Button::Play)[0]["cmd"], "play_toggle"); // the rest works as always
}

#[test]
fn lights_screen_and_pads_go_to_the_push_2_at_once() {
    let mut b = bench();
    assert_eq!(b.setups.last(), Some(&Setup::default()));
    for name in ["Lights", "Screen"] {
        let n = list(&b, name);
        b.press(Button::Upper(n));
    }
    let n = list(&b, "Sensitivity");
    b.press(Input::Turn(Enc::N(n), 8));
    let want = Setup { lights: Level::Medium, screen: Level::Medium, pads: 2, user: false };
    assert_eq!(b.setups.last(), Some(&want));
    let count = b.setups.len();
    b.press(Button::Mix);
    assert_eq!(b.setups.len(), count);
    b.on(Msg::Unplugged);
    b.on(Msg::Plugged); // it forgot it
    assert_eq!((b.setups.len(), b.setups.last()), (count + 1, Some(&want)));
}

#[test]
fn it_says_what_is_what() {
    let mut b = bench();
    let about = |b: &Bench| page(b).about.clone();
    let start = format!("ADD-ON {}   PUSHHACK SCRIPT 0.7.0", env!("CARGO_PKG_VERSION"));
    assert_eq!(about(&b), format!("{start}   POWER: NOT KNOWN YET"));
    b.on(Msg::Power(Power::Usb));
    assert_eq!(about(&b), format!("{start}   POWER: USB ONLY, SO THE LIGHTS ARE DIM"));
    b.on(Msg::Power(Power::Own));
    assert_eq!(about(&b), format!("{start}   POWER: ITS OWN SUPPLY"));
    b.on(Msg::Power(Power::Usb));
    for (stage, words) in
        [(Stage::Low, "LOW: USB POWER"), (Stage::Dark, "LIGHTS OFF: USB POWER"), (Stage::Bare, "NO PICTURE: USB POWER")]
    {
        b.on(Msg::Stage(stage));
        assert_eq!(about(&b), format!("{start}   {words}"));
    }
    // then the supply is not the reason
    b.on(Msg::Power(Power::Own));
    for (stage, words) in [(Stage::Low, "LOW"), (Stage::Dark, "LIGHTS OFF"), (Stage::Bare, "NO PICTURE")] {
        b.on(Msg::Stage(stage));
        assert_eq!(about(&b), format!("{start}   {words}: CHECK THE USB CABLE"));
    }
}

/// The first question for the own track 1.
fn take(b: &mut Bench) -> (u64, Value) {
    b.topic("tracks", selected(1));
    let sent = b.press_all(Button::Note);
    sent.into_iter().find(|s| s.1["cmd"] == "take").unwrap()
}

#[test]
fn tracks_can_play_together_if_the_user_wants_that() {
    assert_eq!(take(&mut Bench::ready()).1["apart"], Value::Null); // Live does it by itself
    assert_eq!(take(&mut Bench::new(&json!({"apart": "off"})).start()).1["apart"], false);
}

#[test]
fn who_sounds_along_is_said_once() {
    let mut b = Bench::ready();
    let said = |b: &Bench| b.view.as_ref().unwrap().said.clone();
    let id = take(&mut b).0;
    b.answer(id, json!({"track": 1, "id": 101, "also": [3, 4, 77]}));
    assert_eq!(said(&b).as_deref(), Some("ALSO PLAYS: 4-TRACK, 5-TRACK, TRACK 78"));
    let again = |b: &mut Bench, also: Value| {
        let id = Bench::asked(&b.wait_all(3000), "take")[0];
        b.answer(id, json!({"track": 1, "id": 101, "also": also}));
        said(b)
    };
    assert_eq!(again(&mut b, json!([3, 4, 77])), None);
    assert_eq!(again(&mut b, json!([])), None);
    assert_eq!(again(&mut b, json!([5])).as_deref(), Some("ALSO PLAYS: 6-TRACK"));
}
