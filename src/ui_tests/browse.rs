//! The browser: going through the folders.

use super::shelf::{Shelf, Shop, file, folder};
use super::*;

const REST: u64 = 150;

#[test]
fn it_opens_with_the_roots_and_what_is_in_the_first_one() {
    let mut s = Shelf::new();
    s.run(300);
    assert_eq!(s.picked(), "[Sounds] > Bass");
    assert_eq!(s.opened, [("/".to_string(), 0), ("Sounds".to_string(), 0)]);
    let p = s.page();
    assert_eq!((p.lists[0].name.as_str(), p.lists[1].name.as_str()), ("BROWSE", "Sounds"));
    assert_eq!((p.lists[0].count.as_str(), p.lists[1].count.as_str()), ("1/8", "1/3"));
    assert_eq!(p.lists[1].lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["Bass", "Pads", "Void"]);
    assert!(p.lists[0].lines[0].folder);
}

#[test]
fn arrows_go_through_lists_in_and_out() {
    let mut s = Shelf::new();
    s.run(300);
    s.arrow(Dir::Right);
    s.run(300);
    assert_eq!(s.picked(), "Sounds > [Bass] > Deep");
    s.arrow(Dir::Right);
    s.arrow(Dir::Down);
    s.run(300);
    assert_eq!(s.picked(), "Sounds > Bass > [Warm]"); // without .adg
    s.arrow(Dir::Right); // nothing in it
    assert_eq!(s.picked(), "Sounds > Bass > [Warm]");
    s.arrow(Dir::Left);
    assert_eq!(s.picked(), "Sounds > [Bass] > Warm"); // it stays there
    s.arrow(Dir::Down);
    assert_eq!(s.picked(), "Sounds > [Pads]"); // that was in the other one
    s.run(300);
    assert_eq!(s.picked(), "Sounds > [Pads] > Air");
    s.arrow(Dir::Left);
    s.arrow(Dir::Left);
    s.arrow(Dir::Up);
    assert_eq!(s.picked(), "[Sounds] > Pads > Air");
}

#[test]
fn right_does_not_wait_for_the_rest() {
    let mut s = Shelf::new();
    s.run(25);
    s.serve();
    s.arrow(Dir::Right);
    assert_eq!(s.opened.last().unwrap().0, "Sounds");
    s.run(50);
    assert_eq!(s.picked(), "Sounds > [Bass]");
}

#[test]
fn each_list_has_two_knobs_one_for_lines_and_one_for_ten() {
    let mut s = Shelf::new();
    s.run(300);
    s.press(Input::Turn(Enc::N(0), 3)); // not yet a line
    assert_eq!(s.picked(), "[Sounds] > Bass");
    s.press(Input::Turn(Enc::N(0), 1));
    assert_eq!(s.picked(), "[Drums]");
    s.turn(1, 1);
    assert_eq!(s.picked(), "[Packs]"); // the end
    s.turn(0, -1);
    s.run(300);
    assert_eq!(s.picked(), "[Samples] > s0.wav");
    s.turn(3, 2);
    s.turn(2, 1);
    assert_eq!(s.picked(), "Samples > [s21.wav]");
    assert_eq!(s.page().lists[1].lines.len(), 7);
    assert_eq!(s.page().lists[1].picked, Some(3)); // stays in the middle
    s.turn(6, 1); // no list there
    assert_eq!(s.picked(), "Samples > [s21.wav]");
}

#[test]
fn a_folder_is_asked_for_only_when_the_hand_rests() {
    let mut s = Shelf::new();
    s.run(300);
    s.opened.clear();
    for _ in 0..4 {
        s.turn(0, 1);
        s.run(REST - 50);
    }
    assert_eq!(s.opened, []);
    s.run(100);
    assert_eq!(s.opened, [("MIDI Effects".to_string(), 0)]);
}

#[test]
fn a_slow_live_does_not_stop_the_hand_and_late_answers_are_thrown_away() {
    let mut s = Shelf::new();
    s.run(300);
    (s.slow, s.opened) = (true, vec![]);
    s.turn(0, 1); // Drums
    s.run(300);
    s.turn(0, 1); // Instruments
    s.run(300);
    assert_eq!(s.opened, [("Drums".to_string(), 0)]); // one open question for each list
    assert_eq!(s.picked(), "[Instruments] > -");
    assert_eq!(s.page().lists[1].note, Some("..."));
    s.slow = false;
    s.serve(); // Drums, late
    assert_eq!(s.picked(), "[Instruments] > -");
    s.run(100);
    assert_eq!(s.picked(), "[Instruments] > Analog");
}

#[test]
fn long_folders_come_a_hundred_at_a_time_and_ahead_of_the_hand() {
    let mut s = Shelf::new();
    s.walk(&["Samples", "s0.wav"]);
    s.opened.clear();
    s.turn(3, 7);
    s.run(100);
    assert_eq!(s.opened, []);
    s.turn(2, 6); // 76
    s.run(100);
    assert_eq!(s.opened, [("Samples".to_string(), 100)]);
    for _ in 0..10 {
        s.turn(3, 1);
    }
    s.turn(3, 9); // 266, far away: that part first
    assert_eq!(s.page().lists[1].lines[3].text, "...");
    s.run(100);
    assert_eq!(s.opened[1], ("Samples".to_string(), 200));
    assert_eq!(s.picked(), "Samples > [s266.wav]");
    s.turn(3, 20);
    s.run(100);
    assert_eq!((s.picked().as_str(), s.page().lists[1].count.as_str()), ("Samples > [s349.wav]", "350/350"));
    // and back: what came once stays
    let n = s.opened.len();
    s.turn(3, -20);
    s.run(100);
    assert_eq!((s.picked().as_str(), s.opened.len()), ("Samples > [s149.wav]", n));
}

#[test]
fn an_empty_folder_says_so() {
    let mut s = Shelf::new();
    s.walk(&["Sounds", "Void"]);
    assert_eq!(s.page().lists[2].note, Some("EMPTY"));
    s.arrow(Dir::Right);
    s.arrow(Dir::Down);
    s.arrow(Dir::Right);
    s.turn(4, 1);
    s.run(300);
    assert_eq!(s.picked(), "Sounds > Void > [-]");
    s.arrow(Dir::Left);
    assert_eq!(s.picked(), "Sounds > [Void] > -");
}

#[test]
fn deep_folders_move_the_lists_to_the_left() {
    let mut s = Shelf::new();
    s.walk(&["Packs", "A", "B"]);
    assert_eq!(s.picked(), "Packs > A > [B] > C");
    s.arrow(Dir::Right);
    s.run(300);
    assert_eq!(s.picked(), "A > B > [C] > D");
    // above each list: back to it
    s.press(Button::Upper(1));
    assert_eq!(s.picked(), "Packs > [A] > B > C");
    s.press(Button::Upper(0));
    assert_eq!(s.picked(), "[Packs] > A > B > C");
    s.press(Button::Upper(6));
    assert_eq!(s.picked(), "A > B > [C] > D");
    s.press(Button::Upper(0));
    s.press(Button::Upper(0));
    s.run(300);
    s.turn(0, -1);
    s.press(Button::Upper(7)); // no list there
    assert_eq!(s.picked(), "[Samples]");
}

/// The knob under the hand must not get another list.
#[test]
fn lists_do_not_move_while_a_hand_is_on_a_knob() {
    let mut s = Shelf::new();
    s.shop.roots[7] =
        folder("Packs", vec![folder("A", vec![folder("B", vec![folder("C", vec![]), folder("D", vec![file("E")])])])]);
    s.walk(&["Packs", "A", "B"]);
    s.press(Input::Touch(Enc::N(6), true));
    s.turn(6, 1);
    s.run(1000);
    assert_eq!(s.picked(), "Packs > A > B > [D]");
    s.turn(6, -1);
    assert_eq!(s.picked(), "Packs > A > B > [C]");
    s.press(Input::Touch(Enc::N(6), false));
    s.run(700);
    assert_eq!(s.picked(), "A > B > [C] > -");
}

#[test]
fn a_list_can_go_while_a_finger_is_on_a_knob() {
    let mut s = Shelf::new();
    s.walk(&["Packs", "A", "B", "C", "D"]);
    s.press(Input::Touch(Enc::N(4), true));
    s.shop.roots.pop();
    s.shop.forget();
    s.turn(5, 1); // nothing: there is only one line
    s.press(Button::Upper(6)); // E is a preset
    s.b.live(LiveMsg::Lost);
    s.open.clear();
    s.b.live(LiveMsg::Up("0.7.0".into()));
    s.run(300);
    assert!(s.picked().starts_with("[Samples]"), "{}", s.picked());
}

/// The script knows only so many folders.
#[test]
fn what_live_forgot_is_found_again_by_name() {
    let mut s = Shelf::new();
    s.walk(&["Instruments", "Operator"]);
    let before = s.b.view.clone();
    s.shop.forget();
    s.shop.roots.insert(0, folder("New", vec![])); // and all stand at another place
    s.opened.clear();
    s.arrow(Dir::Right);
    s.arrow(Dir::Left);
    s.arrow(Dir::Up);
    s.arrow(Dir::Down);
    s.run(600);
    assert_eq!(s.picked(), "Instruments > [Operator] > Bell");
    assert_eq!(s.b.view.as_ref().unwrap().said, None);
    assert_eq!(
        s.page().lists[1],
        match &before.unwrap().body {
            Body::Browse(v) => v.lists[1].clone(),
            _ => panic!(),
        }
    );
    assert_eq!(s.page().lists[0].count, "4/9");
    // it is not there any more
    s.shop.forget();
    s.shop.roots.retain(|r| r.name != "Instruments");
    s.arrow(Dir::Up);
    s.arrow(Dir::Down);
    s.run(600);
    assert!(s.picked().starts_with("[Audio Effects] > "), "{}", s.picked());
}

#[test]
fn another_live_has_other_numbers() {
    let mut s = Shelf::new();
    s.walk(&["Instruments", "Operator"]);
    s.b.live(LiveMsg::Lost);
    (s.shop, s.open) = (Shop::new(), vec![]);
    s.b.live(LiveMsg::Up("0.7.0".into()));
    s.opened.clear();
    s.run(400);
    assert_eq!(s.picked(), "Instruments > [Operator] > Bell");
    assert_eq!(s.opened.iter().map(|o| o.0.as_str()).collect::<Vec<_>>(), ["/", "Instruments", "Operator"]);
}

#[test]
fn a_folder_that_live_cannot_open_is_said_once() {
    let mut s = Shelf::new();
    s.run(300);
    s.slow = true;
    s.turn(0, 1);
    s.run(200);
    let id = s.open.pop().unwrap().0;
    s.answer(id, Err("failed"));
    assert_eq!(s.b.view.as_ref().unwrap().said.as_deref(), Some("LIVE SAYS NO: FAILED"));
    s.opened.clear();
    s.run(500);
    assert_eq!(s.opened, []);
}

#[test]
fn each_way_keeps_its_place() {
    let mut s = Shelf::new();
    s.walk(&["Instruments", "Operator"]);
    s.press(Button::AddDevice);
    s.run(300);
    assert_eq!(s.picked(), "[Sounds] > Bass");
    s.press(Button::Browse);
    s.run(50);
    assert_eq!(s.picked(), "Instruments > [Operator] > Bell");
}

#[test]
fn it_closes_with_its_own_button_and_with_the_one_below() {
    for close in [Button::Browse, Button::Lower(3)] {
        let mut s = Shelf::new();
        s.run(100);
        s.press(close);
        assert!(matches!(s.b.view.as_ref().unwrap().body, Body::Mix(_)));
        s.press(Button::Browse);
        assert!(s.is_open());
    }
    // from one way to the other: back to the page before both
    let mut s = Shelf::new();
    s.press(Button::AddDevice);
    s.press(Button::Lower(3));
    assert!(!s.is_open());
}

#[test]
fn lights_only_where_something_happens() {
    let mut s = Shelf::new();
    s.run(300);
    let lit = |s: &Shelf, b: Button| s.b.button(b.cc()) > 0;
    let arrows = |s: &Shelf| [Dir::Left, Dir::Right, Dir::Up, Dir::Down].map(|d| lit(s, Button::Arrow(d)));
    assert_eq!(arrows(&s), [false, true, false, true]);
    assert_eq!([0, 1, 2, 3, 4].map(|n| lit(&s, Button::Upper(n))), [false, false, true, true, false]);
    assert_eq!([0, 3, 6, 7].map(|n| lit(&s, Button::Lower(n))), [true, true, false, false]); // a folder: no load
    s.walk(&["Sounds", "Bass", "Wobble"]);
    assert_eq!(arrows(&s), [true, false, true, false]);
    assert_eq!([0, 3, 6, 7].map(|n| lit(&s, Button::Lower(n))), [true; 4]);
}
