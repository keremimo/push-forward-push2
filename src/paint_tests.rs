use super::*;
use crate::ui::{Body, Column, DeviceView, Knob, MixView, Name, View};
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
    View { body, master: Some(knob("", "-3.2 dB", 0.7)), tempo: 120., scene: 0, more: true, note: None }
}

fn mix(columns: usize, text: &str) -> View {
    let modes = ["Volume", "Pan", "Send A", "Send B"].map(String::from).to_vec();
    let column = |i: usize| {
        let k = knob("", ["0.0 dB", "-6.2 dB", "-inf dB", "25L"][i % 4], i as f64 / 7.);
        Column { track: name(text, i), knob: (i != 5).then_some(k) }
    };
    view(Body::Mix(MixView { modes, mode: 0, columns: (0..columns).map(column).collect() }))
}

fn device(knobs: usize, text: &str) -> View {
    let words = ["1.2 kHz", "34 %", "0.0", "Low Pass 24 dB", "-12.5 dB", "On", "Off", "1/16"];
    let knob = |i: usize| knob(if text.is_empty() { "Cutoff" } else { text }, words[i % 8], i as f64 / 7.);
    view(Body::Device(DeviceView {
        devices: if knobs == 0 { vec![] } else { vec!["Serum 2".into(), "EQ Eight".into(), text.into()] },
        picked: (knobs > 0).then_some(1),
        bank: 0,
        banks: knobs.div_ceil(8) * 3,
        none: (knobs == 0).then_some("NOT HERE: RETURN OR MASTER"),
        locked: knobs > 1,
        knobs: (0..knobs).map(knob).collect(),
        tracks: (0..4).map(|i| name("3-Audio", i)).collect(),
    }))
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
    assert!(changed(|m| m.mode = 1));
    assert!(changed(|m| m.columns[3].track.picked = true));
    assert!(changed(|m| m.columns[3].track.mute = true));
    assert!(changed(|m| m.columns[3].track.solo = true));
    assert!(changed(|m| m.columns[3].knob.as_mut().unwrap().at = 0.));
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
        ("away", view(Body::Say("LIVE IS NOT THERE"))),
        ("old", view(Body::Say("UPDATE PUSHFORWARD, THEN RESTART LIVE"))),
    ] {
        let c = draw(&v);
        let to = File::create(format!("target/pages/{file}.png")).unwrap();
        let mut e = png::Encoder::new(BufWriter::new(to), 960, 160);
        e.set_color(png::ColorType::Rgba);
        let bytes: Vec<u8> = c.pixels().iter().flat_map(|p| [p.r, p.g, p.b, p.a]).collect();
        e.write_header().unwrap().write_image_data(&bytes).unwrap();
    }
}
