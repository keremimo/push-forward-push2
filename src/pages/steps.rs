//! STEPS: in place of the page while a step is held. The notes of the part on the pads, and the values of the held ones.

use crate::ctx::{Ctx, beats_text};
use crate::model::{Note, note_name};
use crate::pads::steps::{self, held, held_notes};
use crate::paint::notes::Roll;
use crate::view::{Body, Knob};

#[derive(Clone, Debug, PartialEq)]
pub struct StepsView {
    /// The sound.
    pub title: String,
    /// The first held step, as Live counts.
    pub place: String,
    /// By column, from the left.
    pub knobs: Vec<Knob>,
    /// The part on the pads.
    pub roll: Roll,
    /// All of the clip.
    pub whole: (f64, f64),
}

/// One value, or from the lowest to the highest.
fn text(values: &[f64], unit: &str, digits: usize) -> String {
    let low = values.iter().copied().fold(f64::MAX, f64::min);
    let high = values.iter().copied().fold(f64::MIN, f64::max);
    let of = |v: f64| format!("{:.digits$}", if v.abs() < 0.0005 { 0. } else { v });
    match (of(low), of(high)) {
        _ if values.is_empty() => "-".into(),
        (a, b) if a == b => format!("{a}{unit}"),
        (a, b) => format!("{a} - {b}{unit}"),
    }
}

/// None: no step is held long enough.
pub fn body(ctx: &Ctx) -> Option<Body> {
    let (part, c) = (steps::shown_part(ctx).filter(|_| steps::shown(ctx))?, ctx.known_clip()?);
    let (cell, notes) = (&held(ctx).min_by_key(|d| d.cell.n)?.cell, held_notes(ctx));
    let all = |value: fn(&Note, f64, f64) -> f64| -> Vec<f64> {
        notes.iter().map(|(n, cell)| value(n, cell.start(), cell.beats)).collect()
    };
    let knob = |name: &str, values: Vec<f64>, max: f64, unit: &str, digits: usize| Knob {
        name: name.into(),
        text: text(&values, unit, digits),
        at: values.first().map_or(0., |v| (v / max).clamp(0., 1.)),
        middle: false,
        on: !values.is_empty(),
    };
    let sound = |n: u8| ctx.drum_name(n).unwrap_or_else(|| note_name(n));
    let looped = (c.looping && !c.endless).then_some((c.loop_start, c.loop_end));
    Some(Body::Steps(StepsView {
        title: cell.pitches.iter().map(|n| sound(*n)).collect::<Vec<_>>().join(" "),
        place: beats_text(c, cell.start(), 1),
        knobs: vec![
            knob("Velocity", all(|n, _, _| n.velocity), 127., "", 0),
            knob("Length", all(|n, _, step| n.length / step), 16., "", 2),
            knob("Nudge", all(|n, start, step| (n.start - start) / step * 100.), 100., " %", 0),
            knob("Chance", all(|n, _, _| n.chance * 100.), 100., " %", 0),
        ],
        roll: Roll {
            from: part.0,
            to: part.1,
            notes: ctx.notes().to_vec(),
            picked: notes.iter().map(|n| n.0.id).collect(),
            color: c.color,
            looped,
            at: ctx.set.play.pos,
            bar: c.bar(),
        },
        whole: ctx.whole_clip(c),
    }))
}
