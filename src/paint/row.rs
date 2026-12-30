use super::{BIG, BLACK, COLUMN, DIM, GAP, H, INK, Pen, RULE, SKY, W, WHITE, center};
use crate::pages::row::RowView;
use push_draw::text;

pub fn draw(p: &mut Pen, v: &RowView) {
    for (s, base, scale, color) in [(&v.title, 78, BIG, WHITE), (&v.line, 108, 1, DIM)] {
        let s = text::truncate(s, ((W - 12) / (7 * scale)) as usize);
        text::draw_scaled(p.0, (W - text::width_scaled(&s, scale)) / 2, base, scale, &s, color);
    }
    for (i, option) in v.options.iter().enumerate().take(8) {
        let on = v.picked == Some(i);
        let x = i as i32 * COLUMN + GAP;
        p.0.fill(x, 138, COLUMN - 2 * GAP, if on { H - 138 } else { 1 }, if on { SKY } else { RULE });
        p.middle(center(i), 154, 1, option, if on { BLACK } else { INK });
    }
}
