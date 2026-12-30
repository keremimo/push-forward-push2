//! A Simpler that plays slices: one pad for each, in the order of the 64 pads of a drum rack.

use super::play::{self, Kind};
use super::{Pads, drums};
use crate::ctx::{Ctx, News};
use crate::keys::{Button, Dir, Input};
use crate::lights::{GREEN, Lamps};
use crate::player::Score;
use crate::ways::Table;

/// Live gives the first slice this note.
const FIRST: usize = 36;

#[derive(Default)]
pub struct Slices {
    /// The slice at the lower left.
    from: usize,
}

impl Slices {
    fn count(ctx: &Ctx) -> usize {
        ctx.set.slices.get().map_or(0, |s| s.count.min(128 - FIRST))
    }

    /// There can be fewer by now.
    fn first(&self, ctx: &Ctx) -> usize {
        self.from.min(Self::count(ctx).saturating_sub(1) / 4 * 4)
    }

    fn table(&self, ctx: &Ctx) -> Table {
        let (from, count) = (self.first(ctx), Self::count(ctx));
        let note = |i: usize| Some(from + drums::place(i)).filter(|n| *n < count).map(|n| (FIRST + n) as u8);
        play::table(ctx, std::array::from_fn(note))
    }
}

impl Pads for Slices {
    fn button(&self) -> Button {
        Button::Note
    }

    fn fits(&self, ctx: &Ctx) -> bool {
        play::kind(ctx) == Kind::Slices
    }

    fn topics(&self) -> &'static [&'static str] {
        &["own.play", "own.slices"]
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
            Input::Pad { col, row, velocity } => play::hit(ctx, &self.table(ctx), col, row, velocity),
            Input::Press(Button::Octave(dir)) => {
                let (from, by) = (self.first(ctx), drums::far(ctx));
                self.from = if dir == Dir::Up { from + by } else { from.saturating_sub(by) };
                self.from = self.first(ctx);
            }
            _ => return play::input(ctx, i),
        }
        true
    }

    fn lamps(&self, ctx: &Ctx, l: &mut Lamps) {
        if ctx.plays().is_some() {
            let (color, down) = (play::track_color(ctx), play::sounding(ctx));
            for (i, note) in self.table(ctx).notes.iter().enumerate() {
                l.pad(i % 8, 7 - i / 8, note.map_or(0, |n| if down.contains(&n) { GREEN } else { color }));
            }
        }
        l.can(Button::Octave(Dir::Down), self.first(ctx) > 0);
        l.can(Button::Octave(Dir::Up), self.first(ctx) + 4 < Self::count(ctx));
        play::lamps(ctx, l);
    }

    fn notes(&self, ctx: &Ctx) -> Option<Table> {
        Some(self.table(ctx))
    }

    fn score(&self, ctx: &Ctx) -> Score {
        play::score(ctx)
    }
}
