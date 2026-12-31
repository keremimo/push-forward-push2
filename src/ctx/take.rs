//! The own track plays what the pads of the Push 2 send, and no other one.

use super::clips::Edit;
use super::{Ask, Ctx, PADS, TAKE, Take, track_ref};
use crate::model::Play;
use push_app::script::Refused;
use serde_json::{Value, json};

impl Ctx {
    pub(super) fn taken(&mut self, track: u64, no: Option<Refused>) {
        if self.take.want != Some(track) {
            return;
        }
        self.take.has = no.is_none();
        let code = no.as_ref().map(|n| n.code.clone()).unwrap_or_default();
        if let Some(no) = no.filter(|_| self.take.no != code) {
            self.say_no(&no);
        }
        self.take.no = code;
    }

    /// Said when it changes: Live answers again and again.
    pub(super) fn sounds_along(&mut self, track: u64, also: &Value) {
        if self.take.want != Some(track) || self.take.also == *also {
            return;
        }
        self.take.also = also.clone();
        let name = |v: &Value| {
            let at = v.as_u64()? as usize;
            Some(self.set.tracks.tracks.get(at).map_or_else(|| format!("TRACK {}", at + 1), |t| t.name.clone()))
        };
        let names: Vec<_> = also.as_array().into_iter().flatten().filter_map(name).collect();
        if !names.is_empty() {
            self.say(&format!("ALSO PLAYS: {}", names.join(", ")));
        }
    }

    /// The own track has a clip that records, or that is about to.
    pub(super) fn records(&self) -> bool {
        let (w, own, t) = (&self.set.window, self.track_id(), self.track());
        let column = w.tracks.iter().position(|t| Some(t.id) == own);
        let in_slot = |c: usize| w.grid.iter().filter_map(|row| row.get(c)?.clip()).any(|c| c.play == Play::Recording);
        let starts = || self.asked.iter().any(|a| a.1 == Ask::Edit(Edit::Record)) || t.is_some_and(|t| t.fired_slot.is_some());
        self.set.clip.get().is_some_and(|c| c.recording)
            || column.is_some_and(in_slot)
            || (self.slot_picked() && self.clips.before.is_some() && starts())
    }

    /// The pads play this track, or none. Again and again, Live forgets it. A track that records is not given back: Live
    /// would end that. `on`: a Push 2 is there.
    pub(super) fn send_take(&mut self, want: Option<u64>, on: bool) {
        let own = self.take.want.is_some() && self.take.want == self.track_id();
        if own {
            self.take.records = self.take.has && self.records();
        }
        let want = want.or(self.take.want.filter(|_| on && own && self.take.records));
        if want != self.take.want {
            if let Some(left) = self.take.want.filter(|_| on && self.take.records) {
                let name = self.find_track(left).map_or(String::new(), |t| format!(" ON {}", t.name));
                self.say(&format!("NO MORE NOTES INTO THE CLIP{name}"));
            }
            if want.is_none() {
                self.ask("play", "give", json!({}));
            }
            self.take = Take { want, ..Take::default() };
        } else if self.now < self.take.asked + TAKE {
            return;
        }
        if let Some(track) = want {
            self.take.asked = self.now;
            self.asked.retain(|a| !matches!(a.1, Ask::Take(_)));
            let mut more = json!({"track": track_ref(track), "input": PADS});
            if self.kept.text("apart") == "off" {
                more["apart"] = false.into(); // the track of the Push 3 may hear our pads too
            }
            self.ask_as(Ask::Take(track), "play", "take", more);
        }
    }
}
