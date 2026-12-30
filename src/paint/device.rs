use super::{AMBER, BIG, BLACK, COLUMN, DIM, GAP, INK, LETTER, Pen, SKY, STATUS, W, YELLOW, center, knob, name, of_track};
use crate::pages::device::{DeviceView, Tab};
use push_draw::text;

pub fn draw(p: &mut Pen, d: &DeviceView) {
    for (i, t) in d.row.iter().enumerate().take(8) {
        tab(p, i, t, d.picked == Some(i));
    }
    for (more, x, c) in [(d.before, 0, "<"), (d.after, W - LETTER, ">")] {
        if more {
            text::draw(p.0, x, STATUS, c, INK);
        }
    }
    text::draw(p.0, 10, STATUS, &way(&d.path, 49), INK);
    let (word, color) = if d.locked { ("LOCKED", AMBER) } else { ("FOLLOWS PUSH 3", SKY) };
    p.left(3 * COLUMN + 6, STATUS, word, 15, color);
    if d.banks > 0 {
        p.left(
            4 * COLUMN + 6,
            STATUS,
            &format!("{} {}/{}", if d.macros { "MACROS" } else { "BANK" }, d.bank + 1, d.banks),
            15,
            DIM,
        );
    }
    if let Some(none) = d.none {
        text::draw_scaled(p.0, (W - text::width_scaled(none, BIG)) / 2, 92, BIG, none, DIM);
    }
    for (i, k) in d.knobs.iter().enumerate().take(8) {
        p.middle(center(i), 52, 1, &k.name, INK);
        knob(p, i, k, SKY);
        dot(p, i, d.autos.get(i).copied().unwrap_or(0));
    }
    for (i, t) in d.tracks.iter().enumerate().take(8) {
        name(p, i, t);
    }
}

fn tab(p: &mut Pen, column: usize, t: &Tab, picked: bool) {
    let x = column as i32 * COLUMN + GAP;
    if picked {
        p.0.fill(x, 0, COLUMN - 2 * GAP, 19, if t.on { INK } else { DIM });
    }
    let ink = match t {
        _ if picked => BLACK,
        _ if t.solo => SKY,
        _ if t.mute || !t.on => DIM,
        _ => INK,
    };
    let word = [(t.mute, "MUTE "), (t.solo, "SOLO "), (!t.on, "OFF ")].into_iter().find(|w| w.0).map_or("", |w| w.1);
    p.middle(center(column), 14, 1, &format!("{word}{}", t.name), ink);
    if let Some(color) = t.color {
        p.0.fill(x, 19, COLUMN - 2 * GAP, 2, of_track(color));
    }
}

/// The end of the way counts most: what does not fit is cut from the front.
fn way(path: &[String], letters: usize) -> String {
    let mut from = 0;
    loop {
        let cut = if from > 0 { ".. > " } else { "" };
        let way = format!("{cut}{}", path[from..].join(" > "));
        if way.len() <= letters || from + 1 >= path.len() {
            return text::truncate(&way, letters).to_string();
        }
        from += 1;
    }
}

/// Automation: it plays, or a hand has overridden it.
fn dot(p: &mut Pen, column: usize, auto: u8) {
    let (x, y) = (center(column) + 34, 60);
    match auto {
        0 => {}
        1 => p.0.fill(x, y, 7, 7, YELLOW),
        _ => {
            p.0.fill(x, y, 7, 7, DIM);
            p.0.fill(x + 2, y + 2, 3, 3, super::GROUND);
        }
    }
}
