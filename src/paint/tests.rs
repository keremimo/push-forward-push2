mod read;
mod samples;

use super::notes::{Area, Roll};
use super::*;
use crate::model::Note;
use crate::pages::browse::{BrowseView, Tone};
use crate::pages::mix::MixView;
use samples::{knob, *}; // not the `knob` that draws
use std::fs::File;
use std::io::BufWriter;

fn draw(v: &View) -> Canvas {
    let mut c = Canvas::new(960, 160);
    paint(&mut c, v);
    c
}

/// Two columns never touch: what is on the line between them is only the ground or a line that is always there.
fn columns_are_apart(c: &Canvas, empty: &Canvas, what: &str) {
    for x in (120..960).step_by(120) {
        for x in [x - 2, x - 1, x, x + 1] {
            for y in (36..160).chain(0..20) {
                assert_eq!(c.get(x, y), empty.get(x, y), "{what}: {x}, {y}");
            }
        }
    }
}

#[test]
fn mix_columns_do_not_overlap() {
    let empty = draw(&mix(0, ""));
    for columns in [1, 8] {
        for text in ["", "1-Serum 2", LONG] {
            columns_are_apart(&draw(&mix(columns, text)), &empty, text);
        }
    }
}

#[test]
fn device_columns_do_not_overlap() {
    let empty = draw(&mix(0, ""));
    for knobs in [1, 8] {
        for text in ["Filter 1 Freq", LONG] {
            columns_are_apart(&draw(&device(knobs, text)), &empty, text);
        }
    }
    for text in ["Chain 1", LONG] {
        columns_are_apart(&draw(&rack(text)), &empty, text);
        columns_are_apart(&draw(&alone(text)), &empty, text);
    }
    assert!(draw(&device(1, "")).pixels() != draw(&device(2, "")).pixels());
}

fn follows(mut v: View) -> View {
    if let Body::Device(d) = &mut v.body {
        d.locked = false;
    }
    v
}

/// Between the way to the device, or the word that it follows, and the line about what just happened.
#[test]
fn the_name_of_a_bank_stays_in_its_place() {
    let status = |c: &Canvas, from: i32, to: i32| {
        (from..to).flat_map(|x| (21..36).map(move |y| (x, y))).map(|(x, y)| c.get(x, y)).collect::<Vec<_>>()
    };
    let long = |mut v: View| {
        if let Body::Device(d) = &mut v.body {
            d.path = vec![LONG.into()];
        }
        v
    };
    let is = |a: &View, b: &View, from, to| status(&draw(a), from, to) == status(&draw(b), from, to);
    let (short, other, wide) = (long(bank("A")), long(bank("Oscillator")), long(bank(LONG)));
    for (from, to) in [(0, 360), (557, W)] {
        assert!(is(&short, &wide, from, to), "{from}");
    }
    assert!(!is(&short, &other, 360, 565) && !is(&other, &wide, 360, 565));
    let (short, wide) = (follows(short), follows(wide));
    assert!(is(&short, &wide, 0, 470) && is(&short, &wide, 565, W) && !is(&short, &wide, 470, 565));
    // its number is there also when the name is cut
    let mut next = wide.clone();
    if let Body::Device(d) = &mut next.body {
        d.bank = 3;
    }
    assert!(!is(&next, &wide, 470, 565));
}

#[test]
fn an_empty_place_is_only_ground() {
    let c = draw(&bank("Filter"));
    assert!((5 * COLUMN..6 * COLUMN).all(|x| (38..137).all(|y| c.get(x, y) == GROUND)));
}

#[test]
fn odd_values_do_not_stop_it() {
    for at in [f64::NAN, f64::INFINITY, -1., 2.] {
        let mut v = mix(8, "x");
        v.master = Some(knob(LONG, LONG, at));
        v.tempo = at;
        draw(&v);
    }
    draw(&View { master: None, tempo: 0., ..view(Body::Say("LIVE IS NOT THERE")) });
}

#[test]
fn a_note_can_be_seen_on_each_page() {
    for page in [mix(8, "x"), device(8, "x"), view(Body::Say("LIVE IS NOT THERE"))] {
        let note = View { note: Some("LIGHTS OFF: PLUG IN ITS POWER SUPPLY"), ..page.clone() };
        assert!(draw(&note).pixels() != draw(&page).pixels());
    }
}

#[test]
fn what_is_picked_and_what_is_turned_can_be_seen() {
    let base = mix(8, "1-Serum 2");
    let changed = |f: fn(&mut MixView)| {
        let mut v = base.clone();
        if let Body::Mix(m) = &mut v.body {
            f(m);
        }
        draw(&v).pixels() != draw(&base).pixels()
    };
    assert!(changed(|m| m.mode = Some(1)));
    assert!(changed(|m| m.tracks[3].picked = true));
    assert!(changed(|m| m.tracks[3].mute = true));
    assert!(changed(|m| m.tracks[3].solo = true));
    assert!(changed(|m| m.knobs[3].as_mut().unwrap().at = 0.));
}

#[test]
fn choices_do_not_overlap_and_the_picked_one_can_be_seen() {
    let empty = draw(&choices(0, 1, 0, ""));
    for lists in [1, 8] {
        for (options, text) in [(1, "x"), (3, "Major"), (40, LONG)] {
            columns_are_apart(&draw(&choices(lists, options, options / 2, text)), &empty, text);
        }
    }
    let all: Vec<_> = (0..40).map(|picked| draw(&choices(1, 40, picked, "")).pixels().to_vec()).collect();
    assert!(all.windows(2).all(|w| w[0] != w[1]));
    draw(&choices(9, 0, 0, "")); // odd ones
}

#[test]
fn folders_do_not_overlap_and_what_is_picked_can_be_seen() {
    let empty = draw(&browse(vec![], 0, "", Tone::Plain));
    let long: Vec<_> = (0..4).map(|_| list(LONG, "9999/9999", &[LONG; 7], 3)).collect();
    let c = draw(&browse(long.clone(), 2, LONG, Tone::Care));
    for x in [240, 480, 720] {
        for x in [x - 2, x - 1, x, x + 1] {
            for y in (36..138).chain(0..20) {
                assert_eq!(c.get(x, y), empty.get(x, y), "{x}, {y}");
            }
        }
    }
    // the words about the place touch no button
    let short = draw(&browse(vec![], 0, "X", Tone::Care));
    for (from, to) in [(120, 484), (717, 960)] {
        assert!((from..to).all(|x| (138..160).all(|y| c.get(x, y) == short.get(x, y))));
    }
    let base = browse(sounds(), 2, "REPLACE Operator", Tone::Care);
    let changed = |f: fn(&mut BrowseView)| {
        let mut v = base.clone();
        if let Body::Browse(b) = &mut v.body {
            f(b);
        }
        draw(&v).pixels() != draw(&base).pixels()
    };
    assert!(changed(|b| b.on = 1));
    assert!(changed(|b| b.lists[2].picked = Some(4)));
    assert!(changed(|b| b.lists[0].picked = Some(4)));
    assert!(changed(|b| b.lists[2].lines[0].folder = true));
    assert!(changed(|b| b.lists[2].lines[0].dim = true));
    assert!(changed(|b| b.lists[2].note = Some("...")));
    assert!(changed(|b| b.preview = false));
    assert!(changed(|b| b.place.tone = Tone::Busy));
    assert!(changed(|b| b.choose = true));
}

#[test]
fn clip_and_row_columns_do_not_overlap() {
    let empty = draw(&mix(0, ""));
    let words = |c: &Canvas, what: &str| {
        for x in (120..960).step_by(120) {
            // the picture goes over all columns
            for y in (100..160).chain(0..20) {
                assert_eq!(c.get(x, y), empty.get(x, y), "{what}: {x}, {y}");
            }
        }
    };
    for (audio, launch) in [(true, false), (false, false), (true, true)] {
        for text in ["", LONG] {
            words(&draw(&clip(audio, launch, text)), text);
        }
    }
    for text in ["", LONG] {
        let c = draw(&steps(text, [text; 4])); // only its values are in columns
        assert!([120, 240, 360, 480].into_iter().all(|x| (100..160).all(|y| c.get(x, y) == GROUND)), "{text}");
    }
    let c = draw(&row(LONG, "x", &[LONG; 8], Some(3)));
    assert!((120..960).step_by(120).all(|x| (130..160).all(|y| c.get(x, y) == GROUND)));
}

#[test]
fn a_clip_without_a_length_does_not_stop_it() {
    let mut v = clip(false, false, "");
    if let Body::Clip(c) = &mut v.body {
        (c.marks, c.roll) = ((f64::NAN, f64::INFINITY), Some(Roll { to: 0., ..roll() }));
    }
    draw(&v);
}

#[test]
fn a_large_value_stays_on_the_screen() {
    let at = |column| {
        let c = draw(&View { big: Some((knob(LONG, "-12.5 dB", 0.7), column)), ..mix(8, "x") });
        // its frame, in a row where no page has this colour
        let xs: Vec<_> = (0..960).filter(|x| c.get(*x, 38) == INK).collect();
        (xs[0], xs[xs.len() - 1])
    };
    let (first, last) = (at(Some(0)), at(Some(7)));
    assert!(first.0 >= 0 && last.1 < 960 && first.1 - first.0 == last.1 - last.0, "{first:?} {last:?}");
    assert_eq!(at(None), (302, 657));
    for at in [f64::NAN, -1., 2.] {
        draw(&View { big: Some((knob("", "", at), Some(99))), ..mix(8, "x") });
    }
}

/// A line about what just happened goes over the note that the lights are dim, but not over the one that they are off.
#[test]
fn which_line_wins() {
    let line = |note, said: Option<&str>| draw(&View { note, said: said.map(String::from), ..mix(8, "x") }).pixels().to_vec();
    let (off, dim) = (Some("LIGHTS OFF: PLUG IN ITS POWER SUPPLY"), Some("DIM: USB POWER ONLY"));
    let no = Some("NO CLIP");
    assert_eq!(line(dim, no), line(None, no));
    assert_eq!(line(off, no), line(off, None));
    assert_ne!(line(None, no), line(dim, None));
}

fn draw_roll(r: &Roll) -> Canvas {
    let mut c = Canvas::new(960, 160);
    let mut p = Pen::new(&mut c);
    p.0.fill(0, 0, W, H, GROUND);
    notes::draw(&mut p, AREA, r);
    c
}

const AREA: Area = Area { x: 122, y: 40, w: 700, h: 90 };

#[test]
fn notes_stay_in_their_place() {
    let far = |pitch, start, length| Note { pitch, start, length, velocity: 100., ..Note::default() };
    let odd = [far(0, -5., 100.), far(127, 15.99, 9.), far(60, 3., 0.), far(60, f64::NAN, 1.), far(61, 1., f64::INFINITY)];
    for r in [roll(), Roll { notes: odd.to_vec(), ..roll() }, Roll { to: 1000., ..roll() }] {
        let c = draw_roll(&r);
        for y in 0..160 {
            for x in 0..960 {
                let inside = (AREA.x..AREA.x + AREA.w).contains(&x) && (AREA.y..AREA.y + AREA.h).contains(&y);
                assert!(inside || c.get(x, y) == GROUND, "{x}, {y}");
            }
        }
    }
}

#[test]
fn each_note_can_be_seen() {
    let base = roll();
    for i in 0..base.notes.len() {
        let mut less = base.clone();
        less.notes.remove(i);
        assert!(draw_roll(&less).pixels() != draw_roll(&base).pixels(), "{i}");
    }
    assert!(draw_roll(&Roll { picked: vec![], ..base.clone() }).pixels() != draw_roll(&base).pixels());
    // nothing to show, and odd parts
    for r in [Roll::default(), Roll { to: 0., ..roll() }, Roll { to: f64::NAN, ..roll() }, Roll { bar: 0., ..roll() }] {
        draw_roll(&r);
    }
}

/// For people: cargo test pages -- --ignored
#[test]
#[ignore]
fn pages() {
    std::fs::create_dir_all("target/pages").unwrap();
    for (file, v) in [
        ("mix", mix(8, "1-Serum 2")),
        ("mix-long", mix(8, LONG)),
        ("mix-three", mix(3, "3-Audio")),
        ("device", device(8, "Filter 1 Freq")),
        ("device-long", device(8, LONG)),
        ("device-none", device(0, "")),
        ("note", View { note: Some("LIGHTS OFF: PLUG IN ITS POWER SUPPLY"), ..device(8, "Cutoff") }),
        ("rack", rack("Chain 12")),
        ("bank", bank("Filter")),
        ("bank-long", bank(LONG)),
        ("bank-follows", follows(bank("Oscillator A"))),
        ("rack-long", rack(LONG)),
        ("alone", alone("A-Reverb")),
        ("alone-long", alone(LONG)),
        ("setup", real("setup")),
        ("quantize", real("quantize")),
        ("user", view(Body::Say("USER MODE"))),
        ("choices", scale()),
        ("clip-midi", clip(false, false, "")),
        ("clip-audio", clip(true, false, "")),
        ("clip-long", clip(true, false, LONG)),
        ("clip-launch", clip(true, true, "")),
        ("steps", steps("Kick 909", ["100", "1.00", "0 %", "100 %"])),
        ("steps-long", steps(LONG, ["1 - 127", "0.13 - 16.00", "-49 - 49 %", "0 - 100 %"])),
        ("clip-none", no_clip("NO CLIP", "IN SESSION: HOLD SELECT AND TAP A CLIP, OR START ONE ON THIS TRACK")),
        (
            "fixed-length",
            row(
                "FIXED LENGTH",
                "RECORD MAKES A NEW CLIP THIS LONG",
                &["1 Beat", "2 Beats", "1 Bar", "2 Bars", "4 Bars", "8 Bars", "16 Bars", "32 Bars"],
                Some(3),
            ),
        ),
        (
            "convert",
            row(
                "CONVERT",
                "CLIP: Vocals   DRUM PAD: Snare   SIMPLER: Break",
                &["Harmony", "Melody", "Drums", "Simpler", "Drum Rack", "Pad to Track", "Slices to Rack"],
                None,
            ),
        ),
        ("big", View { big: Some((knob("3-Audio VOLUME", "-12.5 dB", 0.6), Some(2))), ..mix(8, "1-Serum 2") }),
        ("big-side", View { big: Some((knob("TEMPO", "120.00 BPM", 0.1), None)), ..device(8, "Cutoff") }),
        ("said", View { said: Some("THE PADS PLAY ONLY MIDI TRACKS".into()), ..mix(8, "1-Serum 2") }),
        ("said-long", View { said: Some("PRESS NOTE, OR ARM WITH SHIFT + RECORD".into()), ..real("quantize") }),
        ("browse", browse(sounds(), 2, "REPLACE Operator", Tone::Care)),
        ("browse-roots", {
            let mut lists = sounds()[..2].to_vec();
            [0, 1, 2, 4].into_iter().for_each(|n| lists[0].lines[n].dim = true);
            browse(lists, 0, "NO MIDI EFFECTS ON A RETURN TRACK", Tone::No)
        }),
        ("browse-loading", browse(sounds(), 2, "LOADING Bass Guitar Long Name of a Preset", Tone::Busy)),
        ("browse-long", browse((0..4).map(|_| list(LONG, "1234/9999", &[LONG; 7], 3)).collect(), 2, LONG, Tone::Plain)),
        ("browse-empty", browse([sounds()[..2].to_vec(), vec![list("Bass", "", &[], 0)]].concat(), 1, "", Tone::Plain)),
        ("browse-track", { view(Body::Browse(BrowseView { choose: true, ..BrowseView::default() })) }),
        ("away", view(Body::Say("LIVE IS NOT THERE"))),
        ("old", view(Body::Say("UPDATE PUSHFORWARD, THEN RESTART LIVE"))),
    ] {
        save(file, &draw(&v));
    }
    save("roll", &draw_roll(&roll()));
    save("roll-one", &draw_roll(&Roll { notes: roll().notes[..1].to_vec(), ..roll() }));
}

fn save(file: &str, c: &Canvas) {
    let to = File::create(format!("target/pages/{file}.png")).unwrap();
    let mut e = png::Encoder::new(BufWriter::new(to), 960, 160);
    e.set_color(png::ColorType::Rgba);
    let bytes: Vec<u8> = c.pixels().iter().flat_map(|p| [p.r, p.g, p.b, p.a]).collect();
    e.write_header().unwrap().write_image_data(&bytes).unwrap();
}

#[test]
fn only_a_device_that_follows_the_push_3_says_so() {
    let words = |locked: bool| {
        let mut v = device(8, "Cutoff");
        let Body::Device(d) = &mut v.body else { unreachable!() };
        d.locked = locked;
        let c = draw(&v);
        (360..480).flat_map(|x| (22..36).map(move |y| (x, y))).filter(|(x, y)| c.get(*x, *y) != GROUND).count()
    };
    assert_eq!(words(true), 0); // the normal case
    assert!(words(false) > 0);
}
