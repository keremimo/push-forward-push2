//! What all pads of Note share: which of them fits the own track, the layouts, Accent, Repeat, arrows, and the notes that
//! are held. The sounds of the own track: `rack`.

use super::rack;
use crate::ctx::{Ctx, EIGHT, Kept, News, Playing, Sound, Told};
use crate::keys::{Button, Dir, Input};
use crate::lights::{self, Lamps, WHITE};
use crate::player::{Cue, Score};
use crate::ways::{self, Curve, MORE, PADS, Pressure, Strip, Table};

/// Of Repeat, for the scene buttons from the top: name, beats, and if swing moves it.
const GRIDS: [(&str, f64, bool); 8] = [
    ("1/32t", 1. / 12., false),
    ("1/32", 1. / 8., true),
    ("1/16t", 1. / 6., false),
    ("1/16", 1. / 4., true),
    ("1/8t", 1. / 3., false),
    ("1/8", 1. / 2., true),
    ("1/4t", 2. / 3., false),
    ("1/4", 1., false),
];
const SIXTEENTH: usize = 3;
/// A repeated note is so long, as a part of the way to the next one.
const LENGTH: f64 = 0.9;

/// Octaves from the lowest note of a layout. Beyond, most pads have no note.
pub const OCTAVES: std::ops::RangeInclusive<i32> = -3..=6;

/// The layouts that the button Layout goes through: the name in the settings, "" for the first one, and what the screen
/// says.
pub struct Layouts {
    kept: &'static str,
    all: &'static [(&'static str, &'static str)],
}

/// Layouts with steps are to come here: keys and steps, and steps.
pub const KEYS: Layouts = Layouts { kept: "keys", all: &[("", "KEYS"), ("chords", "CHORDS")] };
/// The upper half of the first and the last one is free for steps.
pub const DRUMS: Layouts =
    Layouts { kept: "drums", all: &[("", "16 PADS AND LOOP"), ("64", "64 PADS"), ("velocities", "16 VELOCITIES")] };

impl Layouts {
    pub fn is(&self, ctx: &Ctx, name: &str) -> bool {
        self.all[self.now(ctx)].0 == name
    }

    fn now(&self, ctx: &Ctx) -> usize {
        self.all.iter().position(|l| l.0 == ctx.kept.text(self.kept)).unwrap_or(0)
    }

    fn next(&self, ctx: &mut Ctx) {
        let (name, words) = self.all[(self.now(ctx) + 1) % self.all.len()];
        keep_text(ctx, self.kept, name);
        ctx.say(&format!("LAYOUT: {words}"));
    }
}

/// Only what is not the start value is kept.
pub fn keep_text(ctx: &mut Ctx, name: &str, v: &str) {
    ctx.kept.set(name, Some(v).filter(|v| !v.is_empty()));
}

/// What can be played on the own track.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Live did not say yet.
    Wait,
    /// It is no MIDI track.
    None,
    Keys,
    Drums,
    Slices,
}

pub fn kind(ctx: &Ctx) -> Kind {
    let no_notes = |kind: &str| !kind.is_empty() && kind != "midi";
    if ctx.track_id().and_then(|id| ctx.find_track(id)).is_some_and(|t| no_notes(&t.kind)) {
        return Kind::None;
    }
    match ctx.track() {
        None => Kind::Wait,
        Some(t) if no_notes(&t.kind) => Kind::None,
        Some(t) if t.drum_rack.is_some() => Kind::Drums,
        Some(t) => match (rack::simpler(t), &ctx.playing.rack) {
            (None, _) => Kind::Keys,
            (Some(id), r) if r.device == id && r.slices != Told::Waiting => {
                if r.slices == Told::Nothing {
                    Kind::Keys
                } else {
                    Kind::Slices
                }
            }
            _ => Kind::Wait,
        },
    }
}

fn layouts(ctx: &Ctx) -> Option<&'static Layouts> {
    match kind(ctx) {
        Kind::Keys => Some(&KEYS),
        Kind::Drums => Some(&DRUMS),
        _ => None,
    }
}

/// As the settings say.
pub fn saved(kept: &Kept) -> Playing {
    let grid = GRIDS.iter().position(|g| g.0 == kept.text("repeat")).unwrap_or(SIXTEENTH);
    // kept as steps from the lowest, there are no numbers below 0
    let octave = if kept.json()["octave"].is_u64() { kept.number("octave") as i32 + OCTAVES.start() } else { 0 };
    Playing::new(grid, octave.clamp(*OCTAVES.start(), *OCTAVES.end()), kept.number("step").min(11) as i32)
}

/// By an octave of `len` notes, or with Shift by one note.
pub fn shift(ctx: &mut Ctx, dir: Dir, len: i32) {
    let by = if dir == Dir::Up { 1 } else { -1 };
    let p = &ctx.playing;
    let at = p.octave * len + p.step.min(len - 1) + if ctx.held.is(Button::Shift) { by } else { by * len };
    let at = at.clamp(OCTAVES.start() * len, OCTAVES.end() * len);
    (ctx.playing.octave, ctx.playing.step) = (at.div_euclid(len), at.rem_euclid(len));
    ctx.kept.set("octave", ctx.playing.octave - OCTAVES.start());
    ctx.kept.set("step", Some(ctx.playing.step).filter(|s| *s != 0));
}

pub fn octave_lamps(ctx: &Ctx, l: &mut Lamps) {
    l.can(Button::Octave(Dir::Down), ctx.playing.octave > *OCTAVES.start());
    l.can(Button::Octave(Dir::Up), ctx.playing.octave < *OCTAVES.end());
}

fn curve(ctx: &Ctx) -> Curve {
    match ctx.kept.text("curve") {
        "soft" => Curve::Soft,
        "hard" => Curve::Hard,
        _ => Curve::Even,
    }
}

fn pressure(ctx: &Ctx) -> Pressure {
    match ctx.kept.text("pressure") {
        "channel" => Pressure::Channel,
        "off" => Pressure::Off,
        _ => Pressure::Poly,
    }
}

/// With all that the settings and the buttons say.
pub fn table(ctx: &Ctx, notes: [Option<u8>; PADS]) -> Table {
    let bend = (ctx.kept.text("strip") != "mod") != ctx.held.is(Button::Shift);
    let repeat = ctx.playing.repeat.is_on();
    Table {
        accent: ctx.playing.accent.is_on(),
        pressure: pressure(ctx),
        strip: if bend { Strip::Bend } else { Strip::Mod },
        quiet: repeat,
        tell_pressure: repeat && pressure(ctx) != Pressure::Off,
        ..Table::new(notes, curve(ctx))
    }
}

/// The track is ours: it must not change under the hands when the Push 3 goes to another one.
fn stay(ctx: &mut Ctx) {
    if let Some(id) = ctx.track_id() {
        ctx.keep_track(id);
    }
}

pub fn open(ctx: &mut Ctx) {
    stay(ctx);
    rack::look(ctx);
}

/// After a start or a new Live, and when all follows the Push 3 again.
pub fn news(ctx: &mut Ctx, n: &News) -> bool {
    stay(ctx);
    let ours = matches!(n, News::Answer(a) if rack::answer(ctx, a));
    rack::look(ctx);
    ours
}

pub fn tick(ctx: &mut Ctx) {
    rack::look(ctx);
}

/// A pad that plays was hit. It sounds already, or Repeat takes it from here.
pub fn hit(ctx: &mut Ctx, t: &Table, col: u8, row: u8, velocity: u8) {
    let pad = usize::from(7 - row) * EIGHT + usize::from(col);
    let mut notes = [None; 1 + MORE];
    t.all(pad).for_each(|(n, note)| notes[n] = Some(note));
    let (Some(track), true) = (ctx.plays(), velocity > 0 && notes != [None; 1 + MORE]) else {
        return;
    };
    if ctx.held.sounds().is_empty() {
        ctx.playing.since = ctx.now;
    }
    ctx.held.sound(Sound { col, row, track, notes, velocity, fixed: t.fixed[pad] });
}

/// What sounds now, or repeats.
pub fn sounding(ctx: &Ctx) -> Vec<u8> {
    let track = ctx.plays();
    ctx.held.sounds().iter().filter(|s| Some(s.track) == track).flat_map(|s| s.notes).flatten().collect()
}

/// The notes that are held, for Repeat.
pub fn score(ctx: &Ctx) -> Score {
    let track = ctx.plays();
    if !ctx.playing.repeat.is_on() || track.is_none() || ctx.held.sounds().is_empty() {
        return Score::default();
    }
    let (_, grid, swings) = GRIDS[ctx.playing.grid];
    // as far as a triplet at most
    let swing = if swings { ctx.shown(crate::ctx::What::Swing, ctx.set.transport.swing) / 3. } else { 0. };
    let (curve, length) = (curve(ctx).table(), grid * (1. - swing) * LENGTH);
    let mut cues: Vec<Cue> = vec![];
    for s in ctx.held.sounds().iter().filter(|s| Some(s.track) == track) {
        let pad = usize::from(7 - s.row) * EIGHT + usize::from(s.col);
        let velocity = match s.fixed {
            _ if ctx.playing.accent.is_on() => 127,
            0 => curve[usize::from(s.velocity & 127)],
            v => v,
        };
        for (n, note) in s.notes.into_iter().enumerate().filter_map(|(n, note)| Some((n, note?))) {
            cues.retain(|c| c.note != note); // it is on two pads: the last one counts
            cues.push(Cue { beat: 0., note, velocity, length, slot: Some(ways::slot(pad, n)) });
        }
    }
    if swing == 0. {
        return Score { cues, every: Some(grid) };
    }
    let second = cues.clone().into_iter().map(|c| Cue { beat: grid * (1. + swing), ..c });
    cues.extend(second);
    Score { cues, every: Some(2. * grid) }
}

/// What a layout does not take itself.
pub fn input(ctx: &mut Ctx, i: Input) -> bool {
    let repeats = ctx.playing.repeat.is_on();
    match i {
        Input::Press(Button::Accent) => ctx.playing.accent.press(),
        Input::Release(Button::Accent) => ctx.playing.accent.release(),
        Input::Short(Button::Accent) => ctx.playing.accent.short(),
        Input::Press(Button::Repeat) => ctx.playing.repeat.press(),
        Input::Release(Button::Repeat) => ctx.playing.repeat.release(),
        Input::Short(Button::Repeat) => ctx.playing.repeat.short(),
        Input::Press(Button::Scene(n)) if repeats => {
            ctx.held.with(Button::Repeat);
            ctx.playing.grid = usize::from(n) % GRIDS.len();
            let name = GRIDS[ctx.playing.grid].0;
            keep_text(ctx, "repeat", if ctx.playing.grid == SIXTEENTH { "" } else { name });
            ctx.say(&format!("REPEAT {name}"));
        }
        Input::Press(Button::Layout) => match layouts(ctx) {
            Some(l) => l.next(ctx),
            None => return false,
        },
        Input::Press(Button::Arrow(dir)) => arrow(ctx, dir),
        // a light finger is not gone
        Input::Pressure { col, row, value } if value > 0 => ctx.held.press_on(Some((col, row)), value),
        Input::PressureAll(value) if value > 0 => ctx.held.press_on(None, value),
        // the thread that hears them plays all these
        Input::Pressure { .. } | Input::PressureAll(_) | Input::Strip(_) | Input::StripTouch(_) | Input::Pedal(0, _) => {}
        _ => return false,
    }
    true
}

/// The place of the own track among those that have clips.
fn own_place(ctx: &Ctx) -> Option<usize> {
    let own = ctx.track_id()?;
    ctx.set.tracks.tracks.iter().position(|t| t.id == own)
}

fn arrow(ctx: &mut Ctx, dir: Dir) {
    let (track, slot) = (own_place(ctx), ctx.own_scene());
    match dir {
        Dir::Up => ctx.go_to_scene(slot.map_or(ctx.place().1, |s| s.saturating_sub(1))),
        Dir::Down => ctx.go_to_scene(slot.map_or(ctx.place().1, |s| s + 1)),
        Dir::Left | Dir::Right => {
            let all = &ctx.set.tracks.tracks;
            let to = match track {
                Some(t) if dir == Dir::Left => t.checked_sub(1),
                Some(t) => Some(t + 1),
                None => all.len().checked_sub(1), // from a return track or the master
            };
            if let Some((to, id, name)) = to.and_then(|to| all.get(to).map(|t| (to, t.id, t.name.clone()))) {
                ctx.pick_track(id);
                ctx.show(Some(to), None);
                ctx.say(&name);
            }
        }
    }
}

pub fn lamps(ctx: &Ctx, l: &mut Lamps) {
    l.on(Button::Accent, ctx.playing.accent.is_on(), WHITE);
    l.on(Button::Repeat, ctx.playing.repeat.is_on(), WHITE);
    l.can(Button::Layout, layouts(ctx).is_some());
    if ctx.playing.repeat.is_on() {
        (0..8).for_each(|n| l.on(Button::Scene(n), usize::from(n) == ctx.playing.grid, WHITE));
    }
    let (track, tracks) = (own_place(ctx), ctx.set.tracks.tracks.len());
    let (slot, scenes) = (ctx.own_scene(), ctx.set.window.total_scenes);
    let next = |at: Option<usize>, all: usize| at.map_or(all > 0, |n| n + 1 < all);
    let track_before = track.map_or(tracks > 0, |t| t > 0);
    let clips = track.is_some() && scenes > 0;
    l.arrows([track_before, track.is_some() && next(track, tracks), clips && slot != Some(0), clips && next(slot, scenes)]);
}

/// The colour of the own track, dim.
pub fn track_color(ctx: &Ctx) -> u8 {
    lights::dim(ctx.track().map_or(WHITE, |t| lights::clip(t.color)))
}
