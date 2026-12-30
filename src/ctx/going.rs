//! Something was loaded that can be an instrument, but nobody knew. Live has one instrument in a chain: if this is one, the
//! old one went away for it. Only the list of the devices shows that, and it can come after the answer.

use super::Ctx;
use crate::model::OnTrack;
use push_draw::text;
use std::time::Duration;

/// As Live counts.
const INSTRUMENT: u8 = 1;
/// Later than this it is about something else.
const SOON: Duration = Duration::from_secs(30);
/// Of the name, so that the rest of the line can be read.
const LETTERS: usize = 24;

/// An instrument that can go away.
#[derive(Clone, Debug, PartialEq)]
pub struct Going {
    pub id: u64,
    pub name: String,
    /// The own track, and Live's number of the chain in it. None: it is on the track itself.
    pub track: u64,
    pub chain: Option<u64>,
}

pub(super) struct Watch {
    old: Going,
    /// Live's number of what was loaded. None: a plugin that comes later.
    new: Option<u64>,
    until: Duration,
    times: u32,
}

impl Ctx {
    /// `new` was loaded beside it.
    pub fn watch(&mut self, old: Option<Going>, new: Option<u64>) {
        let (until, times) = (self.now + SOON, self.times);
        self.watch = old.filter(|o| Some(o.id) != new).map(|old| Watch { old, new, until, times });
    }

    /// Of a chain only the own device tells us, also when its page is closed.
    pub(crate) fn needs_device(&self) -> bool {
        self.watch.as_ref().is_some_and(|w| w.old.chain.is_some())
    }

    pub(super) fn look_for_gone(&mut self) {
        let Some(w) = &self.watch else {
            return;
        };
        if self.now > w.until || w.times != self.times || self.track_id() != Some(w.old.track) {
            self.watch = None;
            return;
        }
        let there: &[OnTrack] = match w.old.chain {
            None => self.track().map_or(&[], |t| &t.devices),
            Some(chain) => {
                let device = self.set.device.get().filter(|d| d.parent.is_some_and(|p| p.1 == chain));
                device.map_or(&[], |d| &d.siblings)
            }
        };
        if there.iter().any(|d| Some(d.id) == w.new && d.kind != INSTRUMENT) {
            self.watch = None; // an effect
            return;
        }
        // another one is there. Without that it was only deleted
        if there.iter().any(|d| d.kind == INSTRUMENT) && there.iter().all(|d| d.id != w.old.id) {
            let line = format!("REPLACED {}: UNDO BRINGS IT BACK", text::truncate(&w.old.name, LETTERS));
            self.watch = None;
            self.say(&line);
        }
    }
}
