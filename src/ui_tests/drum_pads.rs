//! Which drum pad is picked, and what is said of a sound.

use super::drums::{ask, clip, drums, notes, pads};
use super::notes::own_track;
use super::*;

/// What the Push 3 selects is only where we start.
#[test]
fn the_pad_of_the_hand_stays_picked() {
    let selects = |b: &mut Bench, note: u8| {
        let mut p = pads();
        p["selected"] = note.into();
        b.topic("own.drums", p);
        b.ui.ctx.drum_pad
    };
    let mut b = drums();
    assert_eq!((b.ui.ctx.drum_pad, b.ui.ctx.drum_pad_ours), (Some((77, 36)), false));
    assert_eq!(selects(&mut b, 37), Some((77, 36))); // the steps must not become others under the hand
    b.press(pad(2, 7));
    b.let_go(2, 7);
    assert_eq!((selects(&mut b, 36), b.ui.ctx.drum_pad_ours), (Some((77, 38)), true));
    let id = b.wait_all(200)[0].0;
    assert_eq!(selects(&mut b, 36), Some((77, 38)));
    b.answer(id, Value::Null);
    assert_eq!(selects(&mut b, 36), Some((77, 38)));
    // another rack, and back
    b.topic("own.track", own_track(2, json!({"drum_rack": 78})));
    b.wait(25);
    assert_eq!((b.ui.ctx.drum_pad, b.ui.ctx.drum_pad_ours), (None, false));
    b.topic("own.track", own_track(2, json!({"drum_rack": 77})));
    assert_eq!((selects(&mut b, 36), b.ui.ctx.drum_pad_ours), (Some((77, 38)), true));
    // the same pad as in Live, but by hand
    let mut b = drums();
    b.press(pad(0, 7));
    assert!(b.ui.ctx.drum_pad_ours);
}

/// Words come when Live did it.
#[test]
fn what_was_done_with_a_sound_is_said_after_live_did_it() {
    let start = |held: &[Button]| {
        let mut b = drums();
        b.topic("own.clip", clip());
        held.iter().for_each(|h| _ = b.press(*h));
        b
    };
    for (held, cmd, words) in [
        (vec![Button::Shift, Button::Delete], "clear_drum_pad", "SOUND DELETED: KICK"),
        (vec![Button::Delete], "remove_notes", "NOTES DELETED: KICK"),
        (vec![Button::Quantize], "quantize", "QUANTIZED: KICK"),
    ] {
        let mut b = start(&held);
        let id = Bench::asked(&b.press_all(pad(0, 7)), cmd)[0];
        assert_eq!(b.said(), "");
        b.answer(id, Value::Null);
        assert_eq!(b.said(), words);
        let mut b = start(&held);
        let id = Bench::asked(&b.press_all(pad(0, 7)), cmd)[0];
        b.live(error(id, "refused"));
        assert_eq!(b.said(), "LIVE DOES NOT ALLOW THAT");
    }
    let mut b = start(&[Button::Duplicate]);
    b.press(pad(0, 7));
    let id = b.press_all(pad(3, 7))[0].0;
    assert_eq!(b.said(), "COPY KICK: PRESS ANOTHER PAD");
    b.answer(id, Value::Null);
    assert_eq!(b.said(), "COPIED: KICK");
}

#[test]
fn no_notes_of_a_sound() {
    let mut b = drums();
    b.topic("own.track", own_track(2, json!({"drum_rack": 77, "clip_id": 44})));
    b.topic("own.clip", clip());
    b.wait(25);
    b.press(Button::Delete);
    let notes = |from: f64| json!({"clip_id": 44, "from": from, "to": 16.0, "notes": [[1, 37, 8.0, 1.0, 100.0, false, 1.0]]});
    b.topic("own.notes", notes(4.0));
    assert_eq!(b.press(pad(0, 7))[0]["cmd"], "remove_notes"); // there can be some that we do not know
    b.let_go(0, 7);
    b.topic("own.notes", notes(0.0));
    assert_eq!((b.press(pad(0, 7)), b.said().as_str()), (vec![], "NO NOTES THERE: KICK"));
    assert_eq!(b.press(pad(1, 7))[0]["cmd"], "remove_notes");
}

/// Solo makes no sound, and letting it go is not Solo of the track.
#[test]
fn solo_is_held_for_a_pad() {
    let mut b = drums();
    b.press(Button::Solo);
    assert!(notes(&b).iter().all(Option::is_none));
    assert_eq!(b.press(pad(0, 7)), [ask("set_drum_pad", json!({"note": 36, "solo": true}))]);
    b.let_go(0, 7);
    assert_eq!(b.release(Button::Solo), [] as [Value; 0]);
}
