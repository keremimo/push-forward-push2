//! The step sequencer, with the pads of a drum rack: the upper half are steps of the picked sound.

use super::steps_live::*;
use super::*;
use crate::lights::YELLOW;
use crate::pages::steps::StepsView;

const NONE: [Value; 0] = [];

fn view(s: &Seq) -> Option<&StepsView> {
    if let Body::Steps(v) = &s.b.view.as_ref().unwrap().body { Some(v) } else { None }
}

fn row(s: &Seq, row: usize) -> String {
    (0..8).map(|c| if s.lit(c, row) { 'x' } else { '.' }).collect()
}

fn knob(n: u8, steps: i8) -> Input {
    Input::Turn(Enc::N(n), steps)
}

fn undo_ends(s: &mut Seq) -> usize {
    let n = s.others.iter().filter(|v| v["ns"] == "undo").count();
    s.others.clear();
    n
}

#[test]
fn steps_of_the_picked_sound() {
    // one was played by hand, and a bit late: it is at the nearest step
    let mut s = Seq::drums(vec![note(1, 36, 0.), note(2, 36, 1.1), note(3, 36, 1.13), note(4, 38, 0.5), note(5, 36, 7.75)], 16.);
    assert_eq!([0, 1, 2, 3].map(|r| row(&s, r)), ["x...xx..", "........", "........", ".......x"]);
    s.press(pad(2, 7)); // the hat
    s.up(2, 7);
    assert_eq!(row(&s, 0), "..x.....");
}

#[test]
fn a_press_makes_a_note_and_a_short_one_removes_it() {
    let mut s = Seq::drums(vec![], 16.);
    assert_eq!(s.press(Input::Pad { col: 2, row: 1, velocity: 77 }), [add(36, 2.5, 0.25, 77)]);
    assert!(s.lit(2, 1)); // at once
    assert_eq!(s.up(2, 1), NONE);
    s.settle();
    assert_eq!(s.press(pad(2, 1)), NONE);
    assert_eq!(s.up(2, 1), [edits(json!({"remove": [5001]}))]);
    assert!(!s.lit(2, 1));
    // Accent
    s.press(Button::Accent);
    assert_eq!(s.press(pad(0, 0)), [add(36, 0., 0.25, 127)]);
}

#[test]
fn a_step_that_was_held_stays() {
    let mut s = Seq::drums(vec![note(1, 36, 0.)], 16.);
    s.press(pad(0, 0));
    s.wait(500);
    assert_eq!(s.up(0, 0), NONE);
    assert!(s.lit(0, 0));
}

#[test]
fn step_pads_make_no_sound_and_drum_pads_go_on() {
    let s = Seq::drums(vec![], 16.);
    let notes = s.b.table().notes;
    assert!(notes[32..].iter().all(Option::is_none) && notes[0] == Some(36));
}

#[test]
fn knobs_edit_the_held_steps() {
    // two in one step, and one of another sound
    let mut s = Seq::drums(vec![note(1, 36, 0.), note(2, 36, 0.05), note(3, 38, 0.), note(4, 36, 1.)], 16.);
    assert!(view(&s).is_none());
    s.press(pad(0, 0));
    assert!(view(&s).is_none()); // a short press does not flicker
    s.wait(200);
    let v = view(&s).unwrap();
    assert_eq!(v.roll.picked, [1, 2]);
    assert_eq!((v.roll.from, v.roll.to), (0., 8.));
    let names: Vec<_> = v.knobs.iter().map(|k| (k.name.as_str(), k.text.as_str())).collect();
    assert_eq!(names, [("Velocity", "100"), ("Length", "1.00"), ("Nudge", "0 - 20 %"), ("Chance", "100 %")]);
    let sent = s.press(knob(0, 20));
    assert_eq!(sent, [edits(json!({"change": [{"id": 1, "velocity": 110.0}, {"id": 2, "velocity": 110.0}], "turn": true}))]);
    // the next ones wait for the answer, and go out as one
    assert_eq!(s.press(knob(0, 2)), NONE);
    assert_eq!(s.press(knob(0, 2)), NONE);
    assert_eq!(view(&s).unwrap().knobs[0].text, "112");
    assert_eq!(s.serve(), [edits(json!({"change": [{"id": 1, "velocity": 112.0}, {"id": 2, "velocity": 112.0}], "turn": true}))]);
    s.serve();
    assert_eq!(undo_ends(&mut s), 0);
    assert_eq!(s.up(0, 0), NONE); // not removed
    assert_eq!(undo_ends(&mut s), 1);
    assert_eq!((s.notes[0][4].clone(), s.notes[2][4].clone(), s.notes[3][4].clone()), (json!(112.0), json!(100.0), json!(100.0)));
    assert!(view(&s).is_none());
}

#[test]
fn length_nudge_and_chance() {
    let mut s = Seq::drums(vec![note(1, 36, 1.05)], 16.);
    s.press(pad(4, 0));
    s.wait(200);
    s.press(knob(1, 8)); // one step more
    s.settle();
    assert_eq!(s.first(), &json!([1, 36, 1.05, 0.5, 100.0, false, 1.0])); // its place stays
    s.press(knob(1, -127));
    s.settle();
    assert!(s.first()[3].as_f64().unwrap() > 0.);
    s.press(knob(2, 10));
    s.settle();
    assert_eq!(s.first()[2], 1.075);
    s.press(knob(2, 127)); // never into the next step
    s.settle();
    assert!(s.first()[2].as_f64().unwrap() < 1.125);
    s.press(knob(2, -127));
    s.press(knob(2, -127));
    s.settle();
    assert!(s.first()[2].as_f64().unwrap() > 0.875);
    assert!(s.lit(4, 0));
    s.press(knob(3, -25));
    s.settle();
    assert_eq!(s.first()[6], 0.75);
    s.press(knob(3, -127));
    s.settle();
    assert_eq!(s.first()[6], 0.0);
    assert_eq!(s.press(knob(3, -1)), NONE);
    assert_eq!(s.press(knob(6, -1)), NONE); // no knob of the page behind it
    assert!(s.others.iter().all(|v| v["cmd"] != "set_volume" && v["cmd"] != "set"), "{:?}", s.others);
}

#[test]
fn a_finger_on_a_knob_shows_the_step_and_not_the_page() {
    let mut s = Seq::drums(vec![note(1, 36, 0.)], 16.);
    s.press(pad(0, 0));
    s.press(Input::Touch(Enc::N(0), true));
    assert!(view(&s).is_some() && s.b.view.as_ref().unwrap().big.is_none());
    s.press(knob(0, 2));
    s.press(Input::Touch(Enc::N(0), false));
    s.wait(25);
    assert_eq!(undo_ends(&mut s), 1); // the next turn is another Undo
    s.up(0, 0);
    assert_eq!(undo_ends(&mut s), 0);
}

#[test]
fn a_fresh_step_can_be_edited_at_once() {
    let mut s = Seq::drums(vec![], 16.);
    s.press(pad(0, 0));
    assert_eq!(s.press(knob(0, 20)), NONE); // Live did not give it a number yet
    assert_eq!(s.serve(), [edits(json!({"change": [{"id": 5001, "velocity": 110.0}], "turn": true}))]);
    s.up(0, 0);
    s.settle();
    assert_eq!(s.first()[4], 110.0);
}

#[test]
fn a_held_step_and_a_later_one_make_it_longer() {
    let mut s = Seq::drums(vec![note(1, 36, 0.), note(2, 36, 1.5)], 16.);
    s.press(pad(0, 0));
    // two fingers that play fast are two steps
    assert_eq!(s.press(pad(3, 0)), [add(36, 0.75, 0.25, 100)]);
    s.up(3, 0);
    s.settle();
    s.wait(300);
    assert_eq!(s.press(pad(2, 0)), [edits(json!({"change": [{"id": 1, "length": 0.75}]}))]);
    assert_eq!(s.up(2, 0), NONE);
    assert_eq!(s.up(0, 0), NONE);
    s.settle();
    assert_eq!(s.first()[3], 0.75);
    // the rest of it glows, but it is no step
    assert!(s.b.pad(1, 0) > 0 && s.b.pad(1, 0) != s.b.pad(0, 0));
    // one that has a note is held too
    s.press(pad(0, 0));
    s.wait(300);
    assert_eq!(s.press(pad(6, 0)), NONE);
    let sent = s.press(knob(0, 2));
    assert_eq!(sent[0]["change"].as_array().unwrap().len(), 2);
    // another row: a new step
    assert_eq!(s.press(pad(0, 1)), [add(36, 2., 0.25, 100)]);
}

#[test]
fn delete_and_mute_with_a_step() {
    let mut s = Seq::drums(vec![note(1, 36, 0.), note(2, 36, 0.02), note(3, 36, 1.)], 16.);
    s.press(Button::Mute);
    assert_eq!(s.press(pad(0, 0)), [edits(json!({"change": [{"id": 1, "mute": true}, {"id": 2, "mute": true}]}))]);
    assert_eq!((s.b.pad(0, 0), s.up(0, 0)), (dim(dim(YELLOW)), vec![]));
    assert_eq!(s.tap(0, 0), [edits(json!({"change": [{"id": 1, "mute": false}, {"id": 2, "mute": false}]}))]);
    s.release(Button::Mute);
    s.press(Button::Delete);
    assert_eq!(s.tap(0, 0), [edits(json!({"remove": [1, 2]}))]);
    assert_eq!(s.tap(1, 0), NONE);
    s.release(Button::Delete);
    // the others are not for steps
    for b in [Button::Solo, Button::Duplicate, Button::Quantize] {
        s.press(b);
        assert_eq!(s.tap(4, 0), NONE);
        assert_eq!(s.said(), "WITH A STEP: DELETE, MUTE OR SELECT");
        s.release(b);
        s.others.clear();
    }
    // only a look
    s.press(Button::Select);
    assert_eq!((s.tap(4, 0), s.tap(5, 0)), (vec![], vec![]));
}

/// The answer is still out: nothing is lost, and nothing goes to a note without a number.

#[test]
fn quick_presses() {
    let mut s = Seq::drums(vec![], 16.);
    for col in [0, 2, 4] {
        assert_eq!(s.tap(col, 0).len(), 1);
    }
    assert_eq!(s.tap(2, 0), NONE); // away again
    assert_eq!(row(&s, 0), "x...x...");
    s.tell(); // Live speaks before it did anything
    assert_eq!(row(&s, 0), "x...x...");
    assert_eq!(s.serve(), NONE);
    assert_eq!(s.serve(), [edits(json!({"remove": [5002]}))]);
    s.settle();
    assert_eq!(row(&s, 0), "x...x...");
    assert_eq!(s.notes.iter().map(|n| n[2].clone()).collect::<Vec<_>>(), [json!(0.0), json!(1.0)]);
}

#[test]
fn a_note_that_is_gone() {
    let mut s = Seq::drums(vec![note(1, 36, 0.), note(2, 36, 1.)], 16.);
    s.notes.remove(0); // by somebody else
    let looks = s.b.looks;
    assert_eq!(s.tap(0, 0).len(), 1);
    assert_eq!(s.serve(), NONE);
    assert_eq!((s.b.looks, s.said().as_str()), (looks + 1, "THE NOTES ARE OTHERS BY NOW"));
    assert_eq!((row(&s, 0).as_str(), s.notes.len()), ("....x...", 1));
}

/// Undo brings notes back with other numbers. A held step goes on with what is there.

#[test]
fn other_numbers_while_a_step_is_held() {
    let mut s = Seq::drums(vec![note(1, 36, 0.)], 16.);
    s.press(pad(0, 0));
    s.wait(200);
    s.notes[0][0] = 9.into();
    s.tell();
    assert_eq!(s.press(knob(0, 2)), [edits(json!({"change": [{"id": 9, "velocity": 101.0}], "turn": true}))]);
    s.notes.clear();
    s.serve();
    assert_eq!(s.press(knob(0, 2)), NONE);
    assert_eq!(view(&s).unwrap().knobs[0].text, "-");
    assert_eq!(s.up(0, 0), NONE);
}

#[test]
fn scene_buttons_pick_the_step_length() {
    let mut s = Seq::drums(vec![note(1, 36, 0.5)], 16.);
    assert_eq!([2, 3].map(|n| s.b.button(Button::Scene(n).cc())), [dim(WHITE), WHITE]); // 1/16
    s.press(Button::Scene(5));
    assert_eq!((s.said().as_str(), row(&s, 0).as_str()), ("STEPS 1/8", ".x......"));
    assert_eq!(s.tap(2, 0), [add(36, 1., 0.5, 100)]);
    assert_eq!(s.b.saved.last().unwrap()["steps"], "1/8");
    // triplets: six in a row, so that a row is a beat again
    s.press(Button::Scene(2));
    assert_eq!(s.said(), "STEPS 1/16T");
    assert_eq!(s.tap(6, 0), NONE);
    assert_eq!(s.said(), "TRIPLETS: SIX STEPS IN A ROW");
    assert!(!s.lit(6, 0) && s.b.pad(0, 1) > 0);
    let sent = s.tap(1, 1);
    assert_eq!(sent[0]["add"][0]["start"].as_f64().map(|v| (v * 1000.).round()), Some(1167.));
    // Repeat has them while it is on
    s.press(Button::Repeat);
    s.release(Button::Repeat);
    s.press(Button::Scene(7));
    assert_eq!((s.said().as_str(), &s.b.saved.last().unwrap()["steps"]), ("REPEAT 1/4", &json!("1/16t")));
}

#[test]
fn page_buttons_and_shift_with_arrows_go_through_the_clip() {
    let mut s = Seq::drums(vec![note(1, 36, 0.), note(2, 36, 8.25)], 16.);
    s.press(Button::Setup); // it has no pages of its own
    s.release(Button::Setup);
    s.press(Button::Page(Dir::Right));
    assert_eq!((s.said().as_str(), row(&s, 0).as_str()), ("SHOWS BAR 3", ".x......"));
    assert_eq!(s.tap(0, 1), [add(36, 10., 0.25, 100)]);
    s.settle();
    s.press(Button::Page(Dir::Right)); // the clip ends there
    assert_eq!((s.b.pad(1, 0) > 0, s.b.button(Button::Page(Dir::Right).cc())), (true, 0));
    s.press(Button::Mix); // it needs the page buttons
    s.press(Button::Shift);
    s.press(Button::Arrow(Dir::Left));
    assert_eq!(row(&s, 0), "x.......");
    s.press(Button::Arrow(Dir::Left));
    assert_eq!((s.said().as_str(), s.b.own["track"].clone()), ("SHOWS BAR 1", json!("id:102")));
}

#[test]
fn it_follows_what_plays_until_a_part_is_picked() {
    let mut s = Seq::drums(vec![note(1, 36, 0.), note(2, 36, 8.25)], 16.);
    s.play(8.5);
    s.wait(25);
    s.tell();
    assert_eq!(row(&s, 0), ".x......");
    s.press(Button::Shift);
    s.press(Button::Arrow(Dir::Left)); // it stays there
    s.wait(25);
    s.play(9.);
    s.wait(25);
    assert_eq!(row(&s, 0), "x.......");
    s.press(Button::Arrow(Dir::Up));
    assert_eq!(s.said(), "SHOWS WHAT PLAYS");
    s.wait(25);
    assert_eq!(row(&s, 0), ".x......");
    s.press(Button::Arrow(Dir::Down));
    assert_eq!(s.said(), "STAYS HERE");
    s.release(Button::Shift);
    s.play(1.);
    s.wait(25);
    assert_eq!(row(&s, 0), ".x......");
}

#[test]
fn it_does_not_go_on_under_a_held_step() {
    let mut s = Seq::drums(vec![note(1, 36, 0.), note(2, 36, 8.25)], 16.);
    s.play(7.9);
    s.press(pad(0, 0));
    s.play(8.1);
    s.wait(300);
    assert_eq!(row(&s, 0), "x.......");
    assert_eq!(s.press(knob(0, 2))[0]["change"][0]["id"], 1);
    s.up(0, 0);
    s.wait(25);
    s.settle();
    s.press(pad(1, 0));
    assert_eq!(s.press(knob(0, 2))[0]["change"][0]["id"], 2);
}

/// The last value goes out before the end of the turn, or it is another Undo.
#[test]
fn a_turn_ends_behind_its_last_value() {
    let mut s = Seq::drums(vec![note(1, 36, 0.)], 16.);
    s.press(pad(0, 0));
    s.press(knob(0, 2));
    s.press(knob(0, 2)); // waits
    s.up(0, 0);
    assert_eq!(undo_ends(&mut s), 0);
    assert_eq!((s.serve().len(), undo_ends(&mut s)), (1, 1));
}

#[test]
fn nothing_waits_for_a_note_that_live_did_not_make() {
    let mut s = Seq::drums(vec![note(1, 36, 1.)], 16.);
    s.press(pad(0, 0));
    s.press(knob(0, 2)); // waits for its number
    s.tap(1, 1);
    s.tap(1, 1); // this too
    for _ in 0..2 {
        let id = s.open.remove(0).0;
        s.on(Msg::Live(error(id, "failed")));
    }
    s.up(0, 0);
    assert_eq!((s.open.len(), undo_ends(&mut s)), (0, 1));
    // the end of a later turn does not wait for them
    s.press(pad(4, 0));
    s.press(knob(0, 2));
    s.up(4, 0);
    assert_eq!(undo_ends(&mut s), 1);
}

#[test]
fn a_bar_of_the_loop_area_shows_that_part() {
    let mut s = Seq::drums(vec![note(1, 36, 0.), note(2, 36, 8.25)], 16.);
    s.tap(6, 4); // the third bar
    assert_eq!((s.said().as_str(), row(&s, 0).as_str()), ("SHOWS BAR 3", ".x......"));
    assert!(s.b.pad(6, 4) == s.b.pad(7, 4) && s.b.pad(6, 4) != s.b.pad(4, 4)); // both are shown
    s.wait(1000);
    s.tap(6, 4); // again
    assert_eq!(s.said(), "SHOWS WHAT PLAYS");
    s.others.clear();
    s.wait(1000);
    s.press(pad(4, 4));
    s.press(pad(5, 4));
    assert_eq!(s.others.last().unwrap()["loop_end"], 8.0);
}

#[test]
fn behind_the_end_there_are_no_steps() {
    let mut s = Seq::drums(vec![], 4.);
    assert!(s.b.pad(0, 1) > 0 && s.b.pad(0, 2) == 0);
    assert_eq!(s.tap(0, 2), NONE);
    assert_eq!(s.said(), "THE CLIP ENDS BEFORE: DOUBLE LOOP MAKES IT LONGER");
}

#[test]
fn the_step_that_plays_is_lit() {
    let mut s = Seq::drums(vec![note(1, 36, 0.)], 4.);
    s.play(0.);
    assert_eq!(s.b.pad(0, 0), GREEN);
    s.wait(130); // Live says it only ten times a second
    assert_eq!(s.b.pad(1, 0), dim(GREEN));
    assert!(s.b.pad(0, 0) != GREEN);
    s.play(3.99);
    s.wait(20); // the loop
    assert_eq!(s.b.pad(0, 0), GREEN);
    s.topic("own.play", json!({"playing": false, "beat": 4.0, "tempo": 120.0, "pos": null}));
    assert!((0..8).all(|c| ![GREEN, dim(GREEN)].contains(&s.b.pad(c, 0))));
}

#[test]
fn an_edit_that_live_refuses_takes_what_hangs_on_it_along() {
    let mut s = Seq::drums(vec![note(1, 36, 1.)], 16.);
    s.tap(0, 0);
    s.tap(0, 0); // waits for the number
    let id = s.open.remove(0).0;
    s.on(Msg::Live(error(id, "failed")));
    assert_eq!((s.open.len(), s.said().as_str(), row(&s, 0).as_str()), (0, "LIVE SAYS NO: FAILED", "....x..."));
    // no answer at all
    s.tap(0, 0);
    s.open.clear();
    s.wait(6000);
    assert_eq!(row(&s, 0), "....x...");
    assert_eq!(s.tap(4, 0), [edits(json!({"remove": [1]}))]);
}

/// Another part is shown at once, and Live needs a moment to tell of it.

#[test]
fn a_press_on_a_part_that_is_not_known_yet_waits() {
    let mut s = Seq::drums(vec![note(1, 36, 64.)], 128.);
    s.b.now += Duration::from_secs(1);
    s.b.press(pad(4, 6)); // two bars for each pad: bar 17
    s.b.let_go(4, 6);
    assert_eq!(s.said(), "SHOWS BAR 17");
    assert_eq!((s.tap(0, 0), s.tap(1, 0)), (vec![], vec![]));
    assert!(s.lit(1, 0));
    let sent = s.wait(25);
    assert_eq!(sent, [edits(json!({"remove": [1]})), add(36, 64.25, 0.25, 100)]);
}

#[test]
fn sixteen_velocities_have_steps_too() {
    let mut s = Seq::drums(vec![], 16.);
    (0..2).for_each(|_| _ = s.press(Button::Layout));
    assert_eq!(s.said(), "LAYOUT: 16 VELOCITIES AND STEPS");
    assert_eq!(s.tap(0, 1), [add(36, 2., 0.25, 100)]);
    s.press(pad(4, 7)); // a velocity pad plays, and is no step
    assert!(s.up(4, 7).is_empty() && s.open.len() == 1);
    let mut s = Seq::drums(vec![], 16.);
    s.press(Button::Layout);
    assert_eq!((s.said().as_str(), s.tap(0, 1)), ("LAYOUT: 64 PADS", vec![]));
}

#[test]
fn live_goes_and_the_push_too() {
    for m in [Msg::Live(LiveMsg::Lost), Msg::Unplugged] {
        let mut s = Seq::drums(vec![note(1, 36, 0.)], 16.);
        s.press(pad(0, 0));
        s.press(knob(0, 2));
        s.press(knob(0, 2));
        s.on(m);
        assert!(s.b.ui.ctx.steps.down.is_empty() && s.b.ui.ctx.steps.early.is_empty());
        s.wait(25);
        assert_eq!(s.open.len(), 1);
    }
}

/// Quick and slow, with answers that come whenever: at the end Live has what the presses say.

#[test]
fn many_presses_and_late_answers() {
    let mut seed = 7_u32;
    let mut dice = |n: u32| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 16) % n
    };
    for _ in 0..200 {
        let mut s = Seq::drums(vec![note(1, 36, 0.), note(2, 36, 1.)], 16.);
        let mut want = [true, false, false, false, true, false, false, false];
        for _ in 0..40 {
            match dice(6) {
                0..3 => {
                    let col = dice(8) as u8;
                    s.tap(col, 0);
                    want[usize::from(col)] ^= true;
                }
                3 if !s.open.is_empty() => _ = s.serve(),
                4 => _ = s.tell(),
                _ => _ = s.wait(dice(90).into()),
            }
            let shows: Vec<_> = (0..8).map(|c| s.lit(c, 0)).collect();
            assert_eq!(shows, want);
        }
        s.settle();
        let has: Vec<_> = (0..8).map(|c| s.notes.iter().filter(|n| n[2] == f64::from(c) / 4.).count()).collect();
        assert_eq!(has, want.map(usize::from));
    }
}
