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
    pub chains: Vec<Chain>,
    pub drums: bool,
    pub macros: usize,
    /// The rack and the chain it is in.
    pub parent: Option<(u64, u64)>,
    /// All in the same chain, with this one.
    pub siblings: Vec<OnTrack>,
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
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn grid_by_scene_and_track() {
        let clip = |id: u64, state: &str| {
            let mut c = json!({"id": id, "name": "x", "color": id, "playing": false, "triggered": false, "recording": false});
            c[state] = true.into();
            c
        };
        // a clip that plays and is started again is both
        let mut again = clip(8, "triggered");
        again["playing"] = true.into();
        let v = json!({
            "track": 30, "scene": 50,
            "tracks": [{"id": 1, "name": "a", "color": 1, "playing": 50, "fired": -1}, {"id": 2, "name": "b", "color": 2}],
            "scenes": [{"id": 3, "name": "", "color": 0}, {"id": 4, "name": "", "color": 0}, {"id": 5}],
            "grid": [[clip(7, "playing"), null], [false, again], [clip(9, "recording"), clip(10, "midi")]],
            "total_tracks": 32, "total_scenes": 53
        });
        let w = window(&v);
        assert_eq!((w.total_tracks, w.total_scenes, w.tracks.len(), w.scenes.len()), (32, 53, 2, 3));
        let at = |track, scene| w.slot(track, scene).and_then(Slot::clip).map(|c| (c.id, c.play));
        assert_eq!((at(30, 50), at(31, 50)), (Some((7, Play::Playing)), None));
        assert_eq!((at(30, 51), at(31, 51)), (None, Some((8, Play::Queued))));
        assert_eq!((at(30, 52), at(31, 52)), (Some((9, Play::Recording)), Some((10, Play::Stopped))));
        assert_eq!((w.slot(31, 50), w.slot(30, 51)), (Some(&Slot::Empty), Some(&Slot::NoStop)));
        for outside in [w.slot(29, 50), w.slot(32, 50), w.slot(30, 49), w.slot(30, 53)] {
            assert_eq!(outside, None);
        }
        assert_eq!((w.column(31).unwrap().id, w.row(52).unwrap().id, w.column(0)), (2, 5, None));
        assert_eq!((w.tracks[0].playing, w.tracks[0].fired), (Some(50), None));
    }

    fn cutoff() -> Value {
        json!({"id": 12, "i": 3, "name": "Cutoff", "v": 0.5, "min": 0.0, "max": 1.0, "default": 1.0, "display": "  1.2 kHz",
               "quantized": false, "auto": 2, "enabled": false})
    }

    #[test]
    fn a_device_in_a_rack_with_the_way_to_it() {
        let mut whole = cutoff();
        whole["quantized"] = true.into();
        let d = device(&json!({
            "id": 5, "name": "Serum 2", "class": "PluginDevice", "on": true, "track": 4,
            "path": [{"id": 3, "name": "Rack"}, {"id": 4, "name": "A"}], "params": [cutoff(), whole],
            "chains": [{"id": 6, "name": "A", "color": 1, "mute": true, "solo": false, "devices": [{"id": 7, "name": "EQ", "on": false}]}],
            "drums": false, "macros": 8, "parent": {"device_id": 3, "chain_id": 4}, "siblings": [{"id": 5, "name": "Serum 2", "on": true}]
        }))
        .unwrap();
        assert_eq!((d.id, d.name.as_str(), d.on, d.macros, d.parent), (5, "Serum 2", true, 8, Some((3, 4))));
        assert_eq!(d.path, [(3, "Rack".into()), (4, "A".into())]);
        let p = &d.params[0];
        assert_eq!((p.id, p.index, p.name.as_str(), p.text.as_str(), p.enabled), (12, 3, "Cutoff", "1.2 kHz", false));
        assert_eq!((p.default, p.auto, p.whole, d.params[1].whole), (Some(1.), 2, false, true));
        assert_eq!((d.chains[0].id, d.chains[0].mute, d.chains[0].devices[0].on), (6, true, false));
        assert_eq!(d.siblings.len(), 1);
        assert_eq!(device(&json!({"id": 5, "parent": null})).unwrap().parent, None);
        assert_eq!(device(&Value::Null), None);
    }

    #[test]
    fn the_devices_of_the_own_track() {
        let t =
            own_track(&json!({"id": 9, "kind": "midi", "name": "3-Bläser", "playing_slot": 2, "fired_slot": -1, "clip_id": 44, "drum_rack": 1,
            "devices": [{"id": 1, "name": "Bläser", "class": "x", "on": true, "chains": 0, "drums": true}, {}]}))
            .unwrap();
        assert_eq!((t.id, t.name.as_str(), t.playing_slot, t.fired_slot, t.clip), (9, "3-Blaser", Some(2), None, Some(44)));
        assert_eq!(
            t.devices.iter().map(|d| (d.id, d.name.as_str(), d.drums)).collect::<Vec<_>>(),
            [(1, "Blaser", true), (0, "", false)]
        );
        assert_eq!(t.drum_rack, Some(1));
        assert_eq!((own_track(&Value::Null), own_track(&json!({"clip_id": null})).unwrap().clip), (None, None));
    }

    #[test]
    fn a_clip_says_only_what_it_has() {
        let c =
            clip(&json!({"id": 44, "midi": true, "length": 4.0, "looping": true, "loop_end": 4.0, "signature": [3, 4]})).unwrap();
        assert_eq!((c.id, c.midi, c.loop_end, c.signature, c.warping, c.gain), (44, true, 4., (3, 4), None, None));
        let c =
            clip(&json!({"id": 44, "midi": false, "warping": true, "gain": 0.4, "gain_text": "0.0 dB", "pitch": -3})).unwrap();
        assert_eq!((c.warping, c.gain, c.gain_text.as_str(), c.pitch), (Some(true), Some(0.4), "0.0 dB", Some(-3.)));
    }

    /// Live has no end for a clip that it records, and says a number for two years.
    #[test]
    fn a_clip_that_is_recorded_has_no_end() {
        let c = clip(
            &json!({"id": 1, "recording": true, "length": 63_072_000.0, "loop_start": 8.0, "loop_end": 63_072_000.0, "end": 4.0}),
        )
        .unwrap();
        assert_eq!((c.endless, c.loop_end, c.end, c.length), (true, 8., 4., 0.));
        let c = clip(&json!({"id": 1, "length": 4.0, "loop_end": 4.0, "end": 4.0})).unwrap();
        assert_eq!((c.endless, c.loop_end), (false, 4.));
    }

    #[test]
    fn notes_and_the_place_in_the_clip() {
        let n = notes(&json!({"clip_id": 44, "from": 0, "to": 16, "more": true, "notes": [[7, 60, 0.5, 0.25, 100, false, 0.5], [8, 200, 0, 1, 1]]}))
            .unwrap();
        let first = Note { id: 7, pitch: 60, start: 0.5, length: 0.25, velocity: 100., mute: false, chance: 0.5 };
        assert_eq!((n.clip, n.to, n.more, n.notes), (44, 16., true, vec![first]));
        let p = play(&json!({"playing": true, "beat": 17.5, "tempo": 120.0, "pos": 1.5}));
        assert_eq!(p, PlayPos { playing: true, beat: 17.5, tempo: 120., pos: Some(1.5) });
        assert_eq!(play(&json!({"playing": false, "pos": null})).pos, None);
    }
}
