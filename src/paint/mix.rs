use super::{Pen, SKY, YELLOW, center, knob, name, of_track, tabs};
use crate::pages::mix::MixView;

pub fn draw(p: &mut Pen, m: &MixView) {
    tabs(p, m.modes.iter().map(String::as_str), Some(m.mode));
    for (i, column) in m.columns.iter().enumerate().take(8) {
        let t = &column.track;
        let state = [("MUTE", t.mute, YELLOW), ("SOLO", t.solo, SKY)];
        for (x, (word, on, color)) in [-24, 24].into_iter().zip(state) {
            if on {
                p.middle(center(i) + x, 52, 1, word, color);
            }
        }
        if let Some(k) = &column.knob {
            knob(p, i, k, of_track(t.color));
        }
        name(p, i, t);
    }
}
