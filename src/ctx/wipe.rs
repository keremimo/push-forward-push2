//! Delete and a knob: the automation goes, else the value is the start value again.

use super::clips::Edit;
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
        let auto = self.numbered(what).map_or(0, |p| p.auto);
        let seen = plays && auto > 0 && self.set.clip.get().is_some_and(|c| c.automation);
        if self.held.with(Button::Automate) || seen {
            self.clear_one(what, clip, seen);
        } else {
            self.reset(what, &p);
        }
    }

    fn clear_one(&mut self, what: What, clip: Option<u64>, seen: bool) {
        let Some(clip) = clip else {
            return self.say("NO CLIP");
        };
        if !matches!(what, What::Param(_) | What::Master | What::Volume(_) | What::Pan(_) | What::Send(..)) {
            return self.say("THIS HAS NO AUTOMATION");
        }
        let Some(id) = self.numbered(what).map(|p| p.id) else {
            return self.say("PICK ITS TRACK FIRST");
        };
        self.edit(Edit::ClearOne(what, seen), "clip", "clear_automation", json!({"clip_id": clip, "param_id": id}));
    }

    /// As Live tells it with its number and its automation: of the mixer only for the own track.
    fn numbered(&self, what: What) -> Option<&Param> {
        let own = |id: u64| self.track().filter(|t| t.id == id);
        let master = self.set.tracks.master.as_ref().map_or(0, |m| m.id);
        let p = match what {
            What::Param(id) => self.set.device.get()?.params.iter().find(|p| p.id == id),
            What::Master => own(master)?.volume.as_ref(),
            What::Volume(t) => own(t)?.volume.as_ref(),
            What::Pan(t) => own(t)?.pan.as_ref(),
            What::Send(t, i) => own(t)?.sends.iter().find(|s| s.index == i),
            _ => None,
        };
        p.filter(|p| p.id != 0)
    }

    fn reset(&mut self, what: What, p: &Param) {
        let mixer = |track: String, what: String| ("track", "reset", json!({"track": track, "what": what}));
        let (ns, cmd, more) = match what {
            What::Param(_) if p.default.is_none() => return self.say("A LIST HAS NO START VALUE"),
            What::Param(id) => ("device", "reset_param", json!({"param_id": id})),
            What::Master => mixer("master".into(), "volume".into()),
            What::Volume(t) => mixer(track_ref(t), "volume".into()),
            What::Pan(t) => mixer(track_ref(t), "pan".into()),
            What::Send(t, i) => mixer(track_ref(t), format!("send:{i}")),
            _ => return self.say("THIS HAS NO START VALUE"),
        };
        self.turns.retain(|w| w != what); // what the hand did before counts no more
        self.ask_as(Ask::Reset(what), ns, cmd, more);
    }
}
