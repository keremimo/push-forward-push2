//! Can it be read on a dim screen, as with USB power only?

use super::*;

fn count(c: &Canvas, x: std::ops::Range<i32>, y: std::ops::Range<i32>, color: Rgba) -> usize {
    x.flat_map(|x| y.clone().map(move |y| (x, y))).filter(|(x, y)| c.get(*x, *y) == color).count()
}

/// The lower row of this column.
fn low(c: &Canvas, column: i32, color: Rgba) -> usize {
    count(c, column * COLUMN..(column + 1) * COLUMN, 138..160, color)
}

/// All pages with names of tracks: 1 is mute, 2 is on solo.
fn with_names() -> [View; 5] {
    [mix(8, "Bass"), device(8, "Cutoff"), clip(true, false, ""), clip(true, true, ""), alone("Bass")]
}

#[test]
fn a_muted_track_has_an_m_and_a_solo_one_an_s_on_every_page() {
    for v in with_names() {
        let c = draw(&v);
        assert!(low(&c, 1, YELLOW) > 40, "{v:?}");
        assert!(low(&c, 2, SKY) > 40, "{v:?}");
        assert_eq!((low(&c, 1, SKY), low(&c, 3, YELLOW), low(&c, 3, SKY)), (0, 0, 0));
    }
}

#[test]
fn a_muted_name_can_be_read() {
    for v in with_names() {
        let c = draw(&v);
        assert!(low(&c, 1, INK) > 30, "{v:?}");
        assert_eq!(low(&c, 1, DIM), 0);
    }
    // its line is darker than the one of the others
    let mut v = mix(8, "Bass");
    let line = |v: &View| draw(v).get(COLUMN + 60, 139);
    let mute = line(&v);
    if let Body::Mix(m) = &mut v.body {
        m.tracks[1].mute = false;
    }
    assert!(light(mute) < light(line(&v)));
}

/// The letters take room from the name, and do not lie on it.
#[test]
fn letters_and_a_long_name_stay_apart() {
    let row = |mute, solo, picked, text: &str| {
        let mut v = mix(8, "");
        if let Body::Mix(m) = &mut v.body {
            m.tracks[3] = Name { mute, solo, picked, ..samples::name(text, 3) };
        }
        draw(&v)
    };
    for picked in [false, true] {
        for (mute, solo, wide) in [(true, false, 14), (false, true, 14), (true, true, 27)] {
            let (long, none) = (row(mute, solo, picked, LONG), row(mute, solo, picked, ""));
            for x in (3 * COLUMN..3 * COLUMN + wide).chain(4 * COLUMN - 2..4 * COLUMN) {
                assert!((141..160).all(|y| long.get(x, y) == none.get(x, y)), "{mute} {solo} {picked}: {x}");
            }
        }
    }
}

/// Grey is for what can not be used now.
#[test]
fn no_text_that_must_be_read_is_grey() {
    let words = |v: &View, x: std::ops::Range<i32>, y: std::ops::Range<i32>| {
        let c = draw(v);
        assert_eq!(count(&c, x.clone(), y.clone(), DIM), 0, "{x:?} {y:?} {v:?}");
        assert!(count(&c, x, y, INK) > 20, "{v:?}");
    };
    for v in with_names() {
        words(&v, 0..W, 21..36); // tempo, master, scenes, bank
    }
    words(&device(8, "Cutoff"), 0..COLUMN, 0..19); // it is off, and can be picked
    words(&rack("Chain"), 2 * COLUMN..3 * COLUMN, 0..18); // mute
    words(&clip(true, false, ""), 0..W, 100..114);
    words(&steps("Kick", ["1"; 4]), 0..W, 0..36);
    words(&steps("Kick", ["1"; 4]), 0..W, 100..114);
    words(&real("setup"), 0..W, 140..160);
    words(&row("CONVERT", "CLIP: Vocals", &["Drums"], None), 0..W, 90..130);
    words(&no_clip("NO CLIP", "IN SESSION"), 0..W, 60..120);
    words(&device(0, ""), 0..W, 60..120);
    words(&view(Body::Say("USER MODE")), 0..W, 90..130);
    let empty = browse([sounds()[..2].to_vec(), vec![list("Bass", "", &[], 0)]].concat(), 1, "", Tone::Plain);
    words(&empty, 480..720, 36..60);
    words(&empty, 0..480, 0..17);
    words(&browse(sounds(), 0, "NO MIDI EFFECTS ON A RETURN TRACK", Tone::No), 480..720, 141..160);
}

/// A yellow and a hollow square say nothing to who sees them first.
#[test]
fn the_marks_of_automation_have_words() {
    let with = |autos: &[u8], said: Option<&str>| {
        let mut v = View { said: said.map(String::from), ..device(8, "Cutoff") };
        if let Body::Device(d) = &mut v.body {
            d.autos = autos.to_vec();
        }
        draw(&v)
    };
    let words = |c: &Canvas| count(c, 570..W, 21..36, INK);
    let [none, plays, changed, both] = [&[0; 8][..], &[1], &[2], &[1, 2]].map(|a| words(&with(a, None)));
    assert!(none == 0 && plays > 20 && changed > 20 && both > plays && both > changed, "{none} {plays} {changed} {both}");
    // what just happened is more important
    let (some, no) = (with(&[1, 2], Some("X")), with(&[0; 8], Some("X")));
    assert!((570..W).all(|x| (21..36).all(|y| some.get(x, y) == no.get(x, y))));
}

/// The own track is the most important name of all.
#[test]
fn the_picked_name_stands_out_in_each_colour() {
    for color in [0xFF_4032, 0x31_ADFF, 0xFA_DC3B, 0x3C_3C3C, 0xFF_FFFF, 0x1A_2F96, 0x7A_4A20, 0x00_0000] {
        for mute in [false, true] {
            let mut v = mix(8, "");
            if let Body::Mix(m) = &mut v.body {
                m.tracks[0] = Name { text: "WWWW".into(), color, mute, solo: false, picked: true };
            }
            let c = draw(&v);
            let block = c.get(COLUMN - 4, 150);
            let ink = [BLACK, WHITE].into_iter().find(|i| *i != block && low(&c, 0, *i) > 30).unwrap();
            assert!((light(block) - light(ink)).abs() >= 140., "{color:06x} {mute}: {block:?} {ink:?}");
        }
    }
}
