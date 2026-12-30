//! Is a Push 2 there, its screen, and how much it may show. On USB power alone it can fall off USB: it goes off and comes
//! back, again and again if we go on as before. So each further drop takes something away, see [`Stage`].

use crate::keys::{Button, Input};
use crate::power::{Power, Stage};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Back after so short a time: it fell off USB, nobody pulled it out.
const DROP: Duration = Duration::from_secs(5);
/// The same if it had been there for less than `SHORT`: who pulls it out then?
const SLOW_DROP: Duration = Duration::from_secs(20);
const SHORT: Duration = Duration::from_secs(10);
/// Two drops in this time are too many. On a real Push there were six minutes between the first two, and seconds later on.
/// A stage that ran so long without one held: it stays, and one drop alone counts no more.
const NEAR: Duration = Duration::from_secs(600);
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
    /// Since when, and the one that was there last.
    since: Duration,
    last: Option<PathBuf>,
    /// USB shows none. Back until then: a drop.
    gone: Option<Duration>,
    stage: Stage,
    dropped: Option<Duration>,
    drops: u32,
    /// Hands off until then, and which pause is next.
    until: Duration,
    pauses: usize,
    /// A hand has ended a pause. The next one does so only after a stage held.
    hand: bool,
    /// Its last answer, also from before the last plug.
    supply: Option<Power>,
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
            since: Duration::ZERO,
            last: None,
            gone: None,
            stage: Stage::All,
            dropped: None,
            drops: 0,
            until: Duration::ZERO,
            pauses: 0,
            hand: false,
            supply: None,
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
        let mut between = false;
        if self.seen.as_ref() != device {
            if self.seen.is_some() {
                let back = if now < self.since + SHORT { SLOW_DROP } else { DROP };
                self.gone = Some(now + back);
                self.last = self.seen.take();
            }
            if let Some(device) = device {
                between = self.last.as_ref().is_some_and(|last| there_between(last, device));
                (self.seen, self.since) = (Some(device.clone()), now);
            }
        }
        let Some(until) = self.gone else {
            return;
        };
        let hand = now > until && !between;
        if device.is_some() {
            self.gone = None;
            if !hand {
                self.drop(now);
            } else if self.stage == Stage::Off && !std::mem::replace(&mut self.hand, true) {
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
        if self.dropped.replace(now).is_none_or(|last| now > last + NEAR) {
            (self.pauses, self.hand) = (0, false);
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
        let own = stage != Stage::All && self.supply == Some(Power::Own);
        let look = if own { ". It has its own supply: look at the USB cable and its plugs" } else { "" };
        self.log(format!("Push 2: {what} (drop {}){look}", self.drops));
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

    /// It said where its power comes from. Its supply came in: a new start. If it was in before, it is not the reason.
    pub fn power(&mut self, p: Power) {
        self.answered = self.there.is_some();
        if self.supply.replace(p) == Some(Power::Usb) && p == Power::Own {
            self.afresh();
        }
    }

    /// Setup without a picture: the user wants to see something. It is the way out without its supply.
    pub fn input(&mut self, i: Input, now: Duration) {
        if self.stage == Stage::Bare && i == Input::Press(Button::Setup) {
            self.dropped = Some(now); // so that the next one counts
            self.go(Stage::Low);
        }
    }

    /// The reason for a lower stage can be gone.
    pub fn afresh(&mut self) {
        (self.dropped, self.pauses, self.hand) = (None, 0, false);
        self.go(Stage::All);
    }
}

/// The kernel counts what comes to a bus, from 1 to 127 and again: one or more came between these two.
fn there_between(last: &Path, now: &Path) -> bool {
    let number = |p: &Path| p.file_name()?.to_str()?.parse().ok();
    match (number(last), number(now)) {
        (Some(a @ 1..=127_u8), Some(b @ 1..=127_u8)) if last.parent() == now.parent() => (b + 127 - a) % 127 > 1,
        _ => false,
    }
}

#[cfg(test)]
#[path = "plug_tests.rs"]
mod tests;
