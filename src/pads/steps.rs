//! Steps of the own clip on pads, for drums and for keys: what a press does, the lights, the knobs while a step is held,
//! and which part of the clip is shown. Which pads are steps, and of which sound: `drums` and `key_steps`.

use super::play::{GRIDS, SIXTEENTH, keep_text};
use crate::ctx::{Act, Cell, Ctx, Down, EIGHT, Kept, Press, Steps};
use crate::keys::{Button, Dir, Enc, Input};
use crate::lights::{self, GREEN, Lamps, WHITE, YELLOW};
use crate::model::Note;
use std::time::Duration;

/// Let go earlier: the note is removed.
const SHORT: Duration = Duration::from_millis(400);
/// Held for so long, it shows its values, and a later step makes it longer. Two fingers that play fast are two steps.
const HOLD: Duration = Duration::from_millis(200);
/// Rounding errors are smaller.
const TINY: f64 = 1e-6;
/// Hold with a step: nothing sensible.
const OTHERS: [Button; 3] = [Button::Solo, Button::Duplicate, Button::Quantize];

/// The part of the clip on the pads.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub from: f64,
    pub to: f64,
    /// Of a step.
    pub beats: f64,
    /// Steps in a row.
    pub columns: usize,
}

pub fn saved(kept: &Kept) -> Steps {
    let grid = GRIDS.iter().position(|g| g.0 == kept.text("steps")).unwrap_or(SIXTEENTH);
    Steps { grid, ..Steps::default() }
}

/// Of so many rows, one after the other. Six triplets in a row, so that a row is a whole beat again.
pub fn part(ctx: &Ctx, rows: usize) -> Part {
    let (name, beats, _) = GRIDS[ctx.steps.grid];
    let columns = if name.ends_with('t') { 6 } else { EIGHT };
    let long = (columns * rows) as f64 * beats;
    let from = ((ctx.steps.at + TINY) / long).floor() * long;
    Part { from, to: from + long, beats, columns }
}

impl Part {
    /// `row`: from the top, of those that show steps. None: there is no step.
    pub fn step(&self, col: usize, row: usize) -> Option<i64> {
        (col < self.columns).then(|| (self.from / self.beats).round() as i64 + (row * self.columns + col) as i64)
    }
}

/// Of the layout that is on. None: it has no steps.
fn rows(ctx: &Ctx) -> Option<usize> {
    super::drums::step_rows(ctx).or(super::key_steps::step_rows(ctx))
}

/// For the picture of the whole clip.
pub fn shown_part(ctx: &Ctx) -> Option<(f64, f64)> {
    let part = part(ctx, rows(ctx).filter(|_| ctx.kept.text("pads") == "note")?);
    ctx.known_clip().map(|_| (part.from, part.to))
}

fn in_cell(ctx: &Ctx, cell: &Cell) -> Vec<Note> {
    ctx.notes().iter().filter(|n| cell.has(n)).copied().collect()
}

fn numbers(notes: &[Note]) -> Vec<u64> {
    notes.iter().map(|n| n.id).collect()
}

/// `row`: from the top. `velocity`: as it shall be.
pub fn press(ctx: &mut Ctx, (col, row): (u8, u8), cell: Option<Cell>, velocity: u8) {
    let Some(cell) = cell else {
        return ctx.say("TRIPLETS: SIX STEPS IN A ROW");
    };
    let act = match () {
        () if ctx.held.with(Button::Delete) => Act::Delete,
        () if ctx.held.with(Button::Mute) => Act::Mute,
        () if ctx.held.with(Button::Select) => Act::Look,
        () if OTHERS.iter().any(|b| ctx.held.with(*b)) => return ctx.say("WITH A STEP: DELETE, MUTE OR SELECT"),
        () => Act::Set,
    };
    if ctx.set.clip == crate::ctx::Told::Nothing && ctx.clip_id().is_none() {
        if act != Act::Set {
            return ctx.say("NO CLIP");
        }
        ctx.make_clip();
    }
    let clip = ctx.clip_id();
    ctx.steps.early.push(Press { col, row, clip, cell, velocity, act, since: ctx.now, up: None });
    look(ctx);
}

/// Does what waited, as soon as it can.
pub fn look(ctx: &mut Ctx) {
    // another clip is ours by now: they mean nothing there
    let (clip, before) = (ctx.clip_id(), ctx.steps.down.len());
    ctx.steps.down.retain(|d| Some(d.clip) == clip);
    if ctx.steps.down.len() < before {
        turn_ends(ctx);
    }
    while let Some(p) = ctx.next_press() {
        ctx.steps.making = false; // the clip is there
        act(ctx, p);
    }
}

fn act(ctx: &mut Ctx, p: Press) {
    let Some((clip, whole, endless)) = ctx.known_clip().map(|c| (c.id, ctx.whole_clip(c), c.endless)) else {
        return;
    };
    let at = p.cell.start();
    if at < whole.0 - TINY || (at > whole.1 - TINY && !endless) {
        return ctx.say(if at < whole.0 { "THE CLIP STARTS LATER" } else { "THE CLIP ENDS BEFORE: DOUBLE LOOP MAKES IT LONGER" });
    }
    let there = in_cell(ctx, &p.cell);
    match p.act {
        Act::Delete if !there.is_empty() => return ctx.remove_notes(clip, numbers(&there)),
        Act::Mute if !there.is_empty() => {
            let mute = if there.iter().all(|n| n.mute) { 0. } else { 1. };
            return ctx.change_notes(clip, "mute", there.iter().map(|n| (n.id, mute)).collect(), false);
        }
        Act::Delete | Act::Mute => return,
        Act::Set | Act::Look => {}
    }
    let empty = p.act == Act::Set && there.is_empty();
    if empty {
        if longer(ctx, clip, &p) {
            return;
        }
        let new = |pitch: &u8| Note {
            pitch: *pitch,
            start: at,
            length: p.cell.beats,
            velocity: p.velocity.into(),
            chance: 1.,
            ..Note::default()
        };
        ctx.add_notes(clip, p.cell.pitches.iter().map(new).collect());
    }
    let down = Down { col: p.col, row: p.row, clip, cell: p.cell, since: p.since, stays: empty || p.act == Act::Look };
    match p.up {
        Some(short) => gone(ctx, &down, short),
        None => ctx.steps.down.push(down),
    }
}

/// A step before it in the same row is held: its notes go to the end of this one.
fn longer(ctx: &mut Ctx, clip: u64, p: &Press) -> bool {
    let before = |d: &&Down| {
        d.row == p.row
            && (&d.cell.pitches, d.cell.beats) == (&p.cell.pitches, p.cell.beats)
            && d.cell.n < p.cell.n
            && p.since >= d.since + HOLD
    };
    let Some(cell) = held(ctx).filter(before).max_by_key(|d| d.cell.n).map(|d| d.cell.clone()) else {
        return false;
    };
    ctx.steps.down.iter_mut().filter(|d| d.cell == cell).for_each(|d| d.stays = true);
    let to = p.cell.start() + p.cell.beats;
    let values: Vec<_> = in_cell(ctx, &cell).iter().map(|n| (n.id, to - n.start)).collect();
    if !values.is_empty() {
        ctx.change_notes(clip, "length", values, false);
    }
    true
}

/// The pad was let go. If it was no step: nothing.
pub fn release(ctx: &mut Ctx, col: u8, row: u8) {
    let now = ctx.now;
    if let Some(p) = ctx.steps.early.iter_mut().find(|p| (p.col, p.row) == (col, row) && p.up.is_none()) {
        p.up = Some(now < p.since + SHORT);
    }
    if let Some(i) = ctx.steps.down.iter().position(|d| (d.col, d.row) == (col, row)) {
        let d = ctx.steps.down.remove(i);
        turn_ends(ctx);
        gone(ctx, &d, now < d.since + SHORT);
    }
}

fn gone(ctx: &mut Ctx, d: &Down, short: bool) {
    let ids = numbers(&in_cell(ctx, &d.cell));
    if short && !d.stays && !ids.is_empty() && ctx.clip_id() == Some(d.clip) {
        ctx.remove_notes(d.clip, ids);
    }
}

fn turn_ends(ctx: &mut Ctx) {
    if std::mem::take(&mut ctx.steps.turned) {
        ctx.end_turn();
    }
}

/// Those that are down still: a pad can be let go without a word, for example in User mode. And only of the own clip.
pub fn held(ctx: &Ctx) -> impl Iterator<Item = &Down> {
    let clip = ctx.clip_id();
    ctx.steps
        .down
        .iter()
        .filter(move |d| Some(d.clip) == clip && ctx.held.pads().iter().any(|p| (p.col, p.row) == (d.col, d.row)))
}

/// The screen shows the held steps and not the page.
pub fn shown(ctx: &Ctx) -> bool {
    held(ctx).any(|d| ctx.steps.finger || ctx.steps.turned || ctx.now >= d.since + HOLD)
}

/// All notes in held steps, each with its step.
pub fn held_notes(ctx: &Ctx) -> Vec<(Note, &Cell)> {
    held(ctx).flat_map(|d| in_cell(ctx, &d.cell).into_iter().map(|n| (n, &d.cell))).collect()
}

/// Before the page: the knobs are for the held steps.
pub fn first(ctx: &mut Ctx, i: Input) -> bool {
    if held(ctx).next().is_none() {
        return false;
    }
    match i {
        Input::Turn(Enc::N(n), by) => turn(ctx, n, by.into()),
        Input::Touch(Enc::N(_), on) => {
            ctx.steps.finger = on;
            if !on {
                turn_ends(ctx);
            }
        }
        _ => return false,
    }
    true
}

fn turn(ctx: &mut Ctx, knob: u8, by: i32) {
    ctx.steps.down.iter_mut().for_each(|d| d.stays = true);
    let whole = if knob == 0 { 2 } else { 1 };
    let rest = by + if ctx.steps.rest.0 == knob { ctx.steps.rest.1 } else { 0 };
    ctx.steps.rest = (knob, rest % whole);
    let by = f64::from(rest / whole);
    let value = |(n, cell): &(Note, &Cell)| {
        let step = cell.beats;
        let (old, new) = match knob {
            0 => (n.velocity, (n.velocity + by).clamp(1., 127.)),
            1 => (n.length, (n.length + by * step / 8.).max(n.length.min(step / 8.))),
            // it stays in its step, and in the clip
            2 => {
                let low = (cell.start() - 0.49 * step).max(if cell.n < 0 { f64::MIN } else { 0. });
                (n.start, (n.start + by * step / 100.).clamp(low, cell.start() + 0.49 * step))
            }
            _ => (n.chance, (n.chance + by / 100.).clamp(0., 1.)),
        };
        ((n.id, new), (new - old).abs() > TINY)
    };
    let name = match knob {
        0 => "velocity",
        1 => "length",
        2 => "start",
        3 => "chance",
        _ => return,
    };
    let values: Vec<_> = held_notes(ctx).iter().map(value).collect();
    if let (true, Some(clip)) = (values.iter().any(|v| v.1), ctx.clip_id()) {
        ctx.steps.turned = true;
        ctx.change_notes(clip, name, values.into_iter().map(|v| v.0).collect(), true);
    }
}

/// Each 25 ms, and when Live said something.
pub fn tick(ctx: &mut Ctx, rows: usize) {
    if let Some(c) = ctx.known_clip() {
        let (id, start) = (c.id, if c.looping { c.loop_start } else { c.start });
        let (from, to) = ctx.whole_clip(c);
        if ctx.steps.clip != Some(id) {
            (ctx.steps.clip, ctx.steps.at, ctx.steps.pinned) = (Some(id), start, false);
        }
        let still = ctx.steps.pinned || held(ctx).next().is_some();
        if let (Some(at), false) = (ctx.clip_pos(), still) {
            ctx.steps.at = at;
        }
        ctx.steps.at = ctx.steps.at.clamp(from, (to - TINY).max(from));
        // the parts beside it too, so that they are there at once
        let (p, long) = (part(ctx, rows), part(ctx, rows));
        let long = long.to - long.from;
        ctx.look_at_notes(Some((p.from - long, p.to + long)));
    }
    look(ctx);
}

/// Can it go to the part before, and to the next one?
fn ways(ctx: &Ctx, rows: usize) -> [bool; 2] {
    let Some(c) = ctx.known_clip() else {
        return [false; 2];
    };
    let (p, (from, mut to)) = (part(ctx, rows), ctx.whole_clip(c));
    if c.endless {
        to = ctx.set.play.pos.unwrap_or(from); // there is nothing behind it yet
    }
    [p.from > from + TINY, p.to < to - TINY]
}

/// Shows the part with this beat, and stays there.
fn go(ctx: &mut Ctx, at: f64, rows: usize) {
    (ctx.steps.at, ctx.steps.pinned) = (at, true);
    let from = part(ctx, rows).from;
    let bar = ctx.known_clip().map_or(4., |c| c.bar());
    let (n, beat) = ((from + TINY).div_euclid(bar), (from + TINY).rem_euclid(bar).floor());
    let beat = if beat > 0. { format!(".{}", beat + 1.) } else { String::new() };
    ctx.say(&format!("SHOWS BAR {}{beat}", n + 1.));
}

fn follow(ctx: &mut Ctx, on: bool) {
    ctx.steps.pinned = !on;
    ctx.say(if on { "SHOWS WHAT PLAYS" } else { "STAYS HERE" });
}

/// A bar of the loop area was tapped. The one that is shown already: it follows again.
pub fn show_bar(ctx: &mut Ctx, at: f64, rows: usize) {
    let p = part(ctx, rows);
    if ctx.steps.pinned && at >= p.from - TINY && at < p.to - TINY {
        follow(ctx, true);
    } else {
        go(ctx, at, rows);
    }
}

/// What all layouts with steps have.
pub fn input(ctx: &mut Ctx, i: Input, rows: usize) -> bool {
    let shift = ctx.held.is(Button::Shift);
    match i {
        Input::Press(Button::Scene(n)) if !ctx.playing.repeat.is_on() => {
            ctx.steps.grid = usize::from(n) % GRIDS.len();
            let name = GRIDS[ctx.steps.grid].0;
            keep_text(ctx, "steps", if ctx.steps.grid == SIXTEENTH { "" } else { name });
            ctx.say(&format!("STEPS {name}"));
        }
        Input::Press(Button::Arrow(dir @ (Dir::Up | Dir::Down))) if shift => follow(ctx, dir == Dir::Up),
        Input::Press(Button::Page(dir)) => page(ctx, dir, rows),
        Input::Press(Button::Arrow(dir)) if shift => page(ctx, dir, rows),
        _ => return false,
    }
    true
}

fn page(ctx: &mut Ctx, dir: Dir, rows: usize) {
    if ctx.known_clip().is_none() {
        return ctx.say("NO CLIP");
    }
    let (p, [left, right]) = (part(ctx, rows), ways(ctx, rows));
    let to = match dir {
        Dir::Left if left => p.from - (p.to - p.from),
        Dir::Right if right => p.to,
        _ => p.from,
    };
    go(ctx, to, rows);
}

pub fn buttons(ctx: &Ctx, l: &mut Lamps, rows: usize) {
    if !ctx.playing.repeat.is_on() {
        (0..8).for_each(|n| l.on(Button::Scene(n), usize::from(n) == ctx.steps.grid, WHITE));
    }
    let [left, right] = ways(ctx, rows);
    l.can(Button::Page(Dir::Left), left);
    l.can(Button::Page(Dir::Right), right);
}

/// For the lights of all steps, once for each picture.
pub struct Shown<'a> {
    ctx: &'a Ctx,
    pub part: Part,
    /// All that the clip has.
    whole: Option<(f64, f64)>,
    /// The step that plays.
    at: Option<i64>,
}

impl<'a> Shown<'a> {
    pub fn new(ctx: &'a Ctx, rows: usize) -> Self {
        let part = part(ctx, rows);
        let clip = ctx.known_clip();
        let whole = clip.map(|c| if c.endless { (c.start.min(c.loop_start), f64::MAX) } else { ctx.whole_clip(c) });
        let at = ctx.clip_pos().filter(|_| clip.is_some()).map(|p| ((p + TINY) / part.beats).floor() as i64);
        Self { ctx, part, whole, at }
    }

    /// Few are lit, and only a held one is bright.
    pub fn color(&self, step: Option<i64>, pitches: &[u8], color: u8) -> u8 {
        let Some(n) = step else {
            return 0;
        };
        let cell = Cell { pitches: pitches.to_vec(), n, beats: self.part.beats };
        let waits = self.ctx.steps.early.iter().any(|p| p.act == Act::Set && p.cell == cell);
        let start = cell.start();
        if !self.whole.is_some_and(|w| start > w.0 - TINY && start < w.1 - TINY) {
            return if waits { lights::dim(color) } else { 0 };
        }
        let of_sound = || self.ctx.notes().iter().filter(|n| pitches.contains(&n.pitch));
        let (mut any, mut loud) = (waits, waits);
        for n in of_sound().filter(|n| cell.has(n)) {
            (any, loud) = (true, loud || !n.mute);
        }
        match any {
            _ if self.at == Some(n) => {
                if any {
                    GREEN
                } else {
                    lights::dim(GREEN)
                }
            }
            true if !loud => lights::dim(lights::dim(YELLOW)),
            true if held(self.ctx).any(|d| d.cell == cell) => color,
            true => lights::dim(color),
            // a long note that started before
            false if of_sound().any(|n| n.start < start && n.start + n.length > start + TINY) => lights::dim(lights::dim(color)),
            // each beat, to find the way
            false if (start - start.round()).abs() < TINY => lights::dim(lights::dim(WHITE)),
            false => 0,
        }
    }
}
