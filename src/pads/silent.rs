//! An own track that plays no notes: audio, group, return or master. The pads are dark, and the screen says why.

use super::Pads;
use super::play::{self, Kind};
use crate::ctx::{Ctx, News};
use crate::keys::{Button, Input};
use crate::lights::Lamps;

#[derive(Default)]
pub struct Silent {
    /// The screen said it of this one.
    said: Option<u64>,
}

impl Silent {
    fn say(&mut self, ctx: &mut Ctx) {
        self.said = ctx.track_id();
        ctx.say("THIS TRACK PLAYS NO NOTES");
    }
}

impl Pads for Silent {
    fn button(&self) -> Button {
        Button::Note
    }

    fn fits(&self, ctx: &Ctx) -> bool {
        play::kind(ctx) == Kind::None
    }

    fn open(&mut self, ctx: &mut Ctx) {
        play::open(ctx);
        self.say(ctx);
    }

    fn news(&mut self, ctx: &mut Ctx, n: &News) -> bool {
        play::news(ctx, n)
    }

    fn tick(&mut self, ctx: &mut Ctx) {
        if self.said != ctx.track_id() && !ctx.says_track_gone() {
            self.say(ctx);
        }
    }

    fn input(&mut self, ctx: &mut Ctx, i: Input) -> bool {
        match i {
            Input::Pad { velocity, .. } => {
                if velocity > 0 {
                    self.say(ctx);
                }
                true
            }
            Input::Press(Button::Accent | Button::Repeat | Button::Layout | Button::Octave(_)) => {
                self.say(ctx);
                true
            }
            Input::Press(Button::Scene(_)) => false, // Repeat can be on for other tracks
            _ => play::input(ctx, i),
        }
    }

    fn lamps(&self, ctx: &Ctx, l: &mut Lamps) {
        play::arrow_lamps(ctx, l);
    }
}
