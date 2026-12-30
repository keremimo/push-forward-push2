//! The picture, 960 x 160. From the top: what the upper buttons do, a line about the Set, the knobs, the tracks.

use crate::ui::{Body, DeviceView, Knob, MixView, Name, View};
use push_draw::{Canvas, Rgba, text};
use std::f64::consts::PI;

const W: i32 = 960;
const H: i32 = 160;
/// One for each knob.
const COLUMN: i32 = 120;
/// Free on both sides of a column.
const GAP: i32 = 2;
const LETTER: i32 = 7;
/// Big letters are for the values.
const BIG: i32 = 2;
/// The line that its letters stand on.
const STATUS: i32 = 33;
const NONE: &str = "NO DEVICE";

const GROUND: Rgba = rgb(8, 10, 12);
const RULE: Rgba = rgb(0x2a, 0x30, 0x36);
const DIM: Rgba = rgb(0x84, 0x90, 0x9b);
const INK: Rgba = rgb(0xcc, 0xcc, 0xcc);
const WHITE: Rgba = rgb(255, 255, 255);
const BLACK: Rgba = rgb(0, 0, 0);
const AMBER: Rgba = rgb(0xff, 0xb4, 0x54);
const YELLOW: Rgba = rgb(0xfa, 0xdc, 0x3b);
const SKY: Rgba = rgb(0x7a, 0xce, 0xfc);

const fn rgb(r: u8, g: u8, b: u8) -> Rgba {
    Rgba { r, g, b, a: 255 }
}

fn mix(a: Rgba, b: Rgba, t: f64) -> Rgba {
    let part = |a: u8, b: u8| (f64::from(a) + (f64::from(b) - f64::from(a)) * t).round() as u8;
    rgb(part(a.r, b.r), part(a.g, b.g), part(a.b, b.b))
}

fn light(c: Rgba) -> f64 {
    0.3 * f64::from(c.r) + 0.59 * f64::from(c.g) + 0.11 * f64::from(c.b)
}

/// A track's colour, but one that can be seen on the ground.
fn of_track(color: u32) -> Rgba {
    let [_, r, g, b] = color.to_be_bytes();
    let c = rgb(r, g, b);
    if light(c) < 70. { mix(c, WHITE, 0.4) } else { c }
}

struct Pen<'a>(&'a mut Canvas);

impl Pen<'_> {
    /// Its middle at `x`, whole letters only, not wider than a column.
    fn middle(&mut self, x: i32, base: i32, scale: i32, s: &str, c: Rgba) {
        let s = text::truncate(s, ((COLUMN - 2 * GAP - 2) / (LETTER * scale)) as usize);
        text::draw_scaled(self.0, x - text::width_scaled(&s, scale) / 2, base, scale, &s, c);
    }

    fn left(&mut self, x: i32, base: i32, s: &str, letters: usize, c: Rgba) {
        text::draw(self.0, x, base, &text::truncate(s, letters), c);
    }

    /// A ring from 7 to 5 o'clock. From `a` to `b`, 0 to 1 each, it has the colour.
    fn ring(&mut self, (cx, cy): (i32, i32), a: f64, b: f64, c: Rgba) {
        const R: i32 = 24;
        const HALF: f64 = 2.5;
        const END: f64 = PI * 5. / 6.;
        for y in -R - 3..=R + 3 {
            for x in -R - 3..=R + 3 {
                let far = f64::from(x).hypot(y.into());
                let cover = (HALF + 0.5 - (far - f64::from(R)).abs()).clamp(0., 1.);
                let angle = f64::from(x).atan2(f64::from(-y)); // 0 is up, to the right is more
                if cover == 0. || angle.abs() > END {
                    continue;
                }
                let at = (angle + END) / (2. * END);
                let color = if a <= at && at <= b && a < b { c } else { RULE };
                let under = self.0.get(cx + x, cy + y);
                self.0.set(cx + x, cy + y, mix(under, color, cover));
            }
        }
    }
}

/// Middle of a column.
fn center(column: usize) -> i32 {
    column as i32 * COLUMN + COLUMN / 2
}

pub fn paint(c: &mut Canvas, v: &View) {
    let mut p = Pen(c);
    p.0.fill(0, 0, W, H, GROUND);
    match &v.body {
        Body::Say(s) => {
            say(&mut p, s);
            if let Some(note) = v.note {
                text::draw(p.0, (W - text::width(note)) / 2, STATUS, note, AMBER);
            }
            return;
        }
        Body::Mix(m) => mixer(&mut p, m),
        Body::Device(d) => device(&mut p, d),
    }
    about(&mut p, v);
}

fn say(p: &mut Pen, s: &str) {
    text::draw_scaled(p.0, (W - text::width_scaled(s, BIG)) / 2, 84, BIG, s, WHITE);
    let hint = match s {
        "LIVE IS NOT THERE" => "IF IT RUNS: IS PUSHHACK A CONTROL SURFACE IN ITS SETTINGS?",
        _ => return,
    };
    text::draw(p.0, (W - text::width(hint)) / 2, 112, hint, DIM);
}

/// The line about the Set.
fn about(p: &mut Pen, v: &View) {
    if v.tempo > 0. {
        p.left(6, STATUS, &format!("{:.2} BPM", v.tempo.min(999.)), 15, DIM);
    }
    if let Some(m) = &v.master {
        p.left(COLUMN + 6, STATUS, &format!("MASTER {}", m.text), 16, DIM);
    }
    p.left(2 * COLUMN + 6, STATUS, &format!("SCENES {}-{}", v.scene + 1, v.scene + 8), 15, DIM);
    if let Some(note) = v.note {
        p.left(570, STATUS, note, 38, AMBER); // up to MORE IN LIVE
    }
    if v.more {
        p.left(7 * COLUMN + 6, STATUS, "MORE IN LIVE", 15, AMBER);
    }
}

fn mixer(p: &mut Pen, m: &MixView) {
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

fn device(p: &mut Pen, d: &DeviceView) {
    tabs(p, d.devices.iter().map(String::as_str), d.picked);
    let (word, color) = if d.locked { ("LOCKED", AMBER) } else { ("FOLLOWS PUSH 3", SKY) };
    p.left(3 * COLUMN + 6, STATUS, word, 15, color);
    if d.banks > 0 {
        p.left(4 * COLUMN + 6, STATUS, &format!("BANK {}/{}", d.bank + 1, d.banks), 15, DIM);
    }
    if d.none {
        text::draw_scaled(p.0, (W - text::width_scaled(NONE, BIG)) / 2, 92, BIG, NONE, DIM);
    }
    for (i, k) in d.knobs.iter().enumerate().take(8) {
        p.middle(center(i), 52, 1, &k.name, INK);
        knob(p, i, k, SKY);
    }
    for (i, t) in d.tracks.iter().enumerate().take(8) {
        name(p, i, t);
    }
}

/// What the upper buttons do.
fn tabs<'a>(p: &mut Pen, names: impl Iterator<Item = &'a str>, picked: Option<usize>) {
    for (i, name) in names.enumerate().take(8) {
        let on = picked == Some(i);
        if on {
            p.0.fill(i as i32 * COLUMN + GAP, 0, COLUMN - 2 * GAP, 19, INK);
        }
        p.middle(center(i), 14, 1, name, if on { BLACK } else { INK });
    }
}

fn knob(p: &mut Pen, column: usize, k: &Knob, color: Rgba) {
    let at = if k.at.is_finite() { k.at.clamp(0., 1.) } else { 0. };
    let (a, b) = if k.middle { (at.min(0.5), at.max(0.5)) } else { (0., at) };
    p.ring((center(column), 84), a, b, if k.on { color } else { DIM });
    // short words can be big
    let (base, scale) = if k.text.len() <= 8 { (131, BIG) } else { (126, 1) };
    p.middle(center(column), base, scale, &k.text, if k.on { WHITE } else { DIM });
}

/// A track, above its button.
fn name(p: &mut Pen, column: usize, t: &Name) {
    let (x, color) = (column as i32 * COLUMN + GAP, of_track(t.color));
    let color = if t.mute { mix(color, GROUND, 0.6) } else { color };
    p.0.fill(x, 138, COLUMN - 2 * GAP, if t.picked { H - 138 } else { 3 }, color);
    let ink = match t {
        _ if t.picked && light(color) > 90. => BLACK,
        _ if t.mute => DIM,
        _ if t.picked => WHITE,
        _ => INK,
    };
    p.middle(center(column), 155, 1, &t.text, ink);
}

#[cfg(test)]
#[path = "paint_tests.rs"]
mod tests;
