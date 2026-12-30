//! Delete and a knob: the automation goes, else the value is the start value again.

use super::own::track_ref;
use super::{Ask, Ctx, What};
use crate::keys::Button;
use crate::model::Param;
use serde_json::json;

impl Ctx {
    /// Automation of the own clip goes first. While Automate is held too, only the automation goes, never the value.
    pub fn wipe(&mut self, what: What) {
        let Some(p) = self.param(what) else {
            return;
        };
        let clip = self.clip_id();
        let plays = clip.is_some() && clip == self.track().and_then(|t| t.clip); // only then `auto` is about this clip
        let seen = plays && p.auto > 0 && self.set.clip.get().is_some_and(|c| c.automation);
        if self.held.with(Button::Automate) || seen {
            self.clear_automation(what, clip);
        } else {
            self.reset(what, &p);
        }
    }

    fn clear_automation(&mut self, what: What, clip: Option<u64>) {
        let Some(clip) = clip else {
            return self.say("NO CLIP");
        };
        let Some(id) = self.number(what) else {
            return self.say("PICK ITS TRACK FIRST");
        };
        self.say(&format!("AUTOMATION DELETED: {}", self.label(what)));
        self.ask("clip", "clear_automation", json!({"clip_id": clip, "param_id": id}));
    }

    /// Live's number of the parameter. The mixer has them only for the own track.
    fn number(&self, what: What) -> Option<u64> {
        let own = |id: u64| self.track().filter(|t| t.id == id);
        let master = self.set.tracks.master.as_ref().map_or(0, |m| m.id);
        let id = match what {
            What::Tempo => None,
            What::Param(id) => Some(id),
            What::Master => own(master)?.volume.as_ref().map(|p| p.id),
            What::Volume(t) => own(t)?.volume.as_ref().map(|p| p.id),
            What::Pan(t) => own(t)?.pan.as_ref().map(|p| p.id),
            What::Send(t, i) => own(t)?.sends.iter().find(|s| s.index == i).map(|p| p.id),
        };
        id.filter(|id| *id != 0)
    }

    fn reset(&mut self, what: What, p: &Param) {
        let mixer = |track: String, what: String| ("track", "reset", json!({"track": track, "what": what}));
        let (ns, cmd, more) = match what {
            What::Tempo => return self.say("THE TEMPO HAS NO START VALUE"),
            What::Param(_) if p.default.is_none() => return self.say("A LIST HAS NO START VALUE"),
            What::Param(id) => ("device", "reset_param", json!({"param_id": id})),
            What::Master => mixer("master".into(), "volume".into()),
            What::Volume(t) => mixer(track_ref(t), "volume".into()),
            What::Pan(t) => mixer(track_ref(t), "pan".into()),
            What::Send(t, i) => mixer(track_ref(t), format!("send:{i}")),
        };
        self.turns.retain(|w| w != what); // what the hand did before counts no more
        self.ask_as(Ask::Reset(what), ns, cmd, more);
    }
}
