//! What a control of the Push 2 is, by its MIDI number. All presses and all releases come.

use push_map::buttons as b;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

/// All 65. Those in a row have a number, from the left or from the top, 0 first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    /// Above the screen.
    Upper(u8),
    /// Below the screen.
    Lower(u8),
    /// Right of the pads.
    Scene(u8),
    Arrow(Dir),
    /// Left and right.
    Page(Dir),
    /// Up and down.
    Octave(Dir),
    TapTempo,
    Metronome,
    Delete,
    Undo,
    Mute,
    Solo,
    StopClip,
    Convert,
    DoubleLoop,
    Quantize,
    Duplicate,
    New,
    FixedLength,
    Automate,
    Record,
    Play,
    Setup,
    User,
    AddDevice,
    AddTrack,
    Device,
    Mix,
    Browse,
    Clip,
    Master,
    Note,
    Session,
    Layout,
    Scale,
    Repeat,
    Accent,
    Shift,
    Select,
}

/// Those with a number of their own. The rows are in [`button`].
const SINGLE: [(u8, Button); 41] = [
    (b::CC_DPAD_UP, Button::Arrow(Dir::Up)),
    (b::CC_DPAD_DOWN, Button::Arrow(Dir::Down)),
    (b::CC_DPAD_LEFT, Button::Arrow(Dir::Left)),
    (b::CC_DPAD_RIGHT, Button::Arrow(Dir::Right)),
    (b::CC_PAGE_LEFT, Button::Page(Dir::Left)),
    (b::CC_PAGE_RIGHT, Button::Page(Dir::Right)),
    (b::CC_OCTAVE_UP, Button::Octave(Dir::Up)),
    (b::CC_OCTAVE_DOWN, Button::Octave(Dir::Down)),
    (b::CC_TAP_TEMPO, Button::TapTempo),
    (b::CC_METRONOME, Button::Metronome),
    (b::CC_DELETE, Button::Delete),
    (b::CC_UNDO, Button::Undo),
    (b::CC_MUTE, Button::Mute),
    (b::CC_SOLO, Button::Solo),
    (b::CC_STOP_CLIPS, Button::StopClip),
    (b::CC_CONVERT, Button::Convert),
    (b::CC_DOUBLE_LOOP, Button::DoubleLoop),
    (b::CC_QUANTIZE, Button::Quantize),
    (b::CC_DUPLICATE, Button::Duplicate),
    (87, Button::New), // another number than on Push 3
    (b::CC_FIXED_LENGTH, Button::FixedLength),
    (b::CC_AUTOMATE, Button::Automate),
    (b::CC_RECORD, Button::Record),
    (b::CC_PLAY, Button::Play),
    (b::CC_SETTINGS, Button::Setup),
    (b::CC_USER_MODE, Button::User),
    (52, Button::AddDevice), // not on Push 3
    (53, Button::AddTrack),
    (b::CC_DEVICE_VIEW, Button::Device),
    (b::CC_MIXER_VIEW, Button::Mix),
    (111, Button::Browse),
    (b::CC_CLIP_VIEW, Button::Clip),
    (b::CC_SELECT_MAIN, Button::Master),
    (b::CC_NOTE, Button::Note),
    (b::CC_SESSION, Button::Session),
    (b::CC_LAYOUT, Button::Layout),
    (b::CC_SCALE, Button::Scale),
    (b::CC_REPEAT, Button::Repeat),
    (b::CC_ACCENT, Button::Accent),
    (b::CC_SHIFT, Button::Shift),
    (b::CC_SELECT, Button::Select),
];

impl Button {
    /// Its number, for its light too.
    pub fn cc(self) -> u8 {
        match self {
            Self::Upper(n) => b::CC_SCREEN_TOP_1 + n,
            Self::Lower(n) => b::CC_SCREEN_BOT_1 + n,
            Self::Scene(n) => b::CC_SCENE_132T - n,
            _ => SINGLE.iter().find(|s| s.1 == self).map_or(0, |s| s.0),
        }
    }

    pub fn all() -> impl Iterator<Item = Self> {
        (0..128).filter_map(button)
    }
}

pub fn button(cc: u8) -> Option<Button> {
    Some(match cc {
        b::CC_SCREEN_TOP_1..=b::CC_SCREEN_TOP_8 => Button::Upper(cc - b::CC_SCREEN_TOP_1),
        b::CC_SCREEN_BOT_1..=b::CC_SCREEN_BOT_8 => Button::Lower(cc - b::CC_SCREEN_BOT_1),
        b::CC_SCENE_14..=b::CC_SCENE_132T => Button::Scene(b::CC_SCENE_132T - cc),
        _ => SINGLE.iter().find(|s| s.0 == cc)?.1,
    })
}

/// What can be turned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Enc {
    /// The 8 above the screen.
    N(u8),
    Tempo,
    Swing,
    Master,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Press(Button),
    Release(Button),
    /// Comes after `Release`: it was short, and nobody used that the button was held. See `Held`.
    Short(Button),
    Turn(Enc, i8),
    /// A finger is on it.
    Touch(Enc, bool),
    /// From top left. Velocity 0: let go.
    Pad {
        col: u8,
        row: u8,
        velocity: u8,
    },
    Pressure {
        col: u8,
        row: u8,
        value: u8,
    },
    /// Of the pad that is pressed hardest. Which one of the two comes is up to `ways::Pressure`.
    PressureAll(u8),
    /// The touch strip, -8192 (bottom) to 8191.
    Strip(i16),
    StripTouch(bool),
    /// Socket 0 is for sustain, 1 the other one. 0: up.
    Pedal(u8, u8),
}

impl From<Button> for Input {
    fn from(b: Button) -> Self {
        Self::Press(b)
    }
}

const TOUCH_SWING: u8 = 9;
pub const CC_STRIP: u8 = 1;
pub const CC_SUSTAIN: u8 = 64;
const CC_PEDAL_2: u8 = 69;

fn place(note: u8) -> Option<(u8, u8)> {
    let n = b::is_pad(note).then(|| note - b::PAD_NOTE_MIN)?;
    Some((n % 8, 7 - n / 8))
}

/// A note from the Push 2: a pad, or a finger on something. Velocity 0: let go.
pub fn note(note: u8, velocity: u8) -> Option<Input> {
    let on = velocity > 0;
    if let Some((col, row)) = place(note) {
        return Some(Input::Pad { col, row, velocity });
    }
    let enc = match note {
        b::NOTE_ENCODER_1_TOUCH..=b::NOTE_ENCODER_8_TOUCH => Enc::N(note - b::NOTE_ENCODER_1_TOUCH),
        b::NOTE_VOLUME_TOUCH => Enc::Master,
        TOUCH_SWING => Enc::Swing,
        b::NOTE_TEMPO_TOUCH => Enc::Tempo,
        b::NOTE_TOUCH_STRIP => return Some(Input::StripTouch(on)),
        _ => return None,
    };
    Some(Input::Touch(enc, on))
}

pub fn pressure(note: u8, value: u8) -> Option<Input> {
    place(note).map(|(col, row)| Input::Pressure { col, row, value })
}

/// Pitch bend.
pub fn strip(value: i32) -> Input {
    Input::Strip(value.clamp(-8192, 8191) as i16)
}

/// A controller from the Push 2: a button, a knob, a pedal, or the strip if it is set to that.
pub fn control(cc: u8, value: u8) -> Option<Input> {
    let enc = match cc {
        b::CC_ENCODER_1..=b::CC_ENCODER_8 => Enc::N(cc - b::CC_ENCODER_1),
        b::CC_TEMPO => Enc::Tempo,
        15 => Enc::Swing, // on Push 3 the press on the tempo knob
        b::CC_VOLUME => Enc::Master,
        CC_STRIP => return Some(strip(i32::from(value) * 16383 / 127 - 8192)),
        CC_SUSTAIN => return Some(Input::Pedal(0, value)),
        CC_PEDAL_2 => return Some(Input::Pedal(1, value)),
        _ => return button(cc).map(if value > 0 { Input::Press } else { Input::Release }),
    };
    let steps = i8::try_from(b::decode_rel(value)).ok().filter(|n| *n != 0)?;
    Some(Input::Turn(enc, steps))
}

#[cfg(test)]
mod tests {
    use super::*;
    use push_map::Model;

    #[test]
    fn pads_count_from_top_left() {
        let pad = |col, row, velocity| Some(Input::Pad { col, row, velocity });
        assert_eq!(note(36, 100), pad(0, 7, 100));
        assert_eq!(note(99, 1), pad(7, 0, 1));
        assert_eq!(note(92, 1), pad(0, 0, 1));
        for n in [36, 99] {
            assert!(matches!(note(n, 0), Some(Input::Pad { velocity: 0, .. }))); // let go
        }
        for none in [11, 13, 35, 100, 127, 255] {
            assert_eq!(note(none, 127), None, "{none}");
        }
        assert_eq!(pressure(92, 77), Some(Input::Pressure { col: 0, row: 0, value: 77 }));
        assert_eq!(pressure(5, 77), None);
    }

    #[test]
    fn rows_of_buttons() {
        let press = |b| Some(Input::Press(b));
        assert_eq!(control(43, 127), press(Button::Scene(0)));
        assert_eq!(control(36, 127), press(Button::Scene(7)));
        assert_eq!(control(102, 127), press(Button::Upper(0)));
        assert_eq!(control(109, 127), press(Button::Upper(7)));
        assert_eq!(control(20, 127), press(Button::Lower(0)));
        assert_eq!(control(27, 127), press(Button::Lower(7)));
    }

    #[test]
    fn knobs_turn_both_ways() {
        let turn = |e, steps| Some(Input::Turn(e, steps));
        assert_eq!(control(71, 1), turn(Enc::N(0), 1));
        assert_eq!(control(71, 127), turn(Enc::N(0), -1));
        assert_eq!(control(78, 125), turn(Enc::N(7), -3));
        assert_eq!(control(14, 2), turn(Enc::Tempo, 2));
        assert_eq!(control(79, 126), turn(Enc::Master, -2));
        assert_eq!(control(15, 1), turn(Enc::Swing, 1));
        assert_eq!(control(71, 0), None);
    }

    #[test]
    fn a_finger_on_each_knob_and_on_the_strip() {
        for (n, e) in [(0, Enc::N(0)), (7, Enc::N(7)), (8, Enc::Master), (9, Enc::Swing), (10, Enc::Tempo)] {
            assert_eq!((note(n, 127), note(n, 0)), (Some(Input::Touch(e, true)), Some(Input::Touch(e, false))));
        }
        assert_eq!((note(12, 127), note(12, 0)), (Some(Input::StripTouch(true)), Some(Input::StripTouch(false))));
    }

    #[test]
    fn the_strip_has_one_range_in_both_of_its_modes() {
        assert_eq!((strip(0), strip(-8192), strip(8191)), (Input::Strip(0), Input::Strip(-8192), Input::Strip(8191)));
        assert_eq!((control(1, 0), control(1, 127)), (Some(Input::Strip(-8192)), Some(Input::Strip(8191))));
    }

    #[test]
    fn two_pedals() {
        assert_eq!((control(64, 127), control(64, 0)), (Some(Input::Pedal(0, 127)), Some(Input::Pedal(0, 0))));
        assert_eq!(control(69, 127), Some(Input::Pedal(1, 127)));
    }

    #[test]
    fn a_button_comes_twice_when_pressed_and_when_let_go() {
        let some = [
            (85, Button::Play),
            (86, Button::Record),
            (119, Button::Undo),
            (9, Button::Metronome),
            (3, Button::TapTempo),
            (112, Button::Mix),
            (110, Button::Device),
            (44, Button::Arrow(Dir::Left)),
            (45, Button::Arrow(Dir::Right)),
            (46, Button::Arrow(Dir::Up)),
            (47, Button::Arrow(Dir::Down)),
            (62, Button::Page(Dir::Left)),
            (63, Button::Page(Dir::Right)),
            (49, Button::Shift),
            (29, Button::StopClip),
            (60, Button::Mute),
            (61, Button::Solo),
        ];
        for (cc, b) in some {
            assert_eq!((control(cc, 127), control(cc, 0)), (Some(Input::Press(b)), Some(Input::Release(b))));
        }
    }

    #[test]
    fn all_65_buttons_of_a_push_2_and_no_other() {
        let all: Vec<_> = Button::all().collect();
        assert_eq!(all.len(), 65);
        assert_eq!(all.iter().map(|b| b.cc()).collect::<Vec<_>>(), Model::Push2.lights().collect::<Vec<_>>());
    }
}
