//! Session: 8 tracks and 8 scenes, one pad for each clip. While its button is held: the whole Set, 8 x 8 clips a pad.

use super::Pads;
use crate::alone;
use crate::ctx::{BLOCK, Ctx, EIGHT, News, track_ref};
use crate::keys::{Button, Dir, Input};
use crate::lights::{self, GREEN, Lamps, RED, RED_SHADE, WHITE};
use crate::model::{Play, Slot, SlotClip};
use serde_json::json;
use std::time::Duration;

/// A pad that was pressed blinks so long, if Live says nothing: nothing changed there.
const PRESSED: Duration = Duration::from_secs(1);
/// In one turn: lit and dim.
const PULSE: u128 = 500;
const BLINK: u128 = 125;
/// The own clip is white for a moment, once in this time.
const OWN: u128 = 1000;

#[derive(Default)]
pub struct Session {
    /// Pads that were pressed just now: track, scene, when.
    pressed: Vec<(usize, usize, Duration)>,
}

fn clip(ctx: &Ctx, track: usize, scene: usize) -> Option<&SlotClip> {
    ctx.set.window.slot(track, scene).and_then(Slot::clip)
}

/// An empty slot of a track that can be armed.
fn can_record(ctx: &Ctx, track: usize, scene: usize) -> bool {
    let w = &ctx.set.window;
    let can_arm = || w.column(track).and_then(|c| ctx.find_track(c.id)).is_some_and(|t| t.can_arm);
    matches!(w.slot(track, scene), Some(Slot::Empty)) && can_arm()
}

/// An empty slot of an armed track: a clip can be recorded there. `tracks` has our own presses already, the window only
/// what Live said.
fn records(ctx: &Ctx, track: usize, scene: usize) -> bool {
    let w = &ctx.set.window;
    let armed = || w.column(track).is_some_and(|c| ctx.find_track(c.id).map_or(c.arm, |t| t.arm));
    matches!(w.slot(track, scene), Some(Slot::Empty)) && armed()
}

impl Session {
    fn pad(&mut self, ctx: &mut Ctx, track: usize, scene: usize) {
        let w = &ctx.set.window;
        let (column, row) = (w.column(track).map(|t| t.id), w.row(scene).map(|s| s.id));
        let there_is = clip(ctx, track, scene);
        let (clip, recording) = (there_is.map(|c| c.id), there_is.is_some_and(|c| c.play == Play::Recording));
        let (Some(t), Some(s)) = (column, row) else {
            return; // the Set ends before
        };
        if ctx.held.with(Button::StopClip) {
            alone::stop(ctx, t);
        } else if let Some(b) = alone::held_switch(ctx) {
            alone::switch(ctx, b, t);
        } else if ctx.held.with(Button::Delete) {
            there(ctx, clip, Ctx::delete_clip);
        } else if ctx.held.with(Button::Duplicate) {
            copy(ctx, clip, t, s);
        } else if ctx.held.with(Button::Select) {
            pick(ctx, clip, track, scene);
        } else if ctx.held.with(Button::Quantize) {
            there(ctx, clip, Ctx::quantize_clip);
        } else if let Some(id) = clip {
            if recording {
                ctx.end_recording(id);
            } else {
                ctx.ask("session", "fire_clip", json!({"track": track_ref(t), "scene": track_ref(s)}));
            }
            self.pressed.push((track, scene, ctx.now));
            if ctx.clip_picked() && ctx.track_id() == Some(t) {
                ctx.pick_clip(clip);
            }
        } else if records(ctx, track, scene) || can_record(ctx, track, scene) {
            self.pressed.push((track, scene, ctx.now));
            ctx.arm_to_record(t);
            if ctx.track_id() != Some(t) || !ctx.begins_in(s) {
                pick(ctx, None, track, scene); // Record and all buttons for the own clip are for this one now
            }
            ctx.record();
        }
    }

    fn scene(&mut self, ctx: &mut Ctx, scene: usize) {
        let Some(id) = ctx.set.window.row(scene).map(|r| r.id) else {
            return;
        };
        if ctx.held.with(Button::StopClip) {
            alone::stop_all(ctx);
        } else if let Some(b) = alone::held_switch(ctx) {
            ctx.say(&format!("{} DOES NOTHING WITH A SCENE", alone::word(b)));
        } else if ctx.held.with(Button::Delete) {
            ctx.delete_scene(id);
        } else if ctx.held.with(Button::Duplicate) {
            ctx.copy_scene(id);
        } else if ctx.held.with(Button::Select) {
            if let Some(track) = ctx.track_id() {
                ctx.keep_track(track);
                ctx.show_own_track();
                ctx.pick_slot(id);
            }
        } else if !ctx.held.with(Button::Quantize) {
            ctx.ask("session", "fire_scene", json!({"scene": track_ref(id)}));
        }
    }

    fn light(&self, ctx: &Ctx, track: usize, scene: usize) -> u8 {
        let w = &ctx.set.window;
        let own = match (w.column(track), w.row(scene), w.slot(track, scene)) {
            (Some(t), Some(s), Some(slot)) => ctx.is_own_slot(t.id, s.id, slot),
            _ => false,
        };
        if own && ctx.now.as_millis() % OWN < BLINK {
            return WHITE;
        }
        let first_half = |half: u128| (ctx.now.as_millis() / half).is_multiple_of(2);
        let pressed = self.pressed.iter().any(|p| (p.0, p.1) == (track, scene));
        let Some(clip) = clip(ctx, track, scene) else {
            // it waits for the next bar
            let soon = pressed || w.column(track).is_some_and(|c| c.fired == Some(scene));
            return match records(ctx, track, scene) {
                true if soon && first_half(BLINK) => RED,
                true if soon => 0,
                true => RED_SHADE,
                false if own => lights::dim(lights::dim(WHITE)),
                false => 0,
            };
        };
        let color = lights::clip(clip.color);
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

/// The first pad with a clip is what, the next ones are where.
fn copy(ctx: &mut Ctx, clip: Option<u64>, track: u64, scene: u64) {
    match (ctx.taken_clip(), clip) {
        (Some(id), _) if clip == Some(id) => {}
        (Some(id), _) => {
            ctx.use_taken();
            ctx.paste_clip(id, track, scene);
        }
        (None, Some(id)) => {
            ctx.take_clip(id);
            ctx.say("NOW TAP WHERE THE COPY GOES");
        }
        (None, None) => ctx.say("NO CLIP THERE"),
    }
}

/// What a held button does with a clip.
fn there(ctx: &mut Ctx, clip: Option<u64>, f: fn(&mut Ctx, u64)) {
    match clip {
        Some(id) => f(ctx, id),
        None => ctx.say("NO CLIP THERE"),
    }
}

/// Without starting it.
fn pick(ctx: &mut Ctx, clip: Option<u64>, track: usize, scene: usize) {
    let w = &ctx.set.window;
    let (Some(t), Some(s)) = (w.column(track), w.row(scene)) else {
        return;
    };
    let (group, t, s) = (t.kind == "group", t.id, s.id);
    if group {
        return ctx.say("NO CLIPS ON A GROUP TRACK");
    }
    if ctx.track_id() == Some(t) {
        ctx.keep_track(t); // and its device
    } else {
        ctx.pick_track(t);
    }
    match clip {
        Some(id) => ctx.pick_clip(Some(id)),
        None => ctx.pick_slot(s),
    }
}

/// In the overview: goes to the 8 x 8 clips of this pad. `from`: those of the first one.
fn go_to(ctx: &mut Ctx, from: (usize, usize), col: Option<usize>, row: usize) {
    let at = ctx.place();
    let by = |to: usize, at: usize| to as isize - at as isize;
    ctx.go(col.map_or(0, |c| by(from.0 + c * EIGHT, at.0)), by(from.1 + row * EIGHT, at.1));
}

/// The 8 x 8 clips from here on: where we are, one that plays, clips, no clips, not in the Set.
fn block(ctx: &Ctx, track: usize, scene: usize) -> u8 {
    let (w, at) = (&ctx.set.window, ctx.place());
    if track >= w.total_tracks || scene >= w.total_scenes {
        return 0;
    }
    let covers = |from: usize, at: usize| from < at + EIGHT && at < from + EIGHT;
    if covers(track, at.0) && covers(scene, at.1) {
        return WHITE;
    }
    let slots = (scene..scene + EIGHT).flat_map(|s| (track..track + EIGHT).map(move |t| (t, s)));
    let clips = || slots.clone().filter_map(|(t, s)| clip(ctx, t, s));
    let grey = lights::dim(WHITE);
    match clips().next() {
        _ if clips().any(|c| matches!(c.play, Play::Playing | Play::Recording)) => lights::dim(GREEN),
        Some(_) => grey,
        None => lights::dim(grey),
    }
}

impl Pads for Session {
    fn button(&self) -> Button {
        Button::Session
    }

    fn open(&mut self, ctx: &mut Ctx) {
        ctx.end_taken();
    }

    fn input(&mut self, ctx: &mut Ctx, i: Input) -> bool {
        let (track, scene) = ctx.place();
        let overview = ctx.overview();
        match (i, overview) {
            (Input::Pad { velocity: 0, .. }, _) => {}
            (Input::Pad { col, row, .. }, Some(from)) => go_to(ctx, from, Some(col.into()), row.into()),
            (Input::Pad { col, row, .. }, None) => self.pad(ctx, track + usize::from(col), scene + usize::from(row)),
            (Input::Press(Button::Scene(n)), Some(from)) => go_to(ctx, from, None, n.into()),
            (Input::Press(Button::Scene(n)), None) => self.scene(ctx, scene + usize::from(n)),
            (Input::Release(Button::Duplicate), _) => {
                if let Some(id) = ctx.end_taken() {
                    ctx.copy_clip(id);
                }
            }
            (Input::Press(Button::Arrow(dir)), _) => {
                if ctx.held.with(Button::Duplicate) {
                    ctx.use_taken();
                }
                let far = match () {
                    () if overview.is_some() => BLOCK as isize,
                    () if ctx.held.is(Button::Shift) => EIGHT as isize,
                    () => 1,
                };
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
        let overview = ctx.overview();
        for row in 0..EIGHT {
            for col in 0..EIGHT {
                let light = match overview {
                    Some((t, s)) => block(ctx, t + col * EIGHT, s + row * EIGHT),
                    None => self.light(ctx, track + col, scene + row),
                };
                l.pad(col, row, light);
            }
            let there = overview.map_or(scene + row, |(_, s)| s + row * EIGHT);
            l.can(Button::Scene(row as u8), there < w.total_scenes);
        }
        l.arrows([track > 0, track + EIGHT < w.total_tracks, scene > 0, scene + EIGHT < w.total_scenes]);
    }
}
