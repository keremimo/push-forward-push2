//! Convert: what Live can make of the own clip, of the drum pad that is picked in the own track's rack, and of a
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
        note: u8,
    },
    Slices(u64),
}

#[derive(Default)]
pub struct Convert {
    of: Of,
    /// Open questions: clip, pads, slices.
    asked: [Option<u64>; 3],
    /// The places in [`KINDS`] that the clip can become.
    kinds: Vec<usize>,
    /// Those with a sound, and Live's own pick.
    pads: Vec<(u8, String)>,
    selected: Option<u8>,
    /// The Simpler has slices.
    slices: bool,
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
        match n {
            0 => {
                let can = |kind: &str| data["options"].as_array().is_some_and(|o| o.iter().any(|o| o == kind));
                self.kinds = (0..KINDS.len()).filter(|k| can(KINDS[*k].0)).collect();
            }
            1 => {
                let note = |p: &Value| u8::try_from(p["note"].as_u64()?).ok();
                let pads = data["pads"].as_array().map_or(&[][..], Vec::as_slice);
                let name = |p: &Value| crate::model::ascii(p["name"].as_str().unwrap_or_default());
                self.pads = pads.iter().filter_map(|p| Some((note(p)?, name(p)))).collect();
                self.selected = pads.iter().find(|p| p["selected"] == true).and_then(note);
            }
            _ => self.slices = data["playback_mode"].as_u64() == Some(SLICING),
        }
    }

    /// The one that is picked now. Nobody picked one yet: Live's.
    fn pad(&self, ctx: &Ctx) -> Option<&(u8, String)> {
        let note = ctx.drum_pad.filter(|p| Some(p.0) == self.of.rack).map(|p| p.1).or(self.selected)?;
        self.pads.iter().find(|p| p.0 == note)
    }

    /// What the lower buttons are. Nothing while what we asked about is no longer ours: what is not shown is not meant.
    fn options(&self, ctx: &Ctx) -> Vec<Make> {
        if Of::now(ctx) != self.of {
            return vec![];
        }
        let clip = self.of.clip.into_iter().flat_map(|id| self.kinds.iter().map(move |k| Make::Clip(id, *k)));
        let pad = self.of.rack.and_then(|rack| Some(Make::Pad { rack, note: self.pad(ctx)?.0 }));
        let slices = self.of.simpler.filter(|_| self.slices).map(Make::Slices);
        clip.chain(pad).chain(slices).collect()
    }

    fn line(&self, ctx: &Ctx) -> String {
        let options = self.options(ctx);
        let has = |f: fn(&Make) -> bool| options.iter().any(f);
        let mut parts = vec![];
        if has(|m| matches!(m, Make::Clip(..))) {
            parts.push(format!("CLIP: {}", ctx.set.clip.get().map_or("", |c| &c.name)));
        }
        if has(|m| matches!(m, Make::Pad { .. })) {
            parts.push(format!("DRUM PAD: {}", self.pad(ctx).map_or("", |p| &p.1)));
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

    fn aside(&self) -> bool {
        true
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
        match self.options(ctx).get(usize::from(n)).copied() {
            Some(Make::Clip(id, k)) => {
                ctx.make(KINDS[k].1, "clip", "convert", json!({"clip_id": id, "kind": KINDS[k].0}));
            }
            Some(Make::Pad { rack, note }) => {
                if ctx.make("DRUM PAD", "notes", "pad_to_track", json!({"device_id": rack, "note": note})) {
                    self.pads.retain(|p| p.0 != note); // it leaves the rack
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
        let options = self.options(ctx);
        let none = known && options.is_empty() && self.asked == [None; 3];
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
        let options = options.iter().map(|m| name(m).into()).collect();
        Body::Row(RowView { title: title.into(), line, options, picked: None })
    }

    fn lamps(&self, ctx: &Ctx, l: &mut Lamps) {
        for n in 0..self.options(ctx).len() {
            l.on(Button::Lower(n as u8), false, WHITE);
        }
    }
}
