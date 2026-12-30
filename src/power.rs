//! Where the Push 2 has its power from, and how bright it may be then. On USB alone, many lights at once make it fall
//! off USB. And what its pads and its strip send.

use crate::ways::{Pressure, Strip};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power {
    Usb,
    /// Its own power supply.
    Own,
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

/// Brightness of all lights (0 to 127) and of the screen (0 to 255).
pub fn limits(p: Power) -> [Vec<u8>; 2] {
    let (lights, screen): (u8, u8) = match p {
        Power::Own => (127, 255),
        Power::Usb => (4, 100),
    };
    [message(0x06, &[lights]), message(0x08, &[screen & 0x7F, screen >> 7])]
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
        assert_eq!(limits(Power::Own), [hex("f000211d0101067ff7"), hex("f000211d0101087f01f7")]);
        assert_eq!(limits(Power::Usb), [hex("f000211d01010604f7"), hex("f000211d0101086400f7")]);
    }

    #[test]
    fn modes_of_pads_and_strip() {
        let both = |p, s| modes(p, s).map(|m| m[6..].to_vec());
        assert_eq!(modes(Pressure::Poly, Strip::Bend), [hex("f000211d01011e01f7"), hex("f000211d01011768f7")]);
        assert_eq!(both(Pressure::Channel, Strip::Mod), [hex("1e00f7"), hex("170cf7")]);
    }
}
