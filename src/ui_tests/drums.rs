//! Drum racks and sliced Simplers.

use super::notes::own_track;
use super::*;
use crate::lights::{WHITE, YELLOW};

const SKY: u32 = 0x31_ADFF;

fn pads() -> Value {
    let pad = |note: u8, name: &str, mute: bool, solo: bool| json!({"note": note, "name": name, "mute": mute, "solo": solo, "color": SKY, "chain_id": 900 + u32::from(note)});
    json!({"device_id": 77, "selected": 36, "pads": [pad(36, "Kick", false, false), pad(37, "Snäre", true, false), pad(38, "Hat", false, true), pad(52, "Crash", false, false)]})
}

fn ask(cmd: &str, more: Value) -> Value {
    let mut v = json!({"ns": "notes", "cmd": cmd, "device_id": 77});
    v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    v
}

fn with(saved: Value) -> Bench {
    let mut b = Bench::plays(&saved, json!({"drum_rack": 77})).0;
    b.topic("own.drums", pads());
    b
}

fn drums() -> Bench {
    with(json!({}))
}

fn clip() -> Value {
    json!({"id": 44, "midi": true, "looping": true, "loop_start": 4.0, "loop_end": 12.0, "start": 0.0, "end": 16.0, "signature": [4, 4]})
}

fn notes(b: &Bench) -> Vec<Option<u8>> {
    b.table().notes.to_vec()
}

#[test]
fn sixteen_pads_at_the_lower_left() {
    let b = drums();
    let n = notes(&b);
    assert_eq!((n[0], n[3], n[8], n[27]), (Some(36), Some(39), Some(40), Some(51)));
    assert_eq!(n.iter().flatten().count(), 16);
    // picked, muted, solo, empty
    let sky = nearest(SKY);
    assert_eq!([0, 1, 2, 3].map(|c| b.pad(c, 7)), [sky, dim(dim(YELLOW)), dim(BLUE), 0]);
}

#[test]
fn octave_goes_by_sixteen_pads_and_with_shift_by_four() {
    let mut b = drums();
    b.press(Button::Octave(Dir::Up));
    assert_eq!((notes(&b)[0], b.pad(0, 7)), (Some(52), dim(nearest(SKY))));
    b.press(Button::Shift);
    b.press(Button::Octave(Dir::Down));
    assert_eq!(notes(&b)[0], Some(48));
    b.release(Button::Shift);
    (0..9).for_each(|_| _ = b.press(Button::Octave(Dir::Down)));
    assert_eq!(notes(&b)[0], Some(0));
    (0..20).for_each(|_| _ = b.press(Button::Octave(Dir::Up)));
    assert_eq!((notes(&b)[0], notes(&b)[27]), (Some(112), Some(127)));
    assert_eq!(notes(&with(b.saved.last().unwrap().clone()))[0], Some(112));
}

#[test]
fn a_long_name_leaves_room_for_the_words() {
    let mut b = Bench::plays(&json!({}), json!({"drum_rack": 77})).0;
    let name = "Kick 909 Long Tail Processed Two";
    b.topic("own.drums", json!({"device_id": 77, "selected": null, "pads": [{"note": 36, "name": name, "color": SKY}]}));
    b.press(Button::Duplicate);
    b.press(pad(0, 7));
    assert_eq!(b.said(), "COPY KICK 909 LONG TAIL..: PRESS ANOTHER PAD");
}

/// Live is told when the hand has a rest, and only of the last one.
#[test]
fn a_hit_picks_the_pad() {
    let mut b = drums();
    assert_eq!(b.press(pad(2, 7)), [] as [Value; 0]);
    assert_eq!((b.said().as_str(), b.ui.ctx.drum_pad), ("HAT", Some((77, 38))));
    b.let_go(2, 7);
    b.press(pad(1, 7));
    b.let_go(1, 7);
    assert_eq!(b.said(), "SNARE");
    assert_eq!(b.wait(200), [ask("select_drum_pad", json!({"note": 37}))]);
    b.press(pad(1, 7));
    assert_eq!(b.wait(200), [] as [Value; 0]); // it is that one already
    b.press(pad(3, 7));
    assert_eq!(b.said(), "PAD 39: EMPTY");
}

#[test]
fn select_picks_without_a_sound() {
    let mut b = drums();
    b.press(Button::Select);
    assert!(notes(&b).iter().all(Option::is_none));
    b.press(pad(2, 7));
    b.let_go(2, 7);
    assert!(b.ui.ctx.held.used(Button::Select));
    assert_eq!(b.said(), "HAT");
    b.release(Button::Select);
    assert_eq!(notes(&b)[0], Some(36));
    assert_eq!(b.wait(200), [ask("select_drum_pad", json!({"note": 38}))]);
}

#[test]
fn mute_and_solo_with_a_pad() {
    let mut b = drums();
    b.press(Button::Mute);
    assert!(notes(&b).iter().all(Option::is_none));
    assert_eq!(b.press(pad(0, 7)), [ask("set_drum_pad", json!({"note": 36, "mute": true}))]);
    b.let_go(0, 7);
    assert_eq!(b.press(pad(3, 7)), [] as [Value; 0]); // empty
    b.release(Button::Mute);
    b.press(Button::Solo);
    assert_eq!(b.press(pad(2, 7))[0], ask("set_drum_pad", json!({"note": 38, "solo": false})));
}

#[test]
fn a_mute_counts_until_live_says_what_became_of_it() {
    let grey = dim(dim(YELLOW));
    let mut b = drums();
    b.press(Button::Mute);
    let sent = b.press_all(pad(0, 7));
    b.topic("own.drums", pads()); // from before
    assert_eq!(b.pad(0, 7), grey);
    b.let_go(0, 7);
    let again = b.press_all(pad(0, 7)); // quick
    assert_eq!(again[0].1, ask("set_drum_pad", json!({"note": 36, "mute": false})));
    b.let_go(0, 7);
    b.answer(sent[0].0, Value::Null);
    b.answer(again[0].0, Value::Null);
    let mut muted = pads();
    muted["pads"][0]["mute"] = true.into(); // somebody else did that
    b.topic("own.drums", muted);
    assert_eq!(b.pad(0, 7), grey);
    // Live says no
    let mut b = drums();
    b.press(Button::Mute);
    let id = b.press_all(pad(0, 7))[0].0;
    b.live(error(id, "refused"));
    assert_eq!((b.said().as_str(), b.pad(0, 7)), ("LIVE DOES NOT ALLOW THAT", nearest(SKY)));
}

/// Live hears of it later, and what it said before that is old.
#[test]
fn the_pad_of_the_hand_stays_picked() {
    let mut b = drums();
    b.press(pad(2, 7));
    b.let_go(2, 7);
    b.topic("own.drums", pads());
    assert_eq!(b.ui.ctx.drum_pad, Some((77, 38)));
    let id = b.wait_all(200)[0].0;
    b.topic("own.drums", pads());
    assert_eq!(b.ui.ctx.drum_pad, Some((77, 38)));
    b.answer(id, Value::Null);
    b.topic("own.drums", pads()); // picked on the Push 3
    assert_eq!(b.ui.ctx.drum_pad, Some((77, 36)));
}

#[test]
fn with_shift_delete_takes_the_sound() {
    let mut b = drums();
    b.topic("own.clip", clip());
    b.press(Button::Shift);
    b.press(Button::Delete);
    assert_eq!(b.press(pad(0, 7)), [ask("clear_drum_pad", json!({"note": 36}))]);
    assert_eq!(b.said(), "SOUND DELETED: KICK");
    assert_eq!(b.press(pad(3, 7)), [] as [Value; 0]);
    assert_eq!(b.said(), "PAD 39: EMPTY");
}

#[test]
fn delete_and_quantize_act_on_the_sound_in_the_own_clip() {
    let mut b = drums();
    b.press(Button::Delete);
    assert_eq!(b.press(pad(0, 7)), [] as [Value; 0]);
    assert_eq!(b.said(), "NO CLIP");
    b.topic("own.clip", clip());
    let want = json!({"ns": "clip", "cmd": "remove_notes", "clip_id": 44, "from_pitch": 36, "pitch_span": 1, "from_time": 0.0, "time_span": 16.0});
    assert_eq!(b.press(pad(0, 7)), [want]);
    assert_eq!(b.said(), "NOTES DELETED: KICK");
    b.release(Button::Delete);
    b.press(Button::Quantize);
    b.ui.ctx.kept.set("quantize_grid", 8);
    b.ui.ctx.kept.set("quantize_amount", 5);
    let want = json!({"ns": "clip", "cmd": "quantize", "clip_id": 44, "grid": 8, "amount": 0.5, "pitch": 37});
    assert_eq!(b.press(pad(1, 7)), [want]);
    assert_eq!(b.said(), "QUANTIZED: SNARE");
}

#[test]
fn duplicate_copies_a_pad_to_the_next_one_that_is_pressed() {
    let mut b = drums();
    b.press(Button::Duplicate);
    assert_eq!(b.press(pad(3, 7)), [] as [Value; 0]);
    assert_eq!(b.said(), "PAD 39: EMPTY");
    b.press(pad(0, 7));
    assert_eq!(b.said(), "COPY KICK: PRESS ANOTHER PAD");
    assert_eq!(b.press(pad(0, 7)), [] as [Value; 0]); // on itself
    assert_eq!(b.press(pad(3, 7))[0], ask("copy_drum_pad", json!({"from": 36, "to": 39})));
    // let go in between: it starts again
    b.press(pad(0, 7));
    b.release(Button::Duplicate);
    b.wait(50);
    b.press(Button::Duplicate);
    assert_eq!(b.press(pad(1, 7)), [] as [Value; 0]);
}

#[test]
fn layouts_of_a_drum_rack() {
    let mut b = drums();
    b.press(Button::Layout);
    assert_eq!(b.said(), "LAYOUT: 64 PADS");
    let n = notes(&b);
    assert_eq!((n[0], n[3], n[4], n[8], n[63]), (Some(36), Some(39), Some(68), Some(40), Some(99)));
    b.press(Button::Layout);
    assert_eq!(b.said(), "LAYOUT: 16 VELOCITIES");
    b.press(pad(2, 7)); // the hat
    let t = *b.table();
    assert_eq!((t.notes[4], t.notes[31], t.notes[32]), (Some(38), Some(38), None));
    assert_eq!((t.fixed[0], t.fixed[4], t.fixed[5], t.fixed[31]), (0, 8, 16, 127));
    // its velocity pads pick no other pad
    b.press(pad(7, 7));
    assert_eq!(b.said(), "HAT");
    b.press(Button::Layout);
    assert_eq!((b.said().as_str(), notes(&b)[4]), ("LAYOUT: 16 PADS AND LOOP", None));
}

#[test]
fn the_loop_area() {
    let mut b = drums();
    assert_eq!(b.pad(4, 4), 0);
    b.press(pad(4, 4));
    assert_eq!(b.said(), "NO CLIP");
    b.let_go(4, 4);
    b.topic("own.clip", clip());
    // bars 1 to 4, from the upper left. 2 and 3 are in the loop
    let bars: Vec<_> = (4..8).map(|c| b.pad(c, 4)).collect();
    assert!(bars[0] == bars[3] && bars[1] == bars[2] && bars[0] != bars[1] && bars.iter().all(|b| *b > 0), "{bars:?}");
    assert_eq!(b.pad(4, 5), 0);
    // one bar held, another one tapped
    b.press(pad(5, 4));
    let set = |from: f64, to: f64| json!({"ns": "clip", "cmd": "set", "clip_id": 44, "looping": true, "loop_start": from, "loop_end": to});
    assert_eq!(b.press(pad(4, 5)), [set(4., 20.)]);
    b.let_go(4, 5);
    b.let_go(5, 4);
    // two taps: only this one
    b.wait(1000);
    assert_eq!(b.press(pad(6, 4)), [] as [Value; 0]);
    b.let_go(6, 4);
    b.wait(150);
    assert_eq!(b.press(pad(6, 4)), [set(8., 12.)]);
}

#[test]
fn a_long_clip_and_one_with_other_bars() {
    let mut b = drums();
    let mut c = clip();
    (c["signature"], c["loop_start"], c["loop_end"], c["end"]) = (json!([3, 4]), json!(0.0), json!(3.0), json!(6.0));
    b.topic("own.clip", c.clone());
    assert!(b.pad(4, 4) != b.pad(5, 4) && b.pad(5, 4) > 0 && b.pad(6, 4) == 0);
    (c["signature"], c["end"]) = (json!([4, 4]), json!(128.0)); // 32 bars: two for each pad
    b.topic("own.clip", c);
    assert!(b.pad(7, 7) > 0);
    b.press(pad(4, 4));
    assert_eq!(b.press(pad(5, 4))[0]["loop_end"], 16.0);
}

#[test]
fn a_rack_that_is_gone_or_another_one() {
    let mut b = drums();
    b.topic("own.drums", Value::Null);
    assert_eq!((b.said().as_str(), b.pad(0, 7)), ("", 0));
    b.topic("own.drums", pads());
    b.topic("own.track", own_track(2, json!({"drum_rack": 78})));
    assert_eq!((b.pad(0, 7), b.ui.ctx.drum_pad), (0, None)); // they are of the other one
    b.ui.ctx.drum_pad = Some((78, 36));
    b.topic("own.track", own_track(2, json!({})));
    assert_eq!(b.ui.ctx.drum_pad, None);
    assert_eq!(notes(&b)[1], Some(37)); // keys again. No scale yet
}

fn sliced(said: Value) -> Bench {
    let simpler = json!({"devices": [{"id": 5, "name": "Arp", "class": "MidiArpeggiator"}, {"id": 6, "name": "Loop", "class": "OriginalSimpler"}]});
    let mut b = Bench::plays(&json!({}), simpler).0;
    assert!(notes(&b).iter().all(Option::is_none)); // not known yet
    b.topic("own.slices", said);
    b
}

#[test]
fn slices_of_a_simpler() {
    let slices = |n: usize| json!({"device_id": 6, "playback_mode": 2, "slicing_mode": 0, "slices": (0..n).collect::<Vec<_>>(), "length": 9});
    let mut b = sliced(slices(18));
    let n = notes(&b);
    assert_eq!((n[0], n[8], n[33], n[34], n[4]), (Some(36), Some(40), Some(53), None, None));
    assert!(b.pad(0, 7) > 0 && b.pad(2, 3) == 0);
    b.press(pad(0, 7));
    assert_eq!(b.pad(0, 7), GREEN);
    b.topic("own.slices", slices(70)); // more of them
    assert_eq!(notes(&b)[4], Some(68));
    b.press(Button::Octave(Dir::Up));
    assert_eq!((notes(&b)[0], notes(&b)[63]), (Some(52), None));
}

#[test]
fn a_simpler_that_is_not_sliced_has_keys() {
    let mut b = sliced(Value::Null);
    assert_eq!(notes(&b)[1], Some(37));
    // and now it is
    b.topic("own.slices", json!({"device_id": 6, "playback_mode": 2, "slices": [0, 5], "length": 9}));
    assert_eq!(b.table().notes.iter().flatten().count(), 2);
    let b = sliced(Value::Null);
    assert_eq!(b.button(Button::Layout.cc()), 6);
    let mut b = drums();
    assert!(b.pad(0, 7) != WHITE);
    b.topic("own.track", Value::Null); // deleted: it follows, and the pads wait
    assert_eq!(b.pad(0, 7), 0);
}
