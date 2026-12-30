//! Which light has which colour.

use push_draw::{Rgba, palette};
use push_map::Model;

#[derive(Clone, Debug, PartialEq)]
pub struct Lights {
    /// By note: 36 is the first, bottom left. Numbers of the palette.
    pub pads: [u8; 64],
    /// Controller and value.
    pub buttons: Vec<(u8, u8)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lamp {
    Off,
    /// Can be pressed.
    Low,
    On,
}

/// White buttons, how bright: can be pressed, is on.
const LOW: u8 = 14;
const FULL: u8 = 127;

pub const RED: u8 = 127;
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

fn light(n: u8) -> u32 {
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
pub fn lamp(cc: u8, lamp: Lamp, color: u8) -> (u8, u8) {
    let value = match (lamp, Model::Push2.is_rgb(cc)) {
        (Lamp::Off, _) => 0,
        (Lamp::Low, true) => dim(color),
        (Lamp::On, true) => color,
        (Lamp::Low, false) => LOW,
        (Lamp::On, false) => FULL,
    };
    (cc, value)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(lamp(9, Lamp::Off, 1), (9, 0));
        assert_eq!(lamp(9, Lamp::Low, 1), (9, 14));
        assert_eq!(lamp(9, Lamp::On, 1), (9, 127));
        assert_eq!(lamp(60, Lamp::On, 7), (60, 7)); // Mute has colours on a Push 2
        assert_eq!(lamp(60, Lamp::Low, 7), (60, dim(7)));
        assert_eq!(lamp(60, Lamp::Off, 7), (60, 0));
    }
}
