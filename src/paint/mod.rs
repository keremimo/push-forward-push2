//! The picture, 960 x 160. From the top: what the upper buttons do, a line about the Set, the knobs, the tracks. One file
//! for each body, and here what they share.

mod browse;
mod choices;
mod clip;
mod device;
mod mix;
pub mod notes;
mod row;
mod setup;
mod steps;

use crate::view::{Body, Knob, Name, View};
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
/// A ground so light has black letters.
const READS: f64 = 160.;
/// Where the line about what just happened starts.
const LINE: i32 = 570;
/// The line that its letters stand on.
const STATUS: i32 = 33;

const GROUND: Rgba = rgb(8, 10, 12);
const RULE: Rgba = rgb(0x2a, 0x30, 0x36);
/// Only for what can not be used now, and for lines. Text that must be read is in `INK`: with USB power the screen is dark.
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

fn blend(a: Rgba, b: Rgba, t: f64) -> Rgba {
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
    if light(c) < 70. { blend(c, WHITE, 0.4) } else { c }
}

/// Draws on the picture.
pub struct Pen<'a>(&'a mut Canvas);

impl<'a> Pen<'a> {
    pub fn new(c: &'a mut Canvas) -> Self {
        Self(c)
    }
}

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
                self.0.set(cx + x, cy + y, blend(under, color, cover));
            }
        }
    }
}

/// Middle of a column.
fn center(column: usize) -> i32 {
    column as i32 * COLUMN + COLUMN / 2
}

pub fn paint(c: &mut Canvas, v: &View) {
    let mut p = Pen::new(c);
    p.0.fill(0, 0, W, H, GROUND);
    match &v.body {
        Body::Say(s) => {
            say(&mut p, s);
            if let Some(note) = v.note {
                text::draw(p.0, (W - text::width(note)) / 2, STATUS, note, AMBER);
            }
            return;
        }
        Body::Mix(m) => mix::draw(&mut p, m),
        Body::Device(d) => device::draw(&mut p, d),
        Body::Choices(c) => choices::draw(&mut p, c),
        Body::Browse(b) => browse::draw(&mut p, b),
        Body::Setup(s) => setup::draw(&mut p, s),
        Body::Clip(c) => clip::draw(&mut p, c),
        Body::Steps(s) => steps::draw(&mut p, s),
        Body::Row(r) => row::draw(&mut p, r),
    }
    about(&mut p, v);
    if let Some((k, column)) = &v.big {
        big(&mut p, k, *column);
    }
}

fn say(p: &mut Pen, s: &str) {
    text::draw_scaled(p.0, (W - text::width_scaled(s, BIG)) / 2, 84, BIG, s, WHITE);
    let hint = match s {
        "LIVE IS NOT THERE" => "IF IT RUNS: IS PUSHHACK A CONTROL SURFACE IN ITS SETTINGS?",
        "USER MODE" => "ALL CONTROLS GO TO ITS USER PORT, FOR YOUR OWN MIDI MAPPING IN LIVE. PRESS USER TO GO BACK",
        _ => return,
    };
    text::draw(p.0, (W - text::width(hint)) / 2, 112, hint, INK);
}

/// The line about the Set.
fn about(p: &mut Pen, v: &View) {
    // the Device page has the way to the device there
    if !matches!(v.body, Body::Device(_)) {
        about_set(p, v);
    }
    // no lights is worse than all else, dim ones are not
    let dark = v.note.filter(|n| n.starts_with("LIGHTS OFF"));
    if let Some(line) = dark.or(v.said.as_deref()).or(v.note) {
        p.left(LINE, STATUS, line, 54, AMBER);
    } else if let Body::Device(d) = &v.body {
        device::legend(p, &d.autos);
    }
}

fn about_set(p: &mut Pen, v: &View) {
    if v.tempo > 0. {
        p.left(6, STATUS, &format!("{:.2} BPM", v.tempo.min(999.)), 15, INK);
    }
    if let Some(m) = &v.master {
        p.left(COLUMN + 6, STATUS, &format!("MASTER {}", m.text), 16, INK);
    }
    p.left(2 * COLUMN + 6, STATUS, &format!("SCENES {}-{}", v.scene + 1, v.scene + 8), 15, INK);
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

/// The knob that a finger is on, over its neighbours. `column`: where it is. None: at the side, so in the middle.
fn big(p: &mut Pen, k: &Knob, column: Option<usize>) {
    const WIDE: i32 = 3 * COLUMN - 2 * GAP;
    const TOP: i32 = 38;
    const HIGH: i32 = 98;
    let middle = column.map_or(W / 2, center);
    let x = (middle - WIDE / 2).clamp(GAP, W - WIDE - GAP);
    p.0.fill(x, TOP, WIDE, HIGH, INK);
    p.0.fill(x + 2, TOP + 2, WIDE - 4, HIGH - 4, GROUND);
    let mut line = |base, scale: i32, s: &str, c| {
        let s = text::truncate(s, ((WIDE - 16) / (LETTER * scale)) as usize);
        text::draw_scaled(p.0, x + (WIDE - text::width_scaled(&s, scale)) / 2, base, scale, &s, c);
    };
    line(TOP + 26, BIG, &k.name, INK);
    let scale = if k.text.len() <= 11 { 4 } else { 2 };
    line(TOP + 72, scale, &k.text, if k.on { WHITE } else { DIM });
    let at = if k.at.is_finite() { k.at.clamp(0., 1.) } else { 0. };
    let (from, to) = if k.middle { (at.min(0.5), at.max(0.5)) } else { (0., at) };
    let bar = |v: f64| (v * f64::from(WIDE - 24)).round() as i32;
    p.0.fill(x + 12, TOP + 84, WIDE - 24, 5, RULE);
    p.0.fill(x + 12 + bar(from), TOP + 84, (bar(to) - bar(from)).max(2), 5, if k.on { SKY } else { DIM });
}

/// A track, above its button.
fn name(p: &mut Pen, column: usize, t: &Name) {
    let (x, color) = (column as i32 * COLUMN + GAP, of_track(t.color));
    let color = match t.mute {
        true => blend(color, GROUND, 0.6),
        // black letters on it
        false if t.picked && light(color) < READS => blend(color, WHITE, (READS - light(color)) / (255. - light(color))),
        false => color,
    };
    p.0.fill(x, 138, COLUMN - 2 * GAP, if t.picked { H - 138 } else { 3 }, color);
    let ink = match t.picked {
        true if !t.mute => BLACK,
        true => WHITE,
        false => INK,
    };
    // M and S, and the name in the room that is left
    let mut left = x;
    for (_, letter, color) in [(t.mute, "M", YELLOW), (t.solo, "S", SKY)].into_iter().filter(|l| l.0) {
        p.0.fill(left, 143, LETTER + 4, 15, color);
        text::draw(p.0, left + 2, 155, letter, BLACK);
        left += LETTER + 6;
    }
    let right = x + COLUMN - 2 * GAP;
    let s = text::truncate(&t.text, ((right - left - 2) / LETTER) as usize);
    text::draw(p.0, (left + right - text::width(&s)) / 2, 155, &s, ink);
}

#[cfg(test)]
mod tests;
