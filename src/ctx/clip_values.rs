//! The values of the own clip as knobs turn them: range, step, words, and what goes to Live. Two of them are no values of
//! Live's but move all notes at once: see [`Slide`].

use super::clips::GRIDS;
use super::notes::is_known;
use super::{Ask, Ctx, What};
use crate::keys::Button;
use crate::model::{OwnClip, Param};
use push_app::script::Refused;
use serde_json::{Value, json};
use std::time::Duration;

/// Of the own clip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Start,
    End,
    /// Moves the loop, its length stays.
    LoopStart,
    LoopLength,
    Looping,
    LaunchMode,
    LaunchQuantization,
    Legato,
    Color,
    Gain,
    Pitch,
    Fine,
    Warping,
    WarpMode,
    /// All notes.
    Transpose,
    Velocity,
}

/// The shortest that a knob makes: a sixteenth.
const SHORTEST: f64 = 0.25;
/// The last beat that a knob goes to.
const FAR: f64 = 4096.;
/// Steps of a knob for one beat, one line of a list, one more velocity.
const FOR_BEAT: i32 = 4;
const FOR_ONE: i32 = 8;
const FOR_VELOCITY: i32 = 2;
/// The hand rests: Live's Undo ends the turn too.
const REST: Duration = Duration::from_secs(1);
const LOST: Duration = Duration::from_secs(1);

const LAUNCH: [&str; 4] = ["Trigger", "Gate", "Toggle", "Repeat"];
const LAUNCH_QUANTIZATION: [&str; 15] = [
    "Global", "None", "8 Bars", "4 Bars", "2 Bars", "1 Bar", "1/2", "1/2T", "1/4", "1/4T", "1/8", "1/8T", "1/16", "1/16T", "1/32",
];
/// Live's numbers and names. 5 is REX: only for such a file, and it has no other one.
const WARP: [(usize, &str); 6] =
    [(0, "Beats"), (1, "Tones"), (2, "Texture"), (3, "Re-Pitch"), (4, "Complex"), (6, "Complex Pro")];
/// The first row of Live's palette.
const COLORS: [(u32, &str); 14] = [
    (0xFF_94A6, "Rose"),
    (0xFF_A529, "Orange"),
    (0xCC_9927, "Ochre"),
    (0xF7_F47C, "Yellow"),
    (0xBF_FB00, "Lime"),
    (0x1A_FF2F, "Green"),
    (0x25_FFA8, "Mint"),
    (0x5C_FFE8, "Cyan"),
    (0x8B_C5FF, "Sky"),
    (0x54_80E4, "Blue"),
    (0x92_A7FF, "Violet"),
    (0xD8_6CE4, "Magenta"),
    (0xE5_53A0, "Pink"),
    (0xFF_FFFF, "White"),
];

fn nearest(color: u32) -> usize {
    let far = |c: u32| c.to_be_bytes().iter().zip(color.to_be_bytes()).map(|(a, b)| u32::from(a.abs_diff(b)).pow(2)).sum::<u32>();
    (0..COLORS.len()).min_by_key(|i| far(COLORS[*i].0)).unwrap_or(0)
}

/// As Live writes it: bars, beats, sixteenths. The first bar is 1, a length counts from 0.
pub fn beats(c: &OwnClip, v: f64, first: i64) -> String {
    let beat = 4. / f64::from(c.signature.1);
    let bar = beat * f64::from(c.signature.0);
    let v = v + 1e-6;
    let (bars, rest) = ((v / bar).floor() as i64, v.rem_euclid(bar));
    let bars = if bars < 0 { bars } else { bars + first };
    format!("{bars}.{}.{}", (rest / beat).floor() as i64 + first, (rest.rem_euclid(beat) / SHORTEST).floor() as i64 + first)
}

/// Audio without warp has no beats: Live counts its seconds.
fn seconds(c: &OwnClip) -> bool {
    c.warping == Some(false)
}

fn words(c: &OwnClip, f: Field, v: f64) -> Option<String> {
    let n = v.max(0.) as usize;
    let of = |list: &[&str]| list.get(n).unwrap_or(&"?").to_string();
    Some(match f {
        Field::Start | Field::End | Field::LoopStart | Field::LoopLength if seconds(c) => format!("{v:.2} s"),
        Field::Start | Field::End | Field::LoopStart => beats(c, v, 1),
        Field::LoopLength => beats(c, v, 0),
        Field::Looping | Field::Legato | Field::Warping => of(&["Off", "On"]),
        Field::LaunchMode => of(&LAUNCH),
        Field::LaunchQuantization => of(&LAUNCH_QUANTIZATION),
        Field::Color => of(&COLORS.map(|c| c.1)),
        Field::WarpMode if c.warp_mode == Some(5) => "REX".into(),
        Field::WarpMode => of(&WARP.map(|w| w.1)),
        Field::Pitch | Field::Transpose => signed(v, "st"),
        Field::Fine => signed(v, "ct"),
        Field::Velocity => format!("{v:.0}"),
        Field::Gain => return None, // only Live knows the dB
    })
}

fn signed(v: f64, unit: &str) -> String {
    if v == 0. { format!("0 {unit}") } else { format!("{v:+.0} {unit}") }
}

/// All notes at once, by so much: Live has no value for that. It starts at 0 with each turn, and all of one turn is one
/// Undo.
#[derive(Default)]
pub(super) struct Slide {
    clip: u64,
    /// Steps that did not make a whole one yet.
    rest: i32,
    by: i32,
    /// Live has it, or gets it now.
    sent: i32,
    turned: Duration,
    asked: Option<Duration>,
    /// Velocity: the notes as they were, by number.
    notes: Vec<(u64, f64)>,
}

impl Slide {
    fn runs(&self, clip: u64, now: Duration) -> bool {
        self.clip == clip && (self.asked.is_some() || self.by != self.sent || now < self.turned + REST)
    }

    /// Goes to Live now.
    fn due(&mut self, now: Duration) -> bool {
        self.asked = self.asked.filter(|at| now < *at + LOST);
        self.asked.is_none() && self.by != self.sent
    }
}

impl Ctx {
    fn own_clip(&self, id: u64) -> Option<&OwnClip> {
        self.set.clip.get().filter(|c| c.id == id && self.clip_id() == Some(id))
    }

    /// The newest value of it: of the hand, else Live's.
    fn newest(&self, id: u64, f: Field) -> Option<f64> {
        Some(self.shown(What::Clip(id, f), self.live(id, f)?))
    }

    /// For a picture of it.
    pub fn newest_of_clip(&self, id: u64, f: Field) -> f64 {
        self.newest(id, f).unwrap_or(0.)
    }

    fn live(&self, id: u64, f: Field) -> Option<f64> {
        let c = self.own_clip(id)?;
        Some(match f {
            Field::Start => c.start,
            Field::End => c.end,
            Field::LoopStart => c.loop_start,
            Field::LoopLength => c.loop_end - c.loop_start,
            Field::Looping => f64::from(u8::from(c.looping)),
            Field::LaunchMode => c.launch_mode as f64,
            Field::LaunchQuantization => c.launch_quantization as f64,
            Field::Legato => f64::from(u8::from(c.legato)),
            Field::Color => nearest(c.color) as f64,
            Field::Gain => c.gain?,
            Field::Pitch => c.pitch?,
            Field::Fine => c.fine?,
            Field::Warping => f64::from(u8::from(c.warping?)),
            Field::WarpMode => WARP.iter().position(|w| Some(w.0) == c.warp_mode).unwrap_or(0) as f64,
            Field::Transpose => self.slide(id, f).map_or(0, |s| s.by).into(),
            Field::Velocity => self.velocity(id)?,
        })
    }

    fn slide(&self, id: u64, f: Field) -> Option<&Slide> {
        let s = if f == Field::Transpose { &self.transpose } else { &self.velocity };
        Some(s).filter(|s| s.runs(id, self.now))
    }

    /// The middle of all. None: there are no notes, or we do not know them.
    fn velocity(&self, id: u64) -> Option<f64> {
        let now: Vec<_> = match self.slide(id, Field::Velocity) {
            Some(s) => s.notes.iter().map(|n| louder(n.1, s.by)).collect(),
            None => self.set.notes.get().filter(|n| n.clip == id)?.notes.iter().map(|n| n.velocity).collect(),
        };
        (!now.is_empty()).then(|| (now.iter().sum::<f64>() / now.len() as f64).round())
    }

    /// What a knob needs. The ends of its range keep a start before its end.
    pub(super) fn clip_param(&self, id: u64, f: Field) -> Option<Param> {
        let c = self.own_clip(id)?;
        let at = |f| self.newest(id, f).unwrap_or(0.);
        let warped = !seconds(c);
        let looping = warped && at(Field::Looping) > 0.5;
        let (name, min, max, on) = match f {
            Field::Start => ("Start", at(f).min(0.), at(Field::End) - SHORTEST, true),
            Field::End => ("End", at(Field::Start) + SHORTEST, FAR, !c.endless),
            Field::LoopStart => ("Loop Start", at(f).min(0.), FAR, looping && !c.endless),
            Field::LoopLength => ("Loop Length", at(f).min(SHORTEST), FAR, looping && !c.endless),
            Field::Looping => ("Loop", 0., 1., warped),
            Field::LaunchMode => ("Launch", 0., 3., true),
            Field::LaunchQuantization => ("Quantization", 0., 14., true),
            Field::Legato => ("Legato", 0., 1., true),
            Field::Color => ("Color", 0., (COLORS.len() - 1) as f64, true),
            Field::Gain => ("Gain", 0., 1., true),
            Field::Pitch => ("Pitch", -48., 48., true),
            Field::Fine => ("Fine", -50., 50., true),
            Field::Warping => ("Warp", 0., 1., true),
            Field::WarpMode => ("Warp Mode", 0., (WARP.len() - 1) as f64, warped && c.warp_mode != Some(5)),
            Field::Transpose => ("Transpose", -127., 127., true),
            Field::Velocity => ("Velocity", 1., 127., self.velocity(id).is_some()),
        };
        let v = match f {
            Field::Velocity => self.live(id, f).unwrap_or(1.), // no notes: the knob is there, but dark
            _ => self.live(id, f)?,
        };
        let text = match f {
            Field::Velocity if !on => "-".into(),
            Field::End | Field::LoopLength if c.endless => "-".into(),
            _ => words(c, f, v).unwrap_or_else(|| c.gain_text.clone()),
        };
        let max = max.max(v).max(min);
        let whole = !matches!(f, Field::Start | Field::End | Field::LoopStart | Field::LoopLength | Field::Gain);
        Some(Param {
            name: name.into(),
            v: v.clamp(min.min(v), max),
            min: min.min(v),
            max,
            text,
            whole,
            enabled: on,
            ..Param::default()
        })
    }

    /// Words for a value of the hand.
    pub(super) fn clip_words(&self, what: What, v: f64) -> Option<String> {
        match what {
            What::Clip(id, f) => words(self.own_clip(id)?, f, v),
            What::RecordQuantize => Some(RECORD_GRIDS.get(v as usize)?.to_string()),
            _ => None,
        }
    }

    /// True: it was one of ours that are not a part of a range.
    pub(super) fn turn_clip(&mut self, what: What, p: &Param, steps: i8) -> bool {
        let What::Clip(id, f) = what else {
            return false;
        };
        let fine = self.held.is(Button::Shift);
        match f {
            Field::Transpose | Field::Velocity => self.turn_slide(id, f, steps.into()),
            Field::Start | Field::End | Field::LoopStart | Field::LoopLength => {
                let size = match (self.own_clip(id).is_some_and(seconds), fine) {
                    (true, false) => 0.1,
                    (true, true) => 0.01,
                    (false, false) => 1.,
                    (false, true) => SHORTEST,
                };
                self.turns.jump(what, p, steps, (size, FOR_BEAT), self.now);
            }
            _ => return false,
        }
        true
    }

    fn turn_slide(&mut self, id: u64, f: Field, steps: i32) {
        let velocity = f == Field::Velocity;
        if self.slide(id, f).is_none() {
            let notes = self.set.notes.get().filter(|n| n.clip == id && velocity);
            if notes.is_some() && self.is_crowded() {
                return self.say("TOO MANY NOTES");
            }
            let notes: Vec<_> = notes
                .map(|n| n.notes.iter().filter(|n| is_known(n.id)).map(|n| (n.id, n.velocity)).collect())
                .unwrap_or_default();
            if velocity && notes.is_empty() {
                return;
            }
            let new = Slide { clip: id, notes, ..Slide::default() };
            *if velocity { &mut self.velocity } else { &mut self.transpose } = new;
        }
        let (s, one) = if velocity { (&mut self.velocity, FOR_VELOCITY) } else { (&mut self.transpose, FOR_ONE) };
        s.rest += steps;
        s.by = (s.by + s.rest / one).clamp(-127, 127);
        s.rest %= one;
        s.turned = self.now;
    }

    pub(super) fn send_slides(&mut self) {
        let now = self.now;
        if self.transpose.due(now) {
            let s = &mut self.transpose;
            let more = json!({"clip_id": s.clip, "by": s.by - s.sent, "turn": true});
            (s.sent, s.asked) = (s.by, Some(now));
            self.ask_as(Ask::Slide(Field::Transpose), "clip", "transpose", more);
        }
        if self.velocity.due(now) {
            let s = &mut self.velocity;
            let change: Vec<_> = s.notes.iter().map(|n| json!({"id": n.0, "velocity": louder(n.1, s.by)})).collect();
            let more = json!({"clip_id": s.clip, "change": change, "turn": true});
            (s.sent, s.asked) = (s.by, Some(now));
            self.ask_as(Ask::Slide(Field::Velocity), "clip", "edit_notes", more);
        }
    }

    pub(super) fn slid(&mut self, f: Field, no: Option<Refused>) {
        let s = if f == Field::Velocity { &mut self.velocity } else { &mut self.transpose };
        s.asked = None;
        let Some(no) = no else {
            return;
        };
        *s = Slide::default();
        match no.code.as_str() {
            "bad_arg" => self.say("A NOTE WOULD BE TOO HIGH OR TOO LOW"),
            "bad_note" => self.say("OTHER NOTES BY NOW: TURN AGAIN"),
            _ => self.say_no(&no),
        }
    }

    /// What `clip.set` takes. None: another clip is ours by now, and we do not know its loop.
    pub(super) fn clip_set(&self, id: u64, f: Field, v: f64) -> Option<Value> {
        let (n, on) = (v.round() as i64, v >= 0.5);
        let round = |v: f64| (v * 1e5).round() / 1e5;
        let mut m = match f {
            Field::Start => json!({"start": v}),
            Field::End => json!({"end": v}),
            Field::LoopStart => json!({"loop_start": v, "loop_end": round(v + self.newest(id, Field::LoopLength)?)}),
            Field::LoopLength => json!({"loop_end": round(self.newest(id, Field::LoopStart)? + v)}),
            Field::Looping => json!({"looping": on}),
            Field::LaunchMode => json!({"launch_mode": n}),
            Field::LaunchQuantization => json!({"launch_quantization": n}),
            Field::Legato => json!({"legato": on}),
            Field::Color => json!({"color": COLORS.get(n as usize)?.0}),
            Field::Gain => json!({"gain": v}),
            Field::Pitch => json!({"pitch": n}),
            Field::Fine => json!({"fine": n}),
            Field::Warping => json!({"warping": on}),
            Field::WarpMode => json!({"warp_mode": WARP.get(n as usize)?.0}),
            Field::Transpose | Field::Velocity => return None,
        };
        m["clip_id"] = id.into();
        Some(m)
    }

    /// Live has it now, and its next word about it comes later.
    pub(super) fn clip_took(&mut self, id: u64, f: Field, v: f64) {
        let Some(c) = self.set.clip.get_mut().filter(|c| c.id == id) else {
            return;
        };
        let (n, on) = (v.max(0.) as usize, v >= 0.5);
        match f {
            Field::Start => c.start = v,
            Field::End => c.end = v,
            Field::LoopStart => (c.loop_start, c.loop_end) = (v, v + c.loop_end - c.loop_start),
            Field::LoopLength => c.loop_end = c.loop_start + v,
            Field::Looping => c.looping = on,
            Field::LaunchMode => c.launch_mode = n,
            Field::LaunchQuantization => c.launch_quantization = n,
            Field::Legato => c.legato = on,
            Field::Color => c.color = COLORS.get(n).map_or(c.color, |x| x.0),
            Field::Gain => c.gain = Some(v),
            Field::Pitch => c.pitch = Some(v),
            Field::Fine => c.fine = Some(v),
            Field::Warping => c.warping = Some(on),
            Field::WarpMode => c.warp_mode = WARP.get(n).map(|w| w.0),
            Field::Transpose | Field::Velocity => {}
        }
    }
}

fn louder(velocity: f64, by: i32) -> f64 {
    (velocity + f64::from(by)).clamp(1., 127.)
}

/// Quantize while recording: off, and then as [`GRIDS`].
pub const RECORD_GRIDS: [&str; 9] = {
    let mut all = ["Off"; 9];
    let mut i = 0;
    while i < GRIDS.len() {
        all[i + 1] = GRIDS[i];
        i += 1;
    }
    all
};
