//! Keys: the pads play the own track, in the scale of the Set. The root has the colour of the track.

use super::Pads;
use super::play::{self, Kind};
use super::tune::{Role, Tune};
use crate::ctx::{Ctx, News};
use crate::keys::{Button, Input};
use crate::lights::{self, GREEN, Lamps, WHITE};
use crate::player::Score;
use crate::ways::Table;

/// They are on when nothing else fits. Silent until Live told us what is on the track.
pub struct Keys;

fn table(ctx: &Ctx) -> Table {
    let (known, tune) = (play::kind(ctx) == Kind::Keys, Tune::new(ctx));
    let note = |i: usize| tune.note(ctx, (i / 8) as i32 * tune.up + (i % 8) as i32).filter(|_| known);
    play::table(ctx, std::array::from_fn(note))
}

/// All pads whose first note sounds are green, the others say what they are. Few and dim: 64 bright pads are too much for
/// the USB port.
pub(super) fn lamps(ctx: &Ctx, tune: &Tune, t: &Table, l: &mut Lamps) {
    if ctx.plays().is_some() {
        let (color, grey, down) = (play::track_color(ctx), lights::dim(lights::dim(WHITE)), play::sounding(ctx));
        for (i, note) in t.notes.iter().enumerate() {
            let light = match note.map(|n| (down.contains(&n), tune.role(n))) {
                Some((true, _)) => GREEN,
                Some((_, Role::Root)) => color,
                Some((_, Role::InScale)) => grey,
                _ => 0,
            };
            l.pad(i % 8, 7 - i / 8, light);
        }
    }
    play::octave_lamps(ctx, l);
    play::lamps(ctx, l);
}

impl Pads for Keys {
    fn button(&self) -> Button {
        Button::Note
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
            Input::Press(Button::Octave(dir)) => play::shift(ctx, dir, Tune::new(ctx).len()),
            _ => return play::input(ctx, i),
        }
        true
    }

    fn lamps(&self, ctx: &Ctx, l: &mut Lamps) {
        lamps(ctx, &Tune::new(ctx), &table(ctx), l);
    }

    fn notes(&self, ctx: &Ctx) -> Option<Table> {
        Some(table(ctx))
    }

    fn score(&self, ctx: &Ctx) -> Score {
        play::score(ctx)
    }
}
