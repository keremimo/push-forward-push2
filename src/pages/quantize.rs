//! Quantize: how the button does it, and what Live does with notes that are recorded. Opens when the button is held.

use super::Page;
use super::choices::{Choice, ChoicesView, Hand};
use crate::ctx::{Ctx, GRIDS, RECORD_GRIDS, What};
use crate::keys::{Button, Input};
use crate::lights::Lamps;
use crate::view::Body;

const COUNT_IN: [&str; 4] = ["None", "1 Bar", "2 Bars", "4 Bars"];

#[derive(Default)]
pub struct Quantize {
    hand: Hand,
}

fn view(ctx: &Ctx) -> ChoicesView {
    let amounts: Vec<_> = (1..=10).map(|n| format!("{n}0 %")).collect();
    let what = What::RecordQuantize;
    let recording = ctx.param(what).map_or(0, |p| ctx.shown(what, p.v) as usize);
    ChoicesView {
        lists: vec![
            Choice::new("Grid", &GRIDS, ctx.grid() - 1),
            Choice::new("Amount", &amounts, ctx.amount() - 1),
            Choice::new("Recording", &RECORD_GRIDS, recording),
            Choice::new("Count-In", &COUNT_IN, ctx.set.transport.count_in),
        ],
    }
}

impl Page for Quantize {
    fn button(&self) -> Button {
        Button::Quantize
    }

    fn name(&self) -> &'static str {
        "quantize"
    }

    fn input(&mut self, ctx: &mut Ctx, i: Input) -> bool {
        let v = view(ctx);
        let Some((list, n)) = self.hand.input(&v, i) else {
            return false;
        };
        match list {
            0 => ctx.keep_grid(n + 1, ctx.amount()),
            1 => ctx.keep_grid(ctx.grid(), n + 1),
            _ if n == v.lists[list].picked => {}
            2 => ctx.put(What::RecordQuantize, n as f64),
            _ => ctx.say("SET THE COUNT-IN ON THE PUSH 3"), // Live lets nobody else
        }
        true
    }

    fn body(&self, ctx: &Ctx) -> Body {
        Body::Choices(view(ctx))
    }

    fn lamps(&self, ctx: &Ctx, l: &mut Lamps) {
        view(ctx).lamps(l);
    }
}
