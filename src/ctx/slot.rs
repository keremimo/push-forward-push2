//! The own clip slot by its place, for the arrows: a scene of the own track, with a clip or empty.

use super::own::{Pick, Spot};
use super::{Ctx, EIGHT};
use crate::model::Slot;

/// Where the arrows went last.
#[derive(Default)]
pub(super) struct OwnSlot {
    /// Track by Live's number, and scene.
    at: Option<(u64, usize)>,
    /// The screen did not say yet what is in it: Live did not tell of this part of the Set.
    waits: bool,
    /// What is ours since. Something else by now: this place is of no use any more.
    pick: Pick,
}

impl Ctx {
    /// The scene of the own slot: the picked one, else that of the clip that plays.
    pub fn own_scene(&self) -> Option<usize> {
        let (track, s, w) = (self.track_id()?, &self.own_slot, &self.set.window);
        let went = s.at.filter(|at| at.0 == track && s.pick == self.own.clip).map(|at| at.1);
        let seen = || match self.own.clip {
            Pick::Slot(Spot::At(n, _)) => Some(n),
            Pick::Slot(Spot::Is(id)) => w.scenes.iter().position(|s| s.id == id).map(|n| w.scene + n),
            _ => {
                let id = self.clip_id()?;
                let has = |row: &Vec<Slot>| row.iter().any(|s| s.clip().is_some_and(|c| c.id == id));
                let told = self.set.clip.get().filter(|c| c.id == id).and_then(|c| c.scene);
                told.or_else(|| w.grid.iter().position(has).map(|n| w.scene + n))
            }
        };
        // of a picked one nobody knows it then
        went.or_else(seen).or_else(|| self.track().filter(|_| !self.clip_picked())?.playing_slot)
    }

    /// Picks the slot of the own track there, without starting it. The place goes along, so that it can be seen.
    pub fn go_to_scene(&mut self, scene: usize) {
        let total = self.set.window.total_scenes;
        if let (Some(track), true) = (self.track_id(), total > 0) {
            let scene = scene.min(total - 1);
            self.steps.give_up();
            self.show_own_track();
            self.show(None, Some(scene));
            self.pick_spot(Spot::At(scene, 0));
            self.own_slot = OwnSlot { at: Some((track, scene)), waits: true, pick: self.own.clip };
            self.say_slot();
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

    /// Live told of a part of the Set.
    pub(super) fn look_for_own(&mut self) {
        let same = self.own_slot.pick == self.own.clip;
        self.look_in_slot();
        if same {
            self.own_slot.pick = self.own.clip;
            self.say_slot();
        }
    }

    fn say_slot(&mut self) {
        let w = &self.set.window;
        let (Some((track, scene)), true) = (self.own_slot.at, self.own_slot.waits) else {
            return;
        };
        let column = w.tracks.iter().position(|t| t.id == track);
        if let Some(slot) = column.and_then(|c| w.slot(w.track + c, scene)) {
            let line = format!("SCENE {}: {}", scene + 1, slot.clip().map_or("EMPTY", |c| &c.name));
            self.own_slot.waits = false;
            self.say(&line);
        }
    }
}
