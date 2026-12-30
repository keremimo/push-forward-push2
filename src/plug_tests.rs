//! How a Push 2 falls off USB, with made-up time.

use super::*;
use std::cell::Cell;
use std::io::ErrorKind;

const fn s(n: u64) -> Duration {
    Duration::from_secs(n)
}

fn at(n: u8) -> Option<PathBuf> {
    Some(format!("/dev/bus/usb/001/{n:03}").into())
}

#[test]
fn it_is_there_when_usb_and_midi_are() {
    let mut p = Plug::default();
    assert_eq!(p.look(None, false, s(0), || Ok(1)), Change::None);
    assert_eq!(p.look(at(8), false, s(1), || Ok(1)), Change::None);
    assert_eq!(p.look(None, true, s(2), || Ok(1)), Change::None);
    assert!(p.screen().is_none());
    assert_eq!(p.look(at(8), true, s(3), || Ok(1)), Change::Plugged);
    assert_eq!(p.look(at(8), true, s(4), || Ok(2)), Change::None);
    assert_eq!(p.screen(), Some(&1));
    // the list of MIDI ports can be cut for a moment
    assert_eq!(p.look(at(8), false, s(5), || Ok(2)), Change::None);
    assert_eq!(p.look(None, false, s(6), || Ok(2)), Change::Unplugged);
    assert!(p.screen().is_none());
}

#[test]
fn another_number_is_a_new_plug() {
    let mut p = Plug::default();
    p.look(at(8), true, s(0), || Ok(1));
    assert_eq!(p.look(at(9), true, s(1), || Ok(2)), Change::Unplugged);
    assert!(p.screen().is_none());
    assert_eq!(p.look(at(9), true, s(2), || Ok(2)), Change::Plugged);
    assert_eq!(p.screen(), Some(&2));
}

/// The old screen is let go first, else nobody can take the new one.
#[test]
fn a_screen_that_cannot_be_taken_is_tried_again() {
    let mut p = Plug::<u8>::default();
    let tries = Cell::new(0);
    let no = || {
        tries.set(tries.get() + 1);
        Err(io::Error::from(ErrorKind::ResourceBusy))
    };
    assert_eq!(p.look(at(8), true, s(0), no), Change::None);
    assert_eq!(p.look(at(8), true, s(1), no), Change::None);
    assert_eq!(tries.get(), 2);
    assert_eq!(p.look(at(8), true, s(2), || Ok(1)), Change::Plugged);
}

/// It is gone and back at once: that is no hand.
fn drop_at(p: &mut Plug<u8>, n: u8, now: u64) -> Change {
    assert_eq!(p.look(at(n), true, s(now), || Ok(1)), Change::Unplugged);
    p.look(at(n), true, s(now + 1), || Ok(1))
}

/// There since 100 s, and it dropped at these times.
fn dropped(times: &[u64]) -> Plug<u8> {
    let mut p = Plug::default();
    p.look(at(1), true, s(100), || Ok(1));
    for (n, t) in (2..).zip(times) {
        drop_at(&mut p, n, *t);
    }
    p
}

#[test]
fn two_near_drops_are_too_much_light_and_each_further_one_takes_more_away() {
    assert_eq!(dropped(&[110]).stage(), Stage::All);
    assert_eq!(dropped(&[110, 711]).stage(), Stage::All); // long after
    assert_eq!(dropped(&[110, 711, 1300]).stage(), Stage::Low);
    assert_eq!(dropped(&[110, 120, 200]).stage(), Stage::Dark);
    assert_eq!(dropped(&[110, 120, 200, 700]).stage(), Stage::Bare);
    assert_eq!(dropped(&[110, 120, 200, 700, 1200]).stage(), Stage::Off);
}

/// USB, MIDI and the screen need their time.
#[test]
fn a_slow_return_is_a_drop_too() {
    let mut p = dropped(&[]);
    for (n, now) in [(2, 110), (3, 120)] {
        assert_eq!(p.look(None, false, s(now), || Ok(1)), Change::Unplugged);
        p.look(at(n), false, s(now + 2), || Ok(1));
        assert_eq!(p.look(at(n), true, s(now + 6), || Ok(1)), Change::Plugged);
    }
    assert_eq!(p.stage(), Stage::Low);
}

/// Its MIDI port never got ready between them.
#[test]
fn drops_count_before_all_of_it_is_there() {
    let mut p = dropped(&[]);
    assert_eq!(p.look(at(2), false, s(110), || Ok(1)), Change::Unplugged);
    for (n, now) in (3..7).zip(111..) {
        assert_eq!(p.look(at(n), false, s(now), || Ok(1)), Change::None);
    }
    assert_eq!(p.stage(), Stage::Off);
}

#[test]
fn a_stage_that_holds_stays() {
    for (times, stage) in [(&[110, 120][..], Stage::Low), (&[110, 120, 130], Stage::Dark), (&[110, 120, 130, 140], Stage::Bare)] {
        let mut p = dropped(times);
        for now in 150..10_000 {
            assert_eq!(p.look(at(times.len() as u8 + 1), true, s(now), || Ok(1)), Change::None);
        }
        assert_eq!(p.stage(), stage);
        // it held: one drop in hours is no loop, two are
        drop_at(&mut p, 50, 10_000);
        assert_eq!(p.stage(), stage);
        drop_at(&mut p, 51, 10_500);
        assert_ne!(p.stage(), stage);
    }
}

#[test]
fn hands_off_for_one_minute_then_five_then_fifteen() {
    let mut p = dropped(&[110, 120, 130, 140]);
    let mut now = 150;
    for (n, minutes) in (10..).step_by(2).zip([1, 5, 15, 15]) {
        assert_eq!(drop_at(&mut p, n, now), Change::None);
        assert_eq!(p.stage(), Stage::Off);
        let tries = Cell::new(0);
        for t in now + 1..now + minutes * 60 {
            p.look(at(n), true, s(t), || {
                tries.set(tries.get() + 1);
                Ok(1)
            });
        }
        assert_eq!((tries.get(), p.screen()), (0, None));
        now += minutes * 60;
        assert_eq!(p.look(at(n), true, s(now), || Ok(1)), Change::Plugged);
        assert_eq!(p.stage(), Stage::Bare);
        now += 3;
    }
    // one that held: from the start again
    for t in now..now + 700 {
        p.look(at(16), true, s(t), || Ok(1));
    }
    drop_at(&mut p, 17, now + 700);
    drop_at(&mut p, 18, now + 710);
    assert_eq!(p.look(at(18), true, s(now + 769), || Ok(1)), Change::None);
    assert_eq!(p.look(at(18), true, s(now + 770), || Ok(1)), Change::Plugged);
}

/// Uptime of a Push 3, on USB power only, with a program that went on as before each time. At the end every 1 to 3 s.
#[test]
fn the_real_drops_give_low_light_after_the_second_and_eight_tries() {
    let mut real = vec![
        7049, 7447, 7525, 7787, 7800, 7974, 7978, 8050, 8070, 8096, 8184, 8207, 8243, 8245, 8249, 8280, 8309, 8351, 8389, 8440,
        8442, 8471, 8529, 8554, 8589, 8646, 8705, 8744, 8802, 8836, 8871, 8938, 8978, 8998, 9032, 9039,
    ];
    real.extend((9041..9910).step_by(2));
    let mut p = Plug::default();
    let (mut n, mut tries) = (0_u16, vec![]);
    for t in 7000..9950 {
        n += u16::from(real.contains(&t));
        let device = Some(PathBuf::from(format!("/dev/bus/usb/001/{n:03}")));
        loop {
            match p.look(device.clone(), true, s(t), || Ok(1)) {
                Change::Unplugged => {}
                Change::Plugged => {
                    tries.push(t);
                    break;
                }
                Change::None => break,
            }
        }
        match t {
            7446 => assert_eq!(p.stage(), Stage::All),
            7447 => assert_eq!(p.stage(), Stage::Low),
            _ => {}
        }
    }
    // the start, four drops, and then only after 1, 5 and 15 minutes
    assert_eq!(tries, [7000, 7049, 7447, 7525, 7787, 7860, 8274, 9180]);
}

#[test]
fn setup_brings_the_picture_back() {
    let setup = Input::Press(Button::Setup);
    let mut p = dropped(&[110, 120, 130, 140]);
    p.power(Power::Usb);
    p.input(Input::Press(Button::Play), s(5000));
    p.input(Input::Release(Button::Setup), s(5000));
    assert_eq!(p.stage(), Stage::Bare);
    p.input(setup, s(5000));
    assert_eq!(p.stage(), Stage::Low);
    assert!(p.picture().is_some());
    // one drop is enough to go down from here
    drop_at(&mut p, 20, 5005);
    assert_eq!(p.stage(), Stage::Dark);
    // it changes nothing where there is a picture
    p.input(setup, s(5010));
    assert_eq!(p.stage(), Stage::Dark);
    let mut p = dropped(&[]);
    p.input(setup, s(5010));
    assert_eq!(p.stage(), Stage::All);
}

/// It falls off all the time, whatever we do.
#[test]
fn twenty_drops_are_only_a_few_tries() {
    let mut p = Plug::default();
    let tries = Cell::new(0);
    for t in 0..40 {
        let claim = || {
            tries.set(tries.get() + 1);
            Ok(1)
        };
        while p.look(at((t / 2) as u8), true, s(100 + t), claim) == Change::Unplugged {}
    }
    assert_eq!((tries.get(), p.stage()), (5, Stage::Off));
}

/// As on the Push: it falls off 2 s after we begin, and only then.
#[test]
fn an_hour_of_it_is_a_few_tries_and_a_few_lines() {
    let mut p = Plug::default();
    let (mut n, mut tries, mut falls) = (1, 0, None);
    for t in 100..3700 {
        if falls == Some(t) {
            (n, falls) = (n + 1, None);
        }
        loop {
            match p.look(at(n), true, s(t), || Ok(1)) {
                Change::Unplugged => {}
                Change::Plugged => {
                    (tries, falls) = (tries + 1, Some(t + 2));
                    break;
                }
                Change::None => break,
            }
        }
    }
    assert!(tries <= 10, "{tries}");
    assert!(p.lines.len() <= 16, "{:#?}", p.lines);
}

#[test]
fn its_own_power_ends_it_at_once() {
    for times in [&[110, 120][..], &[110, 120, 130], &[110, 120, 130, 140]] {
        let mut p = dropped(times);
        p.power(Power::Usb);
        assert_ne!(p.stage(), Stage::All);
        p.power(Power::Own);
        assert_eq!(p.stage(), Stage::All);
        drop_at(&mut p, 9, 145); // the cable of the supply shakes: the count starts again
        assert_eq!(p.stage(), Stage::All);
    }
}

#[test]
fn other_lights_in_setup_are_a_new_start() {
    let mut p = dropped(&[110, 120, 130]);
    p.afresh();
    assert_eq!(p.stage(), Stage::All);
    drop_at(&mut p, 8, 140);
    assert_eq!(p.stage(), Stage::All);
}

#[test]
fn a_hand_in_the_pause_is_a_try_at_once() {
    let mut p = dropped(&[110, 120, 130, 140, 150]);
    // a drop by itself is not
    p.look(None, false, s(160), || Ok(1));
    assert_eq!(p.look(at(8), true, s(163), || Ok(1)), Change::None);
    p.look(None, false, s(170), || Ok(1));
    assert_eq!(p.look(at(9), true, s(176), || Ok(1)), Change::Plugged);
    assert_eq!(p.stage(), Stage::Bare);
    p.power(Power::Own);
    assert_eq!(p.stage(), Stage::All);
}

/// It comes back with its own brightness. Its answer comes after our limits arrived.
#[test]
fn nothing_bright_before_the_answer() {
    let mut p = dropped(&[]);
    assert!(p.screen().is_some() && !p.answered() && p.picture().is_none());
    p.power(Power::Usb);
    assert!(p.answered() && p.picture().is_some());
    drop_at(&mut p, 2, 110);
    assert!(!p.answered() && p.picture().is_none());
    for (n, now, picture) in [(3, 120, true), (4, 130, true), (5, 140, false)] {
        drop_at(&mut p, n, now);
        p.power(Power::Usb);
        assert_eq!(p.picture().is_some(), picture, "{:?}", p.stage());
    }
}

#[test]
fn the_log_has_a_line_for_a_hand_and_for_a_stage_not_for_a_drop() {
    let mut p = dropped(&[110]);
    assert_eq!(p.lines, ["Push 2: here"]);
    drop_at(&mut p, 3, 120);
    assert_eq!(p.lines[1..], ["Push 2: low light (drop 2)"]);
    p.look(None, false, s(130), || Ok(1));
    p.look(None, false, s(135), || Ok(1));
    assert_eq!(p.lines.len(), 2);
    p.look(None, false, s(136), || Ok(1));
    p.look(None, false, s(137), || Ok(1));
    assert_eq!(p.lines[2..], ["Push 2: gone"]);
    p.look(at(4), true, s(138), || Ok(1));
    assert_eq!(p.lines[3..], ["Push 2: here"]);
}

#[test]
fn pulled_out_by_hand_is_no_drop() {
    let mut p = Plug::default();
    for n in 0..5 {
        p.look(at(n), true, s(u64::from(n) * 7), || Ok(1));
        assert_eq!(p.look(None, false, s(u64::from(n) * 7 + 1), || Ok(1)), Change::Unplugged);
        assert_eq!(p.look(None, false, s(u64::from(n) * 7 + 2), || Ok(1)), Change::None);
    }
    assert_eq!(p.stage(), Stage::All);
}
