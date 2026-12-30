//! Device: the knobs are the parameters of the own device, 8 at a time. The upper buttons go through devices, racks and
//! chains.

mod row;

pub use row::{Level, Row, Tab};

use super::{Page, lower, name_lamps, names, upper_lamps};
use crate::alone;
use crate::ctx::{Ctx, EIGHT, News, Switch, Told, What};
use crate::keys::{Button, Dir, Input};
use crate::lights::Lamps;
use crate::model::{Device, Param};
use crate::view::{Body, Knob, Name};
use serde_json::{Value, json};

/// Live has 16 macros in each rack, and shows only some.
const MACROS: usize = 16;

#[derive(Clone, Debug, PartialEq)]
pub struct DeviceView {
    /// From the track down to the own device, or to the picked chain.
    pub path: Vec<String>,
    /// 8 at most, among them the one that is picked.
    pub row: Vec<Tab>,
    pub picked: Option<usize>,
    /// There are more on that side.
    pub before: bool,
    pub after: bool,
    pub bank: usize,
    pub banks: usize,
    /// The bank has the macros of a rack.
    pub macros: bool,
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
    /// The rack whose chains are shown, and the picked one.
    open: Option<(u64, u64)>,
    /// The row was moved by hand to this one.
    first: Option<usize>,
    /// The last device that Live told: while we wait for one beside it, the row stays.
    last: Option<Device>,
    /// Which pad of this drum rack is picked?
    asked: Option<(u64, u64)>,
    /// Devices that Live deletes: our question, and the name.
    deletes: Vec<(u64, String)>,
}

/// Without "Device On", and without macros that Live does not show.
fn params(ctx: &Ctx) -> impl Iterator<Item = &Param> {
    let macros = ctx.set.device.get().map_or(0, |d| d.macros);
    let hidden = move |i: usize| macros > 0 && i > macros && i <= MACROS;
    ctx.set.device.get().into_iter().flat_map(|d| &d.params).filter(move |p| p.index != 0 && !hidden(p.index))
}

fn banks(ctx: &Ctx) -> usize {
    params(ctx).count().div_ceil(EIGHT)
}

impl DevicePage {
    fn row(&self, ctx: &Ctx) -> Row {
        Row::of(ctx, self.open, self.last.as_ref())
    }

    fn pick(&mut self, ctx: &mut Ctx, id: u64) {
        (self.open, self.first) = (None, None);
        ctx.pick_device(id);
    }

    fn upper(&mut self, ctx: &mut Ctx, button: u8) {
        let row = self.row(ctx);
        let Some(n) = row.at(button, self.first) else {
            let other = [Button::Delete, Button::Mute, Button::Solo, Button::Shift].iter().any(|b| ctx.held.is(*b));
            if button == 0 && row.level != Level::Track && !other {
                self.back(ctx, row.level);
            }
            return;
        };
        let tab = &row.tabs[n];
        if row.level == Level::Rack {
            self.chain(ctx, tab.id, row.picked == Some(n));
        } else if ctx.held.with(Button::Delete) {
            self.delete(ctx, &row, n);
        } else if ctx.held.with(Button::Shift) {
            ctx.switch(Switch::Device(tab.id));
        } else if let Some(b) = alone::held_switch(ctx) {
            ctx.say(&format!("{} DOES NOTHING WITH A DEVICE", alone::word(b)));
        } else if row.picked == Some(n) && ctx.locked() {
            self.go_in(ctx);
        } else {
            self.pick(ctx, tab.id);
        }
    }

    fn chain(&mut self, ctx: &mut Ctx, id: u64, picked: bool) {
        if ctx.held.with(Button::Mute) {
            ctx.switch(Switch::ChainMute(id));
        } else if ctx.held.with(Button::Solo) {
            ctx.switch(Switch::ChainSolo(id));
        } else if ctx.held.with(Button::Delete) {
            ctx.say("DELETE CHAINS ON THE PUSH 3");
        } else if picked {
            self.enter_chain(ctx, id);
        } else if let Some(open) = &mut self.open {
            open.1 = id;
            self.first = None;
        }
    }

    /// Its first device is ours then.
    fn enter_chain(&mut self, ctx: &mut Ctx, id: u64) {
        let chain = ctx.set.device.get().and_then(|d| d.chains.iter().find(|c| c.id == id));
        match chain.and_then(|c| c.devices.first()).map(|d| d.id) {
            Some(first) => self.pick(ctx, first),
            None => ctx.say("THIS CHAIN IS EMPTY"),
        }
    }

    fn go_in(&mut self, ctx: &mut Ctx) {
        let Some(d) = ctx.set.device.get() else {
            return;
        };
        match d.chains.first() {
            _ if d.drums => {
                let rack = d.id;
                let id = ctx.ask("notes", "drum_pads", json!({"device_id": rack, "filled": true}));
                self.asked = Some((id, rack));
            }
            Some(c) => (self.open, self.first) = (Some((d.id, c.id)), None),
            None if d.class.ends_with("GroupDevice") => ctx.say("THIS RACK HAS NO CHAINS"),
            None => {}
        }
    }

    /// Live said which pads there are.
    fn enter_pad(&mut self, ctx: &mut Ctx, rack: u64, pads: &Value) {
        if ctx.device_id() != Some(rack) {
            return;
        }
        let pads = pads["pads"].as_array().map_or(&[][..], Vec::as_slice);
        // ours counts first: Live hears of it when the hand has a rest
        let ours = ctx.drum_pad.filter(|p| p.0 == rack).and_then(|p| pads.iter().find(|x| x["note"] == p.1));
        match ours.or_else(|| pads.iter().find(|p| p["selected"] == true)).and_then(|p| p["chain_id"].as_u64()) {
            Some(chain) => self.enter_chain(ctx, chain),
            None => ctx.say("PICK A DRUM PAD WITH A SOUND FIRST"),
        }
    }

    fn back(&mut self, ctx: &mut Ctx, from: Level) {
        self.first = None;
        if from == Level::Rack {
            self.open = None;
        } else if let Some((rack, chain)) = self.last.as_ref().and_then(|d| d.parent) {
            self.pick(ctx, rack);
            self.open = Some((rack, chain));
        }
    }

    /// The one beside it is ours then. While we follow, Live picks another one itself.
    fn delete(&mut self, ctx: &mut Ctx, row: &Row, n: usize) {
        if row.picked == Some(n) && ctx.locked() {
            match row.tabs.get(n + 1).or(n.checked_sub(1).map(|n| &row.tabs[n])) {
                Some(next) => self.pick(ctx, next.id),
                None => self.back(ctx, row.level),
            }
        }
        let tab = &row.tabs[n];
        self.deletes.push((ctx.ask("device", "delete", json!({"device_id": tab.id})), tab.name.clone()));
    }

    fn shift(&mut self, ctx: &mut Ctx, by: isize) {
        let row = self.row(ctx);
        let Some(at) = row.picked.filter(|_| row.level != Level::Rack) else {
            if row.level == Level::Rack {
                ctx.say("GO BACK FIRST, THEN MOVE THE RACK");
            }
            return;
        };
        if at.checked_add_signed(by).is_some_and(|to| to < row.tabs.len()) {
            self.first = None;
            ctx.ask("device", "move", json!({"device_id": row.tabs[at].id, "by": by}));
        }
    }

    /// Other ones of the row above the screen.
    fn scroll(&mut self, ctx: &Ctx, right: bool) {
        let row = self.row(ctx);
        let first = row.first(self.first);
        self.first = Some(row.first(Some(if right { first + row.fit() } else { first.saturating_sub(row.fit()) })));
    }
}

/// From the track down.
fn path(ctx: &Ctx, row: &Row) -> Vec<String> {
    let mut path: Vec<_> = ctx.track().map(|t| t.name.clone()).into_iter().collect();
    if let Some(d) = ctx.set.device.get() {
        path.extend(d.path.iter().map(|p| p.1.clone()));
        path.push(d.name.clone());
    }
    if row.level == Level::Rack {
        path.extend(row.picked.map(|n| row.tabs[n].name.clone()));
    }
    path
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
            (self.open, self.first) = (None, None);
            ctx.follow();
        }
    }

    fn input(&mut self, ctx: &mut Ctx, i: Input) -> bool {
        match i {
            Input::Press(Button::Upper(n)) => self.upper(ctx, n),
            Input::Press(Button::Page(dir)) if ctx.held.is(Button::Shift) => self.scroll(ctx, dir == Dir::Right),
            Input::Press(Button::Page(Dir::Left)) => self.bank = self.bank.saturating_sub(1),
            Input::Press(Button::Page(_)) => self.bank = (self.bank + 1).min(banks(ctx).saturating_sub(1)),
            // with a clip that was taken it goes to the pads: they look for a place for it
            Input::Press(Button::Arrow(dir @ (Dir::Left | Dir::Right)))
                if ctx.taken_clip().is_none() && ctx.held.with(Button::Duplicate) =>
            {
                self.shift(ctx, if dir == Dir::Right { 1 } else { -1 });
            }
            Input::Press(Button::Lower(n)) => lower(ctx, n),
            _ => return false,
        }
        true
    }

    fn knob(&self, ctx: &Ctx, n: usize) -> Option<What> {
        params(ctx).nth(self.bank * EIGHT + n).map(|p| What::Param(p.id))
    }

    fn news(&mut self, ctx: &mut Ctx, n: &News) -> bool {
        if let Some(d) = ctx.set.device.get() {
            // another one starts at its first bank
            self.bank = if d.id == self.of { self.bank.min(banks(ctx).saturating_sub(1)) } else { 0 };
            self.of = d.id;
            if let Some(open) = self.open.filter(|o| o.0 == d.id) {
                // the picked chain can be gone
                let there = d.chains.iter().find(|c| c.id == open.1).or(d.chains.first());
                self.open = there.map(|c| (d.id, c.id));
            }
            if matches!(n, News::Topic(t) if t == "own.device") {
                self.last = Some(d.clone());
            }
        }
        let News::Answer(a) = n else {
            return false;
        };
        if let Some(i) = self.deletes.iter().position(|d| d.0 == a.id) {
            let (_, name) = self.deletes.swap_remove(i);
            if a.data.is_ok() {
                ctx.say(&format!("DELETED: {name}"));
            }
            return a.data.is_ok();
        }
        let Some((_, rack)) = self.asked.take_if(|asked| asked.0 == a.id) else {
            return false;
        };
        if let Ok(pads) = &a.data {
            self.enter_pad(ctx, rack, pads);
        }
        a.data.is_ok()
    }

    fn body(&self, ctx: &Ctx) -> Body {
        let row = self.row(ctx);
        let (first, (tabs, picked)) = (row.first(self.first), row.shown(self.first));
        Body::Device(DeviceView {
            path: path(ctx, &row),
            row: tabs,
            picked,
            before: first > 0,
            after: first + row.fit() < row.tabs.len(),
            bank: self.bank,
            banks: banks(ctx),
            macros: ctx.set.device.get().is_some_and(|d| self.bank * EIGHT < d.macros),
            none: (ctx.set.device == Told::Nothing).then_some("NO DEVICE"),
            locked: ctx.locked(),
            knobs: (0..EIGHT).map_while(|n| ctx.knob(self.knob(ctx, n)?)).collect(),
            autos: params(ctx).skip(self.bank * EIGHT).take(EIGHT).map(|p| p.auto).collect(),
            tracks: names(ctx),
        })
    }

    fn lamps(&self, ctx: &Ctx, l: &mut Lamps) {
        let (row, picked) = self.row(ctx).shown(self.first);
        upper_lamps(l, row.len(), picked);
        name_lamps(ctx, l);
        l.can(Button::Page(Dir::Left), self.bank > 0);
        l.can(Button::Page(Dir::Right), self.bank + 1 < banks(ctx));
    }
}
