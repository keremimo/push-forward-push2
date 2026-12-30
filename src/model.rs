//! What Live says, as our own types. What is missing or odd gives something empty, never a panic.

use serde_json::Value;

/// A value that a knob can turn.
#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    /// Live's number of it in the device.
    pub index: usize,
    pub name: String,
    pub v: f64,
    pub min: f64,
    pub max: f64,
    /// Live's own words for the value.
    pub text: String,
    /// Only whole values, such as Off and On.
    pub whole: bool,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub name: String,
    pub color: u32,
    pub mute: bool,
    pub solo: bool,
    /// None: has no mixer.
    pub volume: Option<Param>,
    pub pan: Option<Param>,
    pub sends: Vec<Param>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Play {
    Stopped,
    Playing,
    Queued,
    Recording,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clip {
    pub color: u32,
    pub play: Play,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Grid {
    /// By scene, then by track.
    pub cells: Vec<Vec<Option<Clip>>>,
    pub scenes: usize,
    pub tracks: usize,
    /// The Set has more than Live tells us.
    pub more: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Transport {
    pub playing: bool,
    pub tempo: f64,
    pub metronome: bool,
    pub session_record: bool,
    pub record_mode: bool,
}

/// The device that is selected on the Push 3.
#[derive(Clone, Debug, PartialEq)]
pub struct Selected {
    pub track: usize,
    pub device: usize,
    pub name: String,
    pub params: Vec<Param>,
}

pub const NO_DEVICE: &str = "NO DEVICE";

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

/// None: no value, or no range to turn it in. Also the answer of `device.set_param`.
pub fn param(v: &Value) -> Option<Param> {
    let (min, max) = (v["min"].as_f64()?, v["max"].as_f64()?);
    if max <= min {
        return None;
    }
    Some(Param {
        index: count(&v["i"]),
        name: text(&v["name"]),
        v: v["v"].as_f64()?.clamp(min, max),
        min,
        max,
        text: text(&v["display"]).trim().into(), // some plugins fill it up with spaces
        whole: yes(&v["quantized"]),
        enabled: v["enabled"].as_bool() != Some(false), // a mixer does not say
    })
}

fn track(v: &Value) -> Track {
    Track {
        name: text(&v["name"]),
        color: color(&v["color"]),
        mute: yes(&v["mute"]),
        solo: yes(&v["solo"]),
        volume: param(&v["volume"]),
        pan: param(&v["pan"]),
        sends: list(&v["sends"]).iter().enumerate().filter_map(|(index, s)| Some(Param { index, ..param(s)? })).collect(),
    }
}

/// Topic `tracks`: all tracks, and the master.
pub fn tracks(v: &Value) -> (Vec<Track>, Option<Track>) {
    (list(&v["tracks"]).iter().map(track).collect(), v["master"].is_object().then(|| track(&v["master"])))
}

/// Topic `tracks` too: the track that is selected on the Push 3. None: a return track or the master.
pub fn selected_track(v: &Value) -> Option<usize> {
    usize::try_from(v["selected"].as_u64()?).ok()
}

/// Topic `session`.
pub fn grid(v: &Value) -> Grid {
    let clip = |c: &Value| {
        c.is_array().then(|| Clip {
            color: color(&c[0]),
            play: match c[2].as_u64() {
                Some(1) => Play::Playing,
                Some(2) => Play::Queued,
                Some(3) => Play::Recording,
                _ => Play::Stopped,
            },
        })
    };
    let (scenes, tracks) = (list(&v["scenes"]).len(), list(&v["tracks"]).len());
    Grid {
        cells: list(&v["grid"]).iter().map(|row| list(row).iter().map(clip).collect()).collect(),
        scenes,
        tracks,
        more: count(&v["total_scenes"]) > scenes || count(&v["total_tracks"]) > tracks,
    }
}

/// Topic `transport`.
pub fn transport(v: &Value) -> Transport {
    Transport {
        playing: yes(&v["playing"]),
        tempo: v["tempo"].as_f64().unwrap_or(0.),
        metronome: yes(&v["metronome"]),
        session_record: yes(&v["session_record"]),
        record_mode: yes(&v["record_mode"]),
    }
}

/// Topic `device`. Err: what to say in its place.
pub fn selected(v: &Value) -> Result<Selected, &'static str> {
    let number = |v: &Value| usize::try_from(v.as_u64()?).ok();
    let (name, params) = params(v);
    match (number(&v["track"]), number(&v["device"])) {
        (Some(track), Some(device)) => Ok(Selected { track, device, name, params }),
        _ if name.is_empty() => Err(NO_DEVICE),
        (Some(_), None) => Err("NOT HERE: IN A RACK"),
        (None, _) => Err("NOT HERE: RETURN OR MASTER"),
    }
}

/// Answer of `device.list`: their names.
pub fn devices(v: &Value) -> Vec<String> {
    list(&v["devices"]).iter().map(|d| text(&d["name"])).collect()
}

/// Answer of `device.params`: the name of the device, and its parameters.
pub fn params(v: &Value) -> (String, Vec<Param>) {
    (text(&v["name"]), list(&v["params"]).iter().filter_map(param).collect())
}

/// The letters of the screen are ASCII only.
pub fn ascii(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        out.push_str(match c {
            ' '..='~' => {
                out.push(c);
                continue;
            }
            // marks of their own, and what joins two signs into one
            '\u{300}'..='\u{36F}' | '\u{200B}'..='\u{200D}' | '\u{FE00}'..='\u{FE0F}' => "",
            c if c.is_whitespace() => " ",
            c if c.is_control() => "",
            'À'..='Å' | 'Ā' | 'Ă' | 'Ą' => "A",
            'à'..='å' | 'ā' | 'ă' | 'ą' => "a",
            'Æ' => "AE",
            'æ' => "ae",
            'Ç' | 'Ć' | 'Č' => "C",
            'ç' | 'ć' | 'č' => "c",
            'Ď' | 'Đ' | 'Ð' => "D",
            'ď' | 'đ' | 'ð' => "d",
            'È'..='Ë' | 'Ē' | 'Ė' | 'Ę' | 'Ě' => "E",
            'è'..='ë' | 'ē' | 'ė' | 'ę' | 'ě' => "e",
            'Ğ' => "G",
            'ğ' => "g",
            'Ì'..='Ï' | 'Ī' | 'Į' | 'İ' => "I",
            'ì'..='ï' | 'ī' | 'į' | 'ı' => "i",
            'Ł' => "L",
            'ł' => "l",
            'Ñ' | 'Ń' | 'Ň' => "N",
            'ñ' | 'ń' | 'ň' => "n",
            'Ò'..='Ö' | 'Ø' | 'Ō' | 'Ő' => "O",
            'ò'..='ö' | 'ø' | 'ō' | 'ő' => "o",
            'Œ' => "OE",
            'œ' => "oe",
            'Ř' => "R",
            'ř' => "r",
            'Ś' | 'Ş' | 'Š' | 'Ș' => "S",
            'ś' | 'ş' | 'š' | 'ș' => "s",
            'ß' => "ss",
            'Ţ' | 'Ť' | 'Ț' => "T",
            'ţ' | 'ť' | 'ț' => "t",
            'Ù'..='Ü' | 'Ū' | 'Ů' | 'Ű' => "U",
            'ù'..='ü' | 'ū' | 'ů' | 'ű' | 'µ' | 'μ' => "u",
            'Ý' | 'Ÿ' => "Y",
            'ý' | 'ÿ' => "y",
            'Ź' | 'Ż' | 'Ž' => "Z",
            'ź' | 'ż' | 'ž' => "z",
            '\u{2010}'..='\u{2015}' | '\u{2212}' => "-",
            '\u{2018}' | '\u{2019}' => "'",
            '\u{201C}' | '\u{201D}' => "\"",
            '\u{2026}' => "...",
            '♭' => "b",
            '♯' => "#",
            '°' => " deg",
            '∞' => "inf",
            '×' => "x",
            _ => "?",
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn tracks_with_and_without_a_mixer() {
        let v = json!({
            "tracks": [
                {"ref": 0, "name": "1-Bläser", "kind": "midi", "color": 0xFF4032, "mute": true, "solo": false,
                 "volume": {"v": 0.85, "min": 0.0, "max": 1.0, "display": "0.0 dB"},
                 "pan": {"v": 0.0, "min": -1.0, "max": 1.0, "display": "C"},
                 "sends": [{}, {"v": 0.0, "min": 0.0, "max": 1.0, "display": "-inf dB"}]},
                {"ref": 1, "name": "2-MIDI", "kind": "midi", "color": 0, "solo": true}
            ],
            "returns": [], "selected": 0,
            "master": {"ref": "master", "name": "Main", "kind": "master", "color": 5,
                       "volume": {"v": 0.5, "min": 0.0, "max": 1.0, "display": "-14.0 dB"},
                       "pan": {"v": 0.0, "min": -1.0, "max": 1.0, "display": "C"}, "sends": []}
        });
        let (all, master) = tracks(&v);
        assert_eq!(all.len(), 2);
        let one = &all[0];
        assert_eq!((one.name.as_str(), one.color, one.mute, one.solo), ("1-Blaser", 0xFF4032, true, false));
        let volume = one.volume.as_ref().unwrap();
        assert_eq!((volume.v, volume.min, volume.max, volume.text.as_str()), (0.85, 0., 1., "0.0 dB"));
        assert!(volume.enabled && !volume.whole);
        assert_eq!(one.pan.as_ref().unwrap().min, -1.);
        assert_eq!((one.sends.len(), one.sends[0].index), (1, 1)); // the number that Live knows it by
        assert_eq!((&all[1].volume, &all[1].pan, all[1].sends.len(), all[1].solo), (&None, &None, 0, true));
        assert_eq!(master.unwrap().volume.unwrap().text, "-14.0 dB");
        assert_eq!(selected_track(&v), Some(0));
        assert_eq!(selected_track(&json!({"selected": "return:0"})), None);
    }

    #[test]
    fn grid_by_scene_and_track() {
        let v = json!({
            "track_offset": 0, "scene_offset": 0,
            "tracks": [{"name": "a", "color": 1}, {"name": "b", "color": 2}],
            "scenes": [{"name": "", "color": 0}, {"name": "", "color": 0}, {"name": "", "color": 0}],
            "grid": [[[7, "x", 1, 4.0], 0], [0, [8, "y", 2, 4.0]], [[9, "z", 3, 4.0], [10, "w", 0, 4.0]]],
            "total_tracks": 2, "total_scenes": 3
        });
        let g = grid(&v);
        assert_eq!((g.tracks, g.scenes, g.more), (2, 3, false));
        let clip = |color, play| Some(Clip { color, play });
        assert_eq!(g.cells[0], [clip(7, Play::Playing), None]);
        assert_eq!(g.cells[1], [None, clip(8, Play::Queued)]);
        assert_eq!(g.cells[2], [clip(9, Play::Recording), clip(10, Play::Stopped)]);
        for total in ["total_tracks", "total_scenes"] {
            let mut v = v.clone();
            v[total] = 41.into();
            assert!(grid(&v).more, "{total}");
        }
    }

    #[test]
    fn the_transport() {
        let v = json!({"playing": true, "tempo": 128.5, "metronome": true, "record_mode": false, "session_record": true});
        let want = Transport { playing: true, tempo: 128.5, metronome: true, session_record: true, record_mode: false };
        assert_eq!(transport(&v), want);
    }

    fn cutoff() -> Value {
        json!({"i": 3, "name": "Cutoff", "v": 0.5, "min": 0.0, "max": 1.0, "default": 1.0, "display": "  1.2 kHz",
               "quantized": false, "auto": 0, "enabled": false})
    }

    #[test]
    fn the_device_that_is_selected() {
        let v = json!({"track": 4, "device": 1, "name": "Serum 2", "params": [cutoff()]});
        let s = selected(&v).unwrap();
        assert_eq!((s.track, s.device, s.name.as_str(), s.params.len()), (4, 1, "Serum 2", 1));
        let p = &s.params[0];
        assert_eq!((p.index, p.name.as_str(), p.text.as_str(), p.enabled), (3, "Cutoff", "1.2 kHz", false));
        for (none, why) in [
            (json!({"track": 4, "device": -1}), NO_DEVICE),
            (json!({"track": 4, "device": -1, "name": "Simpler"}), "NOT HERE: IN A RACK"),
            (json!({"track": "return:0", "device": 0, "name": "Reverb"}), "NOT HERE: RETURN OR MASTER"),
        ] {
            assert_eq!(selected(&none), Err(why), "{none}");
        }
    }

    #[test]
    fn the_answer_of_device_params() {
        let mut whole = cutoff();
        whole["quantized"] = true.into();
        let (name, all) = params(&json!({"name": "Filter", "total": 2, "params": [cutoff(), whole]}));
        assert_eq!((name.as_str(), all.len(), all[0].whole, all[1].whole), ("Filter", 2, false, true));
    }

    #[test]
    fn the_answer_of_device_list() {
        assert_eq!(devices(&json!({"devices": [{"i": 0, "name": "Bläser"}, {}]})), ["Blaser", ""]);
        assert!(devices(&Value::Null).is_empty());
    }

    #[test]
    fn odd_answers_give_something_empty() {
        for v in [Value::Null, json!([]), json!("x"), json!({"tracks": 3, "grid": [1, [2]], "params": [{}, 5]})] {
            assert_eq!(transport(&v), Transport::default());
            assert_eq!(selected(&v), Err(NO_DEVICE));
            assert!(tracks(&v).0.is_empty() && tracks(&v).1.is_none());
            assert!(params(&v).1.is_empty());
            assert!(grid(&v).cells.iter().flatten().all(Option::is_none));
        }
    }

    #[test]
    fn names_are_ascii() {
        assert_eq!(ascii("Bläser"), "Blaser");
        assert_eq!(ascii("Straße"), "Strasse");
        assert_eq!(ascii("🔥 Kick"), "? Kick");
        assert_eq!(ascii("Çığ Şarkı"), "Cig Sarki");
        assert_eq!(ascii("a\u{308}\u{2764}\u{fe0f}"), "a?"); // marks of their own are left out
        assert_eq!(ascii("Mid\u{2013}Side \u{201c}x\u{201d}\u{2026}\t"), "Mid-Side \"x\"... ");
        assert!(ascii(&"ä".repeat(200)).bytes().all(|b| (32..127).contains(&b)));
    }
}
