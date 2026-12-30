//! Session: 8 tracks and 8 scenes, one pad for each clip.

use super::Pads;
use crate::ctx::{Ctx, EIGHT, News, track_ref};
use crate::keys::{Button, Dir, Input};
use crate::lights::{self, Lamps, RED};
use crate::model::{Play, Slot, SlotClip};
use serde_json::json;
use std::time::Duration;

/// A pad that was pressed blinks so long, if Live says nothing: nothing changed there.
const PRESSED: Duration = Duration::from_secs(1);
/// In one turn: lit and dim.
const PULSE: u128 = 500;
const BLINK: u128 = 125;

#[derive(Default)]
pub struct Session {
    /// Pads that were pressed just now: track, scene, when.
    pressed: Vec<(usize, usize, Duration)>,
}

fn clip(ctx: &Ctx, track: usize, scene: usize) -> Option<&SlotClip> {
    ctx.set.window.slot(track, scene).and_then(Slot::clip)
}

impl Session {
    fn pad(&mut self, ctx: &mut Ctx, track: usize, scene: usize) {
        let w = &ctx.set.window;
        let (column, row) = (w.column(track).map(|t| track_ref(t.id)), w.row(scene).map(|s| track_ref(s.id)));
        if ctx.held.with(Button::StopClip) {
            if let Some(track) = column {
                ctx.ask("track", "stop", json!({"track": track}));
            }
        } else if let (Some(_), Some(c), Some(r)) = (clip(ctx, track, scene), column, row) {
            ctx.ask("session", "fire_clip", json!({"track": c, "scene": r}));
            self.pressed.push((track, scene, ctx.now));
        }
    }

    fn light(&self, ctx: &Ctx, track: usize, scene: usize) -> u8 {
        let Some(clip) = clip(ctx, track, scene) else {
            return 0;
        };
        let first_half = |half: u128| (ctx.now.as_millis() / half).is_multiple_of(2);
        let color = lights::clip(clip.color);
        let pressed = self.pressed.iter().any(|p| (p.0, p.1) == (track, scene));
        match clip.play {
            _ if pressed && !first_half(BLINK) => 0,
            Play::Queued if !first_half(BLINK) => 0,
            _ if pressed => color,
            Play::Recording => RED,
            Play::Playing if !first_half(PULSE) => lights::dim(color),
            _ => color,
        }
    }
}

impl Pads for Session {
    fn button(&self) -> Button {
        Button::Session
    }

    fn input(&mut self, ctx: &mut Ctx, i: Input) -> bool {
        let (track, scene) = ctx.place();
        match i {
            Input::Pad { col, row, velocity } => {
                if velocity > 0 {
                    self.pad(ctx, track + usize::from(col), scene + usize::from(row));
                }
            }
            Input::Press(Button::Scene(n)) => {
                if let Some(id) = ctx.set.window.row(scene + usize::from(n)).map(|r| r.id) {
                    ctx.ask("session", "fire_scene", json!({"scene": track_ref(id)}));
                }
            }
            Input::Press(Button::Arrow(dir)) => {
                let far = if ctx.held.is(Button::Shift) { EIGHT as isize } else { 1 };
                match dir {
                    Dir::Left => ctx.go(-far, 0),
                    Dir::Right => ctx.go(far, 0),
                    Dir::Up => ctx.go(0, -far),
                    Dir::Down => ctx.go(0, far),
                }
            }
            _ => return false,
        }
        true
    }

    fn news(&mut self, _: &mut Ctx, n: &News) -> bool {
        if matches!(n, News::Topic(t) if t == "own.window") {
            self.pressed.clear();
        }
        false
    }

    fn tick(&mut self, ctx: &mut Ctx) {
        self.pressed.retain(|p| ctx.now < p.2 + PRESSED);
    }

    fn lamps(&self, ctx: &Ctx, l: &mut Lamps) {
        let ((track, scene), w) = (ctx.place(), &ctx.set.window);
        for row in 0..EIGHT {
            for col in 0..EIGHT {
                l.pad(col, row, self.light(ctx, track + col, scene + row));
            }
            l.can(Button::Scene(row as u8), scene + row < w.total_scenes);
        }
        l.arrows([track > 0, track + EIGHT < w.total_tracks, scene > 0, scene + EIGHT < w.total_scenes]);
    }
}
