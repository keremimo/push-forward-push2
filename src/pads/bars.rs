//! The loop of the own clip on 16 pads, one for each bar. A long clip: one for 2, 4, .. bars.

use super::steps;
use crate::ctx::Ctx;
use crate::lights::{self, BLUE, GREEN, WHITE};
use crate::model::OwnClip;
use serde_json::json;
use std::time::Duration;

const COUNT: f64 = 16.;
/// Above it.
pub const STEP_ROWS: usize = 4;
/// Two taps so close are one act.
const TWICE: Duration = Duration::from_millis(400);

#[derive(Default)]
pub struct Bars {
    tapped: Option<(usize, Duration)>,
}

/// Beats of one pad.
fn beats(c: &OwnClip) -> f64 {
    let mut n = c.bar();
    while c.end.max(c.loop_end) > n * COUNT && n < 1e6 {
        n *= 2.;
    }
    n
}

impl Bars {
    /// `held`: another one that is down.
    pub fn tap(&mut self, ctx: &mut Ctx, n: usize, held: Option<usize>) {
        let Some(c) = ctx.set.clip.get() else {
            return ctx.say("NO CLIP");
        };
        let twice = self.tapped.is_some_and(|(bar, at)| bar == n && ctx.now < at + TWICE);
        self.tapped = Some((n, ctx.now));
        let Some(other) = held.or(twice.then_some(n)) else {
            let at = n as f64 * beats(c);
            return steps::show_bar(ctx, at, STEP_ROWS);
        };
        let (id, beats) = (c.id, beats(c));
        let (from, to) = (n.min(other) as f64 * beats, (n.max(other) + 1) as f64 * beats);
        self.tapped = None;
        ctx.ask("clip", "set", json!({"clip_id": id, "looping": true, "loop_start": from, "loop_end": to}));
    }
}

/// Where it plays, what the steps show, in the loop, in the clip, not in it.
pub fn color(ctx: &Ctx, n: usize) -> u8 {
    let Some(c) = ctx.set.clip.get() else {
        return 0;
    };
    let from = n as f64 * beats(c);
    let to = from + beats(c);
    let end = c.end.max(c.loop_end);
    let part = steps::part(ctx, STEP_ROWS);
    let grey = lights::dim(lights::dim(WHITE));
    match ctx.set.play.pos {
        Some(p) if p >= from && p < to => lights::dim(GREEN),
        _ if from < end && from < part.to && to > part.from => lights::dim(BLUE),
        _ if c.looping && from < c.loop_end && to > c.loop_start => lights::dim(WHITE),
        _ if from < end => grey,
        _ => 0,
    }
}
