//! Mix: the knobs are the volume, pan or one send of 8 tracks, or all of the own track.

use super::{Page, at_lower, lamps_of, names_of, press_track, upper_lamps};
use crate::ctx::{Ctx, EIGHT, News, What};
use crate::keys::{Button, Dir, Input};
use crate::lights::{Lamps, WHITE};
use crate::model::Track;
use crate::view::{Body, Knob, Name};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct MixView {
    /// What the knobs can do, and what they do.
    pub modes: Vec<String>,
    /// None: something of all, for one track.
    pub mode: Option<usize>,
    /// The last upper button shows the return tracks, and does. None: there are no such tracks.
    pub returns: Option<bool>,
    /// The knobs are all of this track.
    pub alone: Option<String>,
    /// Page left, page right have more.
    pub more: (bool, bool),
    /// 8 at most.
    pub knobs: Vec<Option<Knob>>,
    pub tracks: Vec<Name>,
}

/// The start of the row of modes. Behind them: the sends.
const VOLUME: usize = 0;
const PAN: usize = 1;
const SENDS: usize = 2;
/// The last upper button, and the ones between: so many sends at a time.
const RETURNS: u8 = 7;
const FIVE: usize = RETURNS as usize - SENDS;

pub struct Mix {
    /// `VOLUME`, `PAN`, `SENDS` + n.
    mode: usize,
    /// The knobs are all of the own track.
    alone: bool,
    /// The return tracks are there, not those above the pads.
    returns: bool,
    /// What Page moved: the sends at the buttons, the return tracks, and the knobs of this track.
    sends: usize,
    row: usize,
    knobs: (Option<u64>, usize),
}

impl Mix {
    pub fn new(ctx: &mut Ctx) -> Self {
        let mode = ctx.kept.number("knobs");
        ctx.kept.set("knobs", mode);
        let alone = ctx.kept.number("alone") > 0;
        Self { mode, alone, returns: false, sends: mode.saturating_sub(SENDS) / FIVE, row: 0, knobs: (None, 0) }
    }

    fn pick(&mut self, ctx: &mut Ctx, mode: usize) {
        self.mode = mode;
        ctx.kept.set("knobs", mode);
    }

    /// What is gone: a send, or the return tracks.
    fn check(&mut self, ctx: &mut Ctx) {
        let t = &ctx.set.tracks;
        if t.tracks.is_empty() {
            return;
        }
        self.returns &= !t.returns.is_empty();
        self.row = self.row.min(t.returns.len().saturating_sub(1) / EIGHT);
        let sends = sends(ctx);
        self.sends = self.sends.min(sends.saturating_sub(1) / FIVE);
        if self.mode >= SENDS + sends {
            self.pick(ctx, VOLUME);
        }
    }

    fn set_alone(&mut self, ctx: &mut Ctx, on: bool) {
        self.alone = on;
        ctx.kept.set("alone", if on { 1.into() } else { Value::Null });
    }

    fn upper(&mut self, ctx: &mut Ctx, n: u8) {
        let to = if usize::from(n) < SENDS { n.into() } else { usize::from(n) + self.sends * FIVE };
        if n == RETURNS {
            if ctx.set.tracks.returns.is_empty() {
                return;
            }
            self.returns = !self.returns;
        } else if to < SENDS + sends(ctx) {
            self.pick(ctx, to);
        } else {
            return;
        }
        self.set_alone(ctx, false);
    }

    /// The tracks at the lower buttons.
    fn tracks<'a>(&self, ctx: &'a Ctx) -> &'a [Track] {
        if !self.returns || ctx.held.is(Button::Master) {
            return at_lower(ctx);
        }
        ctx.set.tracks.returns.chunks(EIGHT).nth(self.row).unwrap_or_default()
    }

    /// All that the own track has, and which 8 of them the knobs have.
    fn own(&self, ctx: &Ctx) -> (Vec<What>, usize) {
        let Some(t) = ctx.track_id().and_then(|id| ctx.find_track(id)) else {
            return (vec![], 0);
        };
        let sends = t.sends.iter().map(|s| What::Send(t.id, s.index));
        let all = [What::Volume(t.id), What::Pan(t.id)].into_iter().chain(sends).collect();
        (all, if self.knobs.0 == Some(t.id) { self.knobs.1 } else { 0 })
    }

    /// Which page of what Page moves now, and the last one.
    fn page(&self, ctx: &Ctx) -> (usize, usize) {
        let last = |all: usize, fit: usize| all.saturating_sub(1) / fit;
        if self.alone {
            let (all, page) = self.own(ctx);
            (page, last(all.len(), EIGHT))
        } else if self.returns {
            (self.row, last(ctx.set.tracks.returns.len(), EIGHT))
        } else {
            (self.sends, last(sends(ctx), FIVE))
        }
    }

    fn turn_page(&mut self, ctx: &Ctx, right: bool) {
        let (at, last) = self.page(ctx);
        let to = if right { (at + 1).min(last) } else { at.saturating_sub(1) };
        if self.alone {
            self.knobs = (ctx.track_id(), to);
        } else if self.returns {
            self.row = to;
        } else {
            self.sends = to;
        }
    }

    /// Volume, pan, and the sends that have a button.
    fn modes(&self, ctx: &Ctx) -> Vec<String> {
        let sends = (0..sends(ctx)).skip(self.sends * FIVE).take(FIVE).map(send_name);
        ["Volume", "Pan"].map(String::from).into_iter().chain(sends).collect()
    }

    /// The upper button of the mode. None: it has none now.
    fn picked(&self) -> Option<usize> {
        match self.mode {
            _ if self.alone => None,
            VOLUME | PAN => Some(self.mode),
            send => (send - SENDS).checked_sub(self.sends * FIVE).filter(|n| *n < FIVE).map(|n| n + SENDS),
        }
    }
}

fn sends(ctx: &Ctx) -> usize {
    ctx.set.tracks.tracks.iter().map(|t| t.sends.len()).max().unwrap_or(0)
}

fn send_name(n: usize) -> String {
    format!("Send {}", char::from(b'A' + (n % 26) as u8))
}

/// Of a knob that is not the same for all tracks.
fn label(ctx: &Ctx, what: What) -> String {
    match what {
        What::Volume(_) => "Volume".into(),
        What::Pan(_) => "Pan".into(),
        What::Send(_, i) => ctx.set.tracks.returns.get(i).map_or_else(|| send_name(i), |t| t.name.clone()),
        _ => String::new(),
    }
}

impl Page for Mix {
    fn button(&self) -> Button {
        Button::Mix
    }

    fn name(&self) -> &'static str {
        "mix"
    }

    fn open(&mut self, ctx: &mut Ctx) {
        if ctx.kept.text("page") == self.name() {
            self.set_alone(ctx, !self.alone); // it was open
        } else {
            self.alone = ctx.kept.number("alone") > 0 || ctx.on_master();
        }
        self.check(ctx);
    }

    fn input(&mut self, ctx: &mut Ctx, i: Input) -> bool {
        match i {
            Input::Press(Button::Upper(n)) => self.upper(ctx, n),
            Input::Press(Button::Page(dir)) => self.turn_page(ctx, dir == Dir::Right),
            Input::Press(Button::Lower(n)) => {
                let id = self.tracks(ctx).get(usize::from(n)).map(|t| t.id);
                ctx.held.with(Button::Master);
                if let Some(id) = id {
                    press_track(ctx, id);
                }
            }
            // the 8 tracks are never the master
            Input::Short(Button::Master) => {
                ctx.toggle_master();
                self.alone = ctx.kept.number("alone") > 0 || ctx.on_master();
            }
            _ => return false,
        }
        true
    }

    fn knob(&self, ctx: &Ctx, n: usize) -> Option<What> {
        if self.alone {
            let (all, page) = self.own(ctx);
            return all.get(page * EIGHT + n).copied();
        }
        let track = self.tracks(ctx).get(n)?.id;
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
        let knob = |n| {
            let what = self.knob(ctx, n)?;
            let k = ctx.knob(what)?;
            Some(if self.alone { Knob { name: label(ctx, what), ..k } } else { k })
        };
        let own = || ctx.track_id().and_then(|id| ctx.find_track(id)).map_or("NO TRACK".into(), |t| t.name.clone());
        let (page, last) = self.page(ctx);
        Body::Mix(MixView {
            modes: self.modes(ctx),
            mode: self.picked(),
            returns: (!ctx.set.tracks.returns.is_empty()).then_some(self.returns),
            alone: self.alone.then(own),
            more: (page > 0, page < last),
            knobs: (0..EIGHT).map(knob).collect(),
            tracks: names_of(ctx, self.tracks(ctx)),
        })
    }

    fn lamps(&self, ctx: &Ctx, l: &mut Lamps) {
        upper_lamps(l, self.modes(ctx).len(), self.picked());
        if !ctx.set.tracks.returns.is_empty() {
            l.on(Button::Upper(RETURNS), self.returns, WHITE);
        }
        lamps_of(&names_of(ctx, self.tracks(ctx)), l);
        let (page, last) = self.page(ctx);
        l.can(Button::Page(Dir::Left), page > 0);
        l.can(Button::Page(Dir::Right), page < last);
    }
}
