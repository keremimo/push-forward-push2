//! The way of a note: from a pad to Live, in the thread that hears the Push 2, with nothing between that can wait. The
//! main loop only hands over a new [`Table`], as a whole.
//!
//! No note may hang. Each note that sounds has a slot with the number it was started with, and whoever empties the slot
//! sends its end. So it ends right when the table is another one by then, and the main loop can end all at any time.

use crate::keys::{CC_STRIP, CC_SUSTAIN};
use push_map::buttons::{NOTE_TOUCH_STRIP, PAD_NOTE_MIN, is_pad};
use push_midi::kind;
use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex, PoisonError, TryLockError};

/// Slots: one for each pad, the rest is for the [`crate::player::Player`].
pub const PADS: usize = 64;
pub const PLAYER: usize = 32;
/// Notes of a chord besides its first one.
pub const MORE: usize = 3;
const SLOTS: usize = PADS + PLAYER + PADS * MORE;

/// The slot of note `n` of a pad: 0 is the first one, then those of its chord.
pub fn slot(pad: usize, n: usize) -> usize {
    if n == 0 { pad } else { PADS + PLAYER + pad * MORE + n - 1 }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pressure {
    #[default]
    Off,
    /// For each key.
    Poly,
    /// One for all.
    Channel,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Strip {
    /// It plays nothing: page and pads get `Input::Strip`.
    #[default]
    Off,
    Bend,
    Mod,
}

/// How hard the pads have to be hit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Curve {
    Soft,
    #[default]
    Even,
    Hard,
}

impl Curve {
    pub fn table(self) -> [u8; 128] {
        let power = match self {
            Self::Soft => 0.6,
            Self::Even => 1.,
            Self::Hard => 1.6,
        };
        std::array::from_fn(|v| match v {
            0 => 0,
            v => ((v as f64 / 127.).powf(power) * 127.).round().clamp(1., 127.) as u8,
        })
    }
}

/// What the pads play. Start from [`Table::new`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Table {
    /// The track that hears it, by Live's number. Set by `ui`: None as long as Live does not hear us. Another one, or
    /// none: all notes end.
    pub(crate) owner: Option<u64>,
    /// By pad, bottom left first. None: silent.
    pub notes: [Option<u8>; PADS],
    /// More notes of a pad, for chords.
    pub more: [[Option<u8>; MORE]; PADS],
    /// This velocity, however hard the pad is hit. 0: by the hit.
    pub fixed: [u8; PADS],
    /// From 0.
    pub channel: u8,
    /// Velocity by how hard it was hit. From [`Curve::table`].
    pub curve: [u8; 128],
    /// All notes as loud as can be.
    pub accent: bool,
    pub pressure: Pressure,
    pub strip: Strip,
    /// The pedal in the first socket holds the notes.
    pub sustain: bool,
    /// A pad that is hit makes no sound by itself, for Repeat: the [`crate::player::Player`] plays its note.
    pub quiet: bool,
    /// Pages and pads get `Input::Pressure` too. Many each second.
    pub tell_pressure: bool,
}

impl Table {
    pub fn new(notes: [Option<u8>; PADS], curve: Curve) -> Self {
        Self {
            owner: None,
            notes,
            more: [[None; MORE]; PADS],
            fixed: [0; PADS],
            channel: 0,
            curve: curve.table(),
            accent: false,
            pressure: Pressure::Poly,
            strip: Strip::Bend,
            sustain: true,
            quiet: false,
            tell_pressure: false,
        }
    }

    /// Nothing sounds.
    pub fn silent() -> Self {
        let t = Self::new([None; PADS], Curve::Even);
        Self { pressure: Pressure::Off, strip: Strip::Off, sustain: false, ..t }
    }

    /// Of a note, from how hard the pad was hit.
    pub fn velocity(&self, pad: usize, hit: u8) -> u8 {
        match self.fixed[pad] {
            _ if self.accent => 127,
            0 => self.curve[usize::from(hit & 127)],
            v => v,
        }
    }

    /// All notes of a pad, with their place in [`slot`].
    pub fn all(&self, pad: usize) -> impl Iterator<Item = (usize, u8)> {
        let more = self.more[pad].into_iter().zip(1..);
        self.notes[pad].into_iter().map(|n| (0, n)).chain(more.filter_map(|(n, i)| Some((i, n?))))
    }

    /// As one number, for all threads.
    fn mode(&self) -> u32 {
        u32::from(self.quiet) | (self.pressure as u32) << 8 | (self.strip as u32) << 16
    }
}

/// Where the notes go: a MIDI port, or a list in a test.
pub trait Sink {
    /// As in `push_midi::Out::event`.
    fn send(&self, kind: u8, data: [u8; 12]);
}

/// What is not a note, but has to come back to rest too. The number says its place.
#[derive(Clone, Copy)]
enum Lever {
    Bend,
    Sustain,
    Press,
}

/// All that threads share. Everything in here can be called from each of them at any time.
pub struct Hands<S> {
    out: S,
    table: Mutex<Table>,
    /// Counts the tables.
    count: AtomicU32,
    /// As in the table, 0: none.
    owner: AtomicU64,
    /// As in the table: [`Table::mode`].
    mode: AtomicU32,
    /// A bit for each pad that is down.
    down: AtomicU64,
    /// What sounds: 0, or [`voice`].
    slots: [AtomicU32; SLOTS],
    /// Is it away from rest: 0, or its channel + 1.
    levers: [AtomicU8; 3],
}

/// Channel and note in one number, never 0.
fn voice(channel: u8, note: u8) -> u32 {
    1 << 16 | u32::from(channel & 15) << 8 | u32::from(note & 127)
}

fn with_value(channel: u8, number: u8, value: i32) -> [u8; 12] {
    let [a, b, c, d] = value.to_le_bytes();
    [channel, 0, 0, 0, number, 0, 0, 0, a, b, c, d]
}

fn value(data: [u8; 12]) -> i32 {
    i32::from_le_bytes([data[8], data[9], data[10], data[11]])
}

impl<S: Sink> Hands<S> {
    pub fn new(out: S) -> Self {
        Self {
            out,
            table: Mutex::new(Table::silent()),
            count: AtomicU32::new(0),
            owner: AtomicU64::new(0),
            mode: AtomicU32::new(Table::silent().mode()),
            down: AtomicU64::new(0),
            slots: [const { AtomicU32::new(0) }; SLOTS],
            levers: [const { AtomicU8::new(0) }; 3],
        }
    }

    /// From now on this one. The order counts: after the owner is another one, a note that starts by the old table ends
    /// itself, and one that started before is in its slot, for `silence`.
    pub fn put(&self, t: Table) {
        *self.table.lock().unwrap_or_else(PoisonError::into_inner) = t;
        self.count.fetch_add(1, SeqCst);
        let owner = t.owner.unwrap_or(0);
        let old = self.mode.swap(t.mode(), SeqCst);
        if self.owner.swap(owner, SeqCst) != owner {
            return self.silence();
        }
        // the Push 2 changes what it sends: the way back to rest may never come
        let [quiet, pressure, strip, _] = (old ^ t.mode()).to_le_bytes();
        if strip != 0 {
            self.rest(Lever::Bend);
        }
        if quiet | pressure != 0 {
            self.rest(Lever::Press);
        }
        if quiet != 0 && t.quiet {
            (0..PADS).for_each(|pad| self.let_go(pad)); // from now on the player has them
        }
    }

    /// Ends all that sounds. A pad that is down now has to be hit again.
    pub fn silence(&self) {
        self.down.store(0, SeqCst);
        for slot in &self.slots {
            let v = slot.swap(0, SeqCst);
            if v != 0 {
                self.note(v, 0);
            }
        }
        for lever in [Lever::Bend, Lever::Sustain, Lever::Press] {
            self.rest(lever);
        }
    }

    fn note(&self, v: u32, velocity: u8) {
        let [note, channel, ..] = v.to_le_bytes();
        self.out.send(kind::NOTE_ON, [channel, note, velocity, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    }

    fn sounds(&self, v: u32) -> bool {
        self.slots.iter().any(|s| s.load(SeqCst) == v)
    }

    /// `owner`: of the table or list that the note is from.
    pub(crate) fn start(&self, slot: usize, channel: u8, note: u8, velocity: u8, owner: Option<u64>) {
        let (Some(owner), true) = (owner, slot < SLOTS) else {
            return;
        };
        self.stop(slot); // the end of that one was lost
        let v = voice(channel, note);
        if self.sounds(v) {
            self.note(v, 0); // the same note from another pad: one start, one end
        }
        self.slots[slot].store(v, SeqCst);
        self.note(v, velocity);
        // somebody ended all in between: then this one too, for its end can have gone out before its start
        if self.owner.load(SeqCst) != owner || self.slots[slot].load(SeqCst) != v {
            let _ = self.slots[slot].compare_exchange(v, 0, SeqCst, SeqCst);
            self.note(v, 0);
        }
    }

    /// Only while the pad of this slot is down.
    pub(crate) fn start_held(&self, slot: usize, channel: u8, note: u8, velocity: u8, owner: Option<u64>) {
        let pad = if slot < PADS { slot } else { slot.saturating_sub(PADS + PLAYER) / MORE };
        let down = || self.down.load(SeqCst) >> (pad % PADS) & 1 == 1;
        if down() {
            self.start(slot, channel, note, velocity, owner);
            if !down() {
                self.stop(slot); // let go in between
            }
        }
    }

    fn let_go(&self, pad: usize) {
        (0..=MORE).for_each(|n| self.stop(slot(pad, n)));
    }

    pub(crate) fn stop(&self, slot: usize) {
        let v = self.slots[slot].swap(0, SeqCst);
        if v != 0 && !self.sounds(v) {
            self.note(v, 0);
        }
    }

    fn lever(&self, lever: Lever, channel: u8, value: i32) {
        let (kind, number) = match lever {
            Lever::Bend => (kind::PITCH_BEND, 0),
            Lever::Sustain => (kind::CONTROLLER, CC_SUSTAIN),
            Lever::Press => (kind::CHANNEL_PRESS, 0),
        };
        self.out.send(kind, with_value(channel, number, value));
    }

    fn rest(&self, lever: Lever) {
        let channel = self.levers[lever as usize].swap(0, SeqCst);
        if channel != 0 {
            self.lever(lever, channel - 1, 0);
        }
    }

    fn push(&self, lever: Lever, t: &Table, value: i32) {
        self.levers[lever as usize].store(t.channel + 1, SeqCst);
        self.lever(lever, t.channel, value);
        let other = !matches!(lever, Lever::Sustain) && self.mode.load(SeqCst) != t.mode();
        if other || self.owner.load(SeqCst) != t.owner.unwrap_or(0) {
            self.levers[lever as usize].store(t.channel + 1, SeqCst);
            self.rest(lever);
        }
    }
}

/// What the listening thread has for itself.
pub struct Ear<S> {
    hands: Arc<Hands<S>>,
    table: Table,
    count: u32,
}

impl<S: Sink> Ear<S> {
    pub fn new(hands: Arc<Hands<S>>) -> Self {
        Self { hands, table: Table::silent(), count: 0 }
    }

    /// Never waits: while a new table is being written, the old one counts for this one time.
    fn look(&mut self) {
        let count = self.hands.count.load(SeqCst);
        if count == self.count {
            return;
        }
        self.table = match self.hands.table.try_lock() {
            Ok(t) => *t,
            Err(TryLockError::Poisoned(t)) => *t.into_inner(),
            Err(TryLockError::WouldBlock) => return,
        };
        self.count = count;
    }

    /// An event from the Push 2, as the kernel gave it. True: it was only for the ear, nobody else needs it.
    pub fn hear(&mut self, kind: u8, data: [u8; 12]) -> bool {
        self.look();
        let (h, t) = (&*self.hands, &self.table);
        let pad = is_pad(data[1]).then(|| usize::from(data[1] - PAD_NOTE_MIN));
        match (kind, pad) {
            (kind::NOTE_ON, Some(pad)) if data[2] > 0 => {
                h.down.fetch_or(1 << pad, SeqCst);
                if !t.quiet {
                    for (n, note) in t.all(pad) {
                        h.start(slot(pad, n), t.channel, note, t.velocity(pad, data[2]), t.owner);
                    }
                    if h.mode.load(SeqCst) & 1 == 1 {
                        h.let_go(pad); // quiet since a moment
                    }
                }
            }
            (kind::NOTE_ON | kind::NOTE_OFF, Some(pad)) => {
                h.down.fetch_and(!(1 << pad), SeqCst);
                h.let_go(pad);
            }
            // no finger on the strip
            (kind::NOTE_ON | kind::NOTE_OFF, None) if data[1] == NOTE_TOUCH_STRIP && (kind == kind::NOTE_OFF || data[2] == 0) => {
                h.rest(Lever::Bend);
            }
            (kind::KEY_PRESS, Some(pad)) => {
                for n in 0..=MORE {
                    let v = h.slots[slot(pad, n)].load(SeqCst);
                    if v != 0 && t.pressure == Pressure::Poly && !t.quiet {
                        let [note, channel, ..] = v.to_le_bytes();
                        h.out.send(kind, [channel, note, data[2], 0, 0, 0, 0, 0, 0, 0, 0, 0]);
                    }
                }
                return !t.tell_pressure;
            }
            (kind::CHANNEL_PRESS, _) => {
                if value(data) == 0 {
                    h.rest(Lever::Press);
                } else if t.pressure == Pressure::Channel && !t.quiet && t.owner.is_some() {
                    h.push(Lever::Press, t, value(data));
                }
                return !t.tell_pressure;
            }
            (kind::PITCH_BEND, _) => {
                if value(data) == 0 {
                    h.rest(Lever::Bend);
                } else if t.strip == Strip::Bend && t.owner.is_some() {
                    h.push(Lever::Bend, t, value(data));
                }
                return t.strip != Strip::Off;
            }
            (kind::CONTROLLER, _) if data[4] == CC_STRIP => {
                if t.strip == Strip::Mod && t.owner.is_some() {
                    h.out.send(kind, with_value(t.channel, CC_STRIP, value(data)));
                }
                return t.strip != Strip::Off;
            }
            (kind::CONTROLLER, _) if data[4] == CC_SUSTAIN => {
                if value(data) == 0 {
                    h.rest(Lever::Sustain);
                } else if t.sustain && t.owner.is_some() {
                    h.push(Lever::Sustain, t, value(data));
                }
                return t.sustain;
            }
            _ => {}
        }
        false
    }
}

#[cfg(test)]
#[path = "ways_tests.rs"]
pub(crate) mod tests;
