//! What the 64 pads do, with the scene buttons, arrows, octave buttons and the strip. A new mode: a file here and a line
//! in [`all`]. See BUILDING.md.

mod bars;
pub mod chords;
pub mod drums;
pub mod key_steps;
pub mod keys;
pub mod play;
mod rack;
pub mod session;
pub mod silent;
pub mod slices;
pub mod steps;
mod tune;

use crate::ctx::{Ctx, News};
use crate::keys::{Button, Input};
use crate::lights::Lamps;
use crate::player::Score;
use crate::ways::Table;

pub trait Pads {
    /// `Session` or `Note`.
    fn button(&self) -> Button;

    /// More than one can have the same button: the first of [`all`] that fits is on. Looked at again all the time, for
    /// example because the own track is another one.
    fn fits(&self, _: &Ctx) -> bool {
        true
    }

    /// As in `Page`.
    fn topics(&self) -> &'static [&'static str] {
        &[]
    }

    /// Its button was pressed.
    fn open(&mut self, _: &mut Ctx) {}

    /// Pads and scene buttons, and what the page did not take. True: it was for us.
    fn input(&mut self, ctx: &mut Ctx, i: Input) -> bool;

    /// As in `Page`.
    fn news(&mut self, _: &mut Ctx, _: &News) -> bool {
        false
    }

    /// Each 25 ms while it is on.
    fn tick(&mut self, _: &mut Ctx) {}

    /// All 64 pads, and the buttons that it takes.
    fn lamps(&self, ctx: &Ctx, l: &mut Lamps);

    /// Some: the pads play the own track, with these notes. They sound without us, straight from the listening thread.
    fn notes(&self, _: &Ctx) -> Option<Table> {
        None
    }

    /// Notes that play by themselves, in time. Needs the topic `own.play` and `notes`.
    fn score(&self, _: &Ctx) -> Score {
        Score::default()
    }
}

/// The first one is there at the first start.
pub fn all(ctx: &mut Ctx) -> Vec<Box<dyn Pads>> {
    vec![
        Box::new(session::Session::default()),
        Box::new(silent::Silent::default()),
        Box::new(drums::Drums::new(ctx)),
        Box::new(slices::Slices::default()),
        Box::new(chords::Chords),
        Box::new(key_steps::KeySteps),
        Box::new(keys::Keys), // the last one of Note: it always fits
    ]
}
