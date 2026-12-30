//! Is a Push 2 there, its screen, and how much it may show. On USB power alone it can fall off USB: it goes off and comes
//! back, again and again if we go on as before. So each further drop takes something away, see [`Stage`].

use crate::power::{Power, Stage};
use std::io;
use std::path::PathBuf;
use std::time::Duration;

/// Back after so short a time: it fell off USB, nobody pulled it out.
const DROP: Duration = Duration::from_secs(5);
/// Two drops in this time are too many.
const NEAR: Duration = Duration::from_secs(30);
/// A lower stage held if it ran so long without one. It stays, and one drop alone counts no more.
const HELD: Duration = Duration::from_secs(600);
/// Hands off for so long, and then one try.
const PAUSES: [Duration; 3] = [Duration::from_secs(60), Duration::from_secs(300), Duration::from_secs(900)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    None,
    Plugged,
    Unplugged,
}

/// `S`: its screen.
pub struct Plug<S> {
    /// Its file in /dev, another one after each plug. This one is ours.
    there: Option<(PathBuf, S)>,
    /// What USB showed at the last look, ours or not.
    seen: Option<PathBuf>,
    /// Since when USB shows none.
    gone: Option<Duration>,
    stage: Stage,
    dropped: Option<Duration>,
    drops: u32,
    /// Hands off until then, and which pause is next.
    until: Duration,
    pauses: usize,
    /// It said where its power comes from, since it is there.
    answered: bool,
    /// The log knows that it is there.
    here: bool,
    /// The last error, so that the log gets it once.
    said: String,
    #[cfg(test)]
    lines: Vec<String>,
}

impl<S> Default for Plug<S> {
    fn default() -> Self {
        Self {
            there: None,
            seen: None,
            gone: None,
            stage: Stage::All,
            dropped: None,
            drops: 0,
            until: Duration::ZERO,
            pauses: 0,
            answered: false,
            here: false,
            said: String::new(),
            #[cfg(test)]
            lines: vec![],
        }
    }
}

impl<S> Plug<S> {
    /// `device`: what USB shows now. `midi`: its port is there. `claim` takes the screen.
    pub fn look(&mut self, device: Option<PathBuf>, midi: bool, now: Duration, claim: impl FnOnce() -> io::Result<S>) -> Change {
        self.watch(device.as_ref(), now);
        if let Some((at, _)) = &self.there {
            if device.as_ref() == Some(at) {
                return Change::None;
            }
            (self.there, self.answered) = (None, false);
            return Change::Unplugged;
        }
        let Some(device) = device.filter(|_| midi) else {
            return Change::None;
        };
        if self.stage == Stage::Off {
            if now < self.until {
                return Change::None;
            }
            self.dropped = Some(now); // so that the next one counts
            self.go(Stage::Bare);
        }
        match claim() {
            Ok(screen) => {
                self.there = Some((device, screen));
                if !std::mem::replace(&mut self.here, true) {
                    self.log("Push 2: here".into());
                }
                Change::Plugged
            }
            Err(e) => {
                let e = e.to_string();
                if e != self.said {
                    self.log(format!("screen of the Push 2: {e}"));
                    self.said = e;
                }
                Change::None
            }
        }
    }

    /// Counts the drops, also of one that is not ours now.
    fn watch(&mut self, device: Option<&PathBuf>, now: Duration) {
        if self.seen.as_ref() != device {
            if self.seen.is_some() {
                self.gone = Some(now);
            }
            self.seen = device.cloned();
        }
        let Some(at) = self.gone else {
            return;
        };
        let hand = now > at + DROP;
        if device.is_some() {
            self.gone = None;
            if !hand {
                self.drop(now);
            } else if self.stage == Stage::Off {
                self.until = now; // its supply can be in
            }
        } else if hand && std::mem::take(&mut self.here) {
            self.said.clear();
            self.log("Push 2: gone".into());
        }
    }

    fn drop(&mut self, now: Duration) {
        self.drops += 1;
        if self.stage == Stage::Off {
            return; // not our doing
        }
        let near = if self.stage == Stage::All { NEAR } else { HELD };
        if self.dropped.replace(now).is_none_or(|last| now > last + near) {
            self.pauses = 0;
            return;
        }
        let next = match self.stage {
            Stage::All => Stage::Low,
            Stage::Low => Stage::Dark,
            Stage::Dark => Stage::Bare,
            Stage::Bare | Stage::Off => {
                self.until = now + PAUSES[self.pauses];
                self.pauses = (self.pauses + 1).min(PAUSES.len() - 1);
                Stage::Off
            }
        };
        self.go(next);
    }

    fn go(&mut self, stage: Stage) {
        if self.stage == stage {
            return;
        }
        let what = match stage {
            Stage::All => "normal light".into(),
            Stage::Low => "low light".into(),
            Stage::Dark => "lights off".into(),
            Stage::Bare if self.stage == Stage::Off => "one try, without lights and picture".into(),
            Stage::Bare => "no picture".into(),
            Stage::Off => {
                format!("hands off for {} min", (self.until.saturating_sub(self.dropped.unwrap_or_default())).as_secs() / 60)
            }
        };
        self.stage = stage;
        self.log(format!("Push 2: {what} (drop {})", self.drops));
    }

    fn log(&mut self, line: String) {
        crate::log(format_args!("{line}"));
        #[cfg(test)]
        self.lines.push(line);
    }

    /// Ours, also when it may show nothing.
    pub fn screen(&self) -> Option<&S> {
        self.there.as_ref().map(|t| &t.1)
    }

    /// Where a picture may go now.
    pub fn picture(&self) -> Option<&S> {
        self.screen().filter(|_| self.answered && self.stage <= Stage::Dark)
    }

    /// Before that it can have its own brightness, much more than USB gives: no light and no picture.
    pub fn answered(&self) -> bool {
        self.answered
    }

    pub fn stage(&self) -> Stage {
        self.stage
    }

    /// It said where its power comes from.
    pub fn power(&mut self, p: Power) {
        self.answered = self.there.is_some();
        if p == Power::Own {
            self.afresh();
        }
    }

    /// The reason for a lower stage can be gone.
    pub fn afresh(&mut self) {
        (self.dropped, self.pauses) = (None, 0);
        self.go(Stage::All);
    }
}

#[cfg(test)]
mod tests {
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
        assert_eq!(dropped(&[110, 150]).stage(), Stage::All); // long after
        assert_eq!(dropped(&[110, 150, 170]).stage(), Stage::Low);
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
        for (times, stage) in
            [(&[110, 120][..], Stage::Low), (&[110, 120, 130], Stage::Dark), (&[110, 120, 130, 140], Stage::Bare)]
        {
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
}
