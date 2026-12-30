//! Pads that play the own track.

use super::*;
use crate::lights::light;
use crate::ways::{PADS, Pressure};

fn take(track: usize) -> Value {
    json!({"ns": "play", "cmd": "take", "track": format!("id:{}", TRACK + track), "input": "Push 2 Pads"})
}

fn give() -> Value {
    json!({"ns": "play", "cmd": "give"})
}

fn topics(cmd: &str) -> Value {
    json!({"cmd": cmd, "topics": ["own.play", "scale"]})
}

/// The topic `own.track`. `more`: what it has besides.
pub fn own_track(track: usize, more: Value) -> Value {
    let mut v = json!({"id": TRACK + track, "kind": "midi", "name": format!("{}-Track", track + 1), "color": RED, "devices": []});
    v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    v
}

pub fn major(root: u8) -> Value {
    json!({"supported": true, "root": root, "name": "Major", "intervals": [0, 2, 4, 5, 7, 9, 11], "mode": true})
}

/// The first number of the table, and who hears it.
fn sounds(b: &Bench) -> Option<(u64, Option<u8>)> {
    b.tables.last().and_then(|t| Some((t.owner?, t.notes[0])))
}

impl Bench {
    /// Note was pressed while track 2 is selected on the Push 3. Live did not take it yet: the number of the question.
    fn asking() -> (Self, u64) {
        let mut b = Self::ready();
        b.topic("tracks", selected(2));
        b.topic("own.track", own_track(2, json!({})));
        let sent = b.press_all(Button::Note);
        assert_eq!(sent.iter().map(|s| s.1.clone()).collect::<Vec<_>>(), [topics("subscribe"), take(2)]);
        b.release(Button::Note);
        (b, sent[1].0)
    }

    pub fn keys() -> Self {
        let (mut b, id) = Self::asking();
        b.answer(id, json!({"track": 2, "id": 102}));
        b.topic("scale", major(0));
        b
    }

    /// Note is on, on track 2, and Live has said all but the scale: what was asked meanwhile, and not answered.
    pub fn plays(saved: &Value, more: Value) -> (Self, Vec<(u64, Value)>) {
        let mut b = Self::new(saved).start();
        // it asks at once if Note is on since the last time
        let mut sent = vec![];
        for (topic, data) in [("tracks", selected(2)), ("own.track", own_track(2, more))] {
            sent.extend(b.all(Msg::Live(LiveMsg::Line(json!({"topic": topic, "data": data})))));
        }
        if b.ui.ctx.kept.text("pads") != "note" {
            sent.extend(b.press_all(Button::Note));
            b.release(Button::Note);
        }
        let id = Self::asked(&sent, "take")[0];
        b.answer(id, json!({"track": 2, "id": 102}));
        sent.retain(|s| s.1["ns"] == "notes");
        (b, sent)
    }

    pub fn table(&self) -> &Table {
        self.tables.last().unwrap()
    }

    pub fn said(&self) -> &str {
        self.view.as_ref().unwrap().said.as_deref().unwrap_or_default()
    }

    pub fn let_go(&mut self, col: u8, row: u8) -> Vec<Value> {
        self.press(Input::Pad { col, row, velocity: 0 })
    }
}

#[test]
fn the_pads_play_when_live_has_taken_them() {
    let (mut b, id) = Bench::asking();
    assert_eq!(sounds(&b), None); // Live would not hear it
    assert_eq!(b.pad(0, 7), 0);
    b.answer(id, json!({"track": 2, "id": 102}));
    assert_eq!(sounds(&b), Some((102, Some(36))));
    let t = b.tables.last().unwrap();
    // the scale is not there yet
    assert_eq!((t.notes[1], t.notes[8], t.pressure), (Some(37), Some(41), Pressure::Poly));
}

#[test]
fn the_track_is_ours_from_then_on() {
    let mut b = Bench::keys();
    assert_eq!(b.own["track"], "id:102");
    b.topic("tracks", selected(5));
    assert_eq!(b.wait(10), [] as [Value; 0]);
    assert_eq!(sounds(&b), Some((102, Some(36))));
}

#[test]
fn live_is_told_again_every_2_seconds_and_at_the_end() {
    let mut b = Bench::keys();
    assert_eq!(b.wait(1999), [] as [Value; 0]);
    assert_eq!(b.wait(1), [take(2)]);
    let sent = b.press(Button::Session);
    assert_eq!(sent, [topics("unsubscribe"), give()]);
    assert_eq!(sounds(&b), None);
    assert!(Bench::asked(&b.wait_all(3000), "take").is_empty());
}

/// A page has nothing to do with it.
#[test]
fn it_plays_with_every_page() {
    let mut b = Bench::keys();
    b.press(Button::Device);
    assert_eq!(sounds(&b), Some((102, Some(36))));
}

#[test]
fn notes_end_before_live_gives_the_track_back() {
    for m in [Msg::Unplugged, Msg::Input(Button::Session.into())] {
        let mut b = Bench::keys();
        b.order.clear();
        assert!(b.on(m).contains(&give()));
        assert_eq!(b.order[..2], ["table", "live"]);
        assert_eq!(sounds(&b), None);
    }
}

#[test]
fn without_live_it_is_silent() {
    let mut b = Bench::keys();
    b.live(LiveMsg::Lost);
    assert_eq!(sounds(&b), None);
    // and it comes back by itself, on the track that is selected then
    b.live(LiveMsg::Up("0.7.0".into()));
    let sent = b.all(Msg::Live(LiveMsg::Line(json!({"topic": "tracks", "data": selected(4)}))));
    b.answer(Bench::asked(&sent, "take")[0], json!({"track": 4, "id": 104}));
    assert_eq!(sounds(&b), Some((104, None))); // we do not know what is on it
    b.topic("own.track", own_track(4, json!({})));
    assert_eq!(sounds(&b), Some((104, Some(36))));
    b.topic("tracks", selected(5)); // and stays on it
    assert_eq!(b.wait(10), [] as [Value; 0]);
    assert_eq!(sounds(&b), Some((104, Some(36))));
}

#[test]
fn another_own_track_is_taken_and_the_one_before_ends() {
    let mut b = Bench::keys();
    let sent = b.press_all(Button::Lower(6));
    assert_eq!((sent[0].1.clone(), sounds(&b)), (take(6), None));
    b.answer(sent[0].0, json!({"track": 6, "id": 106}));
    b.topic("own.track", own_track(6, json!({})));
    assert_eq!(sounds(&b), Some((106, Some(36))));
}

#[test]
fn a_track_that_cannot_be_played_says_so_once() {
    let (mut b, id) = Bench::asking();
    b.live(error(id, "wrong_track_kind"));
    assert_eq!(b.view.as_ref().unwrap().said.as_deref(), Some("THE PADS PLAY ONLY MIDI TRACKS"));
    assert_eq!(sounds(&b), None);
    let id = Bench::asked(&b.wait_all(3000), "take")[0];
    assert_eq!(b.view.as_ref().unwrap().said, None);
    b.live(error(id, "wrong_track_kind"));
    assert_eq!(b.view.as_ref().unwrap().said, None);
}

#[test]
fn octaves() {
    let mut b = Bench::keys();
    let before = b.tables.len();
    b.press(Button::Octave(Dir::Up));
    assert_eq!(sounds(&b), Some((102, Some(48))));
    assert_eq!(b.tables.len(), before + 1); // no silence between them
    b.press(Button::Octave(Dir::Down));
    b.press(Button::Octave(Dir::Down));
    assert_eq!(sounds(&b), Some((102, Some(24))));
}

#[test]
fn root_scale_and_pressed_notes_are_lit() {
    let mut b = Bench::plays(&json!({"in_key": "off", "fixed": "on"}), json!({})).0;
    b.topic("scale", major(2));
    // D major. Bottom row: C C# D D# E F F# G
    let row = |b: &Bench, row| (0..8).map(|c| b.pad(c, row)).collect::<Vec<_>>();
    let lit = row(&b, 7);
    assert_eq!(lit.iter().map(|l| *l > 0).collect::<Vec<_>>(), [false, true, true, false, true, false, true, true]);
    assert_eq!(lit[2], dim(nearest(RED)));
    assert!(lit[1] == lit[4] && lit[1] != lit[2]);
    // G is there on the next row too
    b.press(pad(7, 7));
    let green = b.pad(7, 7);
    assert!(green != lit[7] && b.pad(2, 6) == green);
    b.press(Input::Pad { col: 7, row: 7, velocity: 0 });
    assert_eq!(row(&b, 7), lit);
}

/// All pads at full light make a Push 2 fall off the USB port.
#[test]
fn it_stays_dim() {
    let b = Bench::keys();
    let l = b.lights.as_ref().unwrap();
    let (all, full) = (l.pads.iter().map(|p| light(*p)).sum::<u32>(), 64 * 3 * 255);
    assert!(all > 0 && all < full / 8, "{all} of {full}");
}

#[test]
fn the_mode_and_the_octave_are_kept() {
    let mut b = Bench::keys();
    b.press(Button::Octave(Dir::Up));
    let last = b.saved.last().unwrap().clone();
    assert_eq!(last, json!({"page": "mix", "track": 0, "scene": 0, "knobs": 0, "pads": "note", "octave": 4}));
    let mut b = Bench::new(&last).start();
    let sent = b.all(Msg::Live(LiveMsg::Line(json!({"topic": "tracks", "data": selected(1)}))));
    b.answer(Bench::asked(&sent, "take")[0], json!({"track": 1, "id": 101}));
    b.topic("own.track", own_track(1, json!({})));
    assert_eq!(sounds(&b), Some((101, Some(48))));
    b.press(Button::Session);
    assert!(b.saved.last().unwrap()["pads"].is_null());
}

#[test]
fn arrows_and_scene_buttons_start_no_clip() {
    let mut b = Bench::keys();
    for i in [PAD, Button::Scene(0).into(), Button::Arrow(Dir::Down).into()] {
        assert_eq!(b.press(i), [] as [Value; 0]);
    }
    assert_eq!(b.tables.last().unwrap().notes.len(), PADS);
}
