//! What we know of Live, and what of it is ours. Pages and pads get this, and never each other.

mod clip_values;
mod clips;
mod going;
mod gone;
mod held;
mod kept;
mod master;
mod notes;
mod own;
mod playing;
mod same_track;
mod scale;
mod slot;
mod steps;
mod take;
mod values;
mod wipe;

pub use clip_values::{Field, RECORD_GRIDS, beats as beats_text};
pub use clips::{BLOCK, GRIDS, LENGTHS};
pub use going::Going;
pub use held::{Held, Pad, Sound, TWICE};
pub use kept::Kept;
pub use own::{Told, track_ref};
pub use playing::{Change, Latch, Playing, Rack};
pub use steps::{Act, Cell, Down, Press, Steps};
pub use values::{Switch, What};

use crate::clock::Clock;
use crate::keys::Button;
use crate::model::{self, Device, DrumRack, Notes, OwnClip, OwnTrack, PlayPos, Scale, Slices, Tracks, Transport, Window};
use crate::power::{Power, Stage};
use crate::turn::Turns;
use clip_values::Slide;
use clips::{Clips, Edit};
use own::Own;
use push_app::LiveMsg;
use push_app::script::{Heard, Refused, Script, State, ToLive};
use serde_json::Value;
use std::time::Duration;

/// The first Remote Script that can do all this.
const NEEDS: [u32; 3] = [0, 7, 0];
/// Pads in a row, tracks and knobs on the screen.
pub const EIGHT: usize = 8;
/// So long a line about what just happened stays.
const SAID: Duration = Duration::from_secs(3);
/// Live gives the input of the own track back after 5 s without a word from us.
const TAKE: Duration = Duration::from_secs(2);
/// Our MIDI port, as Live calls it.
pub const PADS: &str = "Push 2 Pads";

/// On while a Push 2 is there.
const ALWAYS: [&str; 5] = ["own.window", "own.track", "own.clip", "tracks", "transport"];
/// Only while a page or the pads ask for them.
const WANTED: [&str; 6] = ["own.device", "own.play", "own.notes", "scale", "own.drums", "own.slices"];

/// What Live told us. Empty while it is away. A topic that is off is empty too.
#[derive(Default)]
pub struct Set {
    pub tracks: Tracks,
    pub window: Window,
    pub transport: Transport,
    pub track: Told<OwnTrack>,
    pub device: Told<Device>,
    pub clip: Told<OwnClip>,
    pub notes: Told<Notes>,
    pub drums: Told<DrumRack>,
    pub slices: Told<Slices>,
    pub play: PlayPos,
    pub scale: Option<Scale>,
}

/// A question of ours that Live did not answer yet.
#[derive(Clone, Copy, PartialEq)]
enum Ask {
    /// And the value that went out.
    Turn(What, f64),
    /// Back to the start value.
    Reset(What),
    /// And if it shall be on.
    Switch(Switch, bool),
    Own,
    /// The input of this track.
    Take(u64),
    Edit(Edit),
    Slide(Field),
    /// Our number of an edit of notes.
    Notes(u64),
    Scale,
    LookAtScale,
}

/// The own track gets our port as its input while the pads play it.
#[derive(Default)]
struct Take {
    want: Option<u64>,
    /// Live did it.
    has: bool,
    asked: Duration,
    /// Why not: said once.
    no: String,
    /// It records, or is about to.
    records: bool,
    /// Other tracks that sound with it, as Live names them.
    also: Value,
}

/// Answer to a question of a page or of the pads, by the number that [`Ctx::ask`] gave.
pub struct Answer {
    pub id: u64,
    pub data: Result<Value, Refused>,
}

/// News from Live for pages and pads.
pub enum News {
    /// This topic was heard, and it is in [`Ctx::set`].
    Topic(String),
    Answer(Answer),
}

pub struct Ctx {
    pub now: Duration,
    pub held: Held,
    /// The button of this track was pressed, and nothing else was meant with it.
    pub track_tapped: Option<(u64, Duration)>,
    pub kept: Kept,
    pub set: Set,
    /// Of the Push 2. None: it did not say yet.
    pub power: Option<Power>,
    /// How much it may show.
    pub stage: Stage,
    /// Live's beat between two answers. Runs only while `own.play` is on.
    pub clock: Clock,
    /// Top left pad: track and scene, from the start of the Set.
    place: (usize, usize),
    script: Script,
    version: String,
    own: Own,
    /// What was ours when Live went.
    aside: Option<Own>,
    turns: Turns<What>,
    asked: Vec<(u64, Ask)>,
    take: Take,
    /// What all layouts of Note share.
    pub playing: Playing,
    own_slot: slot::OwnSlot,
    /// As Live said last, without our changes.
    scale_told: Option<Scale>,
    /// Topics out of [`WANTED`] that are on.
    wanted: Vec<&'static str>,
    said: Option<(String, Duration)>,
    /// How often Live went or came. Another number: what Live called something before counts no more.
    pub times: u32,
    /// The drum pad that is picked: Live's number of its rack, and its note.
    pub drum_pad: Option<(u64, u8)>,
    /// It was picked here. Else it is the one that Live had when we came.
    pub drum_pad_ours: bool,
    /// For `Page::open`: the page was on the screen already.
    pub again: bool,
    left: bool,
    watch: Option<going::Watch>,
    pub(crate) clips: Clips,
    pub steps: Steps,
    edits: notes::NoteEdits,
    /// Live said then where the clip plays.
    played: Duration,
    transpose: Slide,
    velocity: Slide,
    /// The page of this button shall open.
    pub open: Option<Button>,
}

impl Ctx {
    pub fn new(saved: &Value) -> Self {
        let mut kept = Kept::new(saved);
        let place = (kept.number("track"), kept.number("scene"));
        kept.set("track", place.0);
        kept.set("scene", place.1);
        let (playing, steps) = (crate::pads::play::saved(&kept), crate::pads::steps::saved(&kept));
        Self {
            now: Duration::ZERO,
            held: Held::default(),
            track_tapped: None,
            kept,
            set: Set::default(),
            clock: Clock::default(),
            place,
            power: None,
            stage: Stage::default(),
            script: Script::new(NEEDS),
            version: String::new(),
            own: Own::start(),
            aside: None,
            turns: Turns::default(),
            asked: vec![],
            take: Take::default(),
            playing,
            own_slot: slot::OwnSlot::default(),
            scale_told: None,
            wanted: vec![],
            said: None,
            times: 0,
            drum_pad: None,
            drum_pad_ours: false,
            again: false,
            left: false,
            watch: None,
            clips: Clips::default(),
            steps,
            edits: notes::NoteEdits::default(),
            played: Duration::ZERO,
            transpose: Slide::default(),
            velocity: Slide::default(),
            open: None,
        }
    }

    /// Closes the page, if it is a passing one.
    pub fn leave(&mut self) {
        self.left = true;
    }

    pub(crate) fn left(&mut self) -> bool {
        std::mem::take(&mut self.left)
    }

    pub fn state(&self) -> State {
        self.script.state()
    }

    /// Of the Remote Script in Live.
    pub fn script_version(&self) -> &str {
        &self.version
    }

    /// Asks Live. Name what you mean by its number, never by its place: that can be another one by now. If Live says
    /// no and you do not take the answer, the screen says it.
    pub fn ask(&mut self, ns: &str, cmd: &str, more: Value) -> u64 {
        self.script.ask(ns, cmd, more)
    }

    fn ask_as(&mut self, what: Ask, ns: &str, cmd: &str, more: Value) {
        let id = self.script.ask(ns, cmd, more);
        self.asked.push((id, what));
    }

    /// One line on the screen for 3 s.
    pub fn say(&mut self, line: &str) {
        self.said = Some((model::ascii(line).to_ascii_uppercase(), self.now));
    }

    pub fn said(&self) -> Option<&str> {
        self.said.as_ref().filter(|s| self.now < s.1 + SAID).map(|s| s.0.as_str())
    }

    /// Live said no.
    pub fn say_no(&mut self, no: &Refused) {
        let line = match no.code.as_str() {
            "wrong_track_kind" => "THE PADS PLAY ONLY MIDI TRACKS".into(),
            "track_frozen" => "THE TRACK IS FROZEN".into(),
            "bad_routing" => "LIVE DOES NOT SEE THE PADS YET".into(),
            "param_disabled" => "LIVE HAS LOCKED THIS VALUE".into(),
            "no_clip" => "NO CLIP".into(),
            "cannot_arm" => "THIS TRACK CANNOT BE ARMED".into(),
            "refused" => "LIVE DOES NOT ALLOW THAT".into(),
            "recording" => "NOT WHILE THE CLIP RECORDS".into(),
            "busy" => "LIVE IS BUSY: TRY AGAIN".into(),
            "not_loadable" => "LIVE CANNOT LOAD THIS".into(),
            "not_a_drum_rack" => "THIS IS NO DRUM RACK".into(),
            "too_big" => "TOO MUCH AT ONCE".into(),
            "not_sliced" => "THE SIMPLER HAS NO SLICES".into(),
            "bad_arg" => "LIVE DOES NOT TAKE THIS VALUE".into(),
            "bad_pad" => "THE DRUM PAD IS EMPTY".into(),
            "gone" | "bad_track" | "bad_scene" | "bad_device" | "bad_param" | "bad_chain" => "IT IS NOT THERE ANY MORE".into(),
            code => format!("LIVE SAYS NO: {}", code.replace('_', " ")),
        };
        self.say(&line);
    }

    /// Top left pad: track and scene.
    pub fn place(&self) -> (usize, usize) {
        self.place
    }

    /// Moves the place, but not out of the Set. Before Live told us of the Set: stays.
    pub fn go(&mut self, tracks: isize, scenes: isize) {
        let w = &self.set.window;
        if w.total_tracks == 0 {
            return;
        }
        let to = |at: usize, by, all: usize| at.saturating_add_signed(by).min(all.saturating_sub(EIGHT));
        self.place = (to(self.place.0, tracks, w.total_tracks), to(self.place.1, scenes, w.total_scenes));
        self.kept.set("track", self.place.0);
        self.kept.set("scene", self.place.1);
    }

    /// The track that the pads play now, and Live hears them. None: they are silent.
    pub fn plays(&self) -> Option<u64> {
        self.take.want.filter(|_| self.take.has)
    }

    pub(crate) fn tick(&mut self) {
        if self.script.tick(self.now) {
            self.away();
        }
        self.look_for_made();
        self.look_for_gone();
        self.keep_together();
    }

    /// The Push 2 is gone. What is ours stays, for a loose cable.
    pub(crate) fn unplugged(&mut self) {
        self.held = Held::default();
        self.pedal_up();
        self.forget();
    }

    /// What Live said counts no more.
    fn forget(&mut self) {
        self.set = Set::default();
        self.clock = Clock::default();
        self.turns.clear();
        self.asked.clear();
        self.own.sent.clear();
        self.wanted.clear();
        self.clips = Clips::default();
        self.edits = notes::NoteEdits::default();
        self.steps.let_go();
        (self.transpose, self.velocity) = Default::default();
    }

    /// Live went or came: it can be another one, or another Set.
    fn away(&mut self) {
        self.put_aside();
        self.forget();
        (self.times, self.drum_pad, self.drum_pad_ours) = (self.times + 1, None, false);
        self.take = Take::default();
        (self.own_slot, self.playing.rack) = Default::default();
    }

    pub(crate) fn hear(&mut self, m: LiveMsg) -> Option<News> {
        if let LiveMsg::Up(v) = &m {
            self.version = model::ascii(v);
        }
        match self.script.hear(m, self.now) {
            Heard::Up | Heard::Lost => self.away(),
            Heard::Answer { id, data } => {
                let Some(i) = self.asked.iter().position(|a| a.0 == id) else {
                    return Some(News::Answer(Answer { id, data }));
                };
                let ask = self.asked.remove(i).1;
                self.answer(ask, data);
            }
            Heard::Topic { name, data } => {
                self.topic(&name, &data);
                return Some(News::Topic(name));
            }
            Heard::Nothing => {}
        }
        None
    }

    fn topic(&mut self, name: &str, data: &Value) {
        match name {
            "own.window" => {
                self.set.window = model::window(data);
                self.go(0, 0); // the Set can be smaller now
                self.look_for_own();
            }
            "tracks" => {
                self.hear_tracks(model::tracks(data));
                self.switch_again();
            }
            "transport" => {
                self.set.transport = model::transport(data);
                self.switch_again();
            }
            "own.track" => {
                self.hear_track(data);
                self.switch_again();
            }
            "own.clip" => self.hear_clip(data),
            // one that was on its way when we turned it off
            _ if !self.wanted.contains(&name) => {}
            "own.device" => {
                self.hear_device(data);
                self.switch_again();
            }
            "own.notes" => self.hear_notes(data),
            "own.drums" => {
                if let Some(new) = self.told(model::drums(data)) {
                    self.set.drums = new;
                }
            }
            "own.slices" => {
                if let Some(new) = self.told(model::slices(data)) {
                    self.set.slices = new;
                }
            }
            "own.play" => {
                let p = model::play(data);
                self.clock.heard(p.beat, p.tempo, p.playing, self.now);
                (self.set.play, self.played) = (p, self.now);
            }
            "scale" => self.hear_scale(data),
            _ => {}
        }
    }

    fn answer(&mut self, ask: Ask, data: Result<Value, Refused>) {
        if let Ask::Turn(what, _) = ask {
            self.turns.answered(what);
        }
        match (ask, data) {
            (Ask::Take(track), data) => {
                if let Ok(answer) = &data {
                    self.sounds_along(track, &answer["also"]);
                }
                self.taken(track, data.err());
            }
            (Ask::Edit(e), data) => self.edited(e, data),
            (Ask::Notes(n), data) => self.notes_edited(n, data),
            (Ask::Slide(f), data) => self.slid(f, data.err()),
            (Ask::Turn(what @ (What::Clip(..) | What::RecordQuantize), _), Err(no)) => {
                self.turns.retain(|w| w != what); // back to what Live has
                self.say_no(&no);
            }
            (Ask::Scale, data) => self.scale_changed(data.err()),
            (Ask::LookAtScale, data) => data.iter().for_each(|d| self.hear_scale(d)),
            (Ask::Own, Ok(_)) | (Ask::Switch(..), Ok(_)) => {}
            (Ask::Turn(what, v), Ok(answer)) => self.took(what, v, &answer),
            (Ask::Reset(what), Ok(answer)) => self.was_reset(what, &answer),
            (Ask::Own, Err(no)) => crate::log(format_args!("own.set: {}", no.code)),
            (ask, Err(no)) => {
                match ask {
                    Ask::Switch(what, on) => self.set_switch(what, !on),
                    Ask::Turn(What::Param(id), _) | Ask::Reset(What::Param(id))
                        if matches!(no.code.as_str(), "bad_param" | "bad_device") =>
                    {
                        if self.param(What::Param(id)).is_some() && self.lose_device() {
                            return;
                        }
                    }
                    _ => {}
                }
                self.say_no(&no);
            }
        }
    }

    /// All that goes to Live now. `on`: a Push 2 is there. `topics`: what page and pads need, out of [`WANTED`].
    pub(crate) fn send(&mut self, on: bool, topics: &[&'static str], plays: Option<u64>) -> Vec<ToLive> {
        debug_assert!(topics.iter().all(|t| WANTED.contains(t)), "{topics:?}");
        let device = self.needs_device();
        let on_now = |t: &&'static str| on && (topics.contains(t) || device && **t == *"own.device");
        if self.state() == State::Ready {
            for t in WANTED.iter().filter(|t| !on_now(t) && self.wanted.contains(t)) {
                match *t {
                    // what we do not hear of can be another one by now: no knob before Live said it
                    "own.device" => self.set.device = Told::Waiting,
                    "own.notes" => self.set.notes = Told::Waiting,
                    "own.drums" => self.set.drums = Told::Waiting,
                    "own.slices" => self.set.slices = Told::Waiting,
                    "own.play" => (self.set.play, self.clock) = Default::default(),
                    _ => {}
                }
            }
            self.wanted = WANTED.into_iter().filter(|t| on_now(t)).collect();
            if on {
                self.send_notes(); // can ask for them again
                self.send_own();
            }
            let all: Vec<_> = ALWAYS.iter().map(|t| (*t, on)).chain(WANTED.iter().map(|t| (*t, on_now(t)))).collect();
            self.script.topics(&all);
            if on {
                self.send_turns();
                self.send_slides();
            }
            self.send_take(plays.filter(|_| on), on);
        }
        self.script.take()
    }
}
