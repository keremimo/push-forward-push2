//! What Live says, as our own types. What is missing or odd gives something empty, never a panic.

mod ascii;
mod drums;
mod folder;
mod own;
mod scales;

pub use ascii::ascii;
pub use drums::{DrumPad, DrumRack, Slices, drums, slices};
pub use folder::{Folder, Line, folder};
pub use own::*;
pub use scales::SCALES;

use serde_json::Value;

/// A value that a knob can turn.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Param {
    /// Live's number of it, 0 if it has none: a mixer does not say.
    pub id: u64,
    /// Its place in the device, or in the row of sends.
    pub index: usize,
    pub name: String,
    pub v: f64,
    pub min: f64,
    pub max: f64,
    pub default: Option<f64>,
    /// Live's own words for the value.
    pub text: String,
    /// Only whole values, such as Off and On.
    pub whole: bool,
    pub enabled: bool,
    /// Automation: 0 none, 1 plays, 2 overridden.
    pub auto: u8,
    /// The names of whole values, the first is that of `min`. Can be empty.
    pub items: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Track {
    pub id: u64,
    /// `midi`, `audio`, `group`, `return` or `master`.
    pub kind: String,
    pub name: String,
    pub color: u32,
    pub mute: bool,
    pub solo: bool,
    pub arm: bool,
    pub can_arm: bool,
    /// Its tracks are hidden in Live. None: it is no group.
    pub folded: Option<bool>,
    /// None: has no mixer.
    pub volume: Option<Param>,
    pub pan: Option<Param>,
    pub sends: Vec<Param>,
}

/// Topic `tracks`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tracks {
    pub tracks: Vec<Track>,
    pub returns: Vec<Track>,
    pub master: Option<Track>,
    /// Live's number of the one that is selected on the Push 3.
    pub selected: Option<u64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Transport {
    pub playing: bool,
    pub tempo: f64,
    pub metronome: bool,
    pub session_record: bool,
    pub record_mode: bool,
    /// Session automation is recorded.
    pub automation: bool,
    /// Beats of a bar of the Set. 0: not known.
    pub bar: f64,
    /// Live's list, 0 is off.
    pub record_quantize: usize,
    /// 0 none, then 1, 2 and 4 bars.
    pub count_in: usize,
    /// 0 to 1.
    pub swing: f64,
}

/// Topic `scale`: of the whole Set.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scale {
    /// 0 is C.
    pub root: u8,
    pub name: String,
    /// Half tones over the root.
    pub steps: Vec<u8>,
    pub in_key: bool,
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

fn yes(v: &Value) -> bool {
    v.as_bool() == Some(true)
}

fn text(v: &Value) -> String {
    ascii(v.as_str().unwrap_or_default())
}

fn color(v: &Value) -> u32 {
    v.as_u64().unwrap_or(0) as u32 & 0xFF_FFFF
}

fn count(v: &Value) -> usize {
    v.as_u64().and_then(|n| usize::try_from(n).ok()).unwrap_or(0)
}

fn id(v: &Value) -> u64 {
    v["id"].as_u64().unwrap_or(0)
}

/// None: no value, or no range to turn it in. Also the answer of `device.set_param`.
pub fn param(v: &Value) -> Option<Param> {
    let (min, max) = (v["min"].as_f64()?, v["max"].as_f64()?);
    if max <= min {
        return None;
    }
    Some(Param {
        id: id(v),
        index: count(&v["i"]),
        name: text(&v["name"]),
        v: v["v"].as_f64()?.clamp(min, max),
        min,
        max,
        default: v["default"].as_f64(),
        text: text(&v["display"]).trim().into(), // some plugins fill it up with spaces
        whole: yes(&v["quantized"]),
        enabled: v["enabled"].as_bool() != Some(false), // a mixer does not say
        auto: v["auto"].as_u64().unwrap_or(0).min(2) as u8,
        items: list(&v["items"]).iter().map(text).collect(),
    })
}

fn track(v: &Value) -> Track {
    Track {
        id: id(v),
        kind: text(&v["kind"]),
        name: text(&v["name"]),
        color: color(&v["color"]),
        mute: yes(&v["mute"]),
        solo: yes(&v["solo"]),
        arm: yes(&v["arm"]),
        can_arm: v["can_arm"].as_bool() != Some(false) && !matches!(v["kind"].as_str(), Some("return" | "master")),
        folded: yes(&v["foldable"]).then(|| yes(&v["folded"])),
        volume: param(&v["volume"]),
        pan: param(&v["pan"]),
        sends: sends(&v["sends"]),
    }
}

fn sends(v: &Value) -> Vec<Param> {
    list(v).iter().enumerate().filter_map(|(index, s)| Some(Param { index, ..param(s)? })).collect()
}

pub fn tracks(v: &Value) -> Tracks {
    let all = |v: &Value| list(v).iter().map(track).collect::<Vec<_>>();
    let mut t = Tracks {
        tracks: all(&v["tracks"]),
        returns: all(&v["returns"]),
        master: v["master"].is_object().then(|| track(&v["master"])),
        selected: None,
    };
    let selected = match &v["selected"] {
        Value::String(s) if s == "master" => t.master.as_ref(),
        Value::String(s) => s.strip_prefix("return:").and_then(|n| t.returns.get(n.parse::<usize>().ok()?)),
        n => n.as_u64().and_then(|n| t.tracks.get(usize::try_from(n).ok()?)),
    };
    t.selected = selected.map(|t| t.id);
    t
}

/// Topic `transport`.
pub fn transport(v: &Value) -> Transport {
    Transport {
        playing: yes(&v["playing"]),
        tempo: v["tempo"].as_f64().unwrap_or(0.),
        metronome: yes(&v["metronome"]),
        session_record: yes(&v["session_record"]),
        record_mode: yes(&v["record_mode"]),
        automation: yes(&v["automation"]),
        bar: v["signature"][0].as_f64().zip(v["signature"][1].as_f64()).map_or(0., |(n, d)| 4. * n / d.max(1.)),
        record_quantize: count(&v["record_quantize"]),
        count_in: count(&v["count_in"]),
        swing: v["swing"].as_f64().unwrap_or(0.).clamp(0., 1.),
    }
}

/// None: this Live has no scale.
pub fn scale(v: &Value) -> Option<Scale> {
    let steps = list(&v["intervals"]).iter().filter_map(|n| u8::try_from(n.as_u64()?).ok()).collect();
    let root = (v["root"].as_u64()? % 12) as u8;
    Some(Scale { root, name: text(&v["name"]), steps, in_key: yes(&v["mode"]) })
}

/// As Live writes it: 60 is C3.
pub fn note_name(note: u8) -> String {
    const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    format!("{}{}", NAMES[usize::from(note % 12)], i16::from(note / 12) - 2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn tracks_with_and_without_a_mixer() {
        let v = json!({
            "tracks": [
                {"ref": 0, "id": 71, "name": "1-Bläser", "kind": "midi", "color": 0xFF4032, "mute": true, "solo": false,
                 "volume": {"v": 0.85, "min": 0.0, "max": 1.0, "display": "0.0 dB"},
                 "pan": {"v": 0.0, "min": -1.0, "max": 1.0, "display": "C"},
                 "sends": [{}, {"v": 0.0, "min": 0.0, "max": 1.0, "display": "-inf dB"}]},
                {"ref": 1, "id": 72, "name": "2-MIDI", "kind": "midi", "color": 0, "solo": true}
            ],
            "returns": [{"ref": "return:0", "id": 73, "name": "A-Reverb", "kind": "return", "color": 1}], "selected": 0,
            "master": {"ref": "master", "id": 74, "name": "Main", "kind": "master", "color": 5,
                       "volume": {"v": 0.5, "min": 0.0, "max": 1.0, "display": "-14.0 dB"},
                       "pan": {"v": 0.0, "min": -1.0, "max": 1.0, "display": "C"}, "sends": []}
        });
        let t = tracks(&v);
        assert_eq!((t.tracks.len(), t.returns.len()), (2, 1));
        let one = &t.tracks[0];
        assert_eq!((one.name.as_str(), one.color, one.mute, one.solo), ("1-Blaser", 0xFF4032, true, false));
        assert_eq!((one.id, one.kind.as_str()), (71, "midi"));
        let volume = one.volume.as_ref().unwrap();
        assert_eq!((volume.v, volume.min, volume.max, volume.text.as_str()), (0.85, 0., 1., "0.0 dB"));
        assert!(volume.enabled && !volume.whole);
        assert_eq!(one.pan.as_ref().unwrap().min, -1.);
        assert_eq!((one.sends.len(), one.sends[0].index), (1, 1)); // the number that Live knows it by
        let two = &t.tracks[1];
        assert_eq!((&two.volume, &two.pan, two.sends.len(), two.solo), (&None, &None, 0, true));
        assert_eq!(t.master.unwrap().volume.unwrap().text, "-14.0 dB");
        assert_eq!(t.selected, Some(71));
        for (selected, id) in [(json!("return:0"), Some(73)), (json!("master"), Some(74)), (json!("return:9"), None)] {
            let mut v = v.clone();
            v["selected"] = selected;
            assert_eq!(tracks(&v).selected, id);
        }
    }

    #[test]
    fn the_transport() {
        let v = json!({"playing": true, "tempo": 128.5, "metronome": true, "record_mode": false, "session_record": true,
            "automation": true, "signature": [6, 8], "record_quantize": 5, "count_in": 2, "swing": 0.5});
        let (tempo, bar, record_quantize, count_in) = (128.5, 3., 5, 2);
        let want = Transport {
            playing: true,
            tempo,
            metronome: true,
            session_record: true,
            record_mode: false,
            automation: true,
            bar,
            record_quantize,
            count_in,
            swing: 0.5,
        };
        assert_eq!(transport(&v), want);
    }

    #[test]
    fn the_scale() {
        let v = json!({"supported": true, "root": 2, "name": "Major", "intervals": [0, 2, 4], "mode": true});
        assert_eq!(scale(&v), Some(Scale { root: 2, name: "Major".into(), steps: vec![0, 2, 4], in_key: true }));
        assert_eq!(scale(&json!({"supported": false})), None);
    }

    #[test]
    fn odd_answers_give_something_empty() {
        for v in [Value::Null, json!([]), json!("x"), json!({"tracks": 3, "grid": [1, [2]], "params": [{}, 5], "notes": [1, []]})]
        {
            assert_eq!(transport(&v), Transport::default());
            assert_eq!(tracks(&v), Tracks::default());
            assert!(device(&v).is_none_or(|d| d.params.is_empty()));
            assert!(window(&v).grid.iter().flatten().all(|s| s.clip().is_none()));
            assert!(own_track(&v).is_none_or(|t| t.devices.is_empty()));
            assert!(notes(&v).is_none_or(|n| n.notes.is_empty()));
            assert_eq!((scale(&v), play(&v)), (None, PlayPos::default()));
            clip(&v);
        }
    }
}
