use super::notes::{Area, Roll};
use super::*;
use crate::model::Note;
use crate::pages;
use crate::pages::browse::{BrowseView, LineView, ListView, PlaceView, Tone};
use crate::pages::choices::{Choice, ChoicesView};
use crate::pages::clip::{ClipView, Tab as ClipTab};
use crate::pages::device::{DeviceView, Tab};
use crate::pages::mix::MixView;
use crate::pages::row::RowView;
use std::fs::File;
use std::io::BufWriter;

fn name(text: &str, i: usize) -> Name {
    let colors = [0xFF_4032, 0x31_ADFF, 0xFA_DC3B, 0x3C_3C3C, 0xFF_FFFF, 0x62_FF55, 0x1A_2F96, 0xCD_BBE4];
    Name { text: text.into(), color: colors[i % 8], mute: i == 1, solo: i == 2, picked: i == 0 }
}

fn knob(name: &str, text: &str, at: f64) -> Knob {
    Knob { name: name.into(), text: text.into(), at, middle: text == "25L", on: true }
}

fn view(body: Body) -> View {
    View { body, master: Some(knob("", "-3.2 dB", 0.7)), tempo: 120., scene: 0, big: None, note: None, said: None }
}

fn mix(columns: usize, text: &str) -> View {
    let modes = ["Volume", "Pan", "Send A", "Send B"].map(String::from).to_vec();
    let k = |i: usize| (i != 5).then(|| knob("", ["0.0 dB", "-6.2 dB", "-inf dB", "25L"][i % 4], i as f64 / 7.));
    view(Body::Mix(MixView {
        modes,
        mode: Some(0),
        returns: (columns > 0).then_some(false),
        alone: None,
        more: (false, false),
        knobs: (0..columns).map(k).collect(),
        tracks: (0..columns).map(|i| name(text, i)).collect(),
    }))
}

fn tab(name: &str) -> Tab {
    Tab { name: name.into(), on: name != "Serum 2", ..Tab::default() }
}

fn device(knobs: usize, text: &str) -> View {
    let words = ["1.2 kHz", "34 %", "0.0", "Low Pass 24 dB", "-12.5 dB", "On", "Off", "1/16"];
    let knob = |i: usize| knob(if text.is_empty() { "Cutoff" } else { text }, words[i % 8], i as f64 / 7.);
    view(Body::Device(DeviceView {
        path: ["2-Bass", "Rack", "Chain 2", text].map(String::from).to_vec(),
        row: if knobs == 0 { vec![] } else { ["Serum 2", "EQ Eight", text].map(tab).to_vec() },
        picked: (knobs > 0).then_some(1),
        before: false,
        after: false,
        macros: false,
        bank: 0,
        banks: knobs.div_ceil(8) * 3,
        none: (knobs == 0).then_some("NO DEVICE"),
        locked: knobs > 1,
        knobs: (0..knobs).map(knob).collect(),
        autos: (0..knobs as u8).map(|i| i % 3).collect(),
        tracks: (0..4).map(|i| name("3-Audio", i)).collect(),
    }))
}

/// Of a rack: its macros, and its chains above.
fn rack(text: &str) -> View {
    let mut v = device(8, text);
    let Body::Device(d) = &mut v.body else { unreachable!() };
    let chain = |i: usize| Tab { mute: i == 2, solo: i == 3, color: Some(name("", i).color), ..tab(text) };
    d.row = [tab("< BACK")].into_iter().chain((1..8).map(chain)).collect();
    d.path = ["2-Bass", "Instrument Rack", "Verse and Chorus", "Audio Effect Rack", "Chain 2", text].map(String::from).to_vec();
    (d.before, d.after, d.macros) = (true, true, true);
    v
}

/// For the README.
fn eq() -> View {
    let mut v = device(8, "");
    let Body::Device(d) = &mut v.body else { unreachable!() };
    let names = ["1 Filter On", "1 Type", "1 Frequency", "1 Gain", "1 Resonance", "2 Filter On", "2 Type", "2 Frequency"];
    let words = ["On", "Low Cut 12dB", "120 Hz", "0.0 dB", "0.71", "On", "Bell", "850 Hz"];
    for (i, k) in d.knobs.iter_mut().enumerate() {
        (k.name, k.text) = (names[i].into(), words[i].into());
    }
    d.autos = vec![0, 0, 1, 0, 0, 0, 0, 0];
    d.row = ["< BACK", "Serum 2", "EQ Eight", "Reverb"].map(tab).to_vec();
    d.path = ["2-Bass", "Rack", "Chain 2", "EQ Eight"].map(String::from).to_vec();
    d.picked = Some(2);
    for (t, text) in d.tracks.iter_mut().zip(["1-Drums", "2-Bass", "3-Keys", "4-Voice"]) {
        t.text = text.into();
    }
    v
}

fn alone(text: &str) -> View {
    let mut v = mix(8, text);
    let Body::Mix(m) = &mut v.body else { unreachable!() };
    (m.mode, m.alone, m.more) = (None, Some(text.into()), (true, true));
    m.knobs.iter_mut().flatten().for_each(|k| k.name = text.into());
    v
}

fn setup() -> View {
    let mut ctx = crate::ctx::Ctx::new(&serde_json::Value::Null);
    let page = pages::all(&mut ctx).into_iter().find(|p| p.name() == "setup").unwrap();
    view(page.body(&ctx))
}

fn choices(lists: usize, options: usize, picked: usize, text: &str) -> View {
    let option = |i: usize| if text.is_empty() { i.to_string() } else { text.into() };
    let options: Vec<_> = (0..options).map(option).collect();
    view(Body::Choices(ChoicesView { lists: (0..lists).map(|_| Choice::new("Name", &options, picked)).collect() }))
}

/// The first part with the picture, or how it starts.
fn clip(audio: bool, launch: bool, text: &str) -> View {
    let (loop_on, legato) = (Some(ClipTab::Switch("Loop", true)), Some(ClipTab::Switch("Legato", false)));
    let warp = Some(ClipTab::Switch("Warp", true)).filter(|_| audio);
    let front = [Some(ClipTab::Part("Clip", !launch)), Some(ClipTab::Part("Launch", launch))];
    let back = if launch { [None, None, legato, None, None, None] } else { [loop_on, None, None, None, None, warp] };
    let place = [("Start", "1.1.1"), ("End", "129.1.1"), ("Loop Start", "-1.4.1"), ("Loop Length", "128.0.0")];
    let of = match (audio, launch) {
        (true, false) => vec![("Gain", "-12.5 dB"), ("Pitch", "+12 st"), ("Fine", "-50 ct"), ("Warp Mode", "Complex Pro")],
        (false, false) => vec![("Transpose", "+3 st"), ("Velocity", "113")],
        _ => vec![("Launch", "Trigger"), ("Quantization", "Global"), ("Legato", "Off"), ("Color", "Magenta")],
    };
    let k =
        |(n, t): (&str, &str)| Some(knob(if text.is_empty() { n } else { text }, if text.is_empty() { t } else { text }, 0.4));
    let knobs = if launch {
        [None, None].into_iter().chain(of.into_iter().map(k)).collect()
    } else {
        place.into_iter().chain(of).map(k).collect()
    };
    let notes = if audio { vec![] } else { roll().notes };
    view(Body::Clip(ClipView {
        tabs: front.into_iter().chain(back).collect(),
        name: if text.is_empty() { "Bass 1".into() } else { text.into() },
        color: 0x31_ADFF,
        state: "OVERDUB",
        none: None,
        knobs,
        roll: (!launch).then(|| Roll { notes, picked: vec![], ..roll() }),
        marks: (0., 15.),
        tracks: (0..8).map(|i| name(if text.is_empty() { "3-Audio" } else { text }, i)).collect(),
    }))
}

fn no_clip(what: &'static str, hint: &'static str) -> View {
    let v = clip(false, false, "");
    let Body::Clip(c) = v.body else { unreachable!() };
    view(Body::Clip(ClipView { none: Some((what, hint)), knobs: vec![], roll: None, name: String::new(), state: "", ..c }))
}

fn row(title: &str, line: &str, options: &[&str], picked: Option<usize>) -> View {
    let options = options.iter().map(|o| o.to_string()).collect();
    view(Body::Row(RowView { title: title.into(), line: line.into(), options, picked }))
}

/// As the SCALE page can be.
fn scale() -> View {
    let roots = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    let scales = ["Major", "Minor", "Dorian", "Mixolydian", "Lydian", "Phrygian", "Locrian", "Whole Tone"];
    view(Body::Choices(ChoicesView {
        lists: vec![
            Choice::new("Root", &roots, 5),
            Choice::new("Scale", &scales, 1),
            Choice::switch("In Key", true),
            Choice::switch("Fixed", false),
            Choice::new("Layout", &["Fourths", "Thirds", "Sequent"], 0),
        ],
    }))
}

fn list(name: &str, count: &str, lines: &[&str], picked: usize) -> ListView {
    let line = |l: &&str| LineView { text: l.trim_end_matches('>').into(), folder: l.ends_with('>'), dim: false };
    ListView {
        name: name.into(),
        count: count.into(),
        lines: lines.iter().map(line).collect(),
        picked: (!lines.is_empty()).then_some(picked),
        note: lines.is_empty().then_some("EMPTY"),
    }
}

fn browse(lists: Vec<ListView>, on: usize, place: &str, tone: Tone) -> View {
    let place = PlaceView { text: place.into(), tone };
    view(Body::Browse(BrowseView { lists, on, choose: false, preview: true, place }))
}

fn sounds() -> Vec<ListView> {
    let roots = ["Sounds>", "Drums>", "Instruments>", "Audio Effects>", "MIDI Effects>", "Max for Live>", "Plug-Ins>"];
    let bass = ["Acid Reso Bass", "Analog Bass 1", "Basic Sub Sine", "Bass Guitar Long Name of a Preset", "Deep", "Dub", "Fat"];
    vec![
        list("BROWSE", "1/14", &roots, 0),
        list(
            "Sounds",
            "3/17",
            &["Ambient & Evolving>", "Bass>", "Brass>", "Guitar & Plucked>", "Mallets>", "Pad>", "Piano & Keys>"],
            1,
        ),
        list("Bass", "4/212", &bass, 3),
    ]
}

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

const LONG: &str = "WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW\
                    WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW";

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

fn roll() -> Roll {
    let note = |i: usize| Note {
        id: i as u64,
        pitch: [60, 63, 67, 70, 72, 48][i % 6],
        start: i as f64 * 0.5,
        length: if i % 6 == 5 { 2. } else { 0.4 },
        velocity: [127., 90., 40.][i % 3],
        mute: i == 7,
        chance: 1.,
    };
    Roll {
        from: 0.,
        to: 16.,
        notes: (0..32).map(note).collect(),
        picked: vec![4],
        color: 0x31_ADFF,
        looped: Some((0., 8.)),
        at: Some(5.3),
        bar: 4.,
    }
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
        ("eq", eq()),
        ("rack-long", rack(LONG)),
        ("alone", alone("A-Reverb")),
        ("alone-long", alone(LONG)),
        ("setup", setup()),
        ("user", view(Body::Say("USER MODE"))),
        ("choices", scale()),
        ("clip-midi", clip(false, false, "")),
        ("clip-audio", clip(true, false, "")),
        ("clip-long", clip(true, false, LONG)),
        ("clip-launch", clip(true, true, "")),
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
