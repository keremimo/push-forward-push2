use super::{AMBER, BIG, COLUMN, DIM, INK, Pen, SKY, STATUS, W, center, knob, name, tabs};
use crate::pages::device::DeviceView;
use push_draw::text;

pub fn draw(p: &mut Pen, d: &DeviceView) {
    tabs(p, d.devices.iter().map(String::as_str), d.picked);
    let (word, color) = if d.locked { ("LOCKED", AMBER) } else { ("FOLLOWS PUSH 3", SKY) };
    p.left(3 * COLUMN + 6, STATUS, word, 15, color);
    if d.banks > 0 {
        p.left(4 * COLUMN + 6, STATUS, &format!("BANK {}/{}", d.bank + 1, d.banks), 15, DIM);
    }
    if let Some(none) = d.none {
        text::draw_scaled(p.0, (W - text::width_scaled(none, BIG)) / 2, 92, BIG, none, DIM);
    }
    for (i, k) in d.knobs.iter().enumerate().take(8) {
        p.middle(center(i), 52, 1, &k.name, INK);
        knob(p, i, k, SKY);
    }
    for (i, t) in d.tracks.iter().enumerate().take(8) {
        name(p, i, t);
    }
}
