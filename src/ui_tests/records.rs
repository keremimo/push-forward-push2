//! The own track while it records, and its clip after Stop Clip.

use super::notes::own_track;
use super::steps_live::{CLIP, Seq, clip, note};
use super::*;

fn recording(b: &mut Bench, on: bool) -> Vec<Value> {
    let mut c = own_clip(true);
    (c["id"], c["recording"]) = (1002.into(), on.into());
    b.topic("own.clip", c)
}

fn recorder() -> Bench {
    let mut b = Bench::keys();
    b.topic("own.track", own_track(2, json!({"clip_id": 1002, "playing_slot": 3})));
    recording(&mut b, true);
    b
}

fn gives(sent: &[Value]) -> usize {
    sent.iter().filter(|v| v["cmd"] == "give").count()
}

/// Live ends a recording on a track that is not armed any more.
#[test]
fn a_track_that_records_is_given_back_when_that_is_over() {
    let mut b = recorder();
    let sent = b.press(Button::Session);
    assert_eq!((gives(&sent), b.table().owner), (0, None)); // Session is there at once
    b.release(Button::Session);
    assert!(b.pad(0, 0) > 0);
    assert_eq!(Bench::asked(&b.wait_all(2000), "take").len(), 1); // Live forgets it else
    assert_eq!(gives(&recording(&mut b, false)), 1);
    assert!(Bench::asked(&b.wait_all(3000), "take").is_empty());
    // back to Note meanwhile: as if nothing was
    let mut b = recorder();
    b.press(Button::Session);
    assert_eq!(gives(&b.press(Button::Note)), 0);
    assert_eq!(b.table().owner, Some(102));
    // no Push 2 any more
    let mut b = recorder();
    b.press(Button::Session);
    assert_eq!(gives(&b.on(Msg::Unplugged)), 1);
}

#[test]
fn another_track_ends_the_notes_of_a_recording_and_the_screen_says_so() {
    for session in [false, true] {
        let mut b = recorder();
        if session {
            b.press(Button::Session);
            b.release(Button::Session);
        }
        let sent = b.press(Button::Lower(5));
        assert_eq!((b.own["track"].clone(), b.said().as_str()), (json!("id:105"), "NO MORE NOTES INTO THE CLIP ON 3-TRACK"));
        assert_eq!(gives(&sent), usize::from(session));
    }
    let mut b = Bench::keys();
    b.press(Button::Lower(5));
    assert_eq!(b.said(), "");
}

/// The picked slot waits for its bar.
#[test]
fn a_recording_that_is_about_to_start_counts() {
    let mut b = Bench::keys();
    b.press(Button::Arrow(Dir::Down));
    b.press(Button::Arrow(Dir::Down)); // an empty one
    let id = Bench::asked(&b.press_all(Button::Record), "record")[0];
    assert_eq!(gives(&b.press(Button::Session)), 0);
    b.topic("own.track", own_track(2, json!({"fired_slot": 1})));
    b.answer(id, json!({"does": "record"}));
    assert_eq!(gives(&b.wait(25)), 0);
    assert_eq!(gives(&b.topic("own.track", own_track(2, json!({})))), 1); // it was stopped before
}

#[test]
fn after_stop_a_step_goes_into_the_clip_that_was_there() {
    let mut s = Seq::drums(vec![note(1, 36, 0.)], 4.);
    s.press(Button::StopClip);
    s.release(Button::StopClip);
    s.others.clear();
    s.topic("own.clip", Value::Null);
    s.track(json!({"drum_rack": 77, "clip_id": null}));
    assert_eq!(s.b.own["clip_id"], CLIP);
    s.topic("own.clip", clip(4.));
    s.tell();
    assert!(s.lit(0, 0));
    assert_eq!((s.tap(1, 0).len(), s.others.len(), s.b.said().as_str()), (1, 0, ""));
    // another one plays: that one
    s.track(json!({"drum_rack": 77, "clip_id": 1003}));
    assert_eq!((s.b.own["clip_id"].clone(), s.b.ui.ctx.clip_id()), (json!("playing"), Some(1003)));
}

/// A press between the two words of Live is not for a new clip.
#[test]
fn a_step_while_the_clip_stops() {
    let mut s = Seq::drums(vec![note(1, 36, 0.)], 4.);
    s.topic("own.clip", Value::Null);
    s.others.clear();
    s.tap(1, 0);
    s.track(json!({"drum_rack": 77, "clip_id": null}));
    let sent = s.topic("own.clip", clip(4.));
    let later = s.tell();
    assert_eq!((sent.len() + later.len(), s.others.len()), (1, 0));
}

#[test]
fn a_clip_that_was_deleted_does_not_come_back() {
    let mut s = Seq::drums(vec![note(1, 36, 0.)], 4.);
    s.topic("own.clip", Value::Null);
    s.track(json!({"drum_rack": 77, "clip_id": null}));
    s.topic("own.clip", Value::Null); // Live knows no such number
    assert_eq!((s.b.own["clip_id"].clone(), s.b.said().as_str()), (json!("playing"), ""));
    s.press(pad(0, 0));
    assert!(s.others.iter().any(|v| v["cmd"] == "new"));
}
