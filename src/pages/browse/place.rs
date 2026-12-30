//! What a line of the browser is, and where on the own track it goes.

use super::{PlaceView, Tone, Way};
use crate::ctx::{Ctx, Told};
use crate::model::Device;
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Instrument,
    MidiEffect,
    Effect,
    /// Sound: a Simpler on a MIDI track, a clip on an audio track.
    Sample,
    Clip,
}

/// Live does not say it, so by the folders on the way, and by the end of the name. None: it can be anything.
pub fn kind(path: &[&str], name: &str) -> Option<Kind> {
    let end = name.rsplit_once('.').map_or(String::new(), |n| n.1.to_ascii_lowercase());
    match end.as_str() {
        "wav" | "aif" | "aiff" | "flac" | "mp3" | "ogg" | "m4a" => return Some(Kind::Sample),
        "alc" | "mid" | "midi" => return Some(Kind::Clip),
        _ => {}
    }
    let mut way = path.iter().copied().chain([name]);
    match way.next()? {
        "Sounds" | "Drums" | "Instruments" => Some(Kind::Instrument),
        "MIDI Effects" => Some(Kind::MidiEffect),
        "Audio Effects" => Some(Kind::Effect),
        "Samples" => Some(Kind::Sample),
        "Clips" => Some(Kind::Clip),
        "Max for Live" => match way.next()? {
            "Max Instrument" => Some(Kind::Instrument),
            "Max MIDI Effect" => Some(Kind::MidiEffect),
            "Max Audio Effect" => Some(Kind::Effect),
            _ => None,
        },
        _ => None,
    }
}

/// Why a track of this kind does not take it.
pub fn refusal(kind: Option<Kind>, track: &str) -> Option<String> {
    let on = match track {
        "audio" => "AN AUDIO TRACK",
        "group" => "A GROUP",
        "return" => "A RETURN TRACK",
        "master" => "THE MASTER",
        _ => return None,
    };
    let what = match kind? {
        Kind::Instrument => "INSTRUMENTS",
        Kind::MidiEffect => "MIDI EFFECTS",
        Kind::Sample | Kind::Clip if track != "audio" => "CLIPS",
        _ => return None,
    };
    Some(format!("NO {what} ON {on}"))
}

/// The number is Live's, of a device.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    Pad(u8),
    Replace(u64, String),
    After(u64, String),
    Before(u64, String),
    /// At the place that Live gives it.
    Track(String),
    Clip(String),
}

impl Place {
    /// For `browser.load_on`.
    pub fn json(&self) -> Value {
        match self {
            Self::Pad(note) => json!({"pad": note}),
            Self::Replace(id, _) => json!({"replace": id}),
            Self::After(id, _) => json!({"after": id}),
            Self::Before(id, _) => json!({"before": id}),
            Self::Track(_) | Self::Clip(_) => json!({}),
        }
    }

    pub fn view(&self) -> PlaceView {
        let text = match self {
            Self::Pad(note) => format!("ON PAD {}", note_name(*note)),
            Self::Replace(_, name) => format!("REPLACE {name}"),
            Self::After(_, name) => format!("AFTER {name}"),
            Self::Before(_, name) => format!("BEFORE {name}"),
            Self::Track(name) => format!("ON {name}"),
            Self::Clip(name) => format!("CLIP ON {name}"),
        };
        PlaceView { text, tone: if matches!(self, Self::Replace(..)) { Tone::Care } else { Tone::Plain } }
    }
}

/// As Live writes it: 60 is C3.
fn note_name(note: u8) -> String {
    const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    format!("{}{}", NAMES[usize::from(note % 12)], i16::from(note / 12) - 2)
}

/// A device that this page loaded, and what it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mine {
    pub id: u64,
    pub kind: Option<Kind>,
}

/// None: Live did not say yet what is there.
///
/// `other`: Shift was held when the page opened.
pub fn place(ctx: &Ctx, way: Way, other: bool, mine: Option<Mine>, new: Option<Kind>) -> Option<Place> {
    let track = ctx.track()?;
    if ctx.set.device == Told::Waiting {
        return None;
    }
    let midi = track.kind == "midi";
    if new == Some(Kind::Clip) || (new == Some(Kind::Sample) && !midi) {
        return Some(Place::Clip(track.name.clone()));
    }
    let new = if new == Some(Kind::Sample) { Some(Kind::Instrument) } else { new };
    let device = ctx.set.device.get();
    if way == Way::Browse
        && !other
        && let Some((rack, note)) = ctx.drum_pad
        && Some(rack) == track.drum_rack
        && device.is_none_or(|d| d.id == rack || d.path.iter().any(|p| p.0 == rack))
    {
        return Some(Place::Pad(note));
    }
    let on_track = Place::Track(track.name.clone());
    let Some(Device { id, name, .. }) = device else {
        return Some(on_track);
    };
    let (id, name) = (*id, name.clone());
    let mine = mine.filter(|m| m.id == id);
    let old = match mine {
        Some(m) => m.kind,
        None => match track.devices.iter().find(|d| d.id == id).map_or(0, |d| d.kind) {
            1 => Some(Kind::Instrument),
            2 => Some(Kind::Effect),
            4 => Some(Kind::MidiEffect),
            _ => None,
        },
    };
    // an effect in place of an instrument makes the track silent
    let same = old.is_none() || new.is_none() || old == new;
    Some(match way {
        Way::Browse if same => Place::Replace(id, name),
        Way::AddDevice | Way::AddTrack if mine.is_some() && same => Place::Replace(id, name),
        Way::AddDevice if other => Place::Before(id, name),
        Way::AddDevice => Place::After(id, name),
        _ => on_track,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_line_is() {
        for (path, name, want) in [
            (&[][..], "Sounds", Some(Kind::Instrument)),
            (&["Drums", "Kits"], "808.adg", Some(Kind::Instrument)),
            (&["Drums", "Drum Hits"], "Kick 1.WAV", Some(Kind::Sample)),
            (&["Audio Effects"], "Echo", Some(Kind::Effect)),
            (&["Max for Live"], "Max MIDI Effect", Some(Kind::MidiEffect)),
            (&[], "Max for Live", None),
            (&["Packs", "Sounds"], "Bass.adg", None),
            (&["User Library"], "Beat.alc", Some(Kind::Clip)),
        ] {
            assert_eq!(kind(path, name), want, "{path:?} {name}");
        }
    }

    #[test]
    fn notes_have_the_names_of_live() {
        assert_eq!([0, 36, 61, 127].map(note_name), ["C-2", "C1", "C#3", "G8"]);
    }
}
