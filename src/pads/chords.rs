//! Chords of the Set's scale. Each column is a step of it. From below: triad, its two inversions, seventh chord. Above
//! them four octaves of single notes, each over the chord with the same root.

use super::play::{self, KEYS, Kind};
use super::tune::Tune;
use super::{Pads, keys};
use crate::ctx::{Ctx, News};
use crate::keys::{Button, Input};
use crate::lights::Lamps;
use crate::player::Score;
use crate::ways::{MORE, Table};

pub struct Chords;

/// By row: which notes of the scale over the one of the column. `octave`: how many there are in one.
fn chord(row: i32, octave: i32) -> [Option<i32>; 1 + MORE] {
    match row {
        0 => [Some(0), Some(2), Some(4), None],
        1 => [Some(2), Some(4), Some(octave), None],
        2 => [Some(4), Some(octave), Some(octave + 2), None],
        3 => [Some(0), Some(2), Some(4), Some(6)],
        _ => [Some((row - 3) * octave), None, None, None],
    }
}

fn table(ctx: &Ctx) -> Table {
    let tune = Tune::chords(ctx);
    let mut t = play::table(ctx, [None; 64]);
    for i in 0..64 {
        // an octave over the keys: low chords are mud
        let notes = chord(i as i32 / 8, tune.len()).map(|n| tune.note(ctx, tune.len() + i as i32 % 8 + n?));
        (t.notes[i], t.more[i]) = (notes[0], [notes[1], notes[2], notes[3]]);
    }
    t
}

impl Pads for Chords {
    fn button(&self) -> Button {
        Button::Note
    }

    fn fits(&self, ctx: &Ctx) -> bool {
        play::kind(ctx) == Kind::Keys && KEYS.is(ctx, "chords")
    }

    fn topics(&self) -> &'static [&'static str] {
        &["own.play", "scale", "own.slices"]
    }

    fn open(&mut self, ctx: &mut Ctx) {
        play::open(ctx);
    }

    fn news(&mut self, ctx: &mut Ctx, n: &News) -> bool {
        play::news(ctx, n)
    }

    fn tick(&mut self, ctx: &mut Ctx) {
        play::tick(ctx);
    }

    fn input(&mut self, ctx: &mut Ctx, i: Input) -> bool {
        match i {
            Input::Pad { col, row, velocity } => play::hit(ctx, &table(ctx), col, row, velocity),
            Input::Press(Button::Octave(dir)) => play::shift(ctx, dir, Tune::chords(ctx).len()),
            _ => return play::input(ctx, i),
        }
        true
    }

    fn lamps(&self, ctx: &Ctx, l: &mut Lamps) {
        keys::lamps(ctx, &Tune::chords(ctx), &table(ctx), l);
    }

    fn notes(&self, ctx: &Ctx) -> Option<Table> {
        Some(table(ctx))
    }

    fn score(&self, ctx: &Ctx) -> Score {
        play::score(ctx)
    }
}
