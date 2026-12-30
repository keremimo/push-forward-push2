//! What the screen shows, with the knobs and the buttons at it. A new page: a file here, a line in [`all`], a line in
//! `view::Body` and one in `paint`. See BUILDING.md.

pub mod browse;
pub mod choices;
pub mod device;
pub mod mix;

use crate::ctx::{Ctx, EIGHT, News, Switch, What};
use crate::keys::{Button, Input};
use crate::lights::{self, Lamps};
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
    let mut all: Vec<Box<dyn Page>> = vec![Box::new(mix::Mix::new(ctx)), Box::new(device::DevicePage::default())];
    all.extend(browse::Way::ALL.map(|w| Box::new(browse::Browse::new(w)) as Box<dyn Page>));
    all
}

/// A button below the screen, on a page that shows the tracks there: mute and solo while their button is held, else it
/// picks the track.
pub fn lower(ctx: &mut Ctx, n: u8) {
    let Some(id) = ctx.set.tracks.tracks.get(ctx.place().0 + usize::from(n)).map(|t| t.id) else {
        return;
    };
    if ctx.held.with(Button::Mute) {
        ctx.switch(Switch::Mute(id));
    } else if ctx.held.with(Button::Solo) {
        ctx.switch(Switch::Solo(id));
    } else {
        ctx.pick_track(id);
    }
}

/// The tracks above the pads.
pub fn names(ctx: &Ctx) -> Vec<Name> {
    let own = ctx.track_id();
    let name = |t: &crate::model::Track| Name {
        text: t.name.clone(),
        color: t.color,
        mute: t.mute,
        solo: t.solo,
        picked: own == Some(t.id),
    };
    ctx.set.tracks.tracks.iter().skip(ctx.place().0).take(EIGHT).map(name).collect()
}

/// And their buttons.
pub fn name_lamps(ctx: &Ctx, l: &mut Lamps) {
    for (n, name) in (0..).zip(names(ctx)) {
        l.on(Button::Lower(n), name.picked, lights::clip(name.color));
    }
}

/// The upper buttons: so many can be pressed, and this one is on.
pub fn upper_lamps(l: &mut Lamps, count: usize, picked: Option<usize>) {
    for n in 0..count.min(EIGHT) {
        l.on(Button::Upper(n as u8), picked == Some(n), lights::WHITE);
    }
}
