use super::notes::{self, Area};
use super::{BIG, BLACK, COLUMN, DIM, GAP, INK, Pen, SKY, STATUS, W, WHITE, center, knob, name, of_track};
use crate::pages::clip::{ClipView, Tab};
use crate::view::Knob;
use push_draw::text;

const PICTURE: Area = Area { x: 4, y: 40, w: 952, h: 58 };

pub fn draw(p: &mut Pen, v: &ClipView) {
    for (i, tab) in v.tabs.iter().enumerate().take(8) {
        let (word, box_color) = match tab {
            Some(Tab::Part(word, on)) => (word, on.then_some(INK)),
            Some(Tab::Switch(word, on)) => (word, on.then_some(SKY)),
            None => continue,
        };
        if let Some(c) = box_color {
            p.0.fill(i as i32 * COLUMN + GAP, 0, COLUMN - 2 * GAP, 19, c);
        }
        p.middle(center(i), 14, 1, word, if box_color.is_some() { BLACK } else { INK });
    }
    for (i, t) in v.tracks.iter().enumerate().take(8) {
        name(p, i, t);
    }
    if let Some((what, hint)) = v.none {
        text::draw_scaled(p.0, (W - text::width_scaled(what, BIG)) / 2, 84, BIG, what, DIM);
        text::draw(p.0, (W - text::width(hint)) / 2, 110, hint, DIM);
        return;
    }
    p.0.fill(3 * COLUMN + 6, STATUS - 9, 9, 9, of_track(v.color));
    p.left(3 * COLUMN + 20, STATUS, &v.name, 17, INK);
    p.left(4 * COLUMN + 24, STATUS, v.state, 9, SKY);
    if let Some(r) = &v.roll {
        notes::draw(p, PICTURE, r);
        if let Some((from, to)) = v.part {
            let x = |beat: f64| PICTURE.x + (((beat - r.from) / (r.to - r.from)).clamp(0., 1.) * f64::from(PICTURE.w)) as i32;
            p.0.fill(x(from), PICTURE.y + PICTURE.h, x(to) - x(from), 2, WHITE);
        }
        flag(p, (v.marks.0 - r.from) / (r.to - r.from), 1);
        flag(p, (v.marks.1 - r.from) / (r.to - r.from), -1);
    }
    for (i, k) in v.knobs.iter().enumerate().take(8) {
        let Some(k) = k else { continue };
        if v.roll.is_some() {
            value(p, i, k);
        } else {
            p.middle(center(i), 52, 1, &k.name, INK);
            knob(p, i, k, SKY);
        }
    }
}

/// Where it starts or ends: `to` says to which side it points.
fn flag(p: &mut Pen, at: f64, to: i32) {
    if !(0. ..=1.).contains(&at) {
        return;
    }
    let x = PICTURE.x + (at * f64::from(PICTURE.w - 1)).round() as i32;
    p.0.fill(x, PICTURE.y, 1, PICTURE.h, WHITE);
    for n in 0..6 {
        p.0.fill(if to > 0 { x } else { x - 5 + n }, PICTURE.y + n, 6 - n, 1, WHITE);
    }
}

/// A knob without its ring: the picture is there.
pub fn value(p: &mut Pen, column: usize, k: &Knob) {
    p.middle(center(column), 111, 1, &k.name, DIM);
    let (base, scale) = if k.text.len() <= 8 { (131, BIG) } else { (127, 1) };
    p.middle(center(column), base, scale, &k.text, if k.on { WHITE } else { DIM });
}
