//! Convert: what Live can make of the own clip, of the drum pad that is selected in the own track's rack, and of a
//! Simpler's slices there.

use super::Page;
use super::row::RowView;
use crate::ctx::{Ctx, News};
use crate::keys::{Button, Input};
use crate::lights::{Lamps, WHITE};
use crate::view::Body;
use serde_json::{Value, json};

/// Live's words for what a clip can become, and ours.
const KINDS: [(&str, &str); 5] =
    [("harmony", "Harmony"), ("melody", "Melody"), ("drums", "Drums"), ("simpler", "Simpler"), ("drum_rack", "Drum Rack")];
/// Live's class of a Simpler, and its mode for slices.
const SIMPLER: &str = "OriginalSimpler";
const SLICING: u64 = 2;

/// What we ask about, by Live's numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Of {
    clip: Option<u64>,
    rack: Option<u64>,
    simpler: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Make {
    /// The place in [`KINDS`].
    Clip(u64, usize),
    Pad {
        rack: u64,
        note: u64,
    },
    Slices(u64),
}

#[derive(Default)]
pub struct Convert {
    of: Of,
    /// Open questions: clip, pads, slices.
    asked: [Option<u64>; 3],
    options: Vec<Make>,
    pad: String,
}

impl Of {
    fn now(ctx: &Ctx) -> Self {
        let t = ctx.track();
        Self {
            clip: ctx.clip_id(),
            rack: t.and_then(|t| t.drum_rack),
            simpler: t.and_then(|t| t.devices.iter().find(|d| d.class == SIMPLER)).map(|d| d.id),
        }
    }
}

impl Convert {
    fn look(&mut self, ctx: &mut Ctx) {
        let of = Of::now(ctx);
        let asked = [
            of.clip.map(|id| ctx.ask("clip", "convert_options", json!({"clip_id": id}))),
            of.rack.map(|id| ctx.ask("notes", "drum_pads", json!({"device_id": id, "filled": true}))),
            of.simpler.map(|id| ctx.ask("notes", "slices", json!({"device_id": id}))),
        ];
        *self = Self { of, asked, ..Self::default() };
    }

    /// The answer to question `n`.
    fn add(&mut self, n: usize, data: &Value) {
        match (n, self.of) {
            (0, Of { clip: Some(id), .. }) => {
                let can = |kind: &str| data["options"].as_array().is_some_and(|o| o.iter().any(|o| o == kind));
                let kinds = (0..KINDS.len()).filter(|k| can(KINDS[*k].0)).map(|k| Make::Clip(id, k));
                self.options.splice(0..0, kinds);
            }
            (1, Of { rack: Some(rack), .. }) => {
                let pad = data["pads"].as_array().and_then(|p| p.iter().find(|p| p["selected"] == true));
                if let Some((pad, note)) = pad.and_then(|p| Some((p, p["note"].as_u64()?))) {
                    self.pad = crate::model::ascii(pad["name"].as_str().unwrap_or_default());
                    self.options.push(Make::Pad { rack, note });
                }
            }
            (2, Of { simpler: Some(id), .. }) if data["playback_mode"].as_u64() == Some(SLICING) => {
                self.options.push(Make::Slices(id));
            }
            _ => {}
        }
    }

    fn line(&self, ctx: &Ctx) -> String {
        let has = |f: fn(&Make) -> bool| self.options.iter().any(f);
        let mut parts = vec![];
        if has(|m| matches!(m, Make::Clip(..))) {
            parts.push(format!("CLIP: {}", ctx.set.clip.get().map_or("", |c| &c.name)));
        }
        if has(|m| matches!(m, Make::Pad { .. })) {
            parts.push(format!("DRUM PAD: {}", self.pad));
        }
        if has(|m| matches!(m, Make::Slices(_))) {
            let name = ctx.track().and_then(|t| t.devices.iter().find(|d| Some(d.id) == self.of.simpler)).map_or("", |d| &d.name);
            parts.push(format!("SIMPLER: {name}"));
        }
        parts.join("   ")
    }
}

impl Page for Convert {
    fn button(&self) -> Button {
        Button::Convert
    }

    fn name(&self) -> &'static str {
        "convert"
    }

    fn open(&mut self, ctx: &mut Ctx) {
        self.look(ctx);
    }

    fn input(&mut self, ctx: &mut Ctx, i: Input) -> bool {
        let Input::Press(Button::Lower(n)) = i else {
            return false;
        };
        // what is not shown is not meant
        match self.options.get(usize::from(n)).copied().filter(|_| Of::now(ctx) == self.of) {
            Some(Make::Clip(id, k)) => {
                ctx.make(KINDS[k].1, "clip", "convert", json!({"clip_id": id, "kind": KINDS[k].0}));
            }
            Some(m @ Make::Pad { rack, note }) => {
                if ctx.make("DRUM PAD", "notes", "pad_to_track", json!({"device_id": rack, "note": note})) {
                    self.options.retain(|o| *o != m); // it leaves the rack
                }
            }
            Some(Make::Slices(id)) => ctx.slices_to_rack(id),
            None => {}
        }
        true
    }

    fn news(&mut self, _: &mut Ctx, n: &News) -> bool {
        let News::Answer(a) = n else {
            return false;
        };
        let Some(n) = self.asked.iter().position(|q| *q == Some(a.id)) else {
            return false;
        };
        self.asked[n] = None;
        // a no is the same as no options
        if let Ok(data) = &a.data {
            self.add(n, data);
        }
        true
    }

    fn tick(&mut self, ctx: &mut Ctx) {
        if Of::now(ctx) != self.of {
            self.look(ctx);
        }
    }

    fn body(&self, ctx: &Ctx) -> Body {
        let known = Of::now(ctx) == self.of;
        let none = known && self.options.is_empty() && self.asked == [None; 3];
        let (title, line) = if none {
            ("NOTHING TO CONVERT", "AUDIO CLIPS, FILLED DRUM PADS AND SLICES IN A SIMPLER CAN BE CONVERTED".into())
        } else {
            ("CONVERT", self.line(ctx))
        };
        let name = |m: &Make| match m {
            Make::Clip(_, k) => KINDS[*k].1,
            Make::Pad { .. } => "Pad to Track",
            Make::Slices(_) => "Slices to Rack",
        };
        let options = self.options.iter().filter(|_| known).map(|m| name(m).into()).collect();
        Body::Row(RowView { title: title.into(), line, options, picked: None })
    }

    fn lamps(&self, _: &Ctx, l: &mut Lamps) {
        for n in 0..self.options.len() {
            l.on(Button::Lower(n as u8), false, WHITE);
        }
    }
}
