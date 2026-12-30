//! The Master button: the master is the own track, and then the one from before again.

use super::Ctx;
use super::own::Pick;

impl Ctx {
    pub fn on_master(&self) -> bool {
        self.set.tracks.master.as_ref().is_some_and(|m| self.track_id() == Some(m.id))
    }

    pub fn toggle_master(&mut self) {
        if !self.on_master() {
            if let Some(master) = self.set.tracks.master.as_ref().map(|m| m.id) {
                self.own.before = Some((self.own.track, self.own.device));
                self.pick_track(master);
            }
            return;
        }
        match self.own.before.take() {
            Some((Pick::Id(track), device)) => {
                self.keep_track(track);
                self.aim(device);
            }
            Some(_) => self.follow(),
            // the Push 3 has it, or it was picked in another way
            None => {
                if let Some(first) = self.set.tracks.tracks.get(self.place.0).map(|t| t.id) {
                    self.pick_track(first);
                }
            }
        }
    }
}
