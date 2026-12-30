//! What a button, knob or pad of the Push 2 means. By MIDI number.

use push_map::buttons as b;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

/// Counts from top left, 0 first. Without a `bool`: only the press comes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Pad { track: u8, row: u8 },
    Scene(u8),
    Upper(u8),
    Lower(u8),
    Knob { n: u8, steps: i8 },
    Tempo(i8),
    Master(i8),
    Arrow(Dir),
    Page(Dir),
    Mix,
    Device,
    Play,
    Record,
    Undo,
    Metronome,
    Tap,
    Shift(bool),
    Stop(bool),
    Mute(bool),
    Solo(bool),
}

/// A note from the Push 2: a pad, or a finger on a knob.
pub fn note(note: u8, velocity: u8) -> Option<Input> {
    if !b::is_pad(note) || velocity == 0 {
        return None;
    }
    let n = note - b::PAD_NOTE_MIN;
    Some(Input::Pad { track: n % 8, row: 7 - n / 8 })
}

/// A controller from the Push 2: a button or a knob.
pub fn control(cc: u8, value: u8) -> Option<Input> {
    let down = value > 0;
    let held = match cc {
        b::CC_SHIFT => Some(Input::Shift(down)),
        b::CC_STOP_CLIPS => Some(Input::Stop(down)),
        b::CC_MUTE => Some(Input::Mute(down)),
        b::CC_SOLO => Some(Input::Solo(down)),
        _ => None,
    };
    if held.is_some() || !down {
        return held; // a knob never sends 0
    }
    let steps = i8::try_from(b::decode_rel(value)).ok()?;
    Some(match cc {
        b::CC_ENCODER_1..=b::CC_ENCODER_8 => Input::Knob { n: cc - b::CC_ENCODER_1, steps },
        b::CC_TEMPO => Input::Tempo(steps),
        b::CC_VOLUME => Input::Master(steps),
        b::CC_SCREEN_TOP_1..=b::CC_SCREEN_TOP_8 => Input::Upper(cc - b::CC_SCREEN_TOP_1),
        b::CC_SCREEN_BOT_1..=b::CC_SCREEN_BOT_8 => Input::Lower(cc - b::CC_SCREEN_BOT_1),
        b::CC_SCENE_14..=b::CC_SCENE_132T => Input::Scene(b::CC_SCENE_132T - cc),
        b::CC_DPAD_UP => Input::Arrow(Dir::Up),
        b::CC_DPAD_DOWN => Input::Arrow(Dir::Down),
        b::CC_DPAD_LEFT => Input::Arrow(Dir::Left),
        b::CC_DPAD_RIGHT => Input::Arrow(Dir::Right),
        b::CC_PAGE_LEFT => Input::Page(Dir::Left),
        b::CC_PAGE_RIGHT => Input::Page(Dir::Right),
        b::CC_MIXER_VIEW => Input::Mix,
        b::CC_DEVICE_VIEW => Input::Device,
        b::CC_PLAY => Input::Play,
        b::CC_RECORD => Input::Record,
        b::CC_UNDO => Input::Undo,
        b::CC_METRONOME => Input::Metronome,
        b::CC_TAP_TEMPO => Input::Tap,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pads_count_from_top_left() {
        assert_eq!(note(36, 100), Some(Input::Pad { track: 0, row: 7 }));
        assert_eq!(note(99, 1), Some(Input::Pad { track: 7, row: 0 }));
        assert_eq!(note(92, 1), Some(Input::Pad { track: 0, row: 0 }));
        for n in [36, 99] {
            assert_eq!(note(n, 0), None); // let go
        }
        for touch in [0, 8, 12, 35, 100, 127, 255] {
            assert_eq!(note(touch, 127), None, "{touch}");
        }
    }

    #[test]
    fn rows_of_buttons() {
        assert_eq!(control(43, 127), Some(Input::Scene(0)));
        assert_eq!(control(36, 127), Some(Input::Scene(7)));
        assert_eq!(control(102, 127), Some(Input::Upper(0)));
        assert_eq!(control(109, 127), Some(Input::Upper(7)));
        assert_eq!(control(20, 127), Some(Input::Lower(0)));
        assert_eq!(control(27, 127), Some(Input::Lower(7)));
    }

    #[test]
    fn knobs_turn_both_ways() {
        assert_eq!(control(71, 1), Some(Input::Knob { n: 0, steps: 1 }));
        assert_eq!(control(71, 127), Some(Input::Knob { n: 0, steps: -1 }));
        assert_eq!(control(78, 125), Some(Input::Knob { n: 7, steps: -3 }));
        assert_eq!(control(14, 2), Some(Input::Tempo(2)));
        assert_eq!(control(79, 126), Some(Input::Master(-2)));
        assert_eq!(control(15, 1), None); // swing
        assert_eq!(control(71, 0), None);
    }

    #[test]
    fn a_button_comes_once_and_one_that_is_held_comes_twice() {
        let once = [
            (85, Input::Play),
            (86, Input::Record),
            (119, Input::Undo),
            (9, Input::Metronome),
            (3, Input::Tap),
            (112, Input::Mix),
            (110, Input::Device),
            (44, Input::Arrow(Dir::Left)),
            (45, Input::Arrow(Dir::Right)),
            (46, Input::Arrow(Dir::Up)),
            (47, Input::Arrow(Dir::Down)),
            (62, Input::Page(Dir::Left)),
            (63, Input::Page(Dir::Right)),
        ];
        for (cc, input) in once {
            assert_eq!((control(cc, 127), control(cc, 0)), (Some(input), None));
        }
        let held = |down| [(49, Input::Shift(down)), (29, Input::Stop(down)), (60, Input::Mute(down)), (61, Input::Solo(down))];
        for ((cc, press), (_, release)) in held(true).into_iter().zip(held(false)) {
            assert_eq!((control(cc, 127), control(cc, 0)), (Some(press), Some(release)));
        }
    }
}
