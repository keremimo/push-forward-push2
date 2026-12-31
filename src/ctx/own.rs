//! What is ours: a track, a device and a clip, each by Live's number. So it stays the same one when it moves or gets a
//! new name. At first the track is the one that is selected on the Push 3, and it stays that one. The device is one of
//! this track. Only Shift + Device lets the device follow the Push 3, and only Keep apart, turned off, the track.

use super::gone::Known;
use super::same_track::Both;
use super::{Ask, Ctx, What};
use crate::model::{self, OwnTrack};
use serde_json::{Map, Value, json};

/// Which one Live shall tell us of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Pick {
    /// Track: Live did not say yet which one is selected. Device: selected on the own track. Clip: plays there, or was the
    /// last one that did.
    #[default]
    Follow,
    Id(u64),
    /// Device: the first one, when Live said which one that is.
    First,
    /// Clip: none, but the slot of the own track in this scene.
    Slot(Spot),
}

/// A scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Spot {
    /// We know its place, and did not see it yet. And its number, or 0.
    At(usize, u64),
    Is(u64),
}

impl Spot {
    /// The name that commands take.
    pub fn json(self) -> Value {
        match self {
            Self::At(n, 0) => n.into(),
            Self::At(_, id) | Self::Is(id) => track_ref(id).into(),
        }
    }
}

impl Pick {
    pub fn id(self) -> Option<u64> {
        if let Self::Id(id) = self { Some(id) } else { None }
    }

    fn json(self, follow: &str, id: impl Fn(u64) -> Value) -> Value {
        match self {
            Self::Follow => follow.into(),
            Self::Id(n) => id(n),
            Self::First | Self::Slot(_) => Value::Null,
        }
    }
}

#[derive(Default)]
pub(super) struct Own {
    pub track: Pick,
    pub device: Pick,
    pub clip: Pick,
    /// The parts of the own clip whose notes page and pads need, in beats.
    pub notes: Vec<(f64, f64)>,
    /// All of them together are too many notes for one answer, in this clip.
    pub crowded: Option<u64>,
    /// How many tracks and scenes Live tells of. Not set: 8 x 8.
    pub size: Option<(usize, usize)>,
    /// Track and device before the master was picked with its button.
    pub(super) before: Option<(Pick, Pick)>,
    /// From this track and scene on. Not set: from the top left pad.
    pub from: Option<(usize, usize)>,
    /// The track and its clip that played last. It is ours until another one plays.
    pub(super) seen: Option<(u64, u64)>,
    pub(super) known: Option<Known>,
    pub(super) both: Both,
    /// The Set that all this is from.
    pub(super) master: Option<u64>,
    /// Devices that were deleted. The list of the track can be older.
    pub(super) gone: Vec<u64>,
    /// Device and clip as Live said last: number, name and kind. And if they have to be the same still.
    pub(super) device_was: Option<(u64, String, String)>,
    pub(super) clip_was: Option<(u64, String, bool)>,
    pub(super) check: (bool, bool),
    /// What Live has. Empty: nothing.
    pub(super) sent: Map<String, Value>,
}

impl Own {
    /// Nothing is picked: the first device of the track.
    pub fn start() -> Self {
        Self { device: Pick::First, ..Self::default() }
    }
}

/// What Live said of one of ours.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Told<T> {
    /// We wait for it.
    #[default]
    Waiting,
    Nothing,
    Is(T),
}

impl<T> Told<T> {
    pub fn get(&self) -> Option<&T> {
        if let Self::Is(t) = self { Some(t) } else { None }
    }

    pub fn get_mut(&mut self) -> Option<&mut T> {
        if let Self::Is(t) = self { Some(t) } else { None }
    }
}

/// The name that commands take.
pub fn track_ref(id: u64) -> String {
    format!("id:{id}")
}

impl Ctx {
    /// Live's number of the own track.
    pub fn track_id(&self) -> Option<u64> {
        match self.own.track {
            Pick::Id(id) => Some(id),
            _ => self.set.track.get().map(|t| t.id).or(self.set.tracks.selected),
        }
    }

    /// The own track, but not one that was it before.
    pub fn track(&self) -> Option<&OwnTrack> {
        self.set.track.get().filter(|t| Some(t.id) == self.track_id())
    }

    pub fn device_id(&self) -> Option<u64> {
        match self.own.device {
            Pick::Id(id) => Some(id),
            Pick::First | Pick::Slot(_) => None,
            Pick::Follow => self.set.device.get().map(|d| d.id),
        }
    }

    /// It stopped, and nothing plays now.
    fn stopped_clip(&self) -> Option<u64> {
        let t = self.track().filter(|t| t.clip.is_none())?;
        self.own.seen.filter(|s| s.0 == t.id && self.own.clip == Pick::Follow).map(|s| s.1)
    }

    /// The picked clip, else the one that plays on the own track, or played there last.
    pub fn clip_id(&self) -> Option<u64> {
        match self.own.clip {
            Pick::Id(id) => Some(id),
            Pick::Slot(_) => None,
            _ => self.track()?.clip.or_else(|| self.stopped_clip()),
        }
    }

    /// The device is ours, not the one that is selected in Live.
    pub fn locked(&self) -> bool {
        self.own.device != Pick::Follow
    }

    /// The device is the one that is selected in Live.
    pub fn follows(&self) -> bool {
        !self.locked()
    }

    /// Its first device is ours too.
    pub fn pick_track(&mut self, id: u64) {
        if id == 0 {
            return; // this Live has no numbers
        }
        self.keep_track(id);
        self.aim(Pick::First);
    }

    /// Only the track: a device that follows goes on to do so.
    pub fn keep_track(&mut self, id: u64) {
        if self.track_id() != Some(id) {
            (self.set.track, self.set.clip, self.set.notes) = (Told::Waiting, Told::Waiting, Told::Waiting);
            (self.set.drums, self.set.slices) = (Told::Waiting, Told::Waiting);
            self.own.clip = Pick::Follow;
        }
        self.own.track = Pick::Id(id);
    }

    /// On the own track, or in a rack there.
    pub fn pick_device(&mut self, id: u64) {
        if let (Some(track), true) = (self.track_id(), id != 0) {
            self.keep_track(track);
            self.aim(Pick::Id(id));
        }
    }

    /// None: the one that plays.
    pub fn pick_clip(&mut self, id: Option<u64>) {
        let pick = id.map_or(Pick::Follow, Pick::Id);
        if self.own.clip != pick {
            self.own.clip = pick;
            (self.set.clip, self.set.notes) = (Told::Waiting, Told::Waiting);
        }
    }

    /// The device is the one that is selected in Live on the own track. Track and clip stay.
    pub fn follow(&mut self) {
        self.aim(Pick::Follow);
    }

    /// Asks for the notes of the own clip in this part, in beats. In each `tick`, and only if the topic `own.notes` is on.
    /// Page and pads can both do it.
    pub fn look_at_notes(&mut self, part: Option<(f64, f64)>) {
        self.own.notes.extend(part);
    }

    /// Before page and pads say again what they need.
    pub(crate) fn look_anew(&mut self) {
        self.own.notes.clear();
    }

    /// We do not know all notes that the page asked for.
    pub(super) fn is_crowded(&self) -> bool {
        self.set.notes.get().is_some_and(|n| n.more) || (self.own.crowded.is_some() && self.own.crowded == self.clip_id())
    }

    /// All that is needed. If that is too much: the shortest part.
    fn part_of_notes(&mut self) -> Option<(f64, f64)> {
        let all = &self.own.notes;
        if all.len() < 2 {
            self.own.crowded = None;
            return all.first().copied();
        }
        if self.is_crowded() {
            return all.iter().copied().min_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0)));
        }
        all.iter().copied().reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
    }

    /// Asks for a larger part of the Set than 8 x 8, for an overview. 64 x 64 at most. None: 8 x 8.
    pub fn look_at_set(&mut self, size: Option<(usize, usize)>) {
        self.own.size = size;
    }

    /// For the overview: as much as Live tells of, from this track and scene on.
    pub fn look_at_block(&mut self, from: Option<(usize, usize)>) {
        if self.own.from != from {
            self.own.from = from;
            self.look_at_set(from.map(|_| (super::BLOCK, super::BLOCK)));
        }
    }

    /// The same one again: nothing. Live would not tell it once more, and we would wait for ever.
    pub(super) fn aim(&mut self, at: Pick) {
        let first = self.track().map(|t| t.devices.first().map_or(0, |d| d.id));
        let (at, none) = match (at, first) {
            (Pick::First, Some(0)) => (at, true),
            (Pick::First, Some(id)) => (Pick::Id(id), false),
            _ => (at, false),
        };
        if self.own.device != at {
            self.own.device = at;
            self.set.device = Told::Waiting;
            self.drop_params();
        }
        if none {
            self.set.device = Told::Nothing;
        }
    }

    /// Of the device that was there before.
    pub(super) fn drop_params(&mut self) {
        self.turns.retain(|what| !matches!(what, What::Param(_)));
    }

    /// Live did not have our last `own.set` yet: "there is none" can be about the one before.
    fn old_news(&self) -> bool {
        self.asked.iter().any(|a| a.1 == Ask::Own)
    }

    /// None: that was about something before.
    pub(super) fn told<T>(&self, data: Option<T>) -> Option<Told<T>> {
        match data {
            Some(t) => Some(Told::Is(t)),
            None => (!self.old_news()).then_some(Told::Nothing),
        }
    }

    pub(super) fn hear_track(&mut self, data: &Value) {
        if self.aside.is_some() {
            return; // is this the same Live? The list says it
        }
        match model::own_track(data) {
            Some(t) if self.own.track.id().is_some_and(|id| id != t.id) => {} // the one before
            Some(t) => {
                if t.id != 0 {
                    self.own.track = Pick::Id(t.id);
                }
                self.own.gone.clear();
                self.own.seen = t.clip.map(|c| (t.id, c)).or(self.own.seen);
                self.set.track = Told::Is(t);
                if self.own.device == Pick::First {
                    self.aim(Pick::First); // now we know which one that is
                }
                self.look_in_slot();
                if self.stopped_clip().is_some() && self.set.clip == Told::Nothing {
                    (self.set.clip, self.set.notes) = (Told::Waiting, Told::Waiting);
                }
            }
            None if self.old_news() => {}
            None if self.own.track == Pick::Follow => self.set.track = Told::Nothing,
            None => self.lose_track(),
        }
    }

    pub(super) fn hear_device(&mut self, data: &Value) {
        match model::device(data) {
            Some(d) => {
                let ours = match self.own.device {
                    Pick::Id(id) => id == d.id,
                    Pick::Follow => true,
                    Pick::First | Pick::Slot(_) => false,
                };
                if ours {
                    let now = (d.id, d.name.clone(), d.class.clone());
                    let was = self.own.device_was.replace(now.clone()).filter(|_| std::mem::take(&mut self.own.check.0));
                    if was.is_some_and(|w| w.0 == now.0 && w != now) {
                        return self.aim(Pick::First);
                    }
                    if self.set.device.get().is_none_or(|old| old.id != d.id) {
                        self.drop_params();
                    }
                    self.set.device = Told::Is(d);
                }
            }
            None if self.old_news() => {}
            None => _ = self.lose_device(),
        }
    }

    pub(super) fn hear_clip(&mut self, data: &Value) {
        match model::clip(data) {
            Some(c) if matches!(self.own.clip, Pick::Id(id) if id != c.id) => {}
            Some(_) if matches!(self.own.clip, Pick::Slot(_)) => {}
            Some(c) => {
                let now = (c.id, c.name.clone(), c.midi);
                let was = self.own.clip_was.replace(now.clone()).filter(|_| std::mem::take(&mut self.own.check.1));
                if was.is_some_and(|w| w.0 == now.0 && w != now) {
                    return self.pick_clip(None);
                }
                self.set.clip = Told::Is(c);
            }
            None if self.old_news() => {}
            None if self.own.clip.id().is_none() => {
                if self.stopped_clip().is_some() {
                    self.own.seen = None; // it was deleted
                }
                self.set.clip = Told::Nothing;
            }
            None => {
                self.pick_clip(None);
                self.say("THE OWN CLIP IS NOT THERE ANY MORE");
            }
        }
    }

    pub(super) fn hear_notes(&mut self, data: &Value) {
        match model::notes(data) {
            Some(n) if matches!(self.own.clip, Pick::Id(id) if id != n.clip) => {}
            Some(n) => {
                if n.more && self.own.notes.len() > 1 {
                    self.own.crowded = Some(n.clip);
                }
                self.set.notes = Told::Is(n);
                self.edit_again();
            }
            None if self.old_news() => {}
            None => self.set.notes = Told::Nothing,
        }
    }

    /// Tells Live what is ours, if it does not know yet.
    pub(super) fn send_own(&mut self) {
        let notes = self.part_of_notes();
        let (track, scene) = self.own.from.unwrap_or(self.place);
        let (tracks, scenes) = self.own.size.unwrap_or((super::EIGHT, super::EIGHT));
        let want = [
            ("track", self.own.track.json("selected", |id| track_ref(id).into())),
            ("device_id", self.own.device.json("selected", Value::from)),
            ("clip_id", self.stopped_clip().map_or_else(|| self.own.clip.json("playing", Value::from), Value::from)),
            ("window", json!({"track": track, "scene": scene, "tracks": tracks, "scenes": scenes})),
            ("notes", notes.map_or(Value::Null, |(from, to)| json!({"from": from, "to": to}))),
        ];
        let new: Map<_, _> =
            want.into_iter().filter(|(k, v)| self.own.sent.get(*k) != Some(v)).map(|(k, v)| (k.to_string(), v)).collect();
        if !new.is_empty() {
            self.own.sent.extend(new.clone());
            self.ask_as(Ask::Own, "own", "set", Value::Object(new));
        }
    }
}
