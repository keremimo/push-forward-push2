//! What a line of the browser is, and where on the own track it goes.

use super::{PlaceView, Tone, Way};
use crate::ctx::{Ctx, Going, Told};
use crate::model::{Line, OnTrack, note_name};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Instrument,
    MidiEffect,
    Effect,
    /// Sound: a Simpler on a MIDI track, a clip on an audio track.
    Sample,
    Clip,
    /// A whole Set of Live.
    Set,
}

/// The line that can be loaded.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct New {
    /// None: it can be anything.
    pub kind: Option<Kind>,
    /// A drum rack with all its pads.
    pub kit: bool,
}

impl New {
    /// `path`: the names of the folders around it. `root`: the first of them, in the script's words.
    pub fn of(path: &[&str], root: &str, line: &Line) -> Self {
        let name = line.name.to_ascii_lowercase();
        let (stem, end) = name.rsplit_once('.').unwrap_or((&name, ""));
        let drums = root == "drums" || path.first() == Some(&"Drums");
        let kit = name == "drum rack" || (end == "adg" && (drums || stem.ends_with("kit")));
        Self { kind: kind(path, root, line, end), kit }
    }
}

/// What Live says it is, else by the end of the name, else by the folders on the way.
fn kind(path: &[&str], root: &str, line: &Line, end: &str) -> Option<Kind> {
    match line.kind.as_str() {
        "instrument" => return Some(Kind::Instrument),
        "midi_effect" => return Some(Kind::MidiEffect),
        "audio_effect" => return Some(Kind::Effect),
        "sample" => return Some(Kind::Sample),
        "clip" | "midi_file" => return Some(Kind::Clip),
        "set" => return Some(Kind::Set),
        "plugin" => return None,
        _ => {}
    }
    match end {
        "wav" | "aif" | "aiff" | "flac" | "mp3" | "ogg" | "m4a" => return Some(Kind::Sample),
        "alc" | "mid" | "midi" => return Some(Kind::Clip),
        "als" => return Some(Kind::Set),
        _ => {}
    }
    let mut way = path.iter().copied().chain([line.name.as_str()]);
    let first = way.next()?;
    let root = [root, &line.key].into_iter().find(|r| !r.is_empty()).unwrap_or(first);
    match root {
        "sounds" | "drums" | "instruments" | "Sounds" | "Drums" | "Instruments" => Some(Kind::Instrument),
        "midi_effects" | "MIDI Effects" => Some(Kind::MidiEffect),
        "audio_effects" | "Audio Effects" => Some(Kind::Effect),
        "samples" | "Samples" => Some(Kind::Sample),
        "clips" | "Clips" => Some(Kind::Clip),
        "max_for_live" | "Max for Live" => match way.next()? {
            "Max Instrument" => Some(Kind::Instrument),
            "Max MIDI Effect" => Some(Kind::MidiEffect),
            "Max Audio Effect" => Some(Kind::Effect),
            _ => None,
        },
        _ => None,
    }
}

/// Of a device that is there, as Live counts.
fn there(kind: u8) -> Option<Kind> {
    match kind {
        1 => Some(Kind::Instrument),
        2 => Some(Kind::Effect),
        4 => Some(Kind::MidiEffect),
        _ => None,
    }
}

/// Why a track of this kind does not take it.
pub fn refusal(kind: Option<Kind>, track: &str) -> Option<String> {
    if kind == Some(Kind::Set) {
        return Some("SETS ARE OPENED ON THE PUSH 3".into());
    }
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

/// The own device is the drum rack of the track, or in it, or there is none: this is the number of the rack.
fn rack(ctx: &Ctx) -> Option<u64> {
    let device = ctx.set.device.get();
    ctx.track()?.drum_rack.filter(|rack| device.is_none_or(|d| d.id == *rack || d.path.iter().any(|p| p.0 == *rack)))
}

/// The pad that was picked here gets it.
fn pad(ctx: &Ctx, way: Way, other: bool, new: New) -> Option<u8> {
    let picked = ctx.drum_pad.filter(|p| ctx.drum_pad_ours && Some(p.0) == rack(ctx))?;
    (way == Way::Browse && !other && !new.kit).then_some(picked.1)
}

/// The instrument in the chain where it goes, and Live's number of that chain. None: it is on the track itself.
fn instrument(ctx: &Ctx, new: New) -> Option<(&OnTrack, Option<u64>)> {
    let device = match &ctx.set.device {
        Told::Waiting => return None,
        told => told.get().filter(|d| !d.path.is_empty()),
    };
    // a kit goes on the track, also from the sound of a pad
    let device = device.filter(|_| !(new.kit && rack(ctx).is_some()));
    let beside = device.map_or(&ctx.track()?.devices, |d| &d.siblings);
    let old = beside.iter().find(|x| there(x.kind) == Some(Kind::Instrument))?;
    Some((old, device.and_then(|d| d.parent).map(|p| p.1)))
}

/// Nobody knows what the new one is. If it is an instrument, Live takes this one away for it.
pub fn may_go(ctx: &Ctx, way: Way, other: bool, new: New) -> Option<Going> {
    let track = ctx.track().filter(|t| t.kind == "midi" && new.kind.is_none())?;
    if pad(ctx, way, other, new).is_some() {
        return None;
    }
    let (old, chain) = instrument(ctx, new)?;
    Some(Going { id: old.id, name: old.name.clone(), track: track.id, chain })
}

/// Why it is not loaded: a whole rack would go away for one sound. Live has one instrument in a chain, and takes the old
/// one away for the new one, whatever effect is picked and wherever we want it.
pub fn keeps(ctx: &Ctx, way: Way, other: bool, new: New) -> Option<&'static str> {
    let track = ctx.track().filter(|t| t.kind == "midi")?;
    if new.kit || !matches!(new.kind, Some(Kind::Instrument | Kind::Sample)) || pad(ctx, way, other, new).is_some() {
        return None;
    }
    let old = instrument(ctx, new)?.0;
    if old.drums || track.drum_rack == Some(old.id) {
        let helps = way == Way::Browse && !other && rack(ctx) == Some(old.id);
        return Some(if helps { "HIT A PAD FIRST" } else { "ONLY A KIT REPLACES A DRUM RACK" });
    }
    (new.kind == Some(Kind::Sample) && old.chains > 0).then_some("A SAMPLE REPLACES NO RACK")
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

/// A device that this page loaded, and what it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mine {
    pub id: u64,
    pub kind: Option<Kind>,
}

/// None: Live did not say yet what is there.
///
/// Only a device of the same kind goes away for the new one, and only if both kinds are known: an effect in place of an
/// instrument makes the track silent.
///
/// `other`: Shift was held when the page opened.
pub fn place(ctx: &Ctx, way: Way, other: bool, mine: Option<Mine>, new: New) -> Option<Place> {
    let track = ctx.track()?;
    if ctx.set.device == Told::Waiting {
        return None;
    }
    let midi = track.kind == "midi";
    let kind = match new.kind {
        Some(Kind::Clip) => return Some(Place::Clip(track.name.clone())),
        Some(Kind::Sample) if !midi => return Some(Place::Clip(track.name.clone())),
        Some(Kind::Sample) => Some(Kind::Instrument),
        kind => kind,
    };
    let device = ctx.set.device.get();
    if let Some(note) = pad(ctx, way, other, new) {
        return Some(Place::Pad(note));
    }
    let on_track = Place::Track(track.name.clone());
    let Some(d) = device else {
        return Some(on_track);
    };
    let around = d.path.iter().find(|p| new.kit && Some(p.0) == rack(ctx));
    let (id, name, old, inside, beside) = match around {
        // a kit is for the whole rack, never for the pad that the own device is on
        Some((id, name)) => (*id, name.clone(), Some(Kind::Instrument), false, &track.devices),
        None => {
            let inside = !d.path.is_empty();
            let beside = if inside { &d.siblings } else { &track.devices };
            let listed = beside.iter().find(|x| x.id == d.id).and_then(|x| there(x.kind));
            let loaded = mine.filter(|m| m.id == d.id).and_then(|m| m.kind);
            (d.id, d.name.clone(), there(d.kind).or(listed).or(loaded), inside, beside)
        }
    };
    let mine = mine.is_some_and(|m| m.id == id);
    let same = kind.is_some() && old == kind;
    // there is room for one instrument: Live takes the old one away itself
    let synth = beside.iter().find(|x| kind == Some(Kind::Instrument) && x.kind == 1);
    if let (Way::Browse, false, Some(x)) = (way, same, synth) {
        return Some(Place::Replace(x.id, x.name.clone()));
    }
    Some(match way {
        Way::Browse if same => Place::Replace(id, name),
        Way::AddDevice | Way::AddTrack if mine && same => Place::Replace(id, name),
        Way::AddDevice if other => Place::Before(id, name),
        Way::AddDevice => Place::After(id, name),
        // behind an instrument it hears no notes
        Way::Browse if inside && kind == Some(Kind::MidiEffect) => Place::Before(id, name),
        Way::Browse if inside => Place::After(id, name),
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
            let line = Line { name: name.into(), ..Line::default() };
            assert_eq!(New::of(path, "", &line).kind, want, "{path:?} {name}");
        }
    }

    #[test]
    fn notes_have_the_names_of_live() {
        assert_eq!([0, 36, 61, 127].map(note_name), ["C-2", "C1", "C#3", "G8"]);
    }
}
