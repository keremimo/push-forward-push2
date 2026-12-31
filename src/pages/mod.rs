//! What the screen shows, with the knobs and the buttons at it. A new page: a file here, a line in [`all`], a line in
//! `view::Body` and one in `paint`. See BUILDING.md.

pub mod browse;
pub mod choices;
pub mod clip;
pub mod convert;
pub mod device;
pub mod mix;
pub mod quantize;
pub mod row;
pub mod scale;
pub mod setup;
pub mod steps;

use crate::alone;
use crate::ctx::{Ctx, EIGHT, News, Switch, TWICE, What};
use crate::keys::{Button, Input};
use crate::lights::{self, Lamps};
use crate::model::Track;
use crate::view::{Body, Name};

pub trait Page {
    /// Opens it. The first page of [`all`] with this button.
    fn button(&self) -> Button;

    /// For the settings file.
    fn name(&self) -> &'static str;

    /// Topics besides those that are always on: `own.device`, `own.play`, `own.notes`, `scale`.
    fn topics(&self) -> &'static [&'static str] {
        &[]
    }

    /// Its button was pressed, also when it is open already.
    fn open(&mut self, _: &mut Ctx) {}

    /// Another page opens, or the Push 2 is gone.
    fn close(&mut self, _: &mut Ctx) {}

    /// It is there only for a moment: after [`Ctx::leave`] the page before it comes back.
    fn passing(&self) -> bool {
        false
    }

    /// Its button closes it too: then the last page that is not so comes back.
    fn aside(&self) -> bool {
        false
    }

    /// First of all: all but the pads and the scene buttons. True: it was for us. Take only what you use, the rest is
    /// for the pads and then for `ui`.
    fn input(&mut self, ctx: &mut Ctx, i: Input) -> bool;

    /// What knob `n` turns, if `input` did not take the turn. All the rest is done: sending it, and showing it large.
    fn knob(&self, _: &Ctx, _: usize) -> Option<What> {
        None
    }

    /// Live said something, only while the page is open. True: that answer was ours.
    fn news(&mut self, _: &mut Ctx, _: &News) -> bool {
        false
    }

    /// Each 25 ms while it is open.
    fn tick(&mut self, _: &mut Ctx) {}

    fn body(&self, ctx: &Ctx) -> Body;

    /// The buttons that it takes.
    fn lamps(&self, ctx: &Ctx, l: &mut Lamps);
}

/// The first one is there at the first start.
pub fn all(ctx: &mut Ctx) -> Vec<Box<dyn Page>> {
    let mut all: Vec<Box<dyn Page>> = vec![
        Box::new(mix::Mix::new(ctx)),
        Box::new(device::DevicePage::default()),
        Box::new(clip::ClipPage::default()),
        Box::new(quantize::Quantize::default()),
        Box::new(convert::Convert::default()),
        Box::new(scale::ScalePage::default()),
        Box::new(setup::SetupPage::default()),
    ];
    all.extend(browse::Way::ALL.map(|w| Box::new(browse::Browse::new(w)) as Box<dyn Page>));
    all
}

/// The tracks at the lower buttons: those above the pads, or the return tracks while Master is held.
pub fn at_lower(ctx: &Ctx) -> &[Track] {
    let t = &ctx.set.tracks;
    let from = if ctx.held.is(Button::Master) { &t.returns[..] } else { t.tracks.get(ctx.place().0..).unwrap_or_default() };
    &from[..from.len().min(EIGHT)]
}

/// A button below the screen, on a page that shows the tracks there.
pub fn lower(ctx: &mut Ctx, n: u8) {
    let id = at_lower(ctx).get(usize::from(n)).map(|t| t.id);
    ctx.held.with(Button::Master);
    if let Some(id) = id {
        press_track(ctx, id);
    }
}

/// The button of a track: stop, mute, solo or fold while their button is held, else it picks the track. Twice: it arms
/// it, as on the Push 3.
pub fn press_track(ctx: &mut Ctx, id: u64) {
    let (group, can_arm) = ctx.find_track(id).map_or((false, false), |t| (t.folded.is_some(), t.can_arm));
    let twice = ctx.track_tapped.take().is_some_and(|(track, at)| track == id && ctx.now < at + TWICE);
    if ctx.held.with(Button::Delete) {
        ctx.say("DELETE TRACKS ON THE PUSH 3");
    } else if ctx.held.with(Button::StopClip) {
        alone::stop(ctx, id);
    } else if let Some(b) = alone::held_switch(ctx) {
        alone::switch(ctx, b, id);
    } else if group && ctx.held.with(Button::Shift) {
        ctx.switch(Switch::Fold(id));
    } else if twice && can_arm && ctx.track_id() == Some(id) {
        alone::arm(ctx);
    } else {
        ctx.pick_track(id);
        ctx.track_tapped = Some((id, ctx.now));
    }
}

/// The tracks at the lower buttons, for the screen.
pub fn names(ctx: &Ctx) -> Vec<Name> {
    names_of(ctx, at_lower(ctx))
}

/// A group has a sign in front: its tracks are shown (-) or hidden (+) in Live.
pub fn names_of(ctx: &Ctx, tracks: &[Track]) -> Vec<Name> {
    let own = ctx.track_id();
    let name = |t: &Track| Name {
        text: format!("{}{}", t.folded.map_or("", |f| if f { "+ " } else { "- " }), t.name),
        color: t.color,
        mute: t.mute,
        solo: t.solo,
        picked: own == Some(t.id),
    };
    tracks.iter().map(name).collect()
}

/// And their buttons.
pub fn name_lamps(ctx: &Ctx, l: &mut Lamps) {
    lamps_of(&names(ctx), l);
}

pub fn lamps_of(names: &[Name], l: &mut Lamps) {
    for (n, name) in (0..).zip(names) {
        l.on(Button::Lower(n), name.picked, lights::clip(name.color));
    }
}

/// The upper buttons: so many can be pressed, and this one is on.
pub fn upper_lamps(l: &mut Lamps, count: usize, picked: Option<usize>) {
    for n in 0..count.min(EIGHT) {
        l.on(Button::Upper(n as u8), picked == Some(n), lights::WHITE);
    }
}
