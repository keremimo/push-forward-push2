//! Keys: the pads play the own track. Fourths: a pad up is 5 half tones, a pad to the right is one. The root and the
//! other notes of the Set's scale are lit.

use super::Pads;
use crate::ctx::{Ctx, News};
use crate::keys::{Button, Dir, Input};
use crate::lights::{self, GREEN, Lamps, WHITE};
use crate::ways::{Curve, Table};

/// Bottom left without a shift: C1, as Push has it.
const LOWEST: i32 = 36;
const UP: i32 = 5;
/// Octaves from there. Beyond, most pads have no note.
const RANGE: std::ops::RangeInclusive<i32> = -3..=6;

pub struct Keys {
    octave: i32,
}

impl Keys {
    pub fn new(ctx: &mut Ctx) -> Self {
        // kept as steps from the lowest, there are no numbers below 0
        let octave = if ctx.kept.json()["octave"].is_u64() { ctx.kept.number("octave") as i32 + RANGE.start() } else { 0 };
        Self { octave: octave.clamp(*RANGE.start(), *RANGE.end()) }
    }

    /// From top left. None: there is no such note.
    fn note(&self, col: u8, row: u8) -> Option<u8> {
        let n = LOWEST + self.octave * 12 + (7 - i32::from(row)) * UP + i32::from(col);
        u8::try_from(n).ok().filter(|n| *n < 128)
    }

    fn shift(&mut self, ctx: &mut Ctx, by: i32) {
        self.octave = (self.octave + by).clamp(*RANGE.start(), *RANGE.end());
        ctx.kept.set("octave", self.octave - RANGE.start());
    }
}

/// The track is ours: it must not change under the hands when the Push 3 goes to another one.
fn stay(ctx: &mut Ctx) {
    if let Some(id) = ctx.track_id() {
        ctx.keep_track(id);
    }
}

impl Pads for Keys {
    fn button(&self) -> Button {
        Button::Note
    }

    fn topics(&self) -> &'static [&'static str] {
        &["scale"]
    }

    fn open(&mut self, ctx: &mut Ctx) {
        stay(ctx);
    }

    /// After a start or a new Live, and when all follows the Push 3 again.
    fn news(&mut self, ctx: &mut Ctx, _: &News) -> bool {
        stay(ctx);
        false
    }

    fn input(&mut self, ctx: &mut Ctx, i: Input) -> bool {
        match i {
            // it sounds already
            Input::Pad { .. } => {}
            Input::Press(Button::Octave(dir)) => self.shift(ctx, if dir == Dir::Up { 1 } else { -1 }),
            _ => return false,
        }
        true
    }

    /// Few and dim: 64 bright pads are too much for the USB port.
    fn lamps(&self, ctx: &Ctx, l: &mut Lamps) {
        let color = lights::dim(ctx.track().map_or(WHITE, |t| lights::clip(t.color)));
        let grey = lights::dim(lights::dim(WHITE));
        let (root, steps) = ctx.set.scale.as_ref().map_or((0, &[][..]), |s| (s.root, &s.steps[..]));
        let plays = ctx.plays().is_some();
        let down: Vec<_> = ctx.held.pads().iter().filter_map(|p| self.note(p.col, p.row)).collect();
        for (row, col) in (0..8_u8).flat_map(|row| (0..8).map(move |col| (row, col))) {
            let Some(note) = self.note(col, row).filter(|_| plays) else {
                continue;
            };
            let light = match (note + 12 - root % 12) % 12 {
                _ if down.contains(&note) => GREEN,
                0 => color,
                step if steps.contains(&step) => grey,
                _ => 0,
            };
            l.pad(col.into(), row.into(), light);
        }
        l.can(Button::Octave(Dir::Down), self.octave > *RANGE.start());
        l.can(Button::Octave(Dir::Up), self.octave < *RANGE.end());
    }

    fn notes(&self, _: &Ctx) -> Option<Table> {
        let note = |i: usize| self.note((i % 8) as u8, 7 - (i / 8) as u8);
        Some(Table::new(std::array::from_fn(note), Curve::Even))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn keys(saved: serde_json::Value) -> (Keys, Ctx) {
        let mut ctx = Ctx::new(&saved);
        (Keys::new(&mut ctx), ctx)
    }

    #[test]
    fn a_layout_in_fourths() {
        let (k, ctx) = keys(json!({}));
        let t = k.notes(&ctx).unwrap().notes;
        assert_eq!((t[0], t[1], t[8], t[63]), (Some(36), Some(37), Some(41), Some(78)));
        assert_eq!((k.note(0, 7), k.note(7, 0)), (Some(36), Some(78)));
    }

    #[test]
    fn octaves_end_and_are_kept() {
        let (mut k, mut ctx) = keys(json!({}));
        let press = |k: &mut Keys, ctx: &mut Ctx, dir, n| {
            (0..n).for_each(|_| assert!(k.input(ctx, Button::Octave(dir).into())));
            k.note(0, 7)
        };
        assert_eq!(press(&mut k, &mut ctx, Dir::Up, 1), Some(48));
        assert_eq!(press(&mut k, &mut ctx, Dir::Down, 9), Some(0));
        assert_eq!(press(&mut k, &mut ctx, Dir::Up, 20), Some(108));
        assert_eq!(k.note(7, 0), None); // 150
        press(&mut k, &mut ctx, Dir::Down, 8);
        assert_eq!(keys(ctx.kept.json()).0.octave, -2);
        for (odd, octave) in [(json!({"octave": 999}), 6), (json!({"octave": "x"}), 0), (json!({"octave": 0}), -3)] {
            assert_eq!(keys(odd).0.octave, octave);
        }
    }
}
