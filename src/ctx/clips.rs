//! What we do with clips, slots and scenes, and what the screen says when Live has done it. Each function names the clip,
//! track or scene by Live's number: the Set can be another one than on the pads by now.

use super::own::{Pick, Spot, track_ref};
use super::{Ask, Ctx, Switch, Told, What};
use crate::keys::Button;
use crate::model::{Play, Slot};
use push_app::script::Refused;
use serde_json::{Value, json};
use std::time::Duration;

/// Session held so long shows the whole Set.
const LOOK: Duration = Duration::from_millis(250);
/// The most that Live tells of, each way.
pub const BLOCK: usize = 64;
/// Live makes a track out of audio so much later at most.
const MAKES: Duration = Duration::from_secs(30);

/// What Fixed Length can be: name, and beats or bars.
pub const LENGTHS: [(&str, f64, bool); 8] = [
    ("1 Beat", 1., false),
    ("2 Beats", 2., false),
    ("1 Bar", 1., true),
    ("2 Bars", 2., true),
    ("4 Bars", 4., true),
    ("8 Bars", 8., true),
    ("16 Bars", 16., true),
    ("32 Bars", 32., true),
];
/// 2 bars.
const LENGTH: usize = 3;

/// Live's list, from 1 on.
pub const GRIDS: [&str; 8] = ["1/4", "1/8", "1/8T", "1/8+T", "1/16", "1/16T", "1/16+T", "1/32"];
/// 1/16.
const GRID: usize = 5;

/// A question about clips. Its answer needs words.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Edit {
    /// For this track.
    New(u64),
    /// Into the next free slot.
    Copy,
    Paste,
    CopyScene,
    DeleteClip(u64),
    DeleteScene,
    Double,
    Quantize,
    /// There was some.
    ClearAutomation(bool),
    /// Of this value. And that there was some, as far as we know.
    ClearOne(What, bool),
    RestoreAutomation,
    /// The slot for the first step on this track, and its clip.
    Room(u64),
    Create(u64, Spot),
    /// Into an empty slot, as we thought.
    Record,
    Overdub,
    /// A track with this, out of a clip or a drum pad.
    Make(&'static str),
    /// The Simpler gets a rack.
    Slices,
}

/// A track that Live makes for us.
struct Made {
    /// Those that were there before.
    tracks: Vec<u64>,
    until: Duration,
}

#[derive(Default)]
pub(crate) struct Clips {
    /// We record into the picked slot, and this clip played on the track before.
    pub(super) before: Option<Option<u64>>,
    /// The track that a tap on an empty pad armed.
    pub(super) armed: Option<u64>,
    made: Option<Made>,
    /// Automate is held, and Delete with it is not for the whole clip.
    pub not_all: bool,
    taken: Option<Taken>,
}

/// Duplicate is held, and this clip was tapped: the next pads are where its copies go.
struct Taken {
    clip: u64,
    /// It has a copy, or the hand went on to look for a place: letting go makes none.
    done: bool,
}

impl Ctx {
    pub(super) fn edit(&mut self, e: Edit, ns: &str, cmd: &str, more: Value) {
        self.ask_as(Ask::Edit(e), ns, cmd, more);
    }

    /// For buttons that change the own clip. None: the screen says why.
    fn clip_to_edit(&mut self) -> Option<u64> {
        let id = self.clip_id();
        if id.is_none() {
            self.say(if self.slot_picked() { "THIS SLOT IS EMPTY" } else { "NO CLIP: HOLD SELECT AND TAP ONE" });
        }
        id
    }

    pub fn take_clip(&mut self, clip: u64) {
        self.clips.taken = Some(Taken { clip, done: false });
    }

    /// The clip that goes onto the next pad.
    pub fn taken_clip(&self) -> Option<u64> {
        self.clips.taken.as_ref().filter(|_| self.held.is(Button::Duplicate)).map(|t| t.clip)
    }

    /// Duplicate was used for something: letting it go copies nothing.
    pub fn use_taken(&mut self) {
        self.clips.taken.iter_mut().for_each(|t| t.done = true);
    }

    /// Duplicate was let go, or it is down once more. Some: this clip shall have a copy in the next free slot.
    pub fn end_taken(&mut self) -> Option<u64> {
        self.clips.taken.take().filter(|t| !t.done).map(|t| t.clip)
    }

    /// Something is picked. Else the own clip is the one that plays.
    pub fn clip_picked(&self) -> bool {
        self.own.clip != Pick::Follow
    }

    /// It is an empty slot of the own track.
    pub fn slot_picked(&self) -> bool {
        matches!(self.own.clip, Pick::Slot(_))
    }

    /// The slot of the own track in this scene. If it has a clip, that one is picked.
    pub fn pick_slot(&mut self, scene: u64) {
        self.pick_spot(Spot::Is(scene));
    }

    pub(super) fn pick_spot(&mut self, at: Spot) {
        self.own.clip = Pick::Slot(at);
        (self.set.clip, self.set.notes) = (Told::Nothing, Told::Nothing);
        self.clips.before = None;
        self.look_in_slot();
    }

    /// The picked slot can have a clip by now: then that one is ours.
    pub(super) fn look_in_slot(&mut self) {
        let Pick::Slot(at) = self.own.clip else {
            return;
        };
        let w = &self.set.window;
        let row = match at {
            Spot::At(n, 0) => n.checked_sub(w.scene).filter(|n| *n < w.scenes.len()),
            Spot::At(_, id) | Spot::Is(id) => w.scenes.iter().position(|s| s.id == id),
        };
        let own = self.track_id();
        let column = w.tracks.iter().position(|t| Some(t.id) == own);
        let clip = row.zip(column).and_then(|(r, c)| w.grid.get(r)?.get(c)?.clip()).map(|c| c.id);
        // out of sight: the track plays another clip than before
        let hidden = row.zip(column).is_none();
        let recorded = self.clips.before.filter(|_| hidden).and_then(|b| self.track()?.clip.filter(|c| Some(*c) != b));
        match (clip.or(recorded), at, row) {
            (Some(id), ..) => self.pick_clip(Some(id)),
            (_, Spot::At(..), Some(row)) => self.own.clip = Pick::Slot(Spot::Is(self.set.window.scenes[row].id)),
            (_, Spot::At(n, _), None) => self.show_scene(n),
            _ => {}
        }
    }

    fn show_scene(&mut self, n: usize) {
        let first = self.place.1;
        let by = if n < first { n as isize - first as isize } else { n.saturating_sub(first + super::EIGHT - 1) as isize };
        self.go(0, by);
    }

    /// Moves the place so that the own track can be seen.
    pub fn show_own_track(&mut self) {
        let own = self.track_id();
        if let Some(n) = self.set.tracks.tracks.iter().position(|t| Some(t.id) == own) {
            let first = self.place.0;
            let by = if n < first { n as isize - first as isize } else { n.saturating_sub(first + super::EIGHT - 1) as isize };
            self.go(by, 0);
        }
    }

    /// The whole Set is on the pads: 8 x 8 clips a pad, from this track and scene on.
    pub fn overview(&self) -> Option<(usize, usize)> {
        let since = self.held.since(Button::Session)?;
        (self.now >= since + LOOK).then_some((self.place.0 / BLOCK * BLOCK, self.place.1 / BLOCK * BLOCK))
    }

    /// What Record does, for the button and for a pedal: into the picked slot, or overdub in the own clip. Without both:
    /// the Session's record switch.
    pub fn record(&mut self) {
        if let (Pick::Slot(at), Some(track)) = (self.own.clip, self.track_id()) {
            // again before we saw the clip: that ends it
            let again = self.clips.before.replace(self.track().and_then(|t| t.clip)).is_some();
            let mut more = json!({"track": track_ref(track), "scene": at.json(), "length": self.fixed_beats()});
            if !again {
                more["only_empty"] = true.into(); // no overdub in a clip that we did not see
            }
            return self.edit(Edit::Record, "session", "record", more);
        }
        let audio = self.set.clip.get().is_some_and(|c| !c.midi && !c.recording);
        match self.clip_id().filter(|_| !audio) {
            Some(id) => self.edit(Edit::Overdub, "session", "record", json!({"clip_id": id})),
            None => self.switch(Switch::SessionRecord),
        }
    }

    /// A clip was told to record in this slot of the own track, and we did not see it yet.
    pub fn begins_in(&self, scene: u64) -> bool {
        self.own.clip == Pick::Slot(Spot::Is(scene)) && self.clips.before.is_some()
    }

    /// So that a tap can record there. The track that we armed in this way before is let go: overdub is for all armed ones.
    pub fn arm_to_record(&mut self, track: u64) {
        if let Some(old) = self.clips.armed.filter(|t| *t != track) {
            let w = &self.set.window;
            let column = w.tracks.iter().position(|t| t.id == old);
            let quiet = |c: usize| {
                let recording = w.grid.iter().filter_map(|row| row.get(c)?.clip()).any(|c| c.play == Play::Recording);
                !recording && w.tracks[c].fired.is_none()
            };
            // out of sight nobody knows
            let quiet = column.is_some_and(quiet) && !(self.track_id() == Some(old) && self.records());
            if quiet && self.find_track(old).is_some_and(|t| t.arm) {
                self.switch(Switch::Arm(old));
            }
            self.clips.armed = None;
        }
        if self.find_track(track).is_some_and(|t| !t.arm) {
            self.switch(Switch::Arm(track));
            self.clips.armed = Some(track);
        }
    }

    /// This clip plays then, and overdub is off. To start it would leave overdub on.
    pub fn end_recording(&mut self, id: u64) {
        self.edit(Edit::Overdub, "session", "record", json!({"clip_id": id, "only_end": true}));
    }

    /// Fixed Length is on.
    pub fn fixed(&self) -> bool {
        self.kept.number("fixed") > 0
    }

    /// Out of [`LENGTHS`].
    pub fn length(&self) -> usize {
        self.kept.number("fixed_length").checked_sub(1).filter(|n| *n < LENGTHS.len()).unwrap_or(LENGTH)
    }

    /// Of the Set.
    pub(super) fn beats_of_bar(&self) -> f64 {
        Some(self.set.transport.bar).filter(|b| *b > 0.).unwrap_or(4.)
    }

    /// 0: until Record is pressed again.
    pub(super) fn fixed_beats(&self) -> f64 {
        let (_, n, bars) = LENGTHS[self.length()];
        let bar = self.beats_of_bar();
        if !self.fixed() { 0. } else { n * if bars { bar } else { 1. } }
    }

    pub fn fix(&mut self, on: bool, length: usize) {
        self.kept.set("fixed", if on { json!(1) } else { Value::Null });
        self.kept.set("fixed_length", if length == LENGTH { Value::Null } else { json!(length + 1) });
        let name = if on { LENGTHS[length].0 } else { "OFF" };
        self.say(&format!("FIXED LENGTH: {name}"));
    }

    /// Live's number of the grid, 1 to 8.
    pub fn grid(&self) -> usize {
        Some(self.kept.number("quantize_grid")).filter(|n| (1..=GRIDS.len()).contains(n)).unwrap_or(GRID)
    }

    /// 1 to 10 tenths.
    pub fn amount(&self) -> usize {
        Some(self.kept.number("quantize_amount")).filter(|n| (1..=10).contains(n)).unwrap_or(10)
    }

    pub fn keep_grid(&mut self, grid: usize, amount: usize) {
        self.kept.set("quantize_grid", if grid == GRID { Value::Null } else { json!(grid) });
        self.kept.set("quantize_amount", if amount == 10 { Value::Null } else { json!(amount) });
    }

    /// Stops the own track and picks its next empty slot.
    pub fn new_clip(&mut self) {
        match self.track().map(|t| (t.id, matches!(t.kind.as_str(), "midi" | "audio"))) {
            Some((id, true)) => {
                self.keep_track(id); // the slot belongs to it
                self.edit(Edit::New(id), "session", "new", json!({"track": track_ref(id)}));
            }
            Some(_) => self.say("THIS TRACK HAS NO CLIPS"),
            None => {}
        }
    }

    pub fn copy_clip(&mut self, id: u64) {
        self.edit(Edit::Copy, "session", "duplicate_clip", json!({"clip_id": id}));
    }

    pub fn copy_own_clip(&mut self) {
        if let Some(id) = self.clip_to_edit() {
            self.copy_clip(id);
        }
    }

    /// Over what is there.
    pub fn paste_clip(&mut self, id: u64, track: u64, scene: u64) {
        let more = json!({"clip_id": id, "to_track": track_ref(track), "to_scene": track_ref(scene)});
        self.edit(Edit::Paste, "session", "copy_clip", more);
    }

    pub fn delete_clip(&mut self, id: u64) {
        self.edit(Edit::DeleteClip(id), "session", "delete_clip", json!({"clip_id": id}));
    }

    pub fn copy_scene(&mut self, id: u64) {
        self.edit(Edit::CopyScene, "session", "duplicate_scene", json!({"scene": track_ref(id)}));
    }

    pub fn delete_scene(&mut self, id: u64) {
        if self.set.window.total_scenes <= 1 {
            self.say("THE LAST SCENE STAYS");
        } else {
            self.edit(Edit::DeleteScene, "session", "delete_scene", json!({"scene": track_ref(id)}));
        }
    }

    pub fn double_loop(&mut self) {
        if let Some(id) = self.clip_to_edit() {
            self.edit(Edit::Double, "clip", "double", json!({"clip_id": id}));
        }
    }

    pub fn quantize_clip(&mut self, id: u64) {
        let more = json!({"clip_id": id, "grid": self.grid(), "amount": self.amount() as f64 / 10.});
        self.edit(Edit::Quantize, "clip", "quantize", more);
    }

    pub fn quantize_own_clip(&mut self) {
        if let Some(id) = self.clip_to_edit() {
            self.quantize_clip(id);
        }
    }

    pub fn clear_automation(&mut self) {
        if let Some(id) = self.clip_to_edit() {
            let had = self.set.clip.get().is_some_and(|c| c.automation);
            self.edit(Edit::ClearAutomation(had), "clip", "clear_automation", json!({"clip_id": id}));
        }
    }

    pub fn restore_automation(&mut self) {
        self.edit(Edit::RestoreAutomation, "transport", "restore_automation", json!({}));
    }

    /// Live makes a new track. `cmd` with `more` asks for it, `what` is in it. False: it still makes the last one.
    pub fn make(&mut self, what: &'static str, ns: &str, cmd: &str, more: Value) -> bool {
        if self.clips.made.is_some() {
            self.say("LIVE STILL MAKES THE LAST ONE");
            return false;
        }
        let tracks = self.set.tracks.tracks.iter().map(|t| t.id).collect();
        self.clips.made = Some(Made { tracks, until: self.now + MAKES });
        self.say(&format!("LIVE MAKES A TRACK: {what}"));
        self.edit(Edit::Make(what), ns, cmd, more);
        true
    }

    /// The slices of this Simpler become the pads of a drum rack in its place.
    pub fn slices_to_rack(&mut self, device: u64) {
        self.edit(Edit::Slices, "notes", "slices_to_drum_rack", json!({"device_id": device}));
    }

    /// The new track is there, or it does not come any more.
    pub(super) fn look_for_made(&mut self) {
        let Some(m) = &self.clips.made else {
            return;
        };
        if let Some(new) = self.set.tracks.tracks.iter().find(|t| !m.tracks.contains(&t.id)) {
            let line = format!("NEW TRACK: {}", new.name);
            self.say(&line);
        } else if self.now < m.until {
            return;
        } else {
            self.say("LIVE MADE NO TRACK");
        }
        self.clips.made = None;
    }

    /// Live's answer to an edit.
    pub(super) fn edited(&mut self, e: Edit, data: Result<Value, Refused>) {
        match data {
            Ok(data) => self.done(e, &data),
            Err(no) => self.not_done(e, &no),
        }
    }

    fn done(&mut self, e: Edit, data: &Value) {
        let scene = data["scene"].as_u64().map_or(0, |n| n as usize);
        let spot = Spot::At(scene, data["scene_id"].as_u64().unwrap_or(0));
        let line = match e {
            Edit::Room(track) => return self.found_room(track, spot),
            Edit::Create(track, at) => return self.made_clip(track, at),
            Edit::New(track) if self.track_id() != Some(track) => return,
            Edit::New(_) => {
                self.pick_spot(spot);
                format!("RECORD STARTS IN SCENE {}", scene + 1)
            }
            Edit::Copy => format!("THE COPY IS IN SCENE {}", scene + 1),
            Edit::CopyScene => "SCENE COPIED".into(),
            Edit::DeleteClip(id) => {
                if self.own.clip == Pick::Id(id) {
                    self.pick_clip(None);
                }
                "CLIP DELETED".into()
            }
            Edit::DeleteScene => "SCENE DELETED".into(),
            Edit::Double => "THE LOOP IS TWICE AS LONG".into(),
            Edit::Quantize => format!("QUANTIZED: {}, {} %", GRIDS[self.grid() - 1], self.amount() * 10),
            Edit::ClearAutomation(true) => "AUTOMATION OF THE CLIP DELETED".into(),
            Edit::ClearAutomation(false) => "THE CLIP HAD NO AUTOMATION".into(),
            Edit::ClearOne(what, true) => format!("AUTOMATION DELETED: {}", self.label(what)),
            Edit::ClearOne(what, false) => format!("NO AUTOMATION NOW: {}", self.label(what)),
            Edit::RestoreAutomation => "AUTOMATION IS BACK".into(),
            Edit::Slices => "THE SIMPLER IS A DRUM RACK NOW".into(),
            Edit::Record | Edit::Overdub => match data["does"].as_str().unwrap_or_default() {
                "record" if self.fixed() => format!("RECORDS {}", LENGTHS[self.length()].0),
                "record" => "RECORDS UNTIL YOU PRESS AGAIN".into(),
                "end" => "RECORDED".into(),
                "stop" => "OVERDUB OFF".into(),
                _ => "OVERDUB ON".into(),
            },
            // it can be seen, or it is said when the track is there
            Edit::Paste | Edit::Make(_) => return,
        };
        self.say(&line);
    }

    fn not_done(&mut self, e: Edit, no: &Refused) {
        match e {
            Edit::Make(_) => self.clips.made = None,
            Edit::Room(_) | Edit::Create(..) => self.steps.give_up(),
            Edit::Record => {
                if no.code != "slot_taken" {
                    self.clips.before = None;
                }
                if no.code == "bad_scene" {
                    self.pick_clip(None);
                }
            }
            _ => {}
        }
        let audio = matches!(e, Edit::Make(_));
        let line = match no.code.as_str() {
            "no_clip" => "THE CLIP IS NOT THERE ANY MORE",
            "wrong_track_kind" => "THIS CLIP DOES NOT FIT ON THAT TRACK",
            "bad_target" => "NO CLIPS ON A GROUP TRACK",
            "wrong_clip_kind" if audio => "ONLY FOR AUDIO CLIPS",
            "wrong_clip_kind" => "ONLY FOR MIDI CLIPS",
            "not_armed" if self.track().is_some_and(|t| t.kind == "midi") => "PRESS NOTE, OR ARM WITH SHIFT + RECORD",
            "not_armed" => "ARM WITH SHIFT + RECORD",
            "slot_taken" if matches!(e, Edit::Create(..)) => "THERE IS A CLIP BY NOW: TRY AGAIN",
            "slot_taken" => "THERE IS A CLIP BY NOW: PRESS AGAIN FOR OVERDUB",
            "failed" => "LIVE COULD NOT DO IT",
            _ => return self.say_no(no),
        };
        self.say(line);
    }

    /// It has the own clip, or it is empty and picked.
    pub fn is_own_slot(&self, track: u64, scene: u64, slot: &Slot) -> bool {
        match slot {
            Slot::Clip(c) => self.clip_id() == Some(c.id),
            _ => self.own.clip == Pick::Slot(Spot::Is(scene)) && self.track_id() == Some(track),
        }
    }
}
