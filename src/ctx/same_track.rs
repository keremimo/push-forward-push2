//! Keep apart is off: both Pushes are on the same track. The one that went to another track last takes the other along.

use super::{Ctx, track_ref};
use crate::model::Play;
use serde_json::json;
use std::time::Duration;

/// Live says that it selected our track so much later at most. It tells of its tracks each half a second.
const SAYS: Duration = Duration::from_millis(1500);

#[derive(Default)]
pub(super) struct Both {
    /// The track of the Push 3 that we know of. None: we are kept apart, or it is the start.
    theirs: Option<u64>,
    ours: Option<u64>,
    /// Live shall select this one. Until it did, or until then, another one is old news.
    told: Option<(u64, Duration)>,
}

impl Ctx {
    pub(super) fn keep_together(&mut self) {
        if self.kept.text("apart") != "off" {
            self.own.both = Both::default();
            return;
        }
        let Some(theirs) = self.set.tracks.selected.filter(|id| self.find_track(*id).is_some()) else {
            return;
        };
        let (ours, now, b) = (self.track_id(), self.now, &mut self.own.both);
        if b.told.is_some_and(|t| t.0 == theirs) {
            (b.told, b.theirs) = (None, Some(theirs));
        }
        b.told = b.told.filter(|t| now < t.1);
        if b.told.is_none() && b.theirs != Some(theirs) {
            b.theirs = Some(theirs);
            self.go_to_theirs(theirs);
            self.own.both.ours = self.track_id();
        } else if b.ours != ours {
            b.ours = ours;
            if let Some(id) = ours.filter(|id| *id != theirs || b.told.is_some()) {
                self.take_along(id, theirs);
            }
        }
    }

    /// One that records stays: its clip would get no more notes.
    fn go_to_theirs(&mut self, id: u64) {
        if self.track_id() == Some(id) {
            return;
        }
        if self.records() {
            return self.say("YOUR TRACK RECORDS: IT STAYS");
        }
        if self.follows() {
            self.keep_track(id); // its device goes on to follow
        } else {
            self.pick_track(id);
        }
        self.show_own_track();
    }

    /// Live would end a recording of the Push 3 on its track.
    fn take_along(&mut self, id: u64, theirs: u64) {
        let w = &self.set.window;
        let column = w.tracks.iter().position(|t| t.id == theirs);
        let recording = |c: usize| w.grid.iter().filter_map(|row| row.get(c)?.clip()).any(|c| c.play == Play::Recording);
        let armed = self.find_track(theirs).is_some_and(|t| t.arm); // then it goes on
        if column.is_some_and(recording) && !armed && self.take.want != Some(theirs) {
            return self.say("THE PUSH 3 RECORDS: IT STAYS");
        }
        self.own.both.told = Some((id, self.now + SAYS));
        self.ask("track", "select", json!({"track": track_ref(id)}));
    }
}
