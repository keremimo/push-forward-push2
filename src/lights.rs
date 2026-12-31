//! Which light has which colour.

use crate::keys::{Button, Dir};
use crate::power::Power;
use push_draw::{Rgba, palette};
use push_map::Model;
use push_map::buttons::PAD_NOTE_MIN;

#[derive(Clone, Debug, PartialEq)]
pub struct Lights {
    /// By note: 36 is the first, bottom left. Numbers of the palette.
    pub pads: [u8; 64],
    /// Controller and value.
    pub buttons: Vec<(u8, u8)>,
}

/// Number and value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Light {
    Pad(u8, u8),
    Button(u8, u8),
}

impl Lights {
    /// What to send if the Push 2 shows `old`. None: we do not know what it shows.
    pub fn since(&self, old: Option<&Self>) -> impl Iterator<Item = Light> {
        let pads = (0..64).zip(self.pads).filter(move |(i, v)| old.is_none_or(|o| o.pads[*i] != *v));
        let pads = pads.map(|(i, v)| Light::Pad(PAD_NOTE_MIN + i as u8, v));
        let buttons = self.buttons.iter().filter(move |l| old.is_none_or(|o| !o.buttons.contains(l)));
        pads.chain(buttons.map(|l| Light::Button(l.0, l.1)))
    }

    /// The same lights, all dark.
    pub fn off(&self) -> Self {
        Self { pads: [0; 64], buttons: self.buttons.iter().map(|l| (l.0, 0)).collect() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lamp {
    Off,
    /// Can be pressed.
    Low,
    On,
}

/// White buttons, how bright: can be pressed, is on.
fn white(p: Power) -> (u8, u8) {
    match p {
        Power::Own => (14, 127),
        Power::Usb => (6, 40),
    }
}

pub const RED: u8 = 127;
/// Where a clip can be recorded. The number that the Push 3 has for it.
pub const RED_SHADE: u8 = 27;
pub const GREEN: u8 = 126;
pub const BLUE: u8 = 125;
pub const YELLOW: u8 = 7;
pub const WHITE: u8 = 122;
const GREY: u8 = 123;

/// The colour of the palette that looks most like it. The first one, if there are two.
pub fn nearest(color: u32) -> u8 {
    find(color, 0)
}

fn find(color: u32, from: u8) -> u8 {
    let [_, r, g, b] = color.to_be_bytes();
    let far = |n: &u8| {
        let c = palette::rgb(*n);
        [(c.r, r), (c.g, g), (c.b, b)].iter().map(|(a, b)| u32::from(a.abs_diff(*b)).pow(2)).sum::<u32>()
    };
    (from..=127).filter(|n| from == 0 || light(*n) > 0).min_by_key(far).unwrap_or(0)
}

/// How much light it gives, 765 at most.
pub fn light(n: u8) -> u32 {
    let Rgba { r, g, b, .. } = palette::rgb(n);
    u32::from(r) + u32::from(g) + u32::from(b)
}

/// A clip that is there must not look like an empty pad.
pub fn clip(color: u32) -> u8 {
    let n = nearest(color);
    if light(n) < 120 { GREY } else { n }
}

/// The same colour with a quarter of the light, but never off.
pub fn dim(n: u8) -> u8 {
    let Rgba { r, g, b, .. } = palette::rgb(n);
    if light(n) == 0 { 0 } else { find(u32::from_be_bytes([0, r / 4, g / 4, b / 4]), 1) }
}

/// The light of a button. `color` is only for those that have one on a Push 2.
pub fn lamp(cc: u8, lamp: Lamp, color: u8, power: Power) -> (u8, u8) {
    let (low, full) = white(power);
    let value = match (lamp, Model::Push2.is_rgb(cc)) {
        (Lamp::Off, _) => 0,
        (Lamp::Low, true) => dim(color),
        (Lamp::On, true) => color,
        (Lamp::Low, false) => low,
        (Lamp::On, false) => full,
    };
    (cc, value)
}

/// Page, pads and `ui` each set theirs in here. What nobody sets stays off.
pub struct Lamps {
    power: Power,
    lights: Lights,
}

impl Lamps {
    pub fn new(power: Power) -> Self {
        Self { power, lights: Lights { pads: [0; 64], buttons: Button::all().map(|b| (b.cc(), 0)).collect() } }
    }

    /// For colours that have to be darker then.
    pub fn power(&self) -> Power {
        self.power
    }

    /// From top left. A colour of the palette, 0 is off.
    pub fn pad(&mut self, col: usize, row: usize, color: u8) {
        if col < 8 && row < 8 {
            self.lights.pads[(7 - row) * 8 + col] = color;
        }
    }

    /// `color` counts only for those that have one.
    pub fn set(&mut self, b: Button, on: Lamp, color: u8) {
        let new = lamp(b.cc(), on, color, self.power);
        self.lights.buttons.iter_mut().filter(|l| l.0 == new.0).for_each(|l| *l = new);
    }

    /// It is on, or it can be.
    pub fn on(&mut self, b: Button, on: bool, color: u8) {
        self.set(b, if on { Lamp::On } else { Lamp::Low }, color);
    }

    /// It does something, or it does not.
    pub fn can(&mut self, b: Button, can: bool) {
        self.set(b, if can { Lamp::Low } else { Lamp::Off }, WHITE);
    }

    /// Left, right, up, down.
    pub fn arrows(&mut self, can: [bool; 4]) {
        for (dir, can) in [Dir::Left, Dir::Right, Dir::Up, Dir::Down].into_iter().zip(can) {
            self.can(Button::Arrow(dir), can);
        }
    }

    pub fn done(self) -> Lights {
        self.lights
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_sets_nothing_leaves_it_dark() {
        let mut l = Lamps::new(Power::Usb);
        l.pad(0, 0, 5);
        l.pad(7, 7, 6);
        l.pad(8, 0, 9); // there is none
        l.on(Button::Mute, true, YELLOW);
        l.can(Button::Clip, true);
        l.arrows([true, false, false, false]);
        let l = l.done();
        assert_eq!((l.pads[56], l.pads[7], l.pads.iter().filter(|p| **p > 0).count()), (5, 6, 2));
        let lit: Vec<_> = l.buttons.iter().filter(|b| b.1 > 0).copied().collect();
        assert_eq!((l.buttons.len(), lit), (65, vec![(44, 6), (60, YELLOW), (113, 6)]));
    }

    #[test]
    fn colours_of_live_as_numbers_of_the_push() {
        assert_eq!(nearest(0xFF_4032), 1);
        assert_eq!(nearest(0), 0);
        assert_eq!(nearest(0xFF_FFFF), 120);
        for n in 0..=127 {
            let c = push_draw::palette::rgb(n);
            let found = push_draw::palette::rgb(nearest(u32::from_be_bytes([0, c.r, c.g, c.b])));
            assert_eq!(found, c, "{n}"); // some are there two times
        }
    }

    #[test]
    fn only_lights_that_changed_go_out() {
        let mut old = Lights { pads: [0; 64], buttons: vec![(9, 14), (85, 0)] };
        let all: Vec<_> = old.since(None).collect();
        assert_eq!(all.len(), 66);
        assert_eq!((all[0], all[63], all[64]), (Light::Pad(36, 0), Light::Pad(99, 0), Light::Button(9, 14)));
        assert_eq!(old.since(Some(&old)).count(), 0);
        let mut new = old.clone();
        (new.pads[3], new.buttons[1].1) = (5, 126);
        assert_eq!(new.since(Some(&old)).collect::<Vec<_>>(), [Light::Pad(39, 5), Light::Button(85, 126)]);
        old.buttons.clear();
        assert_eq!(new.since(Some(&old)).count(), 3); // what the old ones did not have
        assert_eq!(new.off(), Lights { pads: [0; 64], buttons: vec![(9, 0), (85, 0)] });
    }

    #[test]
    fn a_clip_is_never_dark() {
        assert_ne!(clip(0), 0);
        assert_eq!(clip(0xFF_4032), 1);
        for color in [0x00_0000, 0x0A_0A0A, 0xFF_4032, 0x1A_2F96, 0xFF_FFFF] {
            let (full, dim) = (clip(color), dim(clip(color)));
            let light = |n| {
                let c = push_draw::palette::rgb(n);
                u32::from(c.r) + u32::from(c.g) + u32::from(c.b)
            };
            assert!(dim != 0 && light(dim) < light(full), "{color:06x}: {full} {dim}");
        }
    }

    #[test]
    fn a_white_button_gets_how_bright_and_a_coloured_one_a_colour() {
        assert_eq!(lamp(9, Lamp::Off, 1, Power::Own), (9, 0));
        assert_eq!(lamp(9, Lamp::Low, 1, Power::Own), (9, 14));
        assert_eq!(lamp(9, Lamp::On, 1, Power::Own), (9, 127));
        assert_eq!(lamp(9, Lamp::Low, 1, Power::Usb), (9, 6));
        assert_eq!(lamp(9, Lamp::On, 1, Power::Usb), (9, 40));
        assert_eq!(lamp(60, Lamp::On, 7, Power::Usb), (60, 7)); // Mute has colours on a Push 2
        assert_eq!(lamp(60, Lamp::Low, 7, Power::Own), (60, dim(7)));
        assert_eq!(lamp(60, Lamp::Off, 7, Power::Own), (60, 0));
    }
}
