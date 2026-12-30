//! The own clip slot: a scene of the own track. It can be empty, then no clip is picked.

use super::own::Pick;
use super::{Ctx, EIGHT};
use crate::model::Slot;

#[derive(Default)]
pub(super) struct OwnSlot {
    /// Track by Live's number, and scene.
    at: Option<(u64, usize)>,
    /// Live did not tell of this part of the Set yet.
    waits: bool,
    /// What we picked for it. Another one since: the slot is of no use any more.
    pick: Pick,
}

impl Ctx {
    /// The scene of the own slot: the picked one, else that of the clip that plays.
    pub fn own_scene(&self) -> Option<usize> {
        let (track, s) = (self.track_id()?, &self.own_slot);
        let ours = s.at.filter(|at| at.0 == track && s.pick == self.own.clip).map(|at| at.1);
        let clip = || self.scene_of(self.clip_id()?);
        ours.or_else(clip).or_else(|| self.track()?.playing_slot)
    }

    fn scene_of(&self, clip: u64) -> Option<usize> {
        let w = &self.set.window;
        let has = |row: &Vec<Slot>| row.iter().any(|s| s.clip().is_some_and(|c| c.id == clip));
        w.grid.iter().position(has).map(|n| w.scene + n)
    }

    /// Picks it without starting it. The pads of Session go along, so that it can be seen.
    pub fn go_to_scene(&mut self, scene: usize) {
        let total = self.set.window.total_scenes;
        if let (Some(track), true) = (self.track_id(), total > 0) {
            let scene = scene.min(total - 1);
            self.show(None, Some(scene));
            self.own_slot = OwnSlot { at: Some((track, scene)), waits: true, pick: self.own.clip };
            self.find_slot();
        }
    }

    /// Moves the place, but only as far as it has to.
    pub fn show(&mut self, track: Option<usize>, scene: Option<usize>) {
        let by = |at: usize, want: Option<usize>| match want {
            Some(w) if w < at => w as isize - at as isize,
            Some(w) if w >= at + EIGHT => (w + 1 - EIGHT - at) as isize,
            _ => 0,
        };
        let (t, s) = self.place();
        self.go(by(t, track), by(s, scene));
    }

    /// The clip in it, as soon as Live told of it.
    pub(super) fn find_slot(&mut self) {
        let (Some((track, scene)), true) = (self.own_slot.at, self.own_slot.waits) else {
            return;
        };
        if self.track_id() != Some(track) {
            self.own_slot = OwnSlot::default();
            return;
        }
        let w = &self.set.window;
        let Some(column) = w.tracks.iter().position(|t| t.id == track) else {
            return;
        };
        let Some(slot) = w.slot(w.track + column, scene) else {
            return;
        };
        let clip = slot.clip().map(|c| (c.id, c.name.clone()));
        self.own_slot.waits = false;
        let name = match (&clip, slot) {
            (Some((_, name)), _) => name.as_str(),
            (None, Slot::NoStop) => "EMPTY, NO STOP",
            (None, _) => "EMPTY",
        };
        self.say(&format!("SCENE {}: {name}", scene + 1));
        self.pick_clip(clip.map(|c| c.0));
        self.own_slot.pick = self.own.clip;
    }
}
