//! Clip: the own clip, with its notes as a picture.

use super::{Page, lower, name_lamps, names};
use crate::ctx::{Ctx, EIGHT, Field, Told, What};
use crate::keys::{Button, Input};
use crate::lights::{Lamps, WHITE};
use crate::model::OwnClip;
use crate::paint::notes::Roll;
use crate::view::{Body, Knob, Name};

/// A button above the screen.
#[derive(Clone, Debug, PartialEq)]
pub enum Tab {
    /// A part of the page, and if it is open.
    Part(&'static str, bool),
    /// Off and on.
    Switch(&'static str, bool),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClipView {
    /// By column.
    pub tabs: Vec<Option<Tab>>,
    pub name: String,
    pub color: u32,
    /// What it does now.
    pub state: &'static str,
    /// Why there is no clip, and what to do. None too while we wait for Live's answer.
    pub none: Option<(&'static str, &'static str)>,
    pub knobs: Vec<Option<Knob>>,
    pub roll: Option<Roll>,
    /// Where it starts and ends.
    pub marks: (f64, f64),
    pub tracks: Vec<Name>,
}

#[derive(Default)]
pub struct ClipPage {
    /// The second part is open: how it starts.
    launch: bool,
}

const PLACE: [Option<Field>; 4] = [Some(Field::Start), Some(Field::End), Some(Field::LoopStart), Some(Field::LoopLength)];
const MIDI: [Option<Field>; 4] = [Some(Field::Transpose), Some(Field::Velocity), None, None];
const AUDIO: [Option<Field>; 4] = [Some(Field::Gain), Some(Field::Pitch), Some(Field::Fine), Some(Field::WarpMode)];
const LAUNCH: [Option<Field>; EIGHT] =
    [None, None, Some(Field::LaunchMode), Some(Field::LaunchQuantization), Some(Field::Legato), Some(Field::Color), None, None];

impl ClipPage {
    fn field(&self, c: &OwnClip, n: usize) -> Option<Field> {
        match n {
            _ if self.launch => *LAUNCH.get(n)?,
            0..4 => PLACE[n],
            _ => *if c.midi { &MIDI } else { &AUDIO }.get(n - 4)?,
        }
    }

    /// What the button above this column turns on and off.
    fn switch(&self, c: &OwnClip, n: usize) -> Option<(&'static str, Field)> {
        match n {
            2 if !self.launch => Some(("Loop", Field::Looping)),
            7 if !self.launch && !c.midi => Some(("Warp", Field::Warping)),
            4 if self.launch => Some(("Legato", Field::Legato)),
            _ => None,
        }
    }

    fn tabs(&self, ctx: &Ctx) -> Vec<Option<Tab>> {
        let tab = |n| match n {
            0 => Some(Tab::Part("Clip", !self.launch)),
            1 => Some(Tab::Part("Launch", self.launch)),
            _ => {
                let c = clip(ctx)?;
                let (word, f) = self.switch(c, n)?;
                Some(Tab::Switch(word, ctx.knob(What::Clip(c.id, f))?.at > 0.5))
            }
        };
        (0..EIGHT).map(tab).collect()
    }
}

fn clip(ctx: &Ctx) -> Option<&OwnClip> {
    ctx.set.clip.get().filter(|c| Some(c.id) == ctx.clip_id())
}

/// Beats of a bar.
fn bar(c: &OwnClip) -> f64 {
    4. * f64::from(c.signature.0) / f64::from(c.signature.1)
}

/// All of it that can play, as Live has it: from, to. One that is recorded has no end yet: as many times 4 bars as it needs.
fn whole(ctx: &Ctx, c: &OwnClip) -> (f64, f64) {
    let from = c.start.min(c.loop_start);
    if c.endless {
        let (bars, at) = (4. * bar(c), ctx.set.play.pos.unwrap_or(from));
        return (from, from + bars * (((at - from) / bars).floor().max(0.) + 1.));
    }
    (from, c.end.max(c.loop_end).max(from + 0.25))
}

fn roll(ctx: &Ctx, c: &OwnClip) -> Roll {
    let (from, to) = whole(ctx, c);
    let v = |f| ctx.newest_of_clip(c.id, f);
    let looped =
        (v(Field::Looping) > 0.5 && !c.endless).then(|| (v(Field::LoopStart), v(Field::LoopStart) + v(Field::LoopLength)));
    Roll {
        from,
        to,
        notes: ctx.set.notes.get().filter(|n| n.clip == c.id).map(|n| n.notes.clone()).unwrap_or_default(),
        color: c.color,
        looped,
        at: ctx.set.play.pos,
        bar: bar(c),
        ..Roll::default()
    }
}

impl Page for ClipPage {
    fn button(&self) -> Button {
        Button::Clip
    }

    fn name(&self) -> &'static str {
        "clip"
    }

    fn topics(&self) -> &'static [&'static str] {
        &["own.play", "own.notes"]
    }

    fn input(&mut self, ctx: &mut Ctx, i: Input) -> bool {
        match i {
            Input::Press(Button::Upper(n @ (0 | 1))) => self.launch = n == 1,
            Input::Press(Button::Upper(n)) => {
                let Some((id, (_, f))) = clip(ctx).and_then(|c| Some((c.id, self.switch(c, n.into())?))) else {
                    return true;
                };
                match ctx.knob(What::Clip(id, f)) {
                    Some(k) if k.on => ctx.put(What::Clip(id, f), if k.at > 0.5 { 0. } else { 1. }),
                    _ => ctx.say("A LOOP NEEDS WARP"),
                }
            }
            Input::Press(Button::Lower(n)) => lower(ctx, n),
            _ => return false,
        }
        true
    }

    fn knob(&self, ctx: &Ctx, n: usize) -> Option<What> {
        let c = clip(ctx)?;
        Some(What::Clip(c.id, self.field(c, n)?))
    }

    fn tick(&mut self, ctx: &mut Ctx) {
        let part = clip(ctx).filter(|c| c.midi).map(|c| whole(ctx, c));
        ctx.look_at_notes(part);
    }

    fn body(&self, ctx: &Ctx) -> Body {
        let c = clip(ctx);
        let none = match (&ctx.set.clip, ctx.slot_picked()) {
            (_, true) => Some(("EMPTY SLOT", "RECORD MAKES A CLIP HERE")),
            (Told::Nothing, _) => Some(("NO CLIP", "IN SESSION: HOLD SELECT AND TAP A CLIP, OR START ONE ON THIS TRACK")),
            _ => None,
        };
        Body::Clip(ClipView {
            tabs: self.tabs(ctx),
            name: c.map_or(String::new(), |c| c.name.clone()),
            color: c.map_or(0, |c| c.color),
            state: match c {
                Some(c) if c.overdub => "OVERDUB",
                Some(c) if c.recording => "RECORDS",
                Some(c) if c.playing => "PLAYS",
                Some(_) => "STANDS",
                None => "",
            },
            none,
            knobs: (0..EIGHT).map(|n| ctx.knob(self.knob(ctx, n)?)).collect(),
            roll: c.filter(|_| !self.launch).map(|c| roll(ctx, c)),
            marks: c.map_or((0., 0.), |c| (ctx.newest_of_clip(c.id, Field::Start), ctx.newest_of_clip(c.id, Field::End))),
            tracks: names(ctx),
        })
    }

    fn lamps(&self, ctx: &Ctx, l: &mut Lamps) {
        for (n, tab) in (0..).zip(self.tabs(ctx)) {
            if let Some(Tab::Part(_, on) | Tab::Switch(_, on)) = tab {
                l.on(Button::Upper(n), on, WHITE);
            }
        }
        name_lamps(ctx, l);
    }
}
