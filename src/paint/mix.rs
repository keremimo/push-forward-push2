use super::{BLACK, COLUMN, DIM, GAP, INK, Pen, SKY, STATUS, W, YELLOW, center, knob, name, of_track, tabs};
use crate::pages::mix::MixView;

pub fn draw(p: &mut Pen, m: &MixView) {
    tabs(p, m.modes.iter().map(String::as_str), m.mode);
    if let Some(on) = m.returns {
        if on {
            p.0.fill(W - COLUMN + GAP, 0, COLUMN - 2 * GAP, 19, INK);
        }
        p.middle(center(7), 14, 1, "Returns", if on { BLACK } else { INK });
    }
    let page = match m.more {
        (true, true) => "< PAGE >",
        (true, false) => "< PAGE",
        (false, true) => "PAGE >",
        (false, false) => "",
    };
    p.left(4 * COLUMN + 50, STATUS, page, 8, DIM);
    if let Some(track) = &m.alone {
        p.left(3 * COLUMN + 6, STATUS, track, 22, INK);
        for (i, k) in m.knobs.iter().enumerate().take(8) {
            if let Some(k) = k {
                p.middle(center(i), 52, 1, &k.name, INK);
                knob(p, i, k, SKY);
            }
        }
    }
    for (i, t) in m.tracks.iter().enumerate().take(8) {
        name(p, i, t);
        if m.alone.is_some() {
            continue;
        }
        let state = [("MUTE", t.mute, YELLOW), ("SOLO", t.solo, SKY)];
        for (x, (word, on, color)) in [-24, 24].into_iter().zip(state) {
            if on {
                p.middle(center(i) + x, 52, 1, word, color);
            }
        }
        if let Some(Some(k)) = m.knobs.get(i) {
            knob(p, i, k, of_track(t.color));
        }
    }
}
