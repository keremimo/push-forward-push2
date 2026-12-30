//! When what is ours is not there any more: it was deleted, another Set opened, or Live went. The master has another
//! number in each Set and in each run of Live, so it says which of these it was.

use super::own::{Own, Pick};
use super::{Ctx, Told};
use crate::model::{Track, Tracks};

const TRACK: &str = "YOUR TRACK IS GONE";
const DEVICE: &str = "YOUR DEVICE IS GONE";

/// The own track, as Live's list had it last.
pub(super) struct Known {
    returns: bool,
    n: usize,
    name: String,
    kind: String,
}

/// The one that is at this place then, else the last one.
fn next<'a>(all: impl Iterator<Item = &'a u64>, n: usize, gone: &[u64]) -> Option<u64> {
    let left: Vec<_> = all.filter(|id| **id != 0 && !gone.contains(id)).copied().collect();
    left.get(n).or(left.last()).copied()
}

impl Ctx {
    /// These words are still on the screen.
    pub fn says_track_gone(&self) -> bool {
        self.said() == Some(TRACK)
    }

    /// Live went or came. What was ours waits for its first list of tracks.
    pub(super) fn put_aside(&mut self) {
        let own = std::mem::replace(&mut self.own, Own::start());
        if own.known.is_some() {
            self.aside = Some(own);
        }
    }

    /// What pages and pads ask for, and what Live has, stays.
    fn change_own(&mut self, new: Own) {
        let now = std::mem::replace(&mut self.own, new);
        (self.own.sent, self.own.from, self.own.size, self.own.notes) = (now.sent, now.from, now.size, now.notes);
        ["track", "device_id", "clip_id"].iter().for_each(|k| _ = self.own.sent.remove(*k)); // it tells of them again
        let s = &mut self.set;
        (s.track, s.device, s.clip) = (Told::Waiting, Told::Waiting, Told::Waiting);
        (s.notes, s.drums, s.slices) = (Told::Waiting, Told::Waiting, Told::Waiting);
    }

    pub(super) fn hear_tracks(&mut self, new: Tracks) {
        let master = new.master.as_ref().map(|m| m.id);
        self.set.tracks = new;
        if self.own.master.is_some() && self.own.master != master {
            self.another_set();
        }
        if let Some(old) = self.aside.take() {
            let same = |t: &Track| old.known.as_ref().is_some_and(|k| (&k.name, &k.kind) == (&t.name, &t.kind));
            // deleted meanwhile: that is said below
            if old.master == master && old.track.id().is_some_and(|id| self.find_track(id).is_none_or(same)) {
                self.change_own(Own { check: (true, true), ..old });
            } else {
                self.forget_drums();
            }
        }
        self.own.master = master;
        match (self.own.track, self.set.tracks.selected) {
            // from now on it is ours, whatever the Push 3 does
            (Pick::Follow, Some(id)) if id != 0 => self.keep_track(id),
            (Pick::Id(id), _) if self.find_track(id).is_none() => {
                if self.own.known.is_some() || self.set.track == Told::Nothing {
                    self.lose_track();
                }
            }
            _ => {}
        }
        self.remember_track();
    }

    /// The numbers from before mean nothing.
    fn another_set(&mut self) {
        self.change_own(Own::start());
        self.own.sent.clear(); // the script forgot it too
        self.forget_drums();
        self.turns.clear();
        self.steps.let_go();
        (self.edits, self.clips, self.own_slot, self.take) = Default::default();
        (self.times, self.said) = (self.times + 1, None);
    }

    fn forget_drums(&mut self) {
        (self.playing.rack, self.playing.picks) = Default::default();
        (self.drum_pad, self.drum_pad_ours) = (None, false);
    }

    fn remember_track(&mut self) {
        let Some(id) = self.own.track.id() else {
            return;
        };
        let t = &self.set.tracks;
        let find = |all: &[Track], returns| {
            let n = all.iter().position(|t| t.id == id)?;
            Some(Known { returns, n, name: all[n].name.clone(), kind: all[n].kind.clone() })
        };
        let new = find(&t.tracks, false).or_else(|| find(&t.returns, true)).or_else(|| find(t.master.as_slice(), false));
        if new.is_some() {
            self.own.known = new;
        }
    }

    /// It was deleted. Never the one that the Push 3 has: its neighbour.
    pub(super) fn lose_track(&mut self) {
        let Some(gone) = self.own.track.id() else {
            return;
        };
        self.remember_track(); // the list can be older
        let (returns, n) = self.own.known.as_ref().map_or((false, usize::MAX), |k| (k.returns, k.n));
        let ids = |all: &[Track]| all.iter().map(|t| t.id).collect::<Vec<_>>();
        let t = &self.set.tracks;
        let beside = next(ids(&t.returns).iter().filter(|_| returns), n, &[gone]);
        match beside.or_else(|| next(ids(&t.tracks).iter(), n, &[gone])) {
            Some(id) => {
                self.take.records = false;
                self.pick_track(id);
                self.remember_track();
                self.say(TRACK);
            }
            None => self.set.track = Told::Nothing, // there is no list yet
        }
    }

    /// It is not there any more. One of the same track takes its place. True: the screen says so.
    pub(super) fn lose_device(&mut self) -> bool {
        let old = std::mem::take(&mut self.set.device);
        self.drop_params();
        let Pick::Id(id) = self.own.device else {
            self.set.device = Told::Nothing;
            return false;
        };
        self.own.gone.push(id);
        let ids = |all: &[crate::model::OnTrack]| all.iter().map(|d| d.id).collect::<Vec<_>>();
        let beside = |all: Vec<u64>, id: u64| next(all.iter(), all.iter().position(|x| *x == id).unwrap_or(0), &self.own.gone);
        // in its chain, then the rack
        let inner = old.get().and_then(|d| Some((d, d.parent?.0)));
        let new = inner.and_then(|(d, rack)| beside(ids(&d.siblings), id).or(Some(rack)));
        match new.or_else(|| beside(ids(&self.track()?.devices), id)) {
            Some(id) => self.aim(Pick::Id(id)),
            None => (self.own.device, self.set.device) = (Pick::First, Told::Nothing),
        }
        self.say(DEVICE);
        true
    }
}
