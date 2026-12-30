//! The buttons that work on the own clip and its track, whatever page is open. `ui` asks these functions, one each.

use crate::ctx::{Ctx, LENGTHS, Switch};
use crate::keys::{Button, Input};
use crate::lights::{Lamps, RED, WHITE};
use crate::pads::steps;
use crate::pages::{self, row::RowView};
use crate::view::Body;
use std::time::Duration;

/// Fixed Length held: its lengths. Not at once, or a short press flickers.
const SHOW: Duration = Duration::from_millis(200);
/// Quantize held: its page.
const PAGE: Duration = Duration::from_millis(500);

/// Before the page: a held button takes those at the screen, and a held step the knobs.
pub fn first(ctx: &mut Ctx, i: Input) -> bool {
    if steps::first(ctx, i) {
        return true;
    }
    match i {
        Input::Press(Button::Lower(n)) if ctx.held.with(Button::FixedLength) => {
            ctx.fix(true, n.into());
            return true;
        }
        // Delete and Automate: a knob that follows is meant alone, see `Ctx::wipe`. So the whole clip waits until one is let go
        Input::Press(Button::Automate) => {
            ctx.clips.not_all = false;
            return ctx.held.with(Button::Delete);
        }
        Input::Touch(_, true) | Input::Turn(..) | Input::Press(Button::Delete) if ctx.held.is(Button::Automate) => {
            ctx.clips.not_all = true;
        }
        Input::Press(Button::Duplicate) => _ = ctx.end_taken(), // the pads can have missed that it was let go
        // of a clip or a scene
        Input::Pad { velocity: 1.., .. } | Input::Press(Button::Scene(_)) if ctx.held.with(Button::Automate) => {
            ctx.clips.not_all = true;
        }
        // the page has another use for these: not the track too
        Input::Press(Button::Upper(_)) => {
            for b in [Button::Mute, Button::Solo, Button::StopClip] {
                ctx.held.with(b);
            }
        }
        // the first of the two that is let go: fingers do not go up in order
        Input::Release(b @ (Button::Automate | Button::Delete)) => {
            let other = if b == Button::Delete { Button::Automate } else { Button::Delete };
            if ctx.held.with(other) && !std::mem::replace(&mut ctx.clips.not_all, true) {
                ctx.clear_automation();
            }
        }
        _ => {}
    }
    false
}

/// After page and pads: what is left for the own clip.
pub fn input(ctx: &mut Ctx, i: Input) -> bool {
    match i {
        Input::Press(Button::New) => ctx.new_clip(),
        Input::Press(Button::DoubleLoop) => ctx.double_loop(),
        Input::Press(Button::Automate) => {
            if ctx.held.is(Button::Shift) {
                ctx.restore_automation();
            } else {
                ctx.switch(Switch::Automation);
            }
        }
        // these can be held for something else: `Short` says that they were not
        Input::Press(Button::Duplicate | Button::Quantize | Button::FixedLength) => {}
        Input::Short(Button::Duplicate) => ctx.copy_own_clip(),
        Input::Short(Button::Quantize) => ctx.quantize_own_clip(),
        Input::Short(Button::FixedLength) => ctx.fix(!ctx.fixed(), ctx.length()),
        _ => return false,
    }
    true
}

/// Each 25 ms.
pub fn tick(ctx: &mut Ctx) {
    ctx.look_at_block(ctx.overview());
    if ctx.held.long(Button::Quantize, ctx.now, PAGE) {
        ctx.open = Some(Button::Quantize);
    }
}

fn lengths(ctx: &Ctx) -> bool {
    ctx.held.since(Button::FixedLength).is_some_and(|since| ctx.now >= since + SHOW)
}

/// In place of the page.
pub fn body(ctx: &Ctx) -> Option<Body> {
    let lengths = lengths(ctx).then(|| {
        Body::Row(RowView {
            title: "FIXED LENGTH".into(),
            line: "RECORD MAKES A NEW CLIP THIS LONG".into(),
            options: LENGTHS.iter().map(|l| l.0.into()).collect(),
            picked: ctx.fixed().then_some(ctx.length()),
        })
    });
    lengths.or_else(|| pages::steps::body(ctx))
}

/// Before pads and page: what they say of a button counts.
pub fn lamps(ctx: &Ctx, l: &mut Lamps) {
    for b in [Button::New, Button::Duplicate, Button::DoubleLoop, Button::Delete, Button::Select] {
        l.on(b, ctx.held.is(b), WHITE);
    }
    l.on(Button::FixedLength, ctx.fixed(), WHITE);
    l.on(Button::Automate, ctx.set.transport.automation, RED);
}

/// After the page: the buttons of [`body`].
pub fn over(ctx: &Ctx, l: &mut Lamps) {
    if lengths(ctx) {
        for n in 0..8 {
            l.on(Button::Lower(n), ctx.fixed() && ctx.length() == usize::from(n), WHITE);
        }
    }
}
