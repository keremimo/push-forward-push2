//! Device: the knobs are the parameters of the own device, 8 at a time.

use super::{Page, lower, name_lamps, names, upper_lamps};
use crate::ctx::{Ctx, EIGHT, News, Told, What};
use crate::keys::{Button, Dir, Input};
use crate::lights::Lamps;
use crate::model::{OnTrack, Param};
use crate::view::{Body, Knob, Name};

#[derive(Clone, Debug, PartialEq)]
pub struct DeviceView {
    /// 8 at most, among them the one that is picked.
    pub devices: Vec<String>,
    pub picked: Option<usize>,
    pub bank: usize,
    pub banks: usize,
    /// Why there is no device. None while we wait for Live's answer.
    pub none: Option<&'static str>,
    pub locked: bool,
    pub knobs: Vec<Knob>,
    /// Automation of each of them, as in `Param`.
    pub autos: Vec<u8>,
    pub tracks: Vec<Name>,
}

#[derive(Default)]
pub struct DevicePage {
    bank: usize,
    /// The device that the bank belongs to.
    of: u64,
}

/// Without "Device On".
fn params(ctx: &Ctx) -> impl Iterator<Item = &Param> {
    ctx.set.device.get().into_iter().flat_map(|d| &d.params).filter(|p| p.index != 0)
}

fn banks(ctx: &Ctx) -> usize {
    params(ctx).count().div_ceil(EIGHT)
}

/// The devices that the upper buttons have, and which of them is ours. One in a rack: the rack is.
fn row(ctx: &Ctx) -> (&[OnTrack], Option<usize>) {
    let all = ctx.track().map_or(&[][..], |t| &t.devices);
    let outer = ctx.set.device.get().and_then(|d| d.path.first()).map(|p| p.0);
    let at = |id: Option<u64>| all.iter().position(|d| Some(d.id) == id);
    let own = at(ctx.device_id()).or_else(|| at(outer));
    let first = own.unwrap_or(0) / EIGHT * EIGHT;
    let row = &all[first..];
    (&row[..row.len().min(EIGHT)], own.map(|n| n - first))
}

impl Page for DevicePage {
    fn button(&self) -> Button {
        Button::Device
    }

    fn name(&self) -> &'static str {
        "device"
    }

    fn topics(&self) -> &'static [&'static str] {
        &["own.device"]
    }

    fn open(&mut self, ctx: &mut Ctx) {
        if ctx.held.is(Button::Shift) && !ctx.follows() {
            ctx.follow();
        }
    }

    fn input(&mut self, ctx: &mut Ctx, i: Input) -> bool {
        match i {
            Input::Press(Button::Upper(n)) => {
                if let Some(id) = row(ctx).0.get(usize::from(n)).map(|d| d.id) {
                    ctx.pick_device(id);
                }
            }
            Input::Press(Button::Page(Dir::Left)) => self.bank = self.bank.saturating_sub(1),
            Input::Press(Button::Page(_)) => self.bank = (self.bank + 1).min(banks(ctx).saturating_sub(1)),
            Input::Press(Button::Lower(n)) => lower(ctx, n),
            _ => return false,
        }
        true
    }

    fn knob(&self, ctx: &Ctx, n: usize) -> Option<What> {
        params(ctx).nth(self.bank * EIGHT + n).map(|p| What::Param(p.id))
    }

    fn news(&mut self, ctx: &mut Ctx, _: &News) -> bool {
        if let Some(d) = ctx.set.device.get() {
            // another one starts at its first bank
            self.bank = if d.id == self.of { self.bank.min(banks(ctx).saturating_sub(1)) } else { 0 };
            self.of = d.id;
        }
        false
    }

    fn body(&self, ctx: &Ctx) -> Body {
        let (devices, picked) = row(ctx);
        Body::Device(DeviceView {
            devices: devices.iter().map(|d| d.name.clone()).collect(),
            picked,
            bank: self.bank,
            banks: banks(ctx),
            none: (ctx.set.device == Told::Nothing).then_some("NO DEVICE"),
            locked: ctx.locked(),
            knobs: (0..EIGHT).map_while(|n| ctx.knob(self.knob(ctx, n)?)).collect(),
            autos: params(ctx).skip(self.bank * EIGHT).take(EIGHT).map(|p| p.auto).collect(),
            tracks: names(ctx),
        })
    }

    fn lamps(&self, ctx: &Ctx, l: &mut Lamps) {
        let (devices, picked) = row(ctx);
        upper_lamps(l, devices.len(), picked);
        name_lamps(ctx, l);
        l.can(Button::Page(Dir::Left), self.bank > 0);
        l.can(Button::Page(Dir::Right), self.bank + 1 < banks(ctx));
    }
}
