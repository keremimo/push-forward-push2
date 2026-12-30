//! What all layouts of Note share: Accent, Repeat, the octave, and what we know of the sounds on the own track.

use super::Ctx;
use crate::clock::Line;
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

/// Mute or solo of a drum pad that Live did not take yet.
pub struct Change {
    /// The question.
    pub id: u64,
    pub note: u8,
    pub solo: bool,
    pub on: bool,
}

/// What we did with the drum rack of the own track, and Live did not say yet.
#[derive(Default)]
pub struct Rack {
    /// Its number. 0: there is none.
    pub device: u64,
    pub changes: Vec<Change>,
    /// Live gets to know then what is picked, and the open question after it.
    pub(crate) tell: Option<Duration>,
    pub(crate) told: Option<u64>,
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
    /// The sound of this note, if the own track is a drum rack and has one there.
    pub fn drum_name(&self, note: u8) -> Option<String> {
        self.set.drums.get()?.pads.iter().find(|p| p.note == note && !p.name.is_empty()).map(|p| p.name.clone())
    }

    /// The beat for notes that play by themselves: Live's, or one of our own while Live stands and pads are held.
    pub fn line(&self) -> Option<Line> {
        self.clock.line(self.now).or_else(|| {
            let tempo = self.set.transport.tempo;
            let stands = !self.set.play.playing && !self.set.transport.playing && tempo > 0.;
            (stands && !self.held.sounds().is_empty()).then_some(Line { at: self.playing.since, beat: 0., tempo })
        })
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
