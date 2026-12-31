//! Buttons and pads that are down now, and if somebody used that a button is.

use crate::keys::Button;
use crate::ways::MORE;
use std::time::Duration;

/// Held longer: the user thought of something else, or wanted to see what it does.
const SHORT: Duration = Duration::from_millis(400);
/// Two presses so close are one act.
pub const TWICE: Duration = Duration::from_millis(400);

struct Down {
    button: Button,
    since: Duration,
    /// So often.
    used: u32,
}

/// From top left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pad {
    pub col: u8,
    pub row: u8,
    /// How hard it was hit.
    pub velocity: u8,
}

/// Notes that a held pad plays. They stay the same until it is let go, whatever the layout is by then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sound {
    pub col: u8,
    pub row: u8,
    /// Who hears them.
    pub track: u64,
    /// By the numbers of `ways::slot`.
    pub notes: [Option<u8>; 1 + MORE],
    /// How hard it was hit, or how hard it is pressed since.
    pub velocity: u8,
    /// Not 0: this one, however hard.
    pub fixed: u8,
}

#[derive(Default)]
pub struct Held {
    buttons: Vec<Down>,
    pads: Vec<Pad>,
    sounds: Vec<Sound>,
}

impl Held {
    pub fn is(&self, b: Button) -> bool {
        self.buttons.iter().any(|d| d.button == b)
    }

    /// Is it down? Then what comes now is something else for its sake, and letting it go means nothing more.
    pub fn with(&mut self, b: Button) -> bool {
        self.buttons.iter_mut().find(|d| d.button == b).map(|d| d.used += 1).is_some()
    }

    pub fn uses(&self, b: Button) -> u32 {
        self.buttons.iter().find(|d| d.button == b).map_or(0, |d| d.used)
    }

    pub fn since(&self, b: Button) -> Option<Duration> {
        self.buttons.iter().find(|d| d.button == b).map(|d| d.since)
    }

    /// It is held so long now, and nobody used it. Says so once.
    pub fn long(&mut self, b: Button, now: Duration, long: Duration) -> bool {
        let long = self.buttons.iter().any(|d| d.button == b && d.used == 0 && now >= d.since + long);
        long && self.with(b)
    }

    pub(crate) fn press(&mut self, button: Button, now: Duration) {
        self.release(button, now); // that release was lost
        self.buttons.push(Down { button, since: now, used: 0 });
    }

    /// True: it was a short press, and nothing else.
    pub(crate) fn release(&mut self, b: Button, now: Duration) -> bool {
        let Some(i) = self.buttons.iter().position(|d| d.button == b) else {
            return false;
        };
        let d = self.buttons.swap_remove(i);
        d.used == 0 && now < d.since + SHORT
    }

    /// In the order they were hit.
    pub fn pads(&self) -> &[Pad] {
        &self.pads
    }

    /// Velocity 0: let go.
    pub(crate) fn pad(&mut self, p: Pad) {
        self.pads.retain(|o| (o.col, o.row) != (p.col, p.row));
        self.sounds.retain(|o| (o.col, o.row) != (p.col, p.row));
        if p.velocity > 0 {
            self.pads.push(p);
        }
    }

    /// In the order they were hit.
    pub fn sounds(&self) -> &[Sound] {
        &self.sounds
    }

    /// Its pad was hit just now.
    pub(crate) fn sound(&mut self, s: Sound) {
        self.sounds.push(s);
    }

    /// How hard a pad is pressed. None: all of them.
    pub(crate) fn press_on(&mut self, pad: Option<(u8, u8)>, value: u8) {
        self.sounds.iter_mut().filter(|s| pad.is_none_or(|p| p == (s.col, s.row))).for_each(|s| s.velocity = value);
    }

    #[cfg(test)]
    pub(crate) fn used(&self, b: Button) -> bool {
        self.buttons.iter().any(|d| d.button == b && d.used > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn a_short_press_alone_is_one_only_if_nobody_used_it() {
        let mut h = Held::default();
        h.press(Button::Quantize, ms(0));
        assert!(h.is(Button::Quantize) && !h.is(Button::Shift));
        assert!(h.release(Button::Quantize, ms(399)));
        assert!(!h.is(Button::Quantize));
        h.press(Button::Quantize, ms(0));
        assert!(!h.release(Button::Quantize, ms(400))); // too long
        h.press(Button::Quantize, ms(0));
        assert!(h.with(Button::Quantize));
        assert!(!h.release(Button::Quantize, ms(10)));
        assert!(!h.with(Button::Quantize));
    }

    #[test]
    fn to_look_is_not_to_use() {
        let mut h = Held::default();
        h.press(Button::Mute, ms(0));
        h.press(Button::Delete, ms(5));
        assert!(h.is(Button::Mute) && h.with(Button::Delete));
        assert_eq!(h.since(Button::Delete), Some(ms(5)));
        assert!(h.release(Button::Mute, ms(10)));
        assert!(!h.release(Button::Mute, ms(10))); // it was not down
    }

    #[test]
    fn pads_in_the_order_they_were_hit() {
        let mut h = Held::default();
        let p = |col, velocity| Pad { col, row: 0, velocity };
        for x in [p(1, 9), p(2, 9), p(3, 9), p(2, 0), p(1, 5)] {
            h.pad(x);
        }
        assert_eq!(h.pads(), [p(3, 9), p(1, 5)]);
    }
}
