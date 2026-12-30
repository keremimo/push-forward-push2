use super::notes::{self, Area};
use super::{COLUMN, DIM, INK, Pen, RULE, SKY, WHITE, center, clip::value, of_track};
use crate::pages::steps::StepsView;

const PICTURE: Area = Area { x: 4, y: 40, w: 952, h: 58 };
/// The whole clip as a line, right of the knobs.
const LINE: Area = Area { x: 4 * COLUMN + 6, y: 126, w: 4 * COLUMN - 12, h: 4 };

pub fn draw(p: &mut Pen, v: &StepsView) {
    p.0.fill(6, 5, 9, 9, of_track(v.roll.color));
    p.left(20, 14, &v.title, 46, INK);
    p.left(3 * COLUMN + 6, 14, &format!("STEP {}", v.place), 16, SKY);
    p.left(4 * COLUMN + 6, 14, "HOLD IT AND PRESS A LATER ONE IN ITS ROW: LONGER", 66, DIM);
    notes::draw(p, PICTURE, &v.roll);
    for (i, k) in v.knobs.iter().enumerate().take(4) {
        value(p, i, k);
    }
    let long = v.whole.1 - v.whole.0;
    if long.is_finite() && long > 0. {
        let x = |beat: f64| LINE.x + (((beat - v.whole.0) / long).clamp(0., 1.) * f64::from(LINE.w)) as i32;
        p.0.fill(LINE.x, LINE.y, LINE.w, LINE.h, RULE);
        p.0.fill(x(v.roll.from), LINE.y, (x(v.roll.to) - x(v.roll.from)).max(2), LINE.h, WHITE);
    }
    p.middle(center(4), 111, 1, "Part of clip", DIM);
}
