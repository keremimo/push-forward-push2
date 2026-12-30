//! Where the Push 2 has its power from, and how bright it may be then. On USB alone, many lights at once make it fall
//! off USB.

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

/// Brightness of all lights (0 to 127) and of the screen (0 to 255).
pub fn limits(p: Power) -> [Vec<u8>; 2] {
    let (lights, screen): (u8, u8) = match p {
        Power::Own => (127, 255),
        Power::Usb => (4, 100),
    };
    let message = |id: u8, value: &[u8]| [&ASK[..6], &[id], value, &[0xF7]].concat();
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
}
