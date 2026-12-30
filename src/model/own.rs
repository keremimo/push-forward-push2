//! The topics `own.*`: what belongs to the Push 2. Live's number (`id`) says which one it is, wherever it moves.

use super::{Param, color, count, id, list, param, sends, text, yes};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Play {
    Stopped,
    Playing,
    Queued,
    Recording,
}

/// A part of the Set. All lists start at `track` and `scene`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Window {
    pub track: usize,
    pub scene: usize,
    pub total_tracks: usize,
    pub total_scenes: usize,
    pub tracks: Vec<Column>,
    pub scenes: Vec<Row>,
    /// By scene, then by track.
    pub grid: Vec<Vec<Slot>>,
}

impl Window {
    /// By their number in the whole Set. None: not in this part.
    pub fn column(&self, track: usize) -> Option<&Column> {
        self.tracks.get(track.checked_sub(self.track)?)
    }

    pub fn row(&self, scene: usize) -> Option<&Row> {
        self.scenes.get(scene.checked_sub(self.scene)?)
    }

    pub fn slot(&self, track: usize, scene: usize) -> Option<&Slot> {
        self.grid.get(scene.checked_sub(self.scene)?)?.get(track.checked_sub(self.track)?)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Column {
    pub id: u64,
    pub name: String,
    pub color: u32,
    pub kind: String,
    /// Scenes.
    pub playing: Option<usize>,
    pub fired: Option<usize>,
    pub arm: bool,
    pub mute: bool,
    pub solo: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub id: u64,
    pub name: String,
    pub color: u32,
    pub triggered: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slot {
    Empty,
    /// Empty, and a scene that starts does not stop its track.
    NoStop,
    Clip(SlotClip),
}

impl Slot {
    pub fn clip(&self) -> Option<&SlotClip> {
        if let Self::Clip(c) = self { Some(c) } else { None }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SlotClip {
    pub id: u64,
    pub name: String,
    pub color: u32,
    pub play: Play,
    pub midi: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct OwnTrack {
    pub id: u64,
    pub kind: String,
    pub name: String,
    pub color: u32,
    pub devices: Vec<OnTrack>,
    /// Scenes.
    pub playing_slot: Option<usize>,
    pub fired_slot: Option<usize>,
    /// The clip that plays.
    pub clip: Option<u64>,
    /// The first one, also in a rack.
    pub drum_rack: Option<u64>,
    /// As in `tracks`, but here Live says their numbers.
    pub volume: Option<Param>,
    pub pan: Option<Param>,
    pub sends: Vec<Param>,
}

/// A device in a list: on the track, in a chain, or beside the own one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OnTrack {
    pub id: u64,
    pub name: String,
    pub class: String,
    /// As Live counts: 1 instrument, 2 audio effect, 4 MIDI effect. 0: it did not say.
    pub kind: u8,
    pub on: bool,
    pub chains: usize,
    pub drums: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Device {
    pub id: u64,
    pub name: String,
    pub class: String,
    /// As in [`OnTrack`].
    pub kind: u8,
    pub on: bool,
    /// From the track down to this one: rack, chain, rack, chain, by number and name. Empty: it is on the track itself.
    pub path: Vec<(u64, String)>,
    pub params: Vec<Param>,
    /// As Live's own Push has them. Empty: it has none for this device.
    pub banks: Vec<Bank>,
    pub chains: Vec<Chain>,
    pub drums: bool,
    pub macros: usize,
    /// The rack and the chain it is in.
    pub parent: Option<(u64, u64)>,
    /// All in the same chain, with this one.
    pub siblings: Vec<OnTrack>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bank {
    pub name: String,
    /// Live's number of the parameter at each knob. None: nothing is there.
    pub params: [Option<u64>; 8],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chain {
    pub id: u64,
    pub name: String,
    pub color: u32,
    pub mute: bool,
    pub solo: bool,
    pub devices: Vec<OnTrack>,
}

/// None: the clip does not have it. Times are in beats.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OwnClip {
    pub id: u64,
    pub scene: Option<usize>,
    pub name: String,
    pub color: u32,
    pub midi: bool,
    pub length: f64,
    pub looping: bool,
    pub loop_start: f64,
    pub loop_end: f64,
    pub start: f64,
    pub end: f64,
    pub signature: (u8, u8),
    pub launch_mode: usize,
    pub launch_quantization: usize,
    pub legato: bool,
    pub muted: bool,
    pub playing: bool,
    pub recording: bool,
    pub overdub: bool,
    /// Live records it: nobody knows its end. `length` is 0 then, and the loop has none.
    pub endless: bool,
    /// For any parameter.
    pub automation: bool,
    pub warping: Option<bool>,
    pub warp_mode: Option<usize>,
    pub gain: Option<f64>,
    pub gain_text: String,
    pub pitch: Option<f64>,
    pub fine: Option<f64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayPos {
    pub playing: bool,
    pub beat: f64,
    pub tempo: f64,
    /// In the own clip.
    pub pos: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Notes {
    /// Its clip.
    pub clip: u64,
    pub from: f64,
    pub to: f64,
    pub notes: Vec<Note>,
    /// There are more than Live tells.
    pub more: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Note {
    pub id: u64,
    pub pitch: u8,
    pub start: f64,
    pub length: f64,
    pub velocity: f64,
    pub mute: bool,
    /// 0 to 1.
    pub chance: f64,
}

impl OwnClip {
    /// Beats of a bar.
    pub fn bar(&self) -> f64 {
        4. * f64::from(self.signature.0) / f64::from(self.signature.1)
    }
}

/// Live says -1 (or -2) for none.
fn slot(v: &Value) -> Option<usize> {
    usize::try_from(v.as_u64()?).ok()
}

fn number(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.)
}

fn some_id(v: &Value) -> Option<u64> {
    v.as_u64().filter(|n| *n != 0)
}

pub fn window(v: &Value) -> Window {
    let column = |t: &Value| Column {
        id: id(t),
        name: text(&t["name"]),
        color: color(&t["color"]),
        kind: text(&t["kind"]),
        playing: slot(&t["playing"]),
        fired: slot(&t["fired"]),
        arm: yes(&t["arm"]),
        mute: yes(&t["mute"]),
        solo: yes(&t["solo"]),
    };
    let row = |s: &Value| Row { id: id(s), name: text(&s["name"]), color: color(&s["color"]), triggered: yes(&s["triggered"]) };
    let cell = |c: &Value| match c {
        Value::Object(_) => Slot::Clip(SlotClip {
            id: id(c),
            name: text(&c["name"]),
            color: color(&c["color"]),
            play: match () {
                () if yes(&c["recording"]) => Play::Recording,
                () if yes(&c["triggered"]) => Play::Queued,
                () if yes(&c["playing"]) => Play::Playing,
                () => Play::Stopped,
            },
            midi: yes(&c["midi"]),
        }),
        Value::Bool(false) => Slot::NoStop,
        _ => Slot::Empty,
    };
    Window {
        track: count(&v["track"]),
        scene: count(&v["scene"]),
        total_tracks: count(&v["total_tracks"]),
        total_scenes: count(&v["total_scenes"]),
        tracks: list(&v["tracks"]).iter().map(column).collect(),
        scenes: list(&v["scenes"]).iter().map(row).collect(),
        grid: list(&v["grid"]).iter().map(|row| list(row).iter().map(cell).collect()).collect(),
    }
}

fn device_kind(v: &Value) -> u8 {
    v["type"].as_u64().unwrap_or(0).min(9) as u8
}

fn on_track(v: &Value) -> OnTrack {
    OnTrack {
        id: id(v),
        name: text(&v["name"]),
        class: text(&v["class"]),
        kind: device_kind(v),
        on: v["on"].as_bool() != Some(false),
        chains: count(&v["chains"]),
        drums: yes(&v["drums"]),
    }
}

/// None: there is none. So in all that follow.
pub fn own_track(v: &Value) -> Option<OwnTrack> {
    v.is_object().then(|| OwnTrack {
        id: id(v),
        kind: text(&v["kind"]),
        name: text(&v["name"]),
        color: color(&v["color"]),
        devices: list(&v["devices"]).iter().map(on_track).collect(),
        playing_slot: slot(&v["playing_slot"]),
        fired_slot: slot(&v["fired_slot"]),
        clip: some_id(&v["clip_id"]),
        drum_rack: some_id(&v["drum_rack"]),
        volume: param(&v["volume"]),
        pan: param(&v["pan"]),
        sends: sends(&v["sends"]),
    })
}

/// In it are places in Live's list, and we leave out some of that list: so by number from here on.
fn bank(v: &Value, params: &[Value]) -> Bank {
    let at = |n: usize| {
        let place = usize::try_from(v["params"].get(n)?.as_u64()?).ok()?;
        param(params.get(place)?).map(|p| p.id)
    };
    Bank { name: text(&v["name"]), params: std::array::from_fn(at) }
}

pub fn device(v: &Value) -> Option<Device> {
    let chain = |c: &Value| Chain {
        id: id(c),
        name: text(&c["name"]),
        color: color(&c["color"]),
        mute: yes(&c["mute"]),
        solo: yes(&c["solo"]),
        devices: list(&c["devices"]).iter().map(on_track).collect(),
    };
    v.is_object().then(|| Device {
        id: id(v),
        name: text(&v["name"]),
        class: text(&v["class"]),
        kind: device_kind(v),
        on: v["on"].as_bool() != Some(false),
        path: list(&v["path"]).iter().map(|p| (id(p), text(&p["name"]))).collect(),
        params: list(&v["params"]).iter().filter_map(param).collect(),
        banks: list(&v["banks"]).iter().map(|b| bank(b, list(&v["params"]))).collect(),
        chains: list(&v["chains"]).iter().map(chain).collect(),
        drums: yes(&v["drums"]),
        macros: count(&v["macros"]),
        parent: some_id(&v["parent"]["device_id"]).zip(some_id(&v["parent"]["chain_id"])),
        siblings: list(&v["siblings"]).iter().map(on_track).collect(),
    })
}

pub fn clip(v: &Value) -> Option<OwnClip> {
    // Live says 63 072 000 while it records. No loop of ours may run so far
    const ENDLESS: f64 = 1e6;
    let beats = |i: usize| v["signature"][i].as_u64().map_or(4, |n| n.clamp(1, 99) as u8);
    let end = |name: &str, or: &str| Some(number(&v[name])).filter(|n| *n < ENDLESS).unwrap_or_else(|| number(&v[or]));
    v.is_object().then(|| OwnClip {
        id: id(v),
        scene: slot(&v["scene"]),
        name: text(&v["name"]),
        color: color(&v["color"]),
        midi: yes(&v["midi"]),
        length: end("length", ""),
        looping: yes(&v["looping"]),
        loop_start: number(&v["loop_start"]),
        loop_end: end("loop_end", "loop_start"),
        start: number(&v["start"]),
        end: end("end", "start"),
        signature: (beats(0), beats(1)),
        launch_mode: count(&v["launch_mode"]),
        launch_quantization: count(&v["launch_quantization"]),
        legato: yes(&v["legato"]),
        muted: yes(&v["muted"]),
        playing: yes(&v["playing"]),
        recording: yes(&v["recording"]),
        overdub: yes(&v["overdub"]),
        endless: number(&v["loop_end"]) >= ENDLESS || number(&v["length"]) >= ENDLESS,
        automation: yes(&v["automation"]),
        warping: v["warping"].as_bool(),
        warp_mode: slot(&v["warp_mode"]),
        gain: v["gain"].as_f64(),
        gain_text: text(&v["gain_text"]),
        pitch: v["pitch"].as_f64(),
        fine: v["fine"].as_f64(),
    })
}

pub fn play(v: &Value) -> PlayPos {
    PlayPos { playing: yes(&v["playing"]), beat: number(&v["beat"]), tempo: number(&v["tempo"]), pos: v["pos"].as_f64() }
}

pub fn notes(v: &Value) -> Option<Notes> {
    let note = |n: &Value| {
        Some(Note {
            id: n[0].as_u64()?,
            pitch: u8::try_from(n[1].as_u64()?).ok().filter(|p| *p < 128)?,
            start: n[2].as_f64()?,
            length: n[3].as_f64()?,
            velocity: number(&n[4]),
            mute: yes(&n[5]),
            chance: n[6].as_f64().unwrap_or(1.),
        })
    };
    v.is_object().then(|| Notes {
        clip: count(&v["clip_id"]) as u64,
        from: number(&v["from"]),
        to: number(&v["to"]),
        notes: list(&v["notes"]).iter().filter_map(note).collect(),
        more: yes(&v["more"]),
    })
}

#[cfg(test)]
mod tests;
