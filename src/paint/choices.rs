use super::{BIG, BLACK, COLUMN, DIM, GAP, INK, Pen, RULE, SKY, center};
use crate::pages::choices::{Choice, ChoicesView};
use push_draw::text;

/// Lines of options, and how high one is. The picked one stays in the middle of a long list.
const LINES: usize = 7;
const LINE: i32 = 16;
const TOP: i32 = 40;

pub fn draw(p: &mut Pen, v: &ChoicesView) {
    for (i, c) in v.lists.iter().enumerate().take(8) {
        p.middle(center(i), 14, 1, &c.name, INK);
        p.0.fill(i as i32 * COLUMN + GAP, 18, COLUMN - 2 * GAP, 1, RULE);
        list(p, i, c);
    }
}

fn list(p: &mut Pen, column: usize, c: &Choice) {
    let left = column as i32 * COLUMN;
    let first = c.picked.saturating_sub(LINES / 2).min(c.options.len().saturating_sub(LINES));
    for (line, (n, option)) in (0..).zip(c.options.iter().enumerate().skip(first).take(LINES)) {
        let top = TOP + line * LINE;
        let on = n == c.picked;
        if on {
            p.0.fill(left + GAP, top, COLUMN - 2 * GAP, LINE, SKY);
        }
        p.middle(center(column), top + 12, 1, option, if on { BLACK } else { INK });
    }
    // it goes on above and below
    let dots = |p: &mut Pen, base| text::draw(p.0, left + COLUMN - 7 * BIG - GAP, base, "..", DIM);
    if first > 0 {
        dots(p, TOP + 6);
    }
    if first + LINES < c.options.len() {
        dots(p, TOP + LINES as i32 * LINE);
    }
}
