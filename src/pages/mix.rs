//! Mix: the knobs are the volume, pan or one send of the 8 tracks above the pads.

use super::{Page, lower, name_lamps, names, upper_lamps};
use crate::ctx::{Ctx, EIGHT, News, What};
use crate::keys::{Button, Input};
use crate::lights::Lamps;
use crate::view::{Body, Knob, Name};

#[derive(Clone, Debug, PartialEq)]
pub struct MixView {
    /// What the knobs can do, and what they do.
    pub modes: Vec<String>,
    pub mode: usize,
    /// 8 at most.
    pub columns: Vec<Column>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    pub track: Name,
    pub knob: Option<Knob>,
}

/// The start of the row of modes. Behind them: the sends.
const VOLUME: usize = 0;
const PAN: usize = 1;
const SENDS: usize = 2;

pub struct Mix {
    /// `VOLUME`, `PAN`, `SENDS` + n.
    mode: usize,
}

impl Mix {
    pub fn new(ctx: &mut Ctx) -> Self {
        let mode = ctx.kept.number("knobs");
        ctx.kept.set("knobs", mode);
        Self { mode }
    }

    fn pick(&mut self, ctx: &mut Ctx, mode: usize) {
        self.mode = mode;
        ctx.kept.set("knobs", mode);
    }

    /// That send can be gone.
    fn check(&mut self, ctx: &mut Ctx) {
        if !ctx.set.tracks.tracks.is_empty() && self.mode >= modes(ctx).len() {
            self.pick(ctx, VOLUME);
        }
    }
}

/// As many as there are buttons.
fn modes(ctx: &Ctx) -> Vec<String> {
    let sends = ctx.set.tracks.tracks.iter().map(|t| t.sends.len()).max().unwrap_or(0);
    let sends = (b'A'..=b'Z').take(sends).map(|c| format!("Send {}", char::from(c)));
    ["Volume", "Pan"].map(String::from).into_iter().chain(sends).take(EIGHT).collect()
}

impl Page for Mix {
    fn button(&self) -> Button {
        Button::Mix
    }

    fn name(&self) -> &'static str {
        "mix"
    }

    fn open(&mut self, ctx: &mut Ctx) {
        self.check(ctx);
    }

    fn input(&mut self, ctx: &mut Ctx, i: Input) -> bool {
        match i {
            Input::Press(Button::Upper(n)) => {
                if usize::from(n) < modes(ctx).len() {
                    self.pick(ctx, n.into());
                }
            }
            Input::Press(Button::Lower(n)) => lower(ctx, n),
            _ => return false,
        }
        true
    }

    fn knob(&self, ctx: &Ctx, n: usize) -> Option<What> {
        let track = ctx.set.tracks.tracks.get(ctx.place().0 + n)?.id;
        Some(match self.mode {
            VOLUME => What::Volume(track),
            PAN => What::Pan(track),
            send => What::Send(track, send - SENDS),
        })
    }

    fn news(&mut self, ctx: &mut Ctx, n: &News) -> bool {
        if matches!(n, News::Topic(t) if t == "tracks") {
            self.check(ctx);
        }
        false
    }

    fn body(&self, ctx: &Ctx) -> Body {
        let column = |(n, track)| Column { track, knob: self.knob(ctx, n).and_then(|what| ctx.knob(what)) };
        Body::Mix(MixView {
            modes: modes(ctx),
            mode: self.mode,
            columns: names(ctx).into_iter().enumerate().map(column).collect(),
        })
    }

    fn lamps(&self, ctx: &Ctx, l: &mut Lamps) {
        upper_lamps(l, modes(ctx).len(), Some(self.mode));
        name_lamps(ctx, l);
    }
}
