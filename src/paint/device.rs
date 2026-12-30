use super::{BIG, BLACK, COLUMN, DIM, GAP, INK, LETTER, LINE, Pen, SKY, STATUS, W, YELLOW, center, knob, name, of_track};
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
    if !d.locked {
        p.left(3 * COLUMN + 6, STATUS, "FOLLOWS PUSH 3", 15, SKY);
    }
    if d.banks > 0 {
        let left = if d.locked { 3 * COLUMN + 6 } else { 3 * COLUMN + 6 + 15 * LETTER };
        let right = LINE - 2 * LETTER;
        let line = bank(d, ((right - left) / LETTER) as usize);
        // a long one starts further to the left
        text::draw(p.0, (right - text::width(&line)).min(4 * COLUMN + 6), STATUS, &line, INK);
    }
    if let Some(none) = d.none {
        text::draw_scaled(p.0, (W - text::width_scaled(none, BIG)) / 2, 92, BIG, none, INK);
    }
    for (i, k) in d.knobs.iter().enumerate().take(8) {
        let Some(k) = k else { continue };
        p.middle(center(i), 52, 1, &k.name, INK);
        knob(p, i, k, SKY);
        dot(p, center(i) + 34, 60, d.autos.get(i).copied().unwrap_or(0));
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
        _ => INK,
    };
    let word = [(t.mute, "MUTE "), (t.solo, "SOLO "), (!t.on, "OFF ")].into_iter().find(|w| w.0).map_or("", |w| w.1);
    p.middle(center(column), 14, 1, &format!("{word}{}", t.name), ink);
    if let Some(color) = t.color {
        p.0.fill(x, 19, COLUMN - 2 * GAP, 2, of_track(color));
    }
}

/// Which bank it is. The number is always there: a long name is cut.
fn bank(d: &DeviceView, letters: usize) -> String {
    let name = d.bank_name.as_deref().filter(|n| !n.is_empty()).unwrap_or(if d.macros { "MACROS" } else { "BANK" });
    let number = format!(" {}/{}", d.bank + 1, d.banks);
    format!("{}{number}", text::truncate(name, letters.saturating_sub(number.len())))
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

/// What the marks mean, but only of those that are there.
pub fn legend(p: &mut Pen, autos: &[u8]) {
    let mut x = LINE;
    for (mark, there, word) in
        [(1, autos.contains(&1), "AUTOMATION"), (2, autos.iter().any(|a| *a > 1), "OFF BY HAND: SHIFT + AUTOMATE")]
    {
        if there {
            dot(p, x, STATUS - 8, mark);
            text::draw(p.0, x + 12, STATUS, word, INK);
            x += 12 + text::width(word) + 2 * LETTER;
        }
    }
}

/// Automation: it plays, or a hand has overridden it.
fn dot(p: &mut Pen, x: i32, y: i32, auto: u8) {
    match auto {
        0 => {}
        1 => p.0.fill(x, y, 7, 7, YELLOW),
        _ => {
            p.0.fill(x, y, 7, 7, INK);
            p.0.fill(x + 2, y + 2, 3, 3, super::GROUND);
        }
    }
}
