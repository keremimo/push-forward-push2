//! Made-up pages for the pictures and their tests.

use super::super::notes::Roll;
use crate::model::Note;
use crate::pages;
use crate::pages::browse::{BrowseView, LineView, ListView, PlaceView, Tone};
use crate::pages::choices::{Choice, ChoicesView};
use crate::pages::clip::{ClipView, Tab as ClipTab};
use crate::pages::device::{DeviceView, Tab};
use crate::pages::mix::MixView;
use crate::pages::row::RowView;
use crate::pages::steps::StepsView;
use crate::view::{Body, Knob, Name, View};

pub const LONG: &str = "WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW\
                    WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW";

pub fn name(text: &str, i: usize) -> Name {
    let colors = [0xFF_4032, 0x31_ADFF, 0xFA_DC3B, 0x3C_3C3C, 0xFF_FFFF, 0x62_FF55, 0x1A_2F96, 0xCD_BBE4];
    Name { text: text.into(), color: colors[i % 8], mute: i == 1, solo: i == 2, picked: i == 0 }
}

pub fn knob(name: &str, text: &str, at: f64) -> Knob {
    Knob { name: name.into(), text: text.into(), at, middle: text == "25L", on: true }
}

pub fn view(body: Body) -> View {
    View { body, master: Some(knob("", "-3.2 dB", 0.7)), tempo: 120., scene: 0, big: None, note: None, said: None }
}

pub fn mix(columns: usize, text: &str) -> View {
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

pub fn tab(name: &str) -> Tab {
    Tab { name: name.into(), on: name != "Serum 2", ..Tab::default() }
}

pub fn device(knobs: usize, text: &str) -> View {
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
        bank_name: None,
        none: (knobs == 0).then_some("NO DEVICE"),
        locked: knobs > 1,
        knobs: (0..knobs).map(|i| Some(knob(i))).collect(),
        autos: (0..knobs as u8).map(|i| i % 3).collect(),
        tracks: (0..4).map(|i| name("3-Audio", i)).collect(),
    }))
}

/// Of a rack: its macros, and its chains above.
pub fn rack(text: &str) -> View {
    let mut v = device(8, text);
    let Body::Device(d) = &mut v.body else { unreachable!() };
    let chain = |i: usize| Tab { mute: i == 2, solo: i == 3, color: Some(name("", i).color), ..tab(text) };
    d.row = [tab("< BACK")].into_iter().chain((1..8).map(chain)).collect();
    d.path = ["2-Bass", "Instrument Rack", "Verse and Chorus", "Audio Effect Rack", "Chain 2", text].map(String::from).to_vec();
    (d.before, d.after, d.macros) = (true, true, true);
    v
}

/// A bank with a name, and with a place where nothing is. For the README too.
pub fn bank(name: &str) -> View {
    let mut v = device(8, "");
    let Body::Device(d) = &mut v.body else { unreachable!() };
    let of = [("Filter On", "On"), ("Filter Type", "Low Pass"), ("Filter Freq", "1.2 kHz"), ("Filter Res", "34 %")];
    let of = of.into_iter().chain([("Envelope", "-12 %"), ("", ""), ("Drive", "2.0 dB"), ("Morph", "0 %")]).enumerate();
    d.knobs = of.map(|(i, (n, t))| (!n.is_empty()).then(|| knob(n, t, (i as f64 + 1.) / 9.))).collect();
    (d.autos, d.bank, d.banks, d.bank_name) = (vec![0, 0, 1, 0, 0, 0, 0, 0], 2, 9, Some(name.into()));
    (d.row, d.picked) = (["Arpeggiator", "Operator", "Reverb"].map(tab).to_vec(), Some(1));
    d.path = ["2-Bass", "Operator"].map(String::from).to_vec();
    for (t, text) in d.tracks.iter_mut().zip(["1-Drums", "2-Bass", "3-Keys", "4-Voice"]) {
        t.text = text.into();
    }
    v
}

pub fn alone(text: &str) -> View {
    let mut v = mix(8, text);
    let Body::Mix(m) = &mut v.body else { unreachable!() };
    (m.mode, m.alone, m.more) = (None, Some(text.into()), (true, true));
    m.knobs.iter_mut().flatten().for_each(|k| k.name = text.into());
    v
}

/// This page itself, before Live said anything.
pub fn real(name: &str) -> View {
    let mut ctx = crate::ctx::Ctx::new(&serde_json::Value::Null);
    let page = pages::all(&mut ctx).into_iter().find(|p| p.name() == name).unwrap();
    view(page.body(&ctx))
}

pub fn choices(lists: usize, options: usize, picked: usize, text: &str) -> View {
    let option = |i: usize| if text.is_empty() { i.to_string() } else { text.into() };
    let options: Vec<_> = (0..options).map(option).collect();
    view(Body::Choices(ChoicesView { lists: (0..lists).map(|_| Choice::new("Name", &options, picked)).collect() }))
}

/// The first part with the picture, or how it starts.
pub fn clip(audio: bool, launch: bool, text: &str) -> View {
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
        part: Some((0., 8.)),
        tracks: (0..8).map(|i| name(if text.is_empty() { "3-Audio" } else { text }, i)).collect(),
    }))
}

/// While a step is held.
pub fn steps(title: &str, texts: [&str; 4]) -> View {
    let names = ["Velocity", "Length", "Nudge", "Chance"];
    view(Body::Steps(StepsView {
        title: title.into(),
        place: "17.3.2".into(),
        knobs: names.into_iter().zip(texts).map(|(n, t)| knob(n, t, 0.6)).collect(),
        roll: Roll { from: 0., to: 8., ..roll() },
        whole: (0., 32.),
    }))
}

pub fn no_clip(what: &'static str, hint: &'static str) -> View {
    let v = clip(false, false, "");
    let Body::Clip(c) = v.body else { unreachable!() };
    view(Body::Clip(ClipView { none: Some((what, hint)), knobs: vec![], roll: None, name: String::new(), state: "", ..c }))
}

pub fn row(title: &str, line: &str, options: &[&str], picked: Option<usize>) -> View {
    let options = options.iter().map(|o| o.to_string()).collect();
    view(Body::Row(RowView { title: title.into(), line: line.into(), options, picked }))
}

/// As the SCALE page can be.
pub fn scale() -> View {
    let set = crate::model::Scale { root: 5, name: "Phrygian Dominant".into(), ..Default::default() };
    view(Body::Choices(crate::pages::scale::view(Some(&set), crate::pages::scale::Rows::default())))
}

pub fn list(name: &str, count: &str, lines: &[&str], picked: usize) -> ListView {
    let line = |l: &&str| LineView { text: l.trim_end_matches('>').into(), folder: l.ends_with('>'), dim: false };
    ListView {
        name: name.into(),
        count: count.into(),
        lines: lines.iter().map(line).collect(),
        picked: (!lines.is_empty()).then_some(picked),
        note: lines.is_empty().then_some("EMPTY"),
    }
}

pub fn browse(lists: Vec<ListView>, on: usize, place: &str, tone: Tone) -> View {
    let place = PlaceView { text: place.into(), tone };
    view(Body::Browse(BrowseView { lists, on, choose: false, preview: true, place }))
}

pub fn sounds() -> Vec<ListView> {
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

pub fn roll() -> Roll {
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
