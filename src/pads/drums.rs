//! A drum rack. 16 pads at the lower left, and beside them the loop of the own clip or 16 velocities. Or 64 pads. The
//! upper half are steps of the picked sound.

use super::play::{self, DRUMS, Kind};
use super::{Pads, bars, rack, steps};
use crate::ctx::{Cell, Ctx, EIGHT, News};
use crate::keys::{Button, Dir, Input};
use crate::lights::{self, BLUE, GREEN, Lamps, WHITE, YELLOW};
use crate::model::Notes;
use crate::player::Score;
use crate::ways::Table;
use serde_json::json;
use std::time::Duration;

const KICK: u8 = 36;
/// Held with one of these, a pad makes no sound.
const ACTS: [Button; 6] = [Button::Select, Button::Delete, Button::Duplicate, Button::Mute, Button::Solo, Button::Quantize];

pub struct Drums {
    /// The note at the lower left.
    from: u8,
    /// While Duplicate is held since then: the pad to copy.
    copy: Option<(Duration, u8)>,
    bars: bars::Bars,
}

/// What a pad is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Area {
    Drum(u8),
    /// Velocity of the picked pad.
    Velocity(u8),
    /// Of the clip, from the upper left.
    Bar(usize),
    /// Of the picked pad: column, and row from the top.
    Step(usize, usize),
}

/// The place in a layout of 64 pads, from the lower left: four in a row, 32 in the left half, then the right half.
pub fn place(i: usize) -> usize {
    let (col, row) = (i % EIGHT, i / EIGHT);
    row * 4 + col % 4 + col / 4 * 32
}

/// How far the octave buttons go.
pub fn far(ctx: &Ctx) -> usize {
    if ctx.held.is(Button::Shift) { 4 } else { 16 }
}

impl Drums {
    pub fn new(ctx: &mut Ctx) -> Self {
        let from = if ctx.kept.json()["drum_pads"].is_u64() { ctx.kept.number("drum_pads") } else { KICK.into() };
        Self { from: from.min(112) as u8 / 4 * 4, copy: None, bars: bars::Bars::default() }
    }

    fn first(&self, ctx: &Ctx) -> u8 {
        self.from.min(last(ctx))
    }

    /// `i`: from the lower left.
    fn area(&self, ctx: &Ctx, i: usize) -> Area {
        let (col, row, from) = (i % EIGHT, i / EIGHT, self.first(ctx));
        match (row < 4, col < 4) {
            _ if DRUMS.is(ctx, "64") => Area::Drum(from + place(i) as u8),
            (false, _) => Area::Step(col, 7 - row),
            (_, true) => Area::Drum(from + (row * 4 + col) as u8),
            _ if DRUMS.is(ctx, "velocities") => Area::Velocity(((row * 4 + col - 3) * 8).min(127) as u8),
            _ => Area::Bar((3 - row) * 4 + col - 4),
        }
    }

    fn table(&self, ctx: &Ctx) -> Table {
        let mut t = play::table(ctx, [None; 64]);
        if ACTS.iter().any(|b| ctx.held.is(*b)) {
            return t;
        }
        for i in 0..64 {
            match self.area(ctx, i) {
                Area::Drum(note) => t.notes[i] = Some(note),
                Area::Velocity(v) => (t.notes[i], t.fixed[i]) = (Some(self.picked(ctx)), v),
                Area::Bar(_) | Area::Step(..) => {}
            }
        }
        t
    }

    fn picked(&self, ctx: &Ctx) -> u8 {
        rack::picked(ctx).unwrap_or(self.first(ctx))
    }

    fn drum(&mut self, ctx: &mut Ctx, note: u8) {
        if ctx.held.with(Button::Mute) {
            rack::switch(ctx, note, false);
        } else if ctx.held.with(Button::Solo) {
            rack::switch(ctx, note, true);
        } else if ctx.held.is(Button::Shift) && ctx.held.with(Button::Delete) {
            rack::clear(ctx, note);
        } else if ctx.held.with(Button::Delete) {
            // what the clip plays: from its start or its loop, whatever comes first
            let part = |c: &crate::model::OwnClip| (c.start.min(c.loop_start), c.end.max(c.loop_end));
            let (all, notes) = (ctx.set.clip.get().map(part), ctx.set.notes.get());
            let known =
                |n: &&Notes| !n.more && all.is_some_and(|a| n.from <= a.0 && n.to >= a.1) && ctx.clip_id() == Some(n.clip);
            if notes.filter(known).is_some_and(|n| n.notes.iter().all(|n| n.pitch != note)) {
                return ctx.say(&format!("NO NOTES THERE: {}", rack::name(ctx, note)));
            }
            in_clip(ctx, note, "NOTES DELETED", "remove_notes", |c| {
                let (from, to) = part(c);
                json!({"from_pitch": note, "pitch_span": 1, "from_time": from, "time_span": to - from})
            });
        } else if ctx.held.with(Button::Quantize) {
            let (grid, amount) = (ctx.grid(), ctx.amount() as f64 / 10.);
            in_clip(ctx, note, "QUANTIZED", "quantize", |_| json!({"grid": grid, "amount": amount, "pitch": note}));
        } else if ctx.held.with(Button::Duplicate) {
            self.duplicate(ctx, note);
        } else {
            ctx.held.with(Button::Select);
            rack::pick(ctx, note);
        }
    }

    fn duplicate(&mut self, ctx: &mut Ctx, note: u8) {
        let since = ctx.held.since(Button::Duplicate).unwrap_or_default();
        match self.copy.filter(|c| c.0 == since) {
            Some((_, from)) if from == note => {}
            Some((_, from)) => {
                rack::copy(ctx, from, note);
                self.copy = None;
            }
            None if rack::drum(ctx, note).is_none() => ctx.say(&rack::name(ctx, note)),
            None => {
                self.copy = Some((since, note));
                ctx.say(&format!("COPY {}: PRESS ANOTHER PAD", rack::name(ctx, note)));
            }
        }
    }

    fn color(&self, ctx: &Ctx, note: u8) -> u8 {
        let (pad, picked) = (rack::drum(ctx, note), rack::picked(ctx) == Some(note));
        let color = pad.map_or(WHITE, |p| lights::clip(p.color));
        match pad {
            Some(p) if p.solo => lights::dim(BLUE),
            Some(p) if p.mute => lights::dim(lights::dim(YELLOW)),
            Some(_) if picked => color,
            None if picked => lights::dim(WHITE),
            Some(_) => lights::dim(color),
            None => 0,
        }
    }
}

/// How many rows of steps there are. None: this layout is not on.
pub fn step_rows(ctx: &Ctx) -> Option<usize> {
    (play::kind(ctx) == Kind::Drums && !DRUMS.is(ctx, "64")).then_some(bars::STEP_ROWS)
}

/// The highest note at the lower left.
fn last(ctx: &Ctx) -> u8 {
    if DRUMS.is(ctx, "64") { 64 } else { 112 }
}

/// Does it with this sound in the own clip.
fn in_clip(ctx: &mut Ctx, note: u8, words: &str, cmd: &str, more: impl FnOnce(&crate::model::OwnClip) -> serde_json::Value) {
    let Some(clip) = ctx.set.clip.get() else {
        return ctx.say("NO CLIP");
    };
    let mut more = more(clip);
    more["clip_id"] = clip.id.into();
    let words = format!("{words}: {}", rack::name(ctx, note));
    let id = ctx.ask("clip", cmd, more);
    rack::say_later(ctx, id, words);
}

impl Pads for Drums {
    fn button(&self) -> Button {
        Button::Note
    }

    fn fits(&self, ctx: &Ctx) -> bool {
        play::kind(ctx) == Kind::Drums
    }

    fn topics(&self) -> &'static [&'static str] {
        &["own.play", "own.drums", "own.notes"]
    }

    fn open(&mut self, ctx: &mut Ctx) {
        play::open(ctx);
    }

    fn news(&mut self, ctx: &mut Ctx, n: &News) -> bool {
        steps::look(ctx);
        play::news(ctx, n)
    }

    fn tick(&mut self, ctx: &mut Ctx) {
        play::tick(ctx);
        if let Some(rows) = step_rows(ctx) {
            steps::tick(ctx, rows);
        }
    }

    fn input(&mut self, ctx: &mut Ctx, i: Input) -> bool {
        match i {
            Input::Pad { col, row, velocity: 0 } => steps::release(ctx, col, row),
            Input::Pad { col, row, velocity } => {
                let t = self.table(ctx);
                play::hit(ctx, &t, col, row, velocity);
                match self.area(ctx, usize::from(7 - row) * EIGHT + usize::from(col)) {
                    Area::Drum(note) => self.drum(ctx, note),
                    Area::Bar(n) => {
                        let bar = |p: &crate::ctx::Pad| self.area(ctx, usize::from(7 - p.row) * EIGHT + usize::from(p.col));
                        let held = ctx.held.pads().iter().map(bar).find_map(|a| match a {
                            Area::Bar(other) if other != n => Some(other),
                            _ => None,
                        });
                        self.bars.tap(ctx, n, held);
                    }
                    Area::Step(c, r) => {
                        let (p, pitches) = (steps::part(ctx, bars::STEP_ROWS), vec![self.picked(ctx)]);
                        let cell = p.step(c, r).map(|n| Cell { pitches, n, beats: p.beats });
                        steps::press(ctx, (col, row), cell, t.velocity(0, velocity));
                    }
                    Area::Velocity(_) => {}
                }
            }
            Input::Press(Button::Octave(dir)) => {
                let (from, by) = (self.first(ctx), far(ctx) as u8);
                self.from = if dir == Dir::Up { (from + by).min(last(ctx)) } else { from.saturating_sub(by) };
                ctx.kept.set("drum_pads", Some(self.from).filter(|f| *f != KICK));
            }
            _ => return step_rows(ctx).is_some_and(|rows| steps::input(ctx, i, rows)) || play::input(ctx, i),
        }
        true
    }

    fn lamps(&self, ctx: &Ctx, l: &mut Lamps) {
        if ctx.plays().is_some() {
            let down = play::sounding(ctx);
            let (shown, picked) = (steps::Shown::new(ctx, bars::STEP_ROWS), self.picked(ctx));
            let color = rack::drum(ctx, picked).map_or(WHITE, |p| lights::clip(p.color));
            for i in 0..64 {
                let light = match self.area(ctx, i) {
                    Area::Drum(note) if down.contains(&note) => GREEN,
                    Area::Drum(note) => self.color(ctx, note),
                    // the harder, the brighter, but none is bright
                    Area::Velocity(v) if v > 64 => lights::dim(WHITE),
                    Area::Velocity(_) => lights::dim(lights::dim(WHITE)),
                    Area::Bar(n) => bars::color(ctx, n),
                    Area::Step(c, r) => shown.color(shown.part.step(c, r), &[picked], color),
                };
                l.pad(i % 8, 7 - i / 8, light);
            }
        }
        l.can(Button::Octave(Dir::Down), self.first(ctx) > 0);
        l.can(Button::Octave(Dir::Up), self.first(ctx) < last(ctx));
        play::lamps(ctx, l);
        if let Some(rows) = step_rows(ctx) {
            steps::buttons(ctx, l, rows);
        }
    }

    fn notes(&self, ctx: &Ctx) -> Option<Table> {
        Some(self.table(ctx))
    }

    fn score(&self, ctx: &Ctx) -> Score {
        play::score(ctx)
    }
}
