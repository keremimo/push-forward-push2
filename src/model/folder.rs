//! The answer of `browser.open`: a part of one folder of Live's browser.

use super::{count, list, text, yes};
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Folder {
    /// How many are in it.
    pub total: usize,
    pub lines: Vec<Line>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    /// A number of the script. It forgets it after 512 more folders.
    pub item: u64,
    pub name: String,
    /// Something is in it. A device can have presets in it.
    pub folder: bool,
    pub loadable: bool,
    pub device: bool,
    /// `instrument`, `audio_effect`, `midi_effect`, `sample`, `clip`, `midi_file`, `set`, `preset`, `plugin`. Empty: Live
    /// does not say.
    pub kind: String,
    /// Of a root, whatever its name is in the language of Live: for example `sounds`.
    pub key: String,
}

pub fn folder(v: &Value) -> Folder {
    let line = |v: &Value| Line {
        item: v["item"].as_u64().unwrap_or(0),
        name: text(&v["name"]),
        folder: yes(&v["folder"]),
        loadable: yes(&v["loadable"]),
        device: yes(&v["device"]),
        kind: text(&v["kind"]),
        key: text(&v["key"]),
    };
    Folder { total: count(&v["total"]), lines: list(&v["items"]).iter().map(line).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_folder_and_odd_ones() {
        let v = json!({"item": null, "name": "", "total": 250, "items": [
            {"item": 7, "name": "Bläser.adg", "folder": false, "loadable": true, "device": false}, {}]});
        let f = folder(&v);
        assert_eq!((f.total, f.lines.len()), (250, 2));
        assert_eq!(f.lines[0], Line { item: 7, name: "Blaser.adg".into(), loadable: true, ..Line::default() });
        assert_eq!(folder(&Value::Null), Folder::default());
    }
}
