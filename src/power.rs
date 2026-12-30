//! Where the Push 2 has its power from, and how bright it may be then. On USB alone, many lights at once make it fall
//! off USB. And what its pads and its strip send.

use crate::ways::{Pressure, Strip};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power {
    Usb,
    /// Its own power supply.
    Own,
}

/// How much of what the power allows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Level {
    Low,
    Medium,
    #[default]
    Full,
}

/// How much it may show, from all to nothing. Further down after each drop, see `plug`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    /// What power and Setup allow.
    #[default]
    All,
    /// The least that can still be seen.
    Low,
    /// The lights are off.
    Dark,
    /// The picture too.
    Bare,
    /// Hands off: nothing goes to it.
    Off,
}

/// What the Push 2 itself is set to. It forgets it when it goes off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Setup {
    pub lights: Level,
    pub screen: Level,
    /// How easily a pad is hit: 0 as usual, 1 less, 2 least.
    pub pads: u8,
    /// Buttons, knobs and pads go to its User Port, not to us.
    pub user: bool,
}

/// Asks for statistics. The answer begins the same way: power, version, time since it runs.
pub const ASK: [u8; 9] = [0xF0, 0x00, 0x21, 0x1D, 0x01, 0x01, 0x1A, 0x00, 0xF7];

/// None: another message.
pub fn power(sysex: &[u8]) -> Option<Power> {
    match sysex.strip_prefix(&ASK[..7])? {
        [1, _, ..] => Some(Power::Own),
        [0, _, ..] => Some(Power::Usb),
        _ => None,
    }
}

/// `id` and what it takes, as a whole message.
fn message(id: u8, value: &[u8]) -> Vec<u8> {
    [&ASK[..6], &[id], value, &[0xF7]].concat()
}

/// Which pressure the pads send, and what the touch strip sends. The Push 2 forgets it when it goes off.
/// From Ableton's "Push 2 MIDI and Display Interface Manual": "Aftertouch", "Touch Strip Configuration".
pub fn modes(pressure: Pressure, strip: Strip) -> [Vec<u8>; 2] {
    let poly = u8::from(pressure == Pressure::Poly);
    let strip = match strip {
        Strip::Bend | Strip::Off => 0x68, // a point that goes back to the middle, as after power on
        Strip::Mod => 0x0C,               // a bar from below that stays, sent as mod wheel
    };
    [message(0x1E, &[poly]), message(0x17, &[strip])]
}

/// Lights and screen in the stage `Low`.
const LOW: (u8, u8) = (2, 8);

/// Brightness of all lights (0 to 127) and of the screen (0 to 255). `Full` is the most that the power allows.
/// A lower stage than `All`: only what that needs.
pub fn limits(p: Power, stage: Stage, lights: Level, screen: Level) -> [Vec<u8>; 2] {
    let (lamps, screens): ([u8; 3], [u8; 3]) = match p {
        Power::Own => ([32, 72, 127], [80, 160, 255]),
        Power::Usb => ([2, 3, 4], [35, 65, 100]),
    };
    let (lights, screen) = match stage {
        Stage::All => (lamps[lights as usize], screens[screen as usize]),
        Stage::Low | Stage::Dark => (LOW.0.min(lamps[0]), LOW.1),
        Stage::Bare | Stage::Off => (0, 0),
    };
    [message(0x06, &[lights]), message(0x08, &[screen & 0x7F, screen >> 7])]
}

/// "Set MIDI Mode". In User mode notes, buttons and lights go only through its User Port. Its User button always comes
/// on both ports, and so does SysEx.
pub fn live_or_user(user: bool) -> Vec<u8> {
    message(0x0A, &[user.into()])
}

/// "Select Pad Settings" for all pads: 0 regular, 1 reduced, 2 low sensitivity.
pub fn pads(settings: u8) -> Vec<u8> {
    message(0x28, &[0, 0, settings])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
    }

    #[test]
    fn the_answer_says_where_power_comes_from() {
        assert_eq!(power(&hex("f000211d01011a00012a01000000f7")), Some(Power::Usb));
        assert_eq!(power(&hex("f000211d01011a01012a01000000f7")), Some(Power::Own));
        for other in ["f000211d01010700017ff7", "f000211d01011af7", "f07e7f0602f7", "", "f000211d0101"] {
            assert_eq!(power(&hex(other)), None, "{other}");
        }
        assert_eq!(hex("f000211d01011a00f7"), ASK);
    }

    #[test]
    fn limits_for_lights_and_screen() {
        let limits = |p| limits(p, Stage::All, Level::Full, Level::Full);
        assert_eq!(limits(Power::Own), [hex("f000211d0101067ff7"), hex("f000211d0101087f01f7")]);
        assert_eq!(limits(Power::Usb), [hex("f000211d01010604f7"), hex("f000211d0101086400f7")]);
    }

    /// More makes the Push 2 fall off USB.
    #[test]
    fn no_level_is_over_what_the_power_allows() {
        let of = |m: Vec<u8>| m[7..m.len() - 1].iter().rev().fold(0, |n, b| n << 7 | u32::from(*b));
        let values = |p, l| limits(p, Stage::All, l, l).map(of);
        let all = |p| [Level::Low, Level::Medium, Level::Full].map(|l| values(p, l));
        for (p, most) in [(Power::Usb, [4, 100]), (Power::Own, [127, 255])] {
            let [low, medium, full] = all(p);
            assert_eq!(full, most);
            assert!((0..2).all(|i| 0 < low[i] && low[i] < medium[i] && medium[i] < full[i]), "{p:?}");
            for l in [Level::Low, Level::Full] {
                let at = |stage| limits(p, stage, l, l).map(of);
                let less = at(Stage::Low);
                assert!(0 < less[0] && less[0] <= low[0] && 0 < less[1] && less[1] < low[1], "{p:?}");
                assert_eq!((at(Stage::Dark), at(Stage::Bare)), (less, [0, 0]));
            }
        }
    }

    #[test]
    fn user_mode_and_pads_as_in_the_manual() {
        assert_eq!(live_or_user(true), hex("f000211d01010a01f7"));
        assert_eq!(live_or_user(false), hex("f000211d01010a00f7"));
        assert_eq!(pads(2), hex("f000211d010128000002f7")); // 0, 0: all of them
    }

    #[test]
    fn modes_of_pads_and_strip() {
        let both = |p, s| modes(p, s).map(|m| m[6..].to_vec());
        assert_eq!(modes(Pressure::Poly, Strip::Bend), [hex("f000211d01011e01f7"), hex("f000211d01011768f7")]);
        assert_eq!(both(Pressure::Channel, Strip::Mod), [hex("1e00f7"), hex("170cf7")]);
    }
}
