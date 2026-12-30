//! Notes as a picture: time to the right, pitch up. For the clip, for steps, for all that has notes.

use super::{DIM, GROUND, Pen, RULE, SKY, WHITE, blend, of_track};
use crate::model::Note;
use push_draw::Rgba;

/// Where it is drawn.
#[derive(Clone, Copy, Debug)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// Times are in beats.
#[derive(Clone, Debug, PartialEq)]
pub struct Roll {
    /// The part to show.
    pub from: f64,
    pub to: f64,
    pub notes: Vec<Note>,
    /// Live's numbers of the notes that stand out.
    pub picked: Vec<u64>,
    /// Of the clip.
    pub color: u32,
    pub looped: Option<(f64, f64)>,
    /// Where it plays.
    pub at: Option<f64>,
    /// Beats of a bar.
    pub bar: f64,
}

impl Default for Roll {
    fn default() -> Self {
        let (notes, picked) = (vec![], vec![]);
        Self { from: 0., to: 4., notes, picked, color: 0xFF_FFFF, looped: None, at: None, bar: 4. }
    }
}

/// So many pitches at least, so that few notes are no thick beams.
const PITCHES: i32 = 12;
/// Not more lines than this, or they are a grey field.
const LINES: f64 = 64.;

pub fn draw(p: &mut Pen, a: Area, r: &Roll) {
    let span = r.to - r.from;
    if !(span.is_finite() && span > 0.) || a.w <= 0 || a.h <= 0 {
        return;
    }
    let x = |beat: f64| a.x + (((beat - r.from) / span).clamp(0., 1.) * f64::from(a.w)).round() as i32;
    let inside = |beat: f64| beat >= r.from && beat < r.to;
    let line = |p: &mut Pen, beat: f64, c: Rgba| p.0.fill(x(beat).min(a.x + a.w - 1), a.y, 1, a.h, c);
    if let Some((from, to)) = r.looped {
        p.0.fill(x(from), a.y, x(to) - x(from), a.h, blend(GROUND, RULE, 0.5));
        p.0.fill(x(from), a.y, x(to) - x(from), 2, DIM);
    }
    // beats, and bars brighter. Of a long part only the bars
    for (step, color) in [(1., blend(GROUND, RULE, 0.8)), (r.bar, blend(RULE, DIM, 0.4))] {
        if step > 0. && span / step <= LINES {
            let mut n = (r.from / step).ceil();
            while n * step < r.to {
                line(p, n * step, color);
                n += 1.;
            }
        }
    }
    let shown = || r.notes.iter().filter(|n| n.start < r.to && n.start + n.length > r.from);
    let pitches = shown().map(|n| i32::from(n.pitch));
    if let (Some(low), Some(high)) = (pitches.clone().min(), pitches.max()) {
        let more = (PITCHES - (high - low + 1)).max(0);
        let (low, count) = (low - more / 2, high - low + 1 + more);
        // the row of a pitch, from its upper edge to that of the next one
        let edge = |pitch: i32| a.y + 3 + (low + count - pitch) * (a.h - 5) / count;
        for n in shown() {
            let (left, top) = (x(n.start), edge(i32::from(n.pitch) + 1));
            let high = (edge(n.pitch.into()) - top - i32::from(a.h > 3 * count)).max(1);
            let wide = (x(n.start + n.length) - left - 1).max(2).min(a.x + a.w - left);
            let color = match n {
                _ if r.picked.contains(&n.id) => WHITE,
                n if n.mute => RULE,
                n => blend(GROUND, of_track(r.color), 0.4 + 0.6 * (n.velocity / 127.).clamp(0., 1.)),
            };
            p.0.fill(left, top, wide, high, color);
        }
    }
    if let Some(at) = r.at.filter(|b| inside(*b)) {
        line(p, at, SKY);
    }
}
