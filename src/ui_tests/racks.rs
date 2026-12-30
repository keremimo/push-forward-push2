//! The upper buttons of the Device page: into racks and out, on and off, move, delete.

use super::device::{device, knobs, number, own_track, page, turn};
use super::*;

const NONE: [Value; 0] = [];
/// Live's numbers of the chains of the rack, and of what is in them.
const CHAINS: [usize; 3] = [31, 32, 33];
const RACK: usize = number(0, 1);
const INNER: [usize; 2] = [41, 42];

fn short(id: usize, name: &str) -> Value {
    json!({"id": id, "name": name, "on": true})
}

/// Track 0: Serum, a rack, an EQ. The answer of the real script for the rack.
fn rack(drums: bool) -> Value {
    let mut d = device(0, 1, "Rack", 17);
    let devices = [vec![], vec![short(INNER[0], "Comp"), short(INNER[1], "Echo")], vec![short(51, "Rack 2")]];
    let chain = |(i, inside): (usize, &Vec<Value>)| json!({"id": CHAINS[i], "name": format!("Chain {}", i + 1), "color": RED, "mute": false, "solo": false, "devices": inside});
    d["chains"] = devices.iter().enumerate().map(chain).collect();
    (d["drums"], d["macros"], d["class"]) = (drums.into(), 8.into(), "AudioEffectGroupDevice".into());
    d["siblings"] = json!([short(number(0, 0), "Serum"), short(RACK, "Rack"), short(number(0, 2), "EQ")]);
    d["parent"] = Value::Null;
    d
}

/// A device in the second chain of the rack.
fn inner(i: usize) -> Value {
    let mut d = device(0, i, ["Comp", "Echo"][i], 4);
    d["id"] = INNER[i].into();
    d["path"] = json!([{"id": RACK, "name": "Rack"}, {"id": CHAINS[1], "name": "Chain 2"}]);
    d["parent"] = json!({"device_id": RACK, "chain_id": CHAINS[1]});
    d["siblings"] = json!([short(INNER[0], "Comp"), short(INNER[1], "Echo")]);
    d
}

fn said(b: &Bench) -> &str {
    b.view.as_ref().unwrap().said.as_deref().unwrap_or("")
}

/// The names above the screen, the picked one in brackets, and what is beyond.
fn row(b: &Bench) -> String {
    let p = page(b);
    let names = p.row.iter().enumerate().map(|(i, t)| if p.picked == Some(i) { format!("[{}]", t.name) } else { t.name.clone() });
    names.collect::<Vec<_>>().join(" ")
}

fn path(b: &Bench) -> String {
    page(b).path.join(" > ")
}

/// Its chains are shown.
fn opened() -> Bench {
    let mut b = Bench::following();
    b.topic("own.track", own_track(0, &["Serum", "Rack", "EQ"]));
    b.press(Button::Upper(1));
    b.topic("own.device", rack(false));
    assert_eq!((row(&b).as_str(), path(&b).as_str()), ("Serum [Rack] EQ", "x > Rack"));
    b.press(Button::Upper(1));
    b
}

/// In its second chain.
fn inside() -> Bench {
    let mut b = opened();
    b.press(Button::Upper(2));
    b.press(Button::Upper(2));
    assert_eq!(b.own["device_id"], INNER[0]);
    b.topic("own.device", inner(0));
    b
}

#[test]
fn a_rack_opens_and_so_does_a_chain() {
    let mut b = opened();
    assert_eq!((row(&b).as_str(), path(&b).as_str()), ("< BACK [Chain 1] Chain 2 Chain 3", "x > Rack > Chain 1"));
    assert_eq!(b.own["device_id"], RACK); // the knobs are its macros
    assert_eq!(knobs(&b), "P1 P2 P3 P4 P5 P6 P7 P8");
    b.press(Button::Upper(1));
    assert_eq!(said(&b), "THIS CHAIN IS EMPTY");
    assert_eq!(b.press(Button::Upper(2)), NONE);
    assert_eq!((row(&b).as_str(), b.own["device_id"].clone()), ("< BACK Chain 1 [Chain 2] Chain 3", json!(RACK)));
    b.press(Button::Upper(2));
    // Live did not tell of it yet: nothing to press by mistake
    assert_eq!((row(&b).as_str(), knobs(&b).as_str(), b.own["device_id"].clone()), ("< BACK", "", json!(INNER[0])));
    b.topic("own.device", inner(0));
    assert_eq!((row(&b).as_str(), path(&b).as_str()), ("< BACK [Comp] Echo", "x > Rack > Chain 2 > Comp"));
    assert_eq!(b.press(Input::Turn(Enc::N(0), 2)), [turn(number(0, 0), 1, 0.51)]);
    // the next one in the same chain: the row stays
    b.press(Button::Upper(2));
    assert_eq!((row(&b).as_str(), b.own["device_id"].clone()), ("< BACK Comp [Echo]", json!(INNER[1])));
    b.topic("own.device", inner(1));
    b.press(Button::Upper(2)); // it is no rack: nothing to open
    assert_eq!(row(&b), "< BACK Comp [Echo]");
}

#[test]
fn the_first_button_goes_out() {
    let mut b = inside();
    b.press(Button::Upper(0));
    assert_eq!(b.own["device_id"], RACK);
    assert_eq!(row(&b), "< BACK");
    b.topic("own.device", rack(false));
    assert_eq!(row(&b), "< BACK Chain 1 [Chain 2] Chain 3");
    b.press(Button::Upper(0));
    assert_eq!((row(&b).as_str(), b.own["device_id"].clone()), ("Serum [Rack] EQ", json!(RACK)));
    b.press(Button::Upper(0));
    assert_eq!(b.own["device_id"], number(0, 0)); // a device again
}

/// The first press only takes it from the Push 3.
#[test]
fn a_rack_that_is_followed_is_locked_first() {
    let mut b = Bench::following();
    b.topic("own.track", own_track(0, &["Serum", "Rack", "EQ"]));
    b.topic("own.device", rack(false));
    b.press(Button::Upper(1));
    b.topic("own.device", rack(false));
    assert_eq!((row(&b).as_str(), page(&b).locked), ("Serum [Rack] EQ", true));
    b.press(Button::Upper(1));
    assert_eq!(row(&b), "< BACK [Chain 1] Chain 2 Chain 3");
}

#[test]
fn only_a_rack_opens() {
    let mut b = Bench::locked();
    b.topic("own.device", device(0, 1, "EQ Eight", 5));
    b.press(Button::Upper(1));
    assert_eq!((row(&b).as_str(), said(&b)), ("Serum 2 [EQ Eight] Reverb", ""));
    let mut empty = rack(false);
    empty["chains"] = json!([]);
    b.topic("own.device", empty);
    b.press(Button::Upper(1));
    assert_eq!((row(&b).as_str(), said(&b)), ("Serum 2 [EQ Eight] Reverb", "THIS RACK HAS NO CHAINS"));
}

#[test]
fn macros_that_are_hidden_are_no_bank() {
    let mut b = opened(); // 16 macros, 8 of them are shown
    assert_eq!((page(&b).banks, page(&b).macros), (1, true));
    let mut d = rack(false);
    d["macros"] = 16.into();
    b.topic("own.device", d);
    assert_eq!(page(&b).banks, 2);
}

#[test]
fn chains_mute_and_solo() {
    let mut b = opened();
    let set = |more: &str, on: bool| [json!({"ns": "device", "cmd": "set_chain", "chain_id": CHAINS[1], more: on})];
    b.press(Button::Mute);
    assert_eq!(b.press(Button::Upper(2)), set("mute", true));
    assert!(page(&b).row[2].mute); // at once
    assert_eq!(b.press(Button::Upper(2)), set("mute", false));
    b.release(Button::Mute);
    b.press(Button::Solo);
    assert_eq!(b.press(Button::Upper(2)), set("solo", true));
    assert!(page(&b).row[2].solo);
    assert_eq!(b.press(Button::Upper(0)), NONE);
    b.release(Button::Solo);
    b.press(Button::Delete);
    assert_eq!((b.press(Button::Upper(2)), said(&b)), (vec![], "DELETE CHAINS ON THE PUSH 3"));
    assert_eq!(row(&b), "< BACK [Chain 1] Chain 2 Chain 3");
}

#[test]
fn shift_turns_a_device_off_and_on() {
    let mut b = Bench::locked();
    let set = |id: usize, on: bool| [json!({"ns": "device", "cmd": "set_active", "device_id": id, "on": on})];
    b.press(Button::Shift);
    let sent = b.press_all(Button::Upper(2));
    assert_eq!(sent[0].1, set(number(0, 2), false)[0]);
    assert!(!page(&b).row[2].on && page(&b).row[1].on);
    assert_eq!(b.own["device_id"], number(0, 1)); // it is only switched
    b.live(error(sent[0].0, "bad_device"));
    assert!(page(&b).row[2].on);
    // in a rack too
    let mut b = inside();
    b.press(Button::Shift);
    assert_eq!(b.press(Button::Upper(1)), set(INNER[0], false));
    assert_eq!(b.press(Button::Upper(1)), set(INNER[0], true));
}

#[test]
fn delete_takes_the_device_away_and_picks_the_next() {
    let delete = |id: usize| json!({"ns": "device", "cmd": "delete", "device_id": id});
    let mut b = Bench::locked();
    b.press(Button::Delete);
    let sent = b.press_all(Button::Upper(0));
    assert_eq!((&sent[0].1, said(&b)), (&delete(number(0, 0)), "")); // Live did not do it yet
    b.answer(sent[0].0, Value::Null);
    assert_eq!((b.own["device_id"].clone(), said(&b)), (json!(number(0, 1)), "DELETED: SERUM 2"));
    assert_eq!(b.press(Button::Upper(1)), [delete(number(0, 1))]);
    assert_eq!(b.own["device_id"], number(0, 2));
    let mut b = inside();
    b.press(Button::Delete);
    assert_eq!(b.press(Button::Upper(1)), [delete(INNER[0])]);
    assert_eq!(b.own["device_id"], INNER[1]);
    let mut last = inner(1);
    last["siblings"] = json!([short(INNER[1], "Echo")]);
    b.topic("own.device", last);
    assert_eq!(b.press(Button::Upper(1)), [delete(INNER[1])]);
    assert_eq!(b.own["device_id"], RACK); // nothing left in there
    // while it follows, Live picks the next one
    let mut b = Bench::following();
    b.press(Button::Delete);
    assert_eq!(b.press(Button::Upper(0)), [delete(number(0, 0))]);
    assert_eq!(b.own["device_id"], "selected");
}

#[test]
fn duplicate_and_an_arrow_move_the_device() {
    let go = |id: usize, by: i32| json!({"ns": "device", "cmd": "move", "device_id": id, "by": by});
    let arrow = |d| Button::Arrow(d);
    let mut b = Bench::locked();
    b.topic("own.device", device(0, 1, "EQ Eight", 5));
    b.press(Button::Duplicate);
    assert_eq!(b.press(arrow(Dir::Right)), [go(number(0, 1), 1)]);
    let sent = b.press_all(arrow(Dir::Left));
    assert_eq!(sent[0].1, go(number(0, 1), -1));
    b.live(LiveMsg::Line(json!({"id": sent[0].0, "ok": false, "error": "refused", "data": {"name": "by"}})));
    assert_eq!(said(&b), "LIVE DOES NOT ALLOW THAT");
    b.topic("own.track", own_track(0, &["A", "EQ Eight"]));
    assert_eq!(b.press(arrow(Dir::Right)), NONE); // the end
    b.release(Button::Duplicate);
    // what is moved must be on the screen
    let mut b = opened();
    b.press(Button::Duplicate);
    assert_eq!((b.press(arrow(Dir::Right)), said(&b)), (vec![], "GO BACK FIRST, THEN MOVE THE RACK"));
    let mut b = inside();
    b.press(Button::Duplicate);
    assert_eq!(b.press(arrow(Dir::Left)), NONE);
    assert_eq!(b.press(arrow(Dir::Right)), [go(INNER[0], 1)]);
}

#[test]
fn a_drum_rack_opens_at_the_picked_pad() {
    let at_pads = || {
        let mut b = Bench::locked();
        b.topic("own.device", rack(true));
        let sent = b.press_all(Button::Upper(1));
        assert_eq!(sent[0].1, json!({"ns": "notes", "cmd": "drum_pads", "device_id": RACK, "filled": true}));
        assert_eq!(row(&b), "Serum 2 [EQ Eight] Reverb"); // never 128 chains
        (b, sent[0].0)
    };
    let pad = |note: usize, chain: usize, picked: bool| json!({"note": note, "chain_id": CHAINS[chain], "selected": picked});
    let (mut b, id) = at_pads();
    b.answer(id, json!({"pads": [pad(36, 0, false), pad(37, 1, true)]}));
    assert_eq!(b.own["device_id"], INNER[0]);
    b.topic("own.device", inner(0));
    assert_eq!(row(&b), "< BACK [Comp] Echo");
    b.press(Button::Upper(0));
    b.topic("own.device", rack(true));
    assert_eq!(row(&b), "Serum 2 [EQ Eight] Reverb");
    let (mut b, id) = at_pads();
    b.answer(id, json!({"pads": [pad(36, 0, false)]}));
    assert_eq!((said(&b), b.own["device_id"].clone()), ("PICK A DRUM PAD WITH A SOUND FIRST", json!(RACK)));
    let (mut b, id) = at_pads();
    b.press(Button::Upper(0)); // the hand is somewhere else by now
    b.answer(id, json!({"pads": [pad(37, 1, true)]}));
    assert_eq!((said(&b), b.own["device_id"].clone()), ("", json!(number(0, 0))));
}

#[test]
fn more_than_eight_are_reached_with_shift_and_page() {
    let mut b = Bench::following();
    let names: Vec<_> = (0..11).map(|i| format!("D{i}")).collect();
    b.topic("own.track", own_track(0, &names.iter().map(String::as_str).collect::<Vec<_>>()));
    b.press(Button::Shift);
    assert_eq!((page(&b).row.len(), page(&b).before, page(&b).after), (8, false, true));
    b.press(Button::Page(Dir::Right));
    assert_eq!((row(&b).as_str(), page(&b).before, page(&b).after), ("D8 D9 D10", true, false));
    b.press(Button::Page(Dir::Right));
    assert_eq!(row(&b), "D8 D9 D10");
    b.release(Button::Shift);
    b.press(Button::Upper(1));
    assert_eq!((row(&b).as_str(), b.own["device_id"].clone()), ("D8 [D9] D10", json!(number(0, 9))));
}

#[test]
fn shift_and_device_close_the_rack() {
    let mut b = opened();
    b.press(Button::Shift);
    b.press(Button::Device);
    b.topic("own.track", own_track(0, &["Serum", "Rack", "EQ"]));
    b.topic("own.device", rack(false));
    assert_eq!(row(&b), "Serum [Rack] EQ");
}
