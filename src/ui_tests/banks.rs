//! The Device page with the banks that Live's own Push has: with names, and with empty places.

use super::device::{device, knobs, number, page, param, turn};
use super::*;

const NONE: [Value; 0] = [];

/// Places in the list of parameters, from the first knob on.
fn bank(name: &str, places: Value) -> Value {
    json!({"name": name, "params": places})
}

fn with(track: usize, n: usize, banks: Value) -> Value {
    let mut d = device(track, n, "Operator", 20);
    d["banks"] = banks;
    d
}

fn three() -> Value {
    json!([
        bank("Oscillator", json!([7, 3, 5, 1, 9, 11, 13, 15])),
        bank("Filter", json!([12, null, 3, 99, 2, null, null, 0])),
        bank("LFO", json!([4]))
    ])
}

fn named() -> Bench {
    let mut b = Bench::following();
    b.topic("own.device", with(0, 0, three()));
    b
}

/// Its name, its number from 1, and how many.
fn at(b: &Bench) -> (Option<&str>, usize, usize) {
    (page(b).bank_name.as_deref(), page(b).bank + 1, page(b).banks)
}

/// The names at the knobs, and "-" where nothing is.
fn places(b: &Bench) -> String {
    page(b).knobs.iter().map(|k| k.as_ref().map_or("-", |k| k.name.as_str())).collect::<Vec<_>>().join(" ")
}

#[test]
fn page_goes_through_the_banks() {
    let mut b = named();
    assert_eq!((at(&b), places(&b).as_str()), ((Some("Oscillator"), 1, 3), "P7 P3 P5 P1 P9 P11 P13 P15"));
    let lamps = |b: &Bench| [Dir::Left, Dir::Right].map(|d| b.button(Button::Page(d).cc()));
    let (off, on) = (lamps(&b)[0], lamps(&b)[1]);
    assert_ne!(off, on);
    b.press(Button::Page(Dir::Left));
    assert_eq!(at(&b).1, 1);
    b.press(Button::Page(Dir::Right));
    assert_eq!((at(&b), places(&b).as_str()), ((Some("Filter"), 2, 3), "P12 - P3 - P2 - - Device On"));
    b.press(Button::Page(Dir::Right));
    b.press(Button::Page(Dir::Right)); // no pages after them
    assert_eq!((at(&b), places(&b).as_str(), lamps(&b)), ((Some("LFO"), 3, 3), "P4", [on, off]));
}

/// By the number of the parameter, never by its place.
#[test]
fn a_knob_is_the_parameter_that_is_shown() {
    let mut b = named();
    assert_eq!(b.press(Input::Turn(Enc::N(0), 2)), [turn(2000, 7, 0.51)]);
    b.press(Button::Page(Dir::Right));
    assert_eq!(b.press(Input::Turn(Enc::N(4), 2)), [turn(2000, 2, 0.51)]);
    b.press(Button::Shift);
    let v = b.press(Input::Turn(Enc::N(0), 2))[0].clone();
    assert_eq!(v["param_id"], 200_012);
    assert!(v["value"].as_f64().unwrap() < 0.51);
    b.release(Button::Shift);
    b.press(Input::Touch(Enc::N(2), true));
    let (big, column) = b.view.as_ref().unwrap().big.clone().unwrap();
    assert!(big.name.ends_with("P3") && column == Some(2), "{big:?}");
    b.press(Button::Page(Dir::Left)); // the finger is still there
    assert!(b.view.as_ref().unwrap().big.as_ref().unwrap().0.name.ends_with("P5"));
}

#[test]
fn delete_and_the_marks_of_automation_too() {
    let mut b = named();
    let mut d = with(0, 0, three());
    for (i, auto) in [(3, 1), (12, 2)] {
        d["params"][i]["auto"] = auto.into();
    }
    for p in d["params"].as_array_mut().unwrap() {
        p["default"] = 0.25.into();
    }
    b.topic("own.device", d);
    assert_eq!(page(&b).autos, [0, 1, 0, 0, 0, 0, 0, 0]);
    b.press(Button::Page(Dir::Right));
    assert_eq!(page(&b).autos, [2, 0, 1, 0, 0, 0, 0, 0]);
    b.press(Button::Delete);
    let sent = b.press(Input::Touch(Enc::N(4), true));
    assert_eq!((sent.len(), &sent[0]["param_id"]), (1, &json!(200_002)));
}

#[test]
fn an_empty_place_does_nothing() {
    let mut b = named();
    b.press(Button::Page(Dir::Right));
    for n in [1, 3, 5, 6] {
        for held in [None, Some(Button::Delete), Some(Button::Shift)] {
            held.map(|h| b.press(h));
            assert_eq!(b.press(Input::Touch(Enc::N(n), true)), NONE, "{n} {held:?}");
            assert_eq!(b.press(Input::Turn(Enc::N(n), 4)), NONE, "{n} {held:?}");
            assert_eq!((b.said().as_str(), b.view.as_ref().unwrap().big.is_none()), ("", true), "{n} {held:?}");
            b.press(Input::Touch(Enc::N(n), false));
            held.map(|h| b.release(h));
        }
    }
    // Delete and Automate: also no word
    b.press(Button::Delete);
    b.press(Button::Automate);
    assert_eq!((b.press(Input::Touch(Enc::N(1), true)), b.said().as_str()), (vec![], ""));
}

/// Live answers one turn at a time: what waits goes to the parameter that it was for.
#[test]
fn a_turn_that_waits_stays_with_its_parameter() {
    let mut b = named();
    let id = b.press_all(Input::Turn(Enc::N(0), 2))[0].0;
    assert_eq!(b.press(Input::Turn(Enc::N(0), 2)), NONE);
    b.press(Button::Page(Dir::Right));
    let mut sent = b.press(Input::Turn(Enc::N(0), 2));
    let mut p = param(2000, 7);
    p["v"] = 0.51.into();
    sent.extend(b.answer(id, p));
    sent.extend(b.wait(100));
    let sent: Vec<_> = sent.into_iter().filter(|v| v["cmd"] == "set_param").collect();
    assert_eq!(sent, [turn(2000, 12, 0.51), turn(2000, 7, 0.52)]);
}

#[test]
fn the_bank_stays_when_values_and_banks_change() {
    let mut b = named();
    b.press(Button::Page(Dir::Right));
    b.press(Button::Page(Dir::Right));
    b.topic("own.device", with(0, 0, three()));
    assert_eq!(at(&b), (Some("LFO"), 3, 3));
    let four = json!([bank("A", json!([1])), bank("B", json!([2])), bank("C", json!([6])), bank("D", json!([3]))]);
    b.topic("own.device", with(0, 0, four));
    assert_eq!((at(&b), knobs(&b).as_str()), ((Some("C"), 3, 4), "P6"));
    assert_eq!(b.press(Input::Turn(Enc::N(0), 2)), [turn(2000, 6, 0.51)]);
    b.topic("own.device", with(0, 0, json!([bank("A", json!([1])), bank("B", json!([2]))])));
    assert_eq!((at(&b), knobs(&b).as_str()), ((Some("B"), 2, 2), "P2"));
}

#[test]
fn each_device_keeps_its_bank() {
    let mut b = named();
    b.press(Button::Page(Dir::Right));
    b.press(Button::Upper(1));
    b.press(Button::Page(Dir::Right)); // Live did not say yet what is there
    b.topic("own.device", with(0, 1, three()));
    assert_eq!(at(&b).1, 1);
    b.press(Button::Page(Dir::Right));
    b.press(Button::Page(Dir::Right));
    b.press(Button::Upper(0));
    assert_eq!(b.own["device_id"], number(0, 0));
    b.topic("own.device", with(0, 0, three()));
    assert_eq!(at(&b), (Some("Filter"), 2, 3));
    b.press(Button::Upper(1));
    b.topic("own.device", with(0, 1, three()));
    assert_eq!(at(&b).1, 3);
    // the other page
    b.press(Button::Mix);
    b.press(Button::Device);
    b.topic("own.device", with(0, 1, three()));
    assert_eq!(at(&b).1, 3);
}

/// Racks, plugins, and an older script.
#[test]
fn without_banks_there_are_pages_of_eight() {
    for banks in [None, Some(Value::Null), Some(json!([])), Some(json!("x"))] {
        let mut b = Bench::following();
        let mut d = device(0, 0, "Serum 2", 20);
        if let Some(banks) = banks.clone() {
            d["banks"] = banks;
        }
        b.topic("own.device", d);
        assert_eq!((at(&b), knobs(&b).as_str()), ((None, 1, 3), "P1 P2 P3 P4 P5 P6 P7 P8"), "{banks:?}");
    }
}

#[test]
fn odd_banks_do_not_stop_it() {
    let mut b = Bench::following();
    let ten: Vec<_> = (1..11).collect();
    let odd = json!([
        bank("Ten", json!(ten)),
        bank("Odd", json!([-1, 1.5, "x", 18, {}, 4_000_000_000_000_u64])),
        {"name": 5},
        3,
        bank("Same", json!([6, 6])),
        bank("Fixed", json!([1, 2]))
    ]);
    let mut d = with(0, 0, odd);
    d["params"][1]["max"] = d["params"][1]["min"].clone(); // nothing to turn
    b.topic("own.device", d);
    let mut seen = vec![];
    for _ in 0..6 {
        seen.push(places(&b));
        b.press(Button::Page(Dir::Right));
    }
    assert_eq!(seen, ["- P2 P3 P4 P5 P6 P7 P8", "- - - P18", "", "", "P6 P6", "- P2"]);
}

/// How many a rack has is Live's thing: 16 for years, 32 since 13. Only so many of them can be seen in Live.
#[test]
fn a_rack_shows_the_macros_that_live_shows() {
    for all in [16, 32] {
        for selector in [true, false] {
            for macros in [1, 8, 9, 16] {
                let mut d = device(0, 0, "Rim Shot", all + 1);
                d["macros"] = macros.into();
                if selector {
                    let mut last = param(2000, all + 1);
                    last["name"] = "Chain Selector".into();
                    d["params"].as_array_mut().unwrap().push(last);
                }
                let mut b = Bench::following();
                b.topic("own.device", d);
                let mut seen: Vec<String> = vec![];
                for n in 0..page(&b).banks {
                    assert_eq!((page(&b).bank, page(&b).bank_name.clone()), (n, None));
                    seen.extend(page(&b).knobs.iter().flatten().map(|k| k.name.clone()));
                    b.press(Button::Page(Dir::Right));
                }
                let mut want: Vec<_> = (1..=macros).map(|i| format!("P{i}")).collect();
                want.extend(selector.then(|| "Chain Selector".into()));
                assert_eq!(seen, want, "{all} {selector} {macros}");
            }
        }
    }
}
