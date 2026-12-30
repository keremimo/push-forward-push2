//! Steps for a track with keys. Below the keys and above them the steps of the notes that are held or were the last
//! ones, or a row of steps for each note of the scale.

use super::play::{self, KEYS, Kind};
use super::tune::Tune;
use super::{Pads, keys, steps};
use crate::ctx::{Cell, Ctx, News};
use crate::keys::{Button, Input};
use crate::lights::Lamps;
use crate::player::Score;
use crate::ways::Table;

/// The upper rows, if there are keys too.
const UPPER: usize = 4;

pub struct KeySteps;

fn with_keys(ctx: &Ctx) -> bool {
    KEYS.is(ctx, "both")
}

/// How many rows are one line of steps. None: this layout is not on.
pub fn step_rows(ctx: &Ctx) -> Option<usize> {
    let fits = play::kind(ctx) == Kind::Keys && (with_keys(ctx) || KEYS.is(ctx, "steps"));
    fits.then(|| if with_keys(ctx) { UPPER } else { 1 })
}

fn rows(ctx: &Ctx) -> usize {
    if with_keys(ctx) { UPPER } else { 1 }
}

fn table(ctx: &Ctx) -> Table {
    let tune = Tune::new(ctx);
    let below = with_keys(ctx);
    let note = |i: usize| tune.note(ctx, (i / 8) as i32 * tune.up + (i % 8) as i32).filter(|_| below && i < 32);
    play::table(ctx, std::array::from_fn(note))
}

/// The notes of the steps in this row, from the top. None: there are no steps.
fn pitches(ctx: &Ctx, tune: &Tune, row: usize) -> Option<Vec<u8>> {
    if !with_keys(ctx) {
        return tune.note(ctx, 7 - row as i32).map(|n| vec![n]);
    }
    let keys = || if ctx.steps.keys.is_empty() { tune.note(ctx, 0).into_iter().collect() } else { ctx.steps.keys.clone() };
    (row < UPPER).then(keys)
}

fn hit(ctx: &mut Ctx, col: u8, row: u8, velocity: u8) {
    let t = table(ctx);
    if let Some(pitches) = pitches(ctx, &Tune::new(ctx), row.into()) {
        let p = steps::part(ctx, rows(ctx));
        let line = if with_keys(ctx) { row.into() } else { 0 };
        let cell = p.step(col.into(), line).map(|n| Cell { pitches, n, beats: p.beats });
        return steps::press(ctx, (col, row), cell, t.velocity(0, velocity));
    }
    // a new chord starts when no key is down
    if ctx.held.sounds().is_empty() {
        ctx.steps.keys.clear();
    }
    let note = t.notes[usize::from(7 - row) * 8 + usize::from(col)];
    ctx.steps.keys.extend(note.filter(|n| !ctx.steps.keys.contains(n)));
    play::hit(ctx, &t, col, row, velocity);
}

impl Pads for KeySteps {
    fn button(&self) -> Button {
        Button::Note
    }

    fn fits(&self, ctx: &Ctx) -> bool {
        step_rows(ctx).is_some()
    }

    fn topics(&self) -> &'static [&'static str] {
        &["own.play", "own.notes", "scale", "own.slices"]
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
        steps::tick(ctx, rows(ctx));
    }

    fn input(&mut self, ctx: &mut Ctx, i: Input) -> bool {
        match i {
            Input::Pad { col, row, velocity: 0 } => steps::release(ctx, col, row),
            Input::Pad { col, row, velocity } => hit(ctx, col, row, velocity),
            Input::Press(Button::Octave(dir)) => play::shift(ctx, dir, Tune::new(ctx).len()),
            _ => return steps::input(ctx, i, rows(ctx)) || play::input(ctx, i),
        }
        true
    }

    fn lamps(&self, ctx: &Ctx, l: &mut Lamps) {
        let tune = Tune::new(ctx);
        keys::lamps(ctx, &tune, &table(ctx), l);
        let (shown, color) = (steps::Shown::new(ctx, rows(ctx)), ctx.track().map_or(0, |t| crate::lights::clip(t.color)));
        for row in 0..8 {
            let Some(pitches) = pitches(ctx, &tune, row) else { continue };
            for col in 0..8 {
                let step = shown.part.step(col, if with_keys(ctx) { row } else { 0 });
                l.pad(col, row, shown.color(step, &pitches, color));
            }
        }
        steps::buttons(ctx, l, rows(ctx));
    }

    fn notes(&self, ctx: &Ctx) -> Option<Table> {
        Some(table(ctx))
    }

    fn score(&self, ctx: &Ctx) -> Score {
        play::score(ctx)
    }
}
