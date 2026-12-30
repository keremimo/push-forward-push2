//! What all layouts of Note share: Accent, Repeat, the octave, and what we know of the sounds on the own track.

use super::{Ctx, Switch, Told};
use crate::clock::Line;
use crate::model::DrumPad;
use std::time::Duration;

/// On or off by a short press, or as long as it is held.
#[derive(Clone, Copy, Debug, Default)]
pub struct Latch {
    on: bool,
    before: bool,
}

impl Latch {
    pub fn is_on(self) -> bool {
        self.on
    }

    pub(crate) fn press(&mut self) {
        (self.before, self.on) = (self.on, !self.on);
    }

    pub(crate) fn release(&mut self) {
        self.on = self.before;
    }

    /// Comes after `release`.
    pub(crate) fn short(&mut self) {
        self.on = !self.before;
    }
}

/// The drum rack or the Simpler of the own track, as Live said last.
#[derive(Default)]
pub struct Rack {
    /// Its number. 0: there is none.
    pub device: u64,
    pub drums: Vec<DrumPad>,
    /// How many. Nothing: no slices are played.
    pub slices: Told<usize>,
    /// The open question, and when the next one comes.
    pub(crate) asked: Option<u64>,
    pub(crate) next: Duration,
    /// Live gets to know then what is picked.
    pub(crate) tell: Option<Duration>,
}

pub struct Playing {
    pub accent: Latch,
    pub repeat: Latch,
    /// The scene button of the grid.
    pub grid: usize,
    pub octave: i32,
    /// Notes over that octave.
    pub step: i32,
    pub rack: Rack,
    /// The first of the held notes was hit then: the beat of Repeat while Live stands.
    pub(crate) since: Duration,
    pedal: bool,
}

impl Playing {
    pub(crate) fn new(grid: usize, octave: i32, step: i32) -> Self {
        let (accent, repeat) = Default::default();
        Self { accent, repeat, grid, octave, step, rack: Rack::default(), since: Duration::ZERO, pedal: false }
    }
}

impl Ctx {
    /// The beat for notes that play by themselves: Live's, or one of our own while Live stands and pads are held.
    pub fn line(&self) -> Option<Line> {
        self.clock.line(self.now).or_else(|| {
            let tempo = self.set.transport.tempo;
            let stands = !self.set.play.playing && !self.set.transport.playing && tempo > 0.;
            (stands && !self.held.sounds().is_empty()).then_some(Line { at: self.playing.since, beat: 0., tempo })
        })
    }

    /// The part "clips" has this too, and does more. Record without Shift, and the second pedal.
    pub fn record(&mut self) {
        self.switch(Switch::SessionRecord);
    }

    /// Of Quantize, by Live's number: 5 is 1/16. The part "clips" has this too, and its page.
    pub fn grid(&self) -> usize {
        Some(self.kept.number("quantize_grid")).filter(|n| (1..=8).contains(n)).unwrap_or(5)
    }

    /// 1 to 10 tenths. Of "clips" too.
    pub fn amount(&self) -> usize {
        Some(self.kept.number("quantize_amount")).filter(|n| (1..=10).contains(n)).unwrap_or(10)
    }

    /// The second pedal.
    pub(crate) fn pedal(&mut self, value: u8) {
        let down = value >= 64;
        if down && !self.playing.pedal && self.kept.text("pedal") != "nothing" {
            self.record();
        }
        self.playing.pedal = down;
    }

    /// Of a cable that was pulled out no pedal comes up.
    pub(super) fn pedal_up(&mut self) {
        self.playing.pedal = false;
    }
}
