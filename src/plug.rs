//! Is a Push 2 there, its screen, and how much it may show. On USB power alone it can fall off USB: it goes off and comes
//! back, again and again if we go on as before. So each further drop takes something away, see [`Stage`].

use crate::keys::{Button, Input};
use crate::power::{Power, Stage};
use std::io;
use std::path::PathBuf;
use std::time::Duration;

/// Back after so short a time: it fell off USB, nobody pulled it out.
const DROP: Duration = Duration::from_secs(5);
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
        if self.dropped.replace(now).is_none_or(|last| now > last + NEAR) {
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

    /// Setup without a picture: the user wants to see something. It is the way out without its supply.
    pub fn input(&mut self, i: Input, now: Duration) {
        if self.stage == Stage::Bare && i == Input::Press(Button::Setup) {
            self.dropped = Some(now); // so that the next one counts
            self.go(Stage::Low);
        }
    }

    /// The reason for a lower stage can be gone.
    pub fn afresh(&mut self) {
        (self.dropped, self.pauses) = (None, 0);
        self.go(Stage::All);
    }
}

#[cfg(test)]
#[path = "plug_tests.rs"]
mod tests;
