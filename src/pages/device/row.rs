//! What the upper buttons have on the Device page: the devices of the track, the chains of a rack, or the devices of a
//! chain. Inside a rack the first button goes one level out.

use crate::ctx::{Ctx, EIGHT, Told};
use crate::model::{Chain, Device, OnTrack};

/// A device or a chain, above its knob.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tab {
    pub id: u64,
    pub name: String,
    pub on: bool,
    /// Of a chain.
    pub color: Option<u32>,
    pub mute: bool,
    pub solo: bool,
}

impl Tab {
    fn back() -> Self {
        Self { name: "< BACK".into(), on: true, ..Self::default() }
    }

    fn device(d: &OnTrack) -> Self {
        Self { id: d.id, name: d.name.clone(), on: d.on, ..Self::default() }
    }

    fn chain(c: &Chain) -> Self {
        Self { id: c.id, name: c.name.clone(), on: true, color: Some(c.color), mute: c.mute, solo: c.solo }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Level {
    Track,
    /// The chains of the own device.
    Rack,
    Chain,
}

/// All of one level, more than there are buttons.
pub struct Row {
    pub level: Level,
    pub tabs: Vec<Tab>,
    pub picked: Option<usize>,
}

impl Row {
    fn new(level: Level, tabs: Vec<Tab>, picked: Option<u64>) -> Self {
        let picked = tabs.iter().position(|t| Some(t.id) == picked);
        Self { level, tabs, picked }
    }

    /// `open`: the rack whose chains are shown, and the picked one. `last`: the device that Live told before this one.
    pub fn of(ctx: &Ctx, open: Option<(u64, u64)>, last: Option<&Device>) -> Self {
        let own = ctx.device_id();
        let open = open.filter(|o| Some(o.0) == own);
        let devices = |all: &[OnTrack]| all.iter().map(Tab::device).collect::<Vec<_>>();
        let on_track = ctx.track().map_or(&[][..], |t| &t.devices);
        let beside = |d: &&Device| d.siblings.iter().any(|s| Some(s.id) == own);
        match (&ctx.set.device, open) {
            (Told::Is(d), Some((_, chain))) if !d.drums => {
                Self::new(Level::Rack, d.chains.iter().map(Tab::chain).collect(), Some(chain))
            }
            (Told::Is(d), _) if !d.path.is_empty() => Self::new(Level::Chain, devices(&d.siblings), own),
            (Told::Waiting, Some(_)) => Self::new(Level::Rack, vec![], None),
            (Told::Waiting, None) if own.is_some() && !on_track.iter().any(|d| Some(d.id) == own) => {
                let last = last.filter(beside).map_or(&[][..], |d| &d.siblings);
                Self::new(Level::Chain, devices(last), own)
            }
            _ => Self::new(Level::Track, devices(on_track), own),
        }
    }

    fn inside(&self) -> usize {
        (self.level != Level::Track).into()
    }

    /// How many fit beside the way out.
    pub fn fit(&self) -> usize {
        EIGHT - self.inside()
    }

    /// The first one that is shown. `at`: moved there by hand.
    pub fn first(&self, at: Option<usize>) -> usize {
        let last = self.tabs.len().saturating_sub(1) / self.fit() * self.fit();
        at.unwrap_or(self.picked.unwrap_or(0) / self.fit() * self.fit()).min(last)
    }

    /// What is above the screen, and which of it is picked.
    pub fn shown(&self, at: Option<usize>) -> (Vec<Tab>, Option<usize>) {
        let first = self.first(at);
        let back = (self.inside() > 0).then(Tab::back);
        let tabs = back.into_iter().chain(self.tabs.iter().skip(first).take(self.fit()).cloned()).collect();
        let picked = self.picked.and_then(|p| p.checked_sub(first)).filter(|p| *p < self.fit());
        (tabs, picked.map(|p| p + self.inside()))
    }

    /// Of an upper button. None: the way out, or nothing.
    pub fn at(&self, button: u8, at: Option<usize>) -> Option<usize> {
        let n = usize::from(button).checked_sub(self.inside())? + self.first(at);
        (n < self.tabs.len()).then_some(n)
    }
}
