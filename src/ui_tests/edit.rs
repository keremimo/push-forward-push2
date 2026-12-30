//! Record, Fixed Length, New, Duplicate, Double Loop, Quantize, Automate and Play with Shift.

use super::*;

const NONE: [Value; 0] = [];

fn session(cmd: &str, more: Value) -> Value {
    line("session", cmd, more)
}

fn clip(cmd: &str, more: Value) -> Value {
    line("clip", cmd, more)
}

fn short(b: &mut Bench, button: Button) -> Vec<Value> {
    let mut sent = b.press(button);
    b.wait(50);
    sent.extend(b.release(button));
    sent
}

#[test]
fn new_stops_the_track_and_record_starts_in_the_slot_it_found() {
    let mut b = Bench::clip();
    let sent = b.press_all(Button::New);
    assert_eq!(sent[0].1, session("new", json!({"track": "id:101"})));
    b.answer(sent[0].0, json!({"scene": 3}));
    assert_eq!((b.own["clip_id"].clone(), b.said()), (Value::Null, "RECORD STARTS IN SCENE 4".into()));
    let sent = b.press_all(Button::Record);
    assert_eq!(sent[0].1, session("record", json!({"track": "id:101", "scene": "id:503", "length": 0.0, "only_empty": true})));
    b.answer(sent[0].0, json!({"does": "record"}));
    assert_eq!(b.said(), "RECORDS UNTIL YOU PRESS AGAIN");
}

#[test]
fn new_can_make_a_scene_below_the_pads() {
    let mut b = Bench::clip();
    let id = Bench::asked(&b.press_all(Button::New), "new")[0];
    b.answer(id, json!({"scene": 10})); // there were 10
    // Live did not tell of it yet
    assert_eq!(
        b.press(Button::Record),
        [session("record", json!({"track": "id:101", "scene": 10, "length": 0.0, "only_empty": true}))]
    );
    b.set(12, 11);
    assert_eq!(b.own["window"]["scene"], 3);
    assert_eq!(b.press(Button::Record), [session("record", json!({"track": "id:101", "scene": "id:510", "length": 0.0}))]);
}

#[test]
fn an_answer_for_a_track_that_is_ours_no_more_picks_nothing() {
    let mut b = Bench::clip();
    let id = Bench::asked(&b.press_all(Button::New), "new")[0];
    b.ui.ctx.pick_track(103);
    b.answer(id, json!({"scene": 3}));
    assert_eq!(b.own["clip_id"], "playing");
}

/// A scene above is added: the slot goes down with its scene.
#[test]
fn the_picked_slot_stays_the_same_one() {
    let mut b = Bench::clip();
    let id = Bench::asked(&b.press_all(Button::New), "new")[0];
    b.answer(id, json!({"scene": 3}));
    let mut w = window(&b.own["window"], 12, 10);
    w["scenes"].as_array_mut().unwrap().insert(0, json!({"id": 999}));
    w["grid"].as_array_mut().unwrap().insert(0, json!([null, null, null, null, null, null, null, null]));
    b.topic("own.window", w);
    assert_eq!(b.press(Button::Record)[0]["scene"], "id:503");
}

#[test]
fn a_recorded_clip_is_the_own_one() {
    // in sight
    let mut b = Bench::clip();
    let id = Bench::asked(&b.press_all(Button::New), "new")[0];
    b.answer(id, json!({"scene": 3}));
    let id = Bench::asked(&b.press_all(Button::Record), "record")[0];
    b.answer(id, json!({"does": "record"}));
    let mut w = window(&b.own["window"], 12, 10);
    w["grid"][3][1] = json!({"id": 4711, "name": "", "color": 1, "recording": true, "midi": true});
    b.topic("own.window", w);
    assert_eq!(b.own["clip_id"], 4711);
    // out of sight: the track plays another clip than before
    let mut b = Bench::clip();
    let id = Bench::asked(&b.press_all(Button::New), "new")[0];
    b.answer(id, json!({"scene": 3}));
    b.topic("own.window", json!({"track": 0, "scene": 0, "total_tracks": 12, "total_scenes": 10}));
    let id = Bench::asked(&b.press_all(Button::Record), "record")[0];
    b.answer(id, json!({"does": "record"}));
    b.topic("own.track", own_track(Some(1001)));
    assert_eq!(b.own["clip_id"], Value::Null);
    b.topic("own.track", own_track(Some(4711)));
    assert_eq!(b.own["clip_id"], 4711);
}

#[test]
fn record_says_what_it_did() {
    for (does, words) in [("record", "RECORDS UNTIL YOU PRESS AGAIN"), ("end", "RECORDED")] {
        let mut b = Bench::clip();
        let id = Bench::asked(&b.press_all(Button::New), "new")[0];
        b.answer(id, json!({"scene": 3}));
        let id = Bench::asked(&b.press_all(Button::Record), "record")[0];
        b.answer(id, json!({"does": does}));
        assert_eq!(b.said(), words);
    }
    for (code, words) in [
        ("slot_taken", "THERE IS A CLIP BY NOW: PRESS AGAIN FOR OVERDUB"),
        ("not_armed", "PRESS NOTE, OR ARM WITH SHIFT + RECORD"),
        ("bad_scene", "IT IS NOT THERE ANY MORE"),
    ] {
        let mut b = Bench::clip();
        let id = Bench::asked(&b.press_all(Button::New), "new")[0];
        b.answer(id, json!({"scene": 3}));
        let id = Bench::asked(&b.press_all(Button::Record), "record")[0];
        b.live(error(id, code));
        assert_eq!(b.said(), words);
        assert_eq!(b.own["clip_id"] == "playing", code == "bad_scene");
    }
}

/// Live makes the clip a moment later. The second press ends it, and is not for an empty slot.
#[test]
fn a_quick_second_press_of_record_ends_it() {
    let mut b = Bench::clip();
    let id = Bench::asked(&b.press_all(Button::New), "new")[0];
    b.answer(id, json!({"scene": 3}));
    b.press(Button::Record);
    assert_eq!(b.press(Button::Record), [session("record", json!({"track": "id:101", "scene": "id:503", "length": 0.0}))]);
}

#[test]
fn a_slot_that_is_taken_needs_a_second_press() {
    let mut b = Bench::clip();
    let id = Bench::asked(&b.press_all(Button::New), "new")[0];
    b.answer(id, json!({"scene": 3}));
    let id = Bench::asked(&b.press_all(Button::Record), "record")[0];
    b.live(error(id, "slot_taken"));
    assert_eq!(b.press(Button::Record)[0].get("only_empty"), None);
}

/// The script says which one it is, also when it is not among the pads yet.
#[test]
fn new_names_the_scene_by_its_number() {
    let mut b = Bench::clip();
    let id = Bench::asked(&b.press_all(Button::New), "new")[0];
    b.answer(id, json!({"scene": 10, "scene_id": 510, "track_id": 101}));
    assert_eq!(b.press(Button::Record)[0]["scene"], "id:510");
    b.set(12, 11);
    assert_eq!(b.own["window"]["scene"], 3);
}

#[test]
fn record_on_a_clip_is_overdub() {
    let mut b = Bench::clip();
    let sent = b.press_all(Button::Record);
    assert_eq!(sent[0].1, session("record", json!({"clip_id": 1001})));
    b.answer(sent[0].0, json!({"does": "overdub"}));
    assert_eq!(b.said(), "OVERDUB ON");
    let id = Bench::asked(&b.press_all(Button::Record), "record")[0];
    b.answer(id, json!({"does": "stop"}));
    assert_eq!(b.said(), "OVERDUB OFF");
    // audio has no overdub: as without a clip
    let mut audio = own_clip(false);
    b.topic("own.clip", audio.clone());
    let all = line("transport", "set", json!({"session_record": true}));
    assert_eq!(b.press(Button::Record), [all]);
    audio["recording"] = true.into();
    b.topic("own.clip", audio);
    assert_eq!(b.press(Button::Record), [session("record", json!({"clip_id": 1001}))]); // ends it
}

#[test]
fn fixed_length_goes_on_and_off_and_is_kept() {
    let mut b = Bench::clip();
    let id = Bench::asked(&b.press_all(Button::New), "new")[0];
    b.answer(id, json!({"scene": 3}));
    assert_eq!(short(&mut b, Button::FixedLength), NONE);
    assert_eq!(b.said(), "FIXED LENGTH: 2 BARS");
    assert_eq!(b.press(Button::Record)[0]["length"], 8.0);
    short(&mut b, Button::FixedLength);
    assert_eq!(b.said(), "FIXED LENGTH: OFF");
    assert_eq!(b.press(Button::Record)[0]["length"], 0.0);
    // held: the lower buttons, whatever page is open
    b.press(Button::FixedLength);
    b.wait(300);
    let Body::Row(row) = &b.view.as_ref().unwrap().body else { panic!() };
    assert_eq!((row.options.len(), row.options[0].as_str(), row.options[7].as_str()), (8, "1 Beat", "32 Bars"));
    assert_eq!(b.press(Button::Lower(5)), NONE);
    b.release(Button::FixedLength);
    assert!(!matches!(b.view.as_ref().unwrap().body, Body::Row(_)));
    let mut t = transport();
    t["signature"] = json!([3, 4]);
    b.topic("transport", t);
    let sent = b.press_all(Button::Record);
    assert_eq!(sent[0].1["length"], 24.0); // 8 bars of 3
    b.answer(sent[0].0, json!({"does": "record"}));
    assert_eq!(b.said(), "RECORDS 8 BARS");
    let saved = b.saved.last().unwrap().clone();
    let mut b = Bench::new(&saved).start();
    short(&mut b, Button::FixedLength); // it was on
    assert_eq!(b.said(), "FIXED LENGTH: OFF");
    b.press(Button::FixedLength);
    b.press(Button::Lower(0));
    assert_eq!(b.said(), "FIXED LENGTH: 1 BEAT");
}

#[test]
fn duplicate_alone_copies_the_own_clip() {
    let mut b = Bench::clip();
    b.press(Button::Duplicate);
    let sent = b.all(Msg::Input(Input::Release(Button::Duplicate)));
    assert_eq!(sent[0].1, session("duplicate_clip", json!({"clip_id": 1001})));
    b.answer(sent[0].0, json!({"scene": 6}));
    assert_eq!(b.said(), "THE COPY IS IN SCENE 7");
}

#[test]
fn edits_of_the_own_clip() {
    let mut b = Bench::clip();
    assert_eq!(b.press(Button::DoubleLoop), [clip("double", json!({"clip_id": 1001}))]);
    let quantize = clip("quantize", json!({"clip_id": 1001, "grid": 5, "amount": 1.0}));
    assert_eq!(short(&mut b, Button::Quantize), [quantize]);
}

#[test]
fn without_a_clip_nothing_is_changed() {
    let mut b = Bench::ready();
    for button in [Button::Duplicate, Button::DoubleLoop, Button::Quantize] {
        b.topic("tracks", tracks(12, 2));
        assert_eq!(short(&mut b, button), NONE, "{button:?}");
        assert_eq!(b.said(), "NO CLIP: HOLD SELECT AND TAP ONE");
        b.wait(4000);
    }
    b.press(Button::Delete);
    b.press(Button::Automate);
    assert_eq!(b.release(Button::Automate), NONE);
    assert_eq!(b.said(), "NO CLIP: HOLD SELECT AND TAP ONE");
    // an empty slot is picked, another clip plays: that one is not meant
    let mut b = Bench::clip();
    b.press(Button::Select);
    b.press(pad(1, 3));
    b.release(Button::Select);
    assert_eq!(b.press(Button::DoubleLoop), NONE);
    assert_eq!(b.said(), "THIS SLOT IS EMPTY");
}

#[test]
fn a_track_without_clips() {
    let mut b = Bench::ready();
    b.ui.ctx.pick_track(99);
    b.topic("own.track", json!({"id": 99, "kind": "master", "name": "Main", "devices": []}));
    assert_eq!(b.press(Button::New), NONE);
    assert_eq!(b.said(), "THIS TRACK HAS NO CLIPS");
}

#[test]
fn a_picked_clip_that_was_deleted_is_said() {
    let mut b = Bench::clip();
    b.press(Button::Select);
    b.press(pad(1, 0));
    b.release(Button::Select);
    b.topic("own.clip", Value::Null);
    assert_eq!((b.own["clip_id"].clone(), b.said()), (json!("playing"), "THE OWN CLIP IS NOT THERE ANY MORE".into()));
    // the one that we deleted: nobody wonders
    let mut b = Bench::clip();
    b.press(Button::Select);
    b.press(pad(1, 0));
    b.release(Button::Select);
    b.press(Button::Delete);
    let id = Bench::asked(&b.press_all(pad(1, 0)), "delete_clip")[0];
    b.answer(id, Value::Null);
    b.topic("own.clip", Value::Null);
    assert_eq!(b.said(), "CLIP DELETED");
}

#[test]
fn automation() {
    let mut b = Bench::clip();
    let t = |cmd: &str, more: Value| line("transport", cmd, more);
    assert_eq!(b.press(Button::Automate), [t("set", json!({"automation": true}))]);
    assert_eq!(b.button(Button::Automate.cc()), 127);
    assert_eq!(b.press(Button::Automate), [t("set", json!({"automation": false}))]);
    b.press(Button::Shift);
    assert_eq!(b.press(Button::Automate), [t("restore_automation", json!({}))]);
    b.release(Button::Automate);
    b.release(Button::Shift);
    let mut c = own_clip(true);
    c["automation"] = true.into();
    b.topic("own.clip", c);
    b.press(Button::Delete);
    assert_eq!(b.press(Button::Automate), NONE); // a knob can follow: then only its automation is meant
    b.wait(600);
    let sent = b.press_all(Input::Release(Button::Automate));
    assert_eq!(sent[0].1, clip("clear_automation", json!({"clip_id": 1001})));
    b.answer(sent[0].0, Value::Null);
    assert_eq!(b.said(), "AUTOMATION OF THE CLIP DELETED");
}

#[test]
fn delete_and_automate_with_a_knob_leaves_the_rest_of_the_clip() {
    let clears = |b: &mut Bench| b.release(Button::Automate).iter().any(|v| v["cmd"] == "clear_automation");
    for knob in [Input::Touch(Enc::N(1), true), Input::Turn(Enc::N(1), 1)] {
        let mut b = Bench::clip();
        b.press(Button::Delete);
        b.press(Button::Automate);
        b.press(knob);
        b.press(Input::Touch(Enc::N(1), false));
        assert!(!clears(&mut b), "{knob:?}");
        b.press(Button::Automate); // once more, without one
        assert!(clears(&mut b));
    }
    // Delete came after: nobody asked for that
    let mut b = Bench::clip();
    b.press(Button::Automate);
    b.press(Button::Delete);
    assert!(!clears(&mut b));
}

#[test]
fn play_with_shift_is_from_the_start() {
    let mut b = Bench::ready();
    b.press(Button::Shift);
    assert_eq!(b.press(Button::Play), [line("transport", "play", json!({"from": 0.0}))]);
}

/// The own track, as `tracks` says it.
fn with_track(more: Value) -> Bench {
    let mut b = Bench::clip();
    let mut t = selected(1);
    t["tracks"][1].as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    b.topic("tracks", t);
    b
}

#[test]
fn record_with_shift_arms_the_own_track() {
    let mut b = with_track(json!({"kind": "audio", "arm": false, "can_arm": true}));
    let arm = |on: bool| line("track", "set", json!({"track": "id:101", "arm": on}));
    b.press(Button::Shift);
    let dark = b.button(Button::Record.cc());
    assert_eq!((b.press(Button::Record), b.said()), (vec![arm(true)], "ARMED: 2-TRACK".into()));
    assert!(b.button(Button::Record.cc()) != dark); // while Shift is held: this track
    assert_eq!((b.press(Button::Record), b.said()), (vec![arm(false)], "NOT ARMED: 2-TRACK".into()));
    assert_eq!(b.button(Button::Record.cc()), dark);
}

#[test]
fn a_track_that_cannot_be_armed_says_so() {
    let no = "THIS TRACK CANNOT BE ARMED";
    for more in [json!({"kind": "group", "can_arm": false}), json!({"kind": "return"})] {
        let mut b = with_track(more);
        b.press(Button::Shift);
        assert_eq!((b.press(Button::Record), b.said()), (vec![], no.into()));
    }
    // Live knows better, for example when the track was frozen just now
    let mut b = with_track(json!({"kind": "audio", "can_arm": true}));
    b.press(Button::Shift);
    let dark = b.button(Button::Record.cc());
    let id = Bench::asked(&b.press_all(Button::Record), "set")[0];
    b.live(error(id, "cannot_arm"));
    assert_eq!((b.said(), b.button(Button::Record.cc())), (no.into(), dark));
}

#[test]
fn an_audio_track_that_is_not_armed_says_how() {
    let mut b = Bench::clip();
    let mut t = own_track(None);
    t["kind"] = "audio".into();
    b.topic("own.track", t);
    let id = Bench::asked(&b.press_all(Button::New), "new")[0];
    b.answer(id, json!({"scene": 3}));
    let id = Bench::asked(&b.press_all(Button::Record), "record")[0];
    b.live(error(id, "not_armed"));
    assert_eq!(b.said(), "ARM WITH SHIFT + RECORD");
}

/// Until something is picked, the own track is the one that is selected on the Push 3. The slot belongs to the track before.
#[test]
fn the_slot_of_a_new_clip_stays_on_its_track() {
    let mut b = Bench::clip();
    let id = Bench::asked(&b.press_all(Button::New), "new")[0];
    assert_eq!(b.own["track"], "id:101");
    b.topic("tracks", selected(6));
    b.answer(id, json!({"scene": 3}));
    assert_eq!(b.press(Button::Record)[0]["track"], "id:101");
}

#[test]
fn live_says_no_in_words() {
    for (code, words) in [
        ("recording", "NOT WHILE THE CLIP RECORDS"),
        ("busy", "LIVE IS BUSY: TRY AGAIN"),
        ("not_loadable", "LIVE CANNOT LOAD THIS"),
        ("not_a_drum_rack", "THIS IS NO DRUM RACK"),
        ("too_big", "TOO MUCH AT ONCE"),
        ("gone", "IT IS NOT THERE ANY MORE"),
        ("not_sliced", "THE SIMPLER HAS NO SLICES"),
        ("bad_arg", "LIVE DOES NOT TAKE THIS VALUE"),
        ("bad_pad", "THE DRUM PAD IS EMPTY"),
    ] {
        let mut b = Bench::clip();
        let id = b.press_all(Button::DoubleLoop)[0].0;
        b.live(error(id, code));
        assert_eq!(b.said(), words);
    }
}
