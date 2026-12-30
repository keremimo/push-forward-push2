use super::*;
use serde_json::json;

#[test]
fn grid_by_scene_and_track() {
    let clip = |id: u64, state: &str| {
        let mut c = json!({"id": id, "name": "x", "color": id, "playing": false, "triggered": false, "recording": false});
        c[state] = true.into();
        c
    };
    // a clip that plays and is started again is both
    let mut again = clip(8, "triggered");
    again["playing"] = true.into();
    let v = json!({
        "track": 30, "scene": 50,
        "tracks": [{"id": 1, "name": "a", "color": 1, "playing": 50, "fired": -1}, {"id": 2, "name": "b", "color": 2}],
        "scenes": [{"id": 3, "name": "", "color": 0}, {"id": 4, "name": "", "color": 0}, {"id": 5}],
        "grid": [[clip(7, "playing"), null], [false, again], [clip(9, "recording"), clip(10, "midi")]],
        "total_tracks": 32, "total_scenes": 53
    });
    let w = window(&v);
    assert_eq!((w.total_tracks, w.total_scenes, w.tracks.len(), w.scenes.len()), (32, 53, 2, 3));
    let at = |track, scene| w.slot(track, scene).and_then(Slot::clip).map(|c| (c.id, c.play));
    assert_eq!((at(30, 50), at(31, 50)), (Some((7, Play::Playing)), None));
    assert_eq!((at(30, 51), at(31, 51)), (None, Some((8, Play::Queued))));
    assert_eq!((at(30, 52), at(31, 52)), (Some((9, Play::Recording)), Some((10, Play::Stopped))));
    assert_eq!((w.slot(31, 50), w.slot(30, 51)), (Some(&Slot::Empty), Some(&Slot::NoStop)));
    for outside in [w.slot(29, 50), w.slot(32, 50), w.slot(30, 49), w.slot(30, 53)] {
        assert_eq!(outside, None);
    }
    assert_eq!((w.column(31).unwrap().id, w.row(52).unwrap().id, w.column(0)), (2, 5, None));
    assert_eq!((w.tracks[0].playing, w.tracks[0].fired), (Some(50), None));
}

fn cutoff() -> Value {
    json!({"id": 12, "i": 3, "name": "Cutoff", "v": 0.5, "min": 0.0, "max": 1.0, "default": 1.0, "display": "  1.2 kHz",
           "quantized": false, "auto": 2, "enabled": false})
}

#[test]
fn a_device_in_a_rack_with_the_way_to_it() {
    let mut whole = cutoff();
    whole["quantized"] = true.into();
    let d = device(&json!({
        "id": 5, "name": "Serum 2", "class": "PluginDevice", "on": true, "track": 4,
        "path": [{"id": 3, "name": "Rack"}, {"id": 4, "name": "A"}], "params": [cutoff(), whole],
        "chains": [{"id": 6, "name": "A", "color": 1, "mute": true, "solo": false, "devices": [{"id": 7, "name": "EQ", "on": false}]}],
        "drums": false, "macros": 8, "parent": {"device_id": 3, "chain_id": 4}, "siblings": [{"id": 5, "name": "Serum 2", "on": true}]
    }))
    .unwrap();
    assert_eq!((d.id, d.name.as_str(), d.on, d.macros, d.parent), (5, "Serum 2", true, 8, Some((3, 4))));
    assert_eq!(d.path, [(3, "Rack".into()), (4, "A".into())]);
    let p = &d.params[0];
    assert_eq!((p.id, p.index, p.name.as_str(), p.text.as_str(), p.enabled), (12, 3, "Cutoff", "1.2 kHz", false));
    assert_eq!((p.default, p.auto, p.whole, d.params[1].whole), (Some(1.), 2, false, true));
    assert_eq!((d.chains[0].id, d.chains[0].mute, d.chains[0].devices[0].on), (6, true, false));
    assert_eq!(d.siblings.len(), 1);
    assert_eq!(device(&json!({"id": 5, "parent": null})).unwrap().parent, None);
    assert_eq!(device(&Value::Null), None);
}

#[test]
fn the_devices_of_the_own_track() {
    let t = own_track(
        &json!({"id": 9, "kind": "midi", "name": "3-Bläser", "playing_slot": 2, "fired_slot": -1, "clip_id": 44, "drum_rack": 1,
        "devices": [{"id": 1, "name": "Bläser", "class": "x", "on": true, "chains": 0, "drums": true}, {}]}),
    )
    .unwrap();
    assert_eq!((t.id, t.name.as_str(), t.playing_slot, t.fired_slot, t.clip), (9, "3-Blaser", Some(2), None, Some(44)));
    assert_eq!(
        t.devices.iter().map(|d| (d.id, d.name.as_str(), d.drums)).collect::<Vec<_>>(),
        [(1, "Blaser", true), (0, "", false)]
    );
    assert_eq!(t.drum_rack, Some(1));
    assert_eq!((own_track(&Value::Null), own_track(&json!({"clip_id": null})).unwrap().clip), (None, None));
}

#[test]
fn a_clip_says_only_what_it_has() {
    let c = clip(&json!({"id": 44, "midi": true, "length": 4.0, "looping": true, "loop_end": 4.0, "signature": [3, 4]})).unwrap();
    assert_eq!((c.id, c.midi, c.loop_end, c.signature, c.warping, c.gain), (44, true, 4., (3, 4), None, None));
    let c = clip(&json!({"id": 44, "midi": false, "warping": true, "gain": 0.4, "gain_text": "0.0 dB", "pitch": -3})).unwrap();
    assert_eq!((c.warping, c.gain, c.gain_text.as_str(), c.pitch), (Some(true), Some(0.4), "0.0 dB", Some(-3.)));
}

/// Live has no end for a clip that it records, and says a number for two years.
#[test]
fn a_clip_that_is_recorded_has_no_end() {
    let c = clip(
        &json!({"id": 1, "recording": true, "length": 63_072_000.0, "loop_start": 8.0, "loop_end": 63_072_000.0, "end": 4.0}),
    )
    .unwrap();
    assert_eq!((c.endless, c.loop_end, c.end, c.length), (true, 8., 4., 0.));
    let c = clip(&json!({"id": 1, "length": 4.0, "loop_end": 4.0, "end": 4.0})).unwrap();
    assert_eq!((c.endless, c.loop_end), (false, 4.));
}

#[test]
fn notes_and_the_place_in_the_clip() {
    let n = notes(&json!({"clip_id": 44, "from": 0, "to": 16, "more": true, "notes": [[7, 60, 0.5, 0.25, 100, false, 0.5], [8, 200, 0, 1, 1]]}))
        .unwrap();
    let first = Note { id: 7, pitch: 60, start: 0.5, length: 0.25, velocity: 100., mute: false, chance: 0.5 };
    assert_eq!((n.clip, n.to, n.more, n.notes), (44, 16., true, vec![first]));
    let p = play(&json!({"playing": true, "beat": 17.5, "tempo": 120.0, "pos": 1.5}));
    assert_eq!(p, PlayPos { playing: true, beat: 17.5, tempo: 120., pos: Some(1.5) });
    assert_eq!(play(&json!({"playing": false, "pos": null})).pos, None);
}
