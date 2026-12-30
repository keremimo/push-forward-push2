//! Pads of a drum rack, and slices of a Simpler.

use super::{color, list, text, yes};
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrumPad {
    pub note: u8,
    pub name: String,
    pub color: u32,
    pub mute: bool,
    pub solo: bool,
}

/// The first drum rack of the own track. Only pads with a sound.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrumRack {
    pub id: u64,
    /// The pad that is selected in Live.
    pub selected: Option<u8>,
    pub pads: Vec<DrumPad>,
}

/// The first Simpler of the own track that plays slices.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Slices {
    pub id: u64,
    pub count: usize,
}

fn note(v: &Value) -> Option<u8> {
    u8::try_from(v.as_u64()?).ok().filter(|n| *n < 128)
}

/// The topic `own.drums`.
pub fn drums(v: &Value) -> Option<DrumRack> {
    let pad = |p: &Value| {
        Some(DrumPad {
            note: note(&p["note"])?,
            name: text(&p["name"]),
            color: color(&p["color"]),
            mute: yes(&p["mute"]),
            solo: yes(&p["solo"]),
        })
    };
    let pads = || list(&v["pads"]).iter().filter_map(pad).collect();
    v.is_object().then(|| DrumRack { id: v["device_id"].as_u64().unwrap_or(0), selected: note(&v["selected"]), pads: pads() })
}

/// The topic `own.slices`.
pub fn slices(v: &Value) -> Option<Slices> {
    v.is_object().then(|| Slices { id: v["device_id"].as_u64().unwrap_or(0), count: list(&v["slices"]).len() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn odd_answers_give_nothing() {
        assert_eq!((drums(&Value::Null), slices(&Value::Null)), (None, None));
        for v in [json!({}), json!({"pads": 3}), json!({"selected": 200, "pads": [1, {}, {"note": 200}, {"note": -1}]})] {
            assert_eq!((drums(&v), slices(&v)), (Some(DrumRack::default()), Some(Slices::default())));
        }
        let v = json!({"device_id": 7, "selected": 36, "pads": [{"note": 36, "name": "Bläser", "color": null, "chain_id": 1}]});
        let pad = DrumPad { note: 36, name: "Blaser".into(), ..DrumPad::default() };
        assert_eq!(drums(&v), Some(DrumRack { id: 7, selected: Some(36), pads: vec![pad] }));
        assert_eq!(slices(&json!({"device_id": 7, "slices": [0, 9]})), Some(Slices { id: 7, count: 2 }));
    }
}
