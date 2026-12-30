//! What the step sequencer knows between two presses, and the clip that its first step makes. The pads: `pads::steps`.

use super::clips::Edit;
use super::own::{Pick, Spot};
use super::{Ctx, Told, track_ref};
use crate::model::{Note, OwnClip, OwnTrack};
use serde_json::json;
use std::time::Duration;

/// Live needs less for a new clip, or the notes of another part.
const LATE: Duration = Duration::from_secs(4);

/// One step of one sound, or of a chord.
#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub pitches: Vec<u8>,
    /// Counted from beat 0 of the clip.
    pub n: i64,
    /// How long a step is.
    pub beats: f64,
}

impl Cell {
    pub fn start(&self) -> f64 {
        self.n as f64 * self.beats
    }

    /// It is the nearest step of this note.
    pub fn has(&self, n: &Note) -> bool {
        self.pitches.contains(&n.pitch) && (n.start / self.beats + 0.5 + 1e-6).floor() as i64 == self.n
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// A note in an empty step. Else it is held for an edit, and a short press removes it.
    Set,
    Delete,
    Mute,
    /// Held without a change.
    Look,
}

#[derive(Clone, Debug)]
pub struct Press {
    pub col: u8,
    pub row: u8,
    /// None: there was none yet.
    pub clip: Option<u64>,
    pub cell: Cell,
    pub velocity: u8,
    pub act: Act,
    pub since: Duration,
    /// It was let go before we could do it: true if that was a short press.
    pub up: Option<bool>,
}

/// A step that is held.
#[derive(Clone, Debug)]
pub struct Down {
    pub col: u8,
    pub row: u8,
    pub clip: u64,
    pub cell: Cell,
    pub since: Duration,
    /// A short press does not remove its notes: they are new, or were edited.
    pub stays: bool,
}

#[derive(Default)]
pub struct Steps {
    /// The scene button of the step length.
    pub grid: usize,
    /// The part with this beat is shown.
    pub at: f64,
    /// It does not go on with what plays.
    pub pinned: bool,
    /// The clip that `at` is for.
    pub clip: Option<u64>,
    pub down: Vec<Down>,
    /// Presses that wait for a clip, or for its notes.
    pub early: Vec<Press>,
    /// The notes of the keys that are held, or were the last ones.
    pub keys: Vec<u8>,
    /// Of the knob that was turned last: its number, and steps that did not make a whole one yet.
    pub rest: (u8, i32),
    /// A finger is on a knob, and it was turned since it is.
    pub finger: bool,
    pub turned: bool,
    /// Live makes a clip.
    pub making: bool,
}

impl Steps {
    pub fn let_go(&mut self) {
        self.down.clear();
        (self.finger, self.turned) = (false, false);
        self.give_up();
    }

    /// What waits is not for what comes now.
    pub(super) fn give_up(&mut self) {
        self.early.clear();
        self.making = false;
    }
}

impl Ctx {
    /// All of the clip that can play, as Live has it: from, to. One that is recorded has no end yet: as many times 4 bars as
    /// it needs.
    pub fn whole_clip(&self, c: &OwnClip) -> (f64, f64) {
        let from = c.start.min(c.loop_start);
        if c.endless {
            let (bars, at) = (4. * c.bar(), self.set.play.pos.unwrap_or(from));
            return (from, from + bars * (((at - from) / bars).floor().max(0.) + 1.));
        }
        (from, c.end.max(c.loop_end).max(from + 0.25))
    }

    /// Where the own clip plays, also between two words of Live.
    pub fn clip_pos(&self) -> Option<f64> {
        let (p, c) = (&self.set.play, self.set.clip.get()?);
        let on = if p.playing { (self.now.saturating_sub(self.played)).as_secs_f64() * p.tempo / 60. } else { 0. };
        let (was, at, long) = (p.pos?, p.pos? + on.clamp(0., 1.), c.loop_end - c.loop_start);
        let again = c.looping && long > 0. && was < c.loop_end && at >= c.loop_end;
        Some(if again { c.loop_start + (at - c.loop_end) % long } else { at })
    }

    /// Of the own clip, but only when Live told what is in it.
    pub fn known_clip(&self) -> Option<&OwnClip> {
        self.set.clip.get().filter(|c| Some(c.id) == self.clip_id())
    }

    /// The first step in a track without a clip. As long as Fixed Length says, else a bar.
    pub fn make_clip(&mut self) {
        let picked = self.slot_picked();
        // one that is about to start will be the own clip
        let can = |t: &&OwnTrack| picked || t.fired_slot.is_none();
        let Some(track) = self.track().filter(can).map(|t| t.id).filter(|_| !self.steps.making) else {
            return;
        };
        self.keep_track(track); // the clip belongs to it
        self.steps.making = true;
        match self.own.clip {
            Pick::Slot(at) => self.make_clip_in(track, at),
            _ => self.edit(Edit::Room(track), "session", "new", json!({"track": track_ref(track)})),
        }
    }

    fn make_clip_in(&mut self, track: u64, at: Spot) {
        let length = Some(self.fixed_beats()).filter(|n| *n > 0.).unwrap_or(self.beats_of_bar());
        let more = json!({"track": track_ref(track), "scene": at.json(), "length": length});
        self.edit(Edit::Create(track, at), "session", "create_clip", more);
    }

    pub(super) fn found_room(&mut self, track: u64, at: Spot) {
        if self.track_id() == Some(track) && self.steps.making {
            self.pick_spot(at);
            self.make_clip_in(track, at);
        }
    }

    /// If Live plays and the track is silent, it starts: a beat can be made with steps alone.
    pub(super) fn made_clip(&mut self, track: u64, at: Spot) {
        let starts = self.set.transport.playing && self.track().is_some_and(|t| t.id == track && t.clip.is_none());
        if starts {
            self.ask("session", "fire_clip", json!({"track": track_ref(track), "scene": at.json()}));
        }
        let scene = self.own_scene().map_or(String::new(), |n| format!(" IN SCENE {}", n + 1));
        let hint = if starts { "" } else { ": START IT IN SESSION" };
        self.say(&format!("NEW CLIP{scene}{hint}"));
    }

    /// The oldest press that can be done now.
    pub fn next_press(&mut self) -> Option<Press> {
        let now = self.clip_id();
        // another clip plays by now: they were not for that one
        self.steps.early.retain(|p| p.clip.is_none() || now.is_none() || p.clip == now);
        let p = self.steps.early.first()?;
        if self.now > p.since + LATE {
            self.steps.give_up();
            self.say("LIVE DID NOT SHOW THE NOTES: TRY AGAIN");
            return None;
        }
        self.can_press(&p.cell).then(|| self.steps.early.remove(0))
    }

    /// Live told of the notes there.
    pub fn can_press(&self, cell: &Cell) -> bool {
        let at = cell.start();
        let Told::Is(n) = &self.set.notes else {
            return false;
        };
        self.known_clip().is_some_and(|c| c.id == n.clip) && at >= n.from && at < n.to
    }
}
