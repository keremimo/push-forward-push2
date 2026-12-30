//! Pads of a drum rack, and slices of a Simpler.

use super::{color, count, list, text, yes};
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrumPad {
    pub note: u8,
    pub name: String,
    pub color: u32,
    pub mute: bool,
    pub solo: bool,
    pub selected: bool,
}

/// Answer of `notes.drum_pads`.
pub fn drum_pads(v: &Value) -> Vec<DrumPad> {
    let pad = |p: &Value| {
        Some(DrumPad {
            note: u8::try_from(p["note"].as_u64()?).ok().filter(|n| *n < 128)?,
            name: text(&p["name"]),
            color: color(&p["color"]),
            mute: yes(&p["mute"]),
            solo: yes(&p["solo"]),
            selected: yes(&p["selected"]),
        })
    };
    list(&v["pads"]).iter().filter_map(pad).collect()
}

/// Answer of `notes.slices`: how many there are. None: the Simpler does not play slices.
pub fn slices(v: &Value) -> Option<usize> {
    const SLICING: usize = 2;
    (count(&v["playback_mode"]) == SLICING).then(|| list(&v["slices"]).len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn odd_answers_give_nothing() {
        for v in [Value::Null, json!({"pads": 3}), json!({"pads": [1, {}, {"note": 200}, {"note": -1}]})] {
            assert_eq!((drum_pads(&v), slices(&v)), (vec![], None));
        }
        let v = json!({"pads": [{"note": 36, "name": "Bläser", "color": null, "chains": 0, "chain_id": null}]});
        assert_eq!(drum_pads(&v), [DrumPad { note: 36, name: "Blaser".into(), ..DrumPad::default() }]);
        assert_eq!(slices(&json!({"playback_mode": 2, "slices": [0, 9]})), Some(2));
        assert_eq!(slices(&json!({"playback_mode": null, "slices": [0, 9]})), None);
    }
}
