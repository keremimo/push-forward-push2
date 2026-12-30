//! What all layouts of Note share: Accent, Repeat, the octave, and what we know of the sounds on the own track.

use super::Ctx;
use crate::clock::Line;
use crate::keys::Button;
use std::time::Duration;

/// On or off by a short press, or as long as it is held.
#[derive(Clone, Copy, Debug, Default)]
pub struct Latch {
    on: bool,
    /// While it is held, and until we know if that was short: what it was before.
    before: Option<bool>,
}

impl Latch {
    pub fn is_on(self) -> bool {
        self.on
    }

    pub(crate) fn press(&mut self) {
        (self.before, self.on) = (Some(self.on), !self.on);
    }

    pub(crate) fn release(&mut self) {
        self.on = self.before.unwrap_or(self.on);
    }

    /// Comes after `release`.
    pub(crate) fn short(&mut self) {
        self.on = self.before.take().map_or(self.on, |b| !b);
    }

    /// It is not down any more, whoever heard that.
    fn up(&mut self) {
        self.release();
        self.before = None;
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
    /// Live gets to know then what is picked.
    pub(crate) tell: Option<Duration>,
    /// Questions, and what the screen says when Live did it.
    pub(crate) words: Vec<(u64, String)>,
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
    /// The pads that were picked here: rack and note.
    pub(crate) picks: Vec<(u64, u8)>,
    /// The first of the held notes was hit then: the beat of Repeat while Live stands.
    pub(crate) since: Duration,
    pedal: bool,
}

impl Playing {
    pub(crate) fn new(grid: usize, octave: i32, step: i32) -> Self {
        let (accent, repeat) = Default::default();
        Self { accent, repeat, grid, octave, step, rack: Rack::default(), picks: vec![], since: Duration::ZERO, pedal: false }
    }
}

impl Playing {
    /// What was only for as long as its button is held.
    pub(crate) fn look_at(&mut self, held: &super::Held) {
        for (latch, b) in [(&mut self.accent, Button::Accent), (&mut self.repeat, Button::Repeat)] {
            if !held.is(b) {
                latch.up();
            }
        }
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
