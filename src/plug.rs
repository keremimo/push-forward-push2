//! Is a Push 2 there, and its screen.

use std::io;
use std::path::PathBuf;
use std::time::Duration;

/// Back after so short a time: it fell off USB, nobody pulled it out. Too many lights do that.
const DROP: Duration = Duration::from_millis(1500);
/// Two drops in this time: no lights for a while, else it goes on for ever.
const NEAR: Duration = Duration::from_secs(30);
const DARK: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    None,
    Plugged,
    Unplugged,
}

/// `S`: its screen.
pub struct Plug<S> {
    /// Its file in /dev, another one after each plug.
    there: Option<(PathBuf, S)>,
    gone: Option<Duration>,
    dropped: Option<Duration>,
    dark: Option<Duration>,
    /// The last error, so that the log gets it once.
    said: String,
}

impl<S> Default for Plug<S> {
    fn default() -> Self {
        Self { there: None, gone: None, dropped: None, dark: None, said: String::new() }
    }
}

impl<S> Plug<S> {
    /// `device`: what USB shows now. `midi`: its port is there. `claim` takes the screen.
    pub fn look(&mut self, device: Option<PathBuf>, midi: bool, now: Duration, claim: impl FnOnce() -> io::Result<S>) -> Change {
        if let Some((at, _)) = &self.there {
            if device.as_ref() == Some(at) {
                return Change::None;
            }
            self.there = None;
            self.gone = Some(now);
            return Change::Unplugged;
        }
        let Some(device) = device.filter(|_| midi) else {
            return Change::None;
        };
        match claim() {
            Ok(screen) => {
                self.there = Some((device, screen));
                self.said.clear();
                self.plugged(now);
                Change::Plugged
            }
            Err(e) => {
                let e = e.to_string();
                if e != self.said {
                    eprintln!("screen of the Push 2: {e}");
                    self.said = e;
                }
                Change::None
            }
        }
    }

    fn plugged(&mut self, now: Duration) {
        if self.gone.take().is_none_or(|at| now > at + DROP) {
            return;
        }
        if self.dropped.replace(now).is_some_and(|last| now <= last + NEAR) {
            self.dark = Some(now + DARK);
        }
    }

    pub fn screen(&self) -> Option<&S> {
        self.there.as_ref().map(|t| &t.1)
    }

    /// Its lights stay off: they took more than USB gives.
    pub fn dark(&self, now: Duration) -> bool {
        self.dark.is_some_and(|until| now < until)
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
    fn drop_at(p: &mut Plug<u8>, n: u8, now: u64) {
        assert_eq!(p.look(at(n), true, s(now), || Ok(1)), Change::Unplugged);
        assert_eq!(p.look(at(n), true, s(now + 1), || Ok(1)), Change::Plugged);
    }

    #[test]
    fn two_drops_in_half_a_minute_need_the_dark() {
        let mut p = Plug::default();
        p.look(at(1), true, s(100), || Ok(1));
        assert!(!p.dark(s(100)));
        drop_at(&mut p, 2, 110);
        assert!(!p.dark(s(111)));
        drop_at(&mut p, 3, 150); // long after
        assert!(!p.dark(s(151)));
        drop_at(&mut p, 4, 170);
        assert!(p.dark(s(171)) && p.dark(s(230)));
        assert!(!p.dark(s(231)));
        // and once more: light was too much again
        drop_at(&mut p, 5, 240);
        drop_at(&mut p, 6, 250);
        assert!(p.dark(s(251)));
    }

    #[test]
    fn pulled_out_by_hand_is_no_drop() {
        let mut p = Plug::default();
        for n in 0..5 {
            p.look(at(n), true, s(u64::from(n) * 5), || Ok(1));
            assert_eq!(p.look(None, false, s(u64::from(n) * 5 + 1), || Ok(1)), Change::Unplugged);
            assert_eq!(p.look(None, false, s(u64::from(n) * 5 + 2), || Ok(1)), Change::None);
        }
        assert!(!p.dark(s(25)));
    }
}
