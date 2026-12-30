//! The own track plays what the pads of the Push 2 send, and no other one.

use super::{Ask, Ctx, PADS, TAKE, Take, track_ref};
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

    /// The pads play this track, or none. Again and again, Live forgets it.
    pub(super) fn send_take(&mut self, want: Option<u64>) {
        if want != self.take.want {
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
