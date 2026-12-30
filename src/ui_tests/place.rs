//! The browser: where on the track it goes, and what never happens.

use super::browse_load::{LOAD, load_on};
use super::shelf::{Shelf, a_device, file, folder, own};
use super::*;
use crate::pages::browse::Tone;

const STAY: Button = Button::Lower(7);

/// The own device is this one.
fn on(kind: u8, name: &str) -> Shelf {
    Shelf::with(Button::Browse, "midi", &[(7, name, kind)])
}

/// The own device is this one, in a rack.
fn in_a_rack(way: Button, kind: u8, name: &str) -> Shelf {
    let mut s = Shelf::with(way, "midi", &[(6, "Rack", 1)]);
    s.b.ui.ctx.pick_device(41);
    s.b.on(Msg::Tick);
    s.b.topic(
        "own.device",
        json!({"id": 41, "name": name, "type": kind, "path": [{"id": 6, "name": "Rack"}, {"id": 31, "name": "Chain"}], "params": [],
               "parent": {"device_id": 6, "chain_id": 31}, "siblings": [{"id": 41, "name": name, "type": kind, "on": true}]}),
    );
    s
}

/// The synth would be gone, and the track silent.
#[test]
fn only_the_same_kind_takes_the_place_of_a_device() {
    for (kind, name, path, want) in [
        (1, "Operator", &["Instruments", "Analog"][..], "REPLACE Operator"),
        (1, "Operator", &["Sounds", "Bass", "Deep"], "REPLACE Operator"),
        (1, "Operator", &["Samples", "s0.wav"], "REPLACE Operator"),
        (1, "Operator", &["Audio Effects", "Echo"], "ON 1-Track"),
        (1, "Operator", &["Audio Effects", "Reverb", "Hall"], "ON 1-Track"),
        (1, "Operator", &["MIDI Effects", "Arpeggiator"], "ON 1-Track"),
        (1, "Operator", &["Max for Live", "Max Audio Effect", "LFO"], "ON 1-Track"),
        (2, "EQ Eight", &["Audio Effects", "Echo"], "REPLACE EQ Eight"),
        (4, "Chord", &["MIDI Effects", "Arpeggiator"], "REPLACE Chord"),
        // nobody knows what it is
        (1, "Operator", &["Packs", "A", "B", "C", "D", "E"], "MAY REPLACE Operator"),
        (2, "EQ Eight", &["Packs", "A", "B", "C", "D", "E"], "ON 1-Track"),
        (0, "New Thing", &["Audio Effects", "Echo"], "ON 1-Track"),
    ] {
        let mut s = on(kind, name);
        s.walk(path);
        assert_eq!((s.place(), s.page().place.tone == Tone::Care), (want, want.contains("REPLACE")), "{path:?} on {name}");
        s.press(LOAD);
        let want = if want.starts_with("REPLACE") { json!(7) } else { Value::Null };
        assert_eq!(s.sent()[0]["replace"], want, "{path:?} on {name}");
    }
}

#[test]
fn a_plugin_or_a_preset_of_the_user_can_be_anything() {
    for root in ["Plug-Ins", "User Library"] {
        let mut s = on(1, "Operator");
        s.shop.roots.push(folder(root, vec![file("ValhallaRoom")]));
        s.walk(&[root, "ValhallaRoom"]);
        assert_eq!((s.place(), s.page().place.tone), ("MAY REPLACE Operator", Tone::Care), "{root}");
    }
}

#[test]
fn in_a_rack_it_stays_in_the_rack() {
    let place = |kind, path: &[&str]| {
        let mut s = in_a_rack(Button::Browse, kind, "Thing");
        s.walk(path);
        s.press(LOAD);
        let v = s.sent().remove(0);
        ["replace", "after", "before"].into_iter().find(|k| !v[*k].is_null())
    };
    assert_eq!(place(1, &["Audio Effects", "Echo"]), Some("after"));
    assert_eq!(place(1, &["MIDI Effects", "Arpeggiator"]), Some("before")); // behind a synth it hears no notes
    assert_eq!(place(1, &["Instruments", "Analog"]), Some("replace"));
    assert_eq!(place(2, &["Audio Effects", "Echo"]), Some("replace"));
    assert_eq!(place(2, &["Packs", "A", "B", "C", "D", "E"]), Some("after"));
    let mut s = in_a_rack(Button::Browse, 1, "Operator");
    s.walk(&["Audio Effects", "Echo"]);
    assert_eq!(s.place(), "AFTER Operator");
}

/// The names of the folders are in the language of Live.
#[test]
fn a_german_live_has_the_same_kinds() {
    for (i, name, inside, want) in
        [(2, "Instrumente", "Analog", "REPLACE Operator"), (3, "Audioeffekte", "Echo", "ON 1-Track"), (0, "Klaenge", "Bass", "")]
    {
        let mut s = on(1, "Operator");
        s.shop.roots[i].name = name.into();
        s.walk(&[name, inside]);
        assert_eq!(s.place(), want);
    }
    let mut s = Shelf::with(Button::Browse, "audio", &[]);
    s.shop.roots[2].name = "Instrumente".into();
    s.run(300);
    assert!(s.page().lists[0].lines[2].dim);
}

/// With an effect picked, an instrument has one place on a track: that of the old one.
#[test]
fn it_says_which_instrument_goes_away() {
    let mut s = Shelf::with(Button::Browse, "midi", &[(8, "EQ Eight", 2), (7, "Operator", 1)]);
    s.walk(&["Instruments", "Analog"]);
    assert_eq!((s.place(), s.page().place.tone), ("REPLACE Operator", Tone::Care));
    s.press(LOAD);
    assert_eq!(s.sent(), [load_on("Analog", json!({"replace": 7}))]);
}

#[test]
fn a_set_is_not_loaded() {
    let mut s = on(1, "Operator");
    s.shop.roots.push(folder("User Library", vec![file("Song.als")]));
    s.walk(&["User Library", "Song.als"]);
    assert_eq!((s.place(), s.page().place.tone), ("SETS ARE OPENED ON THE PUSH 3", Tone::No));
    assert!(s.page().lists[1].lines[0].dim);
    assert_eq!([LOAD, STAY].map(|b| s.b.button(b.cc())), [0, 0]);
    s.press(LOAD);
    assert_eq!((s.sent().len(), s.b.said().as_str()), (0, "SETS ARE OPENED ON THE PUSH 3"));
}

/// Its rack is 7, and this pad is picked.
fn with_pad(ours: bool, device: Value) -> Shelf {
    let mut s = on(1, "808");
    let mut t = own("midi", &[(7, "808", 1), (8, "EQ", 2)]);
    t["drum_rack"] = 7.into();
    s.b.topic("own.track", t);
    if let Some(id) = device["id"].as_u64() {
        s.b.ui.ctx.pick_device(id);
        s.b.on(Msg::Tick);
    }
    s.b.topic("own.device", device);
    (s.b.ui.ctx.drum_pad, s.b.ui.ctx.drum_pad_ours) = (Some((7, 36)), ours);
    s.shop.roots[1] = folder(
        "Drums",
        vec![
            a_device("Drum Rack", "instrument", &[]),
            a_device("Drum Sampler", "instrument", &["Tight.adv"]),
            file("808 Core Kit.adg"),
            folder("Drum Hits", vec![file("Kick.wav")]),
        ],
    );
    s.shop.roots.push(folder("User Library", vec![file("My Kit.adg"), file("My Kick.adg")]));
    s
}

#[test]
fn a_whole_kit_never_goes_onto_a_pad() {
    let rack = || json!({"id": 7, "name": "808", "type": 1, "path": [], "params": []});
    // the sound of the pad
    let inside = || json!({"id": 41, "name": "Simpler", "type": 1, "params": [], "path": [{"id": 7, "name": "808"}, {"id": 31, "name": "Kick"}]});
    for (path, want) in [
        (&["Drums", "808 Core Kit"][..], "REPLACE 808"),
        (&["Drums", "Drum Rack"], "REPLACE 808"),
        (&["User Library", "My Kit"], "MAY REPLACE 808"),
        (&["User Library", "My Kick"], "ON PAD C1"),
        (&["Drums", "Drum Sampler"], "ON PAD C1"),
        (&["Drums", "Drum Sampler", "Tight"], "ON PAD C1"),
        (&["Drums", "Drum Hits", "Kick.wav"], "ON PAD C1"),
        (&["Audio Effects", "Echo"], "ON PAD C1"),
    ] {
        for device in [rack(), inside()] {
            let mut s = with_pad(true, device);
            s.walk(path);
            assert_eq!(s.place(), want, "{path:?}");
        }
    }
}

/// What Live had selected at the start is no wish of anybody.
#[test]
fn only_a_pad_that_was_picked_here_gets_it() {
    let rack = json!({"id": 7, "name": "808", "type": 1, "path": [], "params": []});
    let mut s = with_pad(false, rack);
    s.walk(&["Audio Effects", "Echo"]);
    assert_eq!(s.place(), "ON 1-Track");
    s.b.ui.ctx.drum_pad_ours = true;
    s.run(25);
    assert_eq!(s.place(), "ON PAD C1");
}

#[test]
fn a_drum_pad_gets_it() {
    let own = |s: &mut Shelf, rack: u64| {
        s.b.topic(
            "own.track",
            json!({"id": TRACK, "kind": "midi", "name": "x", "drum_rack": rack,
                                      "devices": [{"id": 7, "name": "Kit", "type": 1}, {"id": 8, "name": "EQ", "type": 2}]}),
        );
    };
    let mut s = Shelf::new();
    own(&mut s, 7);
    (s.b.ui.ctx.drum_pad, s.b.ui.ctx.drum_pad_ours) = (Some((7, 36)), true);
    s.walk(&["Samples", "s0.wav"]);
    assert_eq!(s.place(), "ON PAD C1");
    s.press(STAY);
    assert_eq!(s.sent(), [load_on("s0.wav", json!({"pad": 36}))]);
    s.done("load_on", Ok(json!({"device_id": 30, "track_id": TRACK})));
    s.run(25);
    s.b.topic(
        "own.device",
        json!({"id": 30, "name": "s0", "type": 1, "params": [], "path": [{"id": 7, "name": "Kit"}, {"id": 9, "name": "s0"}]}),
    );
    assert_eq!(s.place(), "ON PAD C1"); // again there
    // another device is picked, or the pad is of another rack: not the pad
    s.b.ui.ctx.pick_device(8);
    s.run(25);
    s.device(8, "EQ");
    assert_ne!(s.place(), "ON PAD C1");
    s.b.ui.ctx.pick_device(7);
    s.run(25);
    s.device(7, "Kit");
    assert_eq!(s.place(), "ON PAD C1");
    // Shift + Browse: not the pad, and the kit stays
    s.press(Button::Shift);
    s.press(Button::Browse);
    s.b.release(Button::Shift);
    s.run(25);
    assert_eq!(s.place(), "ONLY A KIT REPLACES A DRUM RACK");
    s.press(Button::Browse);
    own(&mut s, 77);
    assert_ne!(s.place(), "ON PAD C1");
}

/// The page says it before the press, and the press does nothing.
fn stays(s: &mut Shelf, why: &str, what: &str) {
    assert_eq!((s.place(), s.page().place.tone), (why, Tone::No), "{what}");
    assert_eq!([LOAD, STAY].map(|b| s.b.button(b.cc())), [0, 0], "{what}");
    for b in [LOAD, STAY] {
        s.press(b);
        s.run(50);
        assert_eq!((s.sent().len(), s.b.said().as_str(), s.is_open()), (0, why, true), "{what}");
    }
}

const SOUNDS: [&[&str]; 5] = [
    &["Drums", "Drum Hits", "Kick.wav"],
    &["Drums", "Drum Sampler"],
    &["Drums", "Drum Sampler", "Tight"],
    &["Samples", "s0.wav"],
    &["Instruments", "Analog"],
];

#[test]
fn only_a_kit_takes_the_place_of_a_kit() {
    let rack = || json!({"id": 7, "name": "808", "type": 1, "path": [], "params": []});
    let eq = || json!({"id": 8, "name": "EQ", "type": 2, "path": [], "params": []});
    for path in SOUNDS {
        let mut s = with_pad(false, rack());
        s.walk(path);
        stays(&mut s, "HIT A PAD FIRST", &format!("{path:?}"));
        s.b.ui.ctx.drum_pad_ours = true;
        s.run(25);
        assert_eq!(s.place(), "ON PAD C1");
        // ours is gone, the next one becomes ours: until Live tells of that one, nothing is loaded
        let mut s = with_pad(false, Value::Null);
        s.walk(path);
        assert_eq!((s.place(), s.page().place.tone, s.b.own["device_id"].clone()), ("...", Tone::No, json!(8)), "{path:?}");
        s.press(LOAD);
        assert_eq!(s.sent().len(), 0);
        // a pad does not help here: Live takes the kit away, whatever effect is picked
        let mut s = with_pad(true, eq());
        s.walk(path);
        stays(&mut s, "ONLY A KIT REPLACES A DRUM RACK", &format!("{path:?}"));
        for device in [rack(), eq()] {
            let mut s = with_pad(true, device);
            s.press(Button::AddDevice);
            s.walk(path);
            stays(&mut s, "ONLY A KIT REPLACES A DRUM RACK", &format!("add {path:?}"));
        }
    }
    for path in [&["Drums", "808 Core Kit"][..], &["Drums", "Drum Rack"]] {
        let mut s = with_pad(false, rack());
        s.walk(path);
        assert_eq!(s.place(), "REPLACE 808");
        s.press(LOAD);
        assert_eq!(s.sent()[0]["replace"], 7);
    }
    // the sound of a pad is no kit
    let sound = json!({"id": 41, "name": "Simpler", "type": 1, "params": [], "path": [{"id": 7, "name": "808"}, {"id": 31, "name": "Kick"}]});
    let mut s = with_pad(false, sound);
    s.walk(SOUNDS[0]);
    assert_eq!(s.place(), "REPLACE Simpler");
}

#[test]
fn a_sample_takes_the_place_of_no_rack() {
    let rack = |device: u64| {
        let mut s = on(1, "Layers");
        let mut t = own("midi", &[(7, "Layers", 1), (8, "EQ", 2)]);
        t["devices"][0]["chains"] = 2.into();
        s.b.topic("own.track", t);
        if device != 7 {
            s.b.ui.ctx.pick_device(device);
            s.run(25);
            s.b.topic("own.device", json!({"id": device, "name": "EQ", "type": 2, "path": [], "params": []}));
        }
        s
    };
    for device in [7, 8] {
        let mut s = rack(device);
        s.walk(&["Samples", "s0.wav"]);
        stays(&mut s, "A SAMPLE REPLACES NO RACK", &device.to_string());
        for path in [&["Instruments", "Analog"][..], &["Sounds", "Bass", "Deep"]] {
            let mut s = rack(device);
            s.walk(path);
            assert_eq!(s.place(), "REPLACE Layers", "{path:?}");
        }
    }
    // a device in the rack is another thing
    let mut s = in_a_rack(Button::Browse, 1, "Simpler");
    s.walk(&["Samples", "s0.wav"]);
    assert_eq!(s.place(), "REPLACE Simpler");
}

/// Its devices, number, name and type, and a plugin is picked.
fn with_plugin(way: Button, devices: &[(u64, &str, u8)]) -> Shelf {
    let mut s = Shelf::with(way, "midi", devices);
    s.shop.roots.push(folder("Plug-Ins 2", vec![file("Thing"), file("Other")]));
    s.walk(&["Plug-Ins 2", "Thing"]);
    s
}

/// Live does not say if it is an instrument. If it is, the old one goes away.
#[test]
fn it_says_which_instrument_may_go_away() {
    let (synth, eq) = ((7, "Operator", 1), (8, "EQ", 2));
    for way in [Button::Browse, Button::AddDevice] {
        for devices in [&[synth, eq][..], &[eq, synth]] {
            let s = with_plugin(way, devices);
            assert_eq!((s.place(), s.page().place.tone), ("MAY REPLACE Operator", Tone::Care), "{way:?}");
            assert_ne!(s.b.button(LOAD.cc()), 0); // it can be loaded
        }
    }
    assert_eq!(with_plugin(Button::Browse, &[eq]).place(), "ON 1-Track");
    assert_eq!(with_plugin(Button::AddDevice, &[eq]).place(), "AFTER EQ");
    // in a rack it is the one beside it
    let mut s = in_a_rack(Button::Browse, 1, "Simpler");
    s.walk(&["Packs", "A", "B", "C", "D", "E"]);
    assert_eq!(s.place(), "MAY REPLACE Simpler");
    // onto a pad: the kit stays
    let mut s = with_pad(true, json!({"id": 7, "name": "808", "type": 1, "path": [], "params": []}));
    s.walk(&["Packs", "A", "B", "C", "D", "E"]);
    assert_eq!(s.place(), "ON PAD C1");
}

#[test]
fn an_instrument_that_went_away_is_named() {
    let (old, eq, new) = ((7, "Operator", 1), (8, "EQ", 2), (30, "Thing", 1));
    const LOADED: &str = "LOADED THING";
    const GONE: &str = "REPLACED OPERATOR: UNDO BRINGS IT BACK";
    for (button, answer, now, want) in [
        (LOAD, json!(30), &[new, eq][..], GONE),
        (STAY, json!(30), &[new, eq], GONE),
        (LOAD, json!(30), &[old, eq, (30, "Thing", 2)], LOADED), // an effect
        (LOAD, json!(30), &[eq, (30, "Thing", 2)], LOADED),      // somebody deleted the old one
        (LOAD, json!(7), &[(7, "Thing", 1), eq], LOADED),        // a preset of the old one
    ] {
        for early in [false, true] {
            let mut s = with_plugin(Button::Browse, &[old, eq]);
            s.press(button);
            if early {
                s.b.topic("own.track", own("midi", now));
            }
            s.done("load_on", Ok(json!({"device_id": answer, "track_id": TRACK, "placed": true})));
            assert_eq!(s.b.said(), LOADED);
            s.run(50);
            s.b.topic("own.track", own("midi", now));
            s.run(50);
            assert_eq!(s.b.said(), want, "{button:?} {now:?} {early}");
        }
    }
    // Live said no, or put it on another track
    for data in [Err("not_loadable"), Ok(json!({"device_id": 30, "track_id": TRACK + 5, "placed": false}))] {
        let mut s = with_plugin(Button::Browse, &[old, eq]);
        s.press(LOAD);
        s.done("load_on", data);
        let said = s.b.said();
        s.b.topic("own.track", own("midi", &[new, eq]));
        s.run(50);
        assert_eq!(s.b.said(), said);
    }
    // much later it is not about this load
    let mut s = with_plugin(Button::Browse, &[old, eq]);
    s.press(LOAD);
    s.done("load_on", Ok(json!({"device_id": 30, "track_id": TRACK, "placed": true})));
    s.b.topic("own.track", own("midi", &[old, eq]));
    s.run(31_000);
    s.b.topic("own.track", own("midi", &[new, eq]));
    s.run(50);
    assert_ne!(s.b.said(), GONE);
}

#[test]
fn an_instrument_that_went_away_in_a_rack_is_named_too() {
    let mut s = in_a_rack(Button::Browse, 1, "Simpler");
    s.walk(&["Packs", "A", "B", "C", "D", "E"]);
    s.press(LOAD);
    s.done("load_on", Ok(json!({"device_id": 42, "track_id": TRACK, "placed": true})));
    s.run(50);
    let now = |chain: u64| {
        json!({"id": 42, "name": "E", "type": 1, "path": [{"id": 6, "name": "Rack"}, {"id": chain, "name": "Chain"}], "params": [],
               "parent": {"device_id": 6, "chain_id": chain}, "siblings": [{"id": 42, "name": "E", "type": 1, "on": true}]})
    };
    s.b.topic("own.device", now(32)); // in another chain: the old one is where it was
    s.run(50);
    assert_eq!(s.b.said(), "LOADED E");
    assert!(!s.is_open() && s.b.ui.ctx.needs_device());
    s.b.topic("own.device", now(31));
    s.run(50);
    assert_eq!(s.b.said(), "REPLACED SIMPLER: UNDO BRINGS IT BACK");
    assert!(!s.b.ui.ctx.needs_device()); // Live need not tell it any more
}
