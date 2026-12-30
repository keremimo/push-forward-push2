//! No note may hang. All of it together, as in the program: the pads of the Push 2, the thread that hears them, `Ui`,
//! and the player. Whatever happens while pads are held, at the end each note that started has ended.

use super::notes::{major, own_track};
use super::*;
use crate::player::Player;
use crate::ways::tests::Log;
use crate::ways::{Ear, Hands};
use push_midi::kind::NOTE_ON;
use std::collections::BTreeSet;
use std::sync::Arc;

struct Rig {
    b: Bench,
    hands: Arc<Hands<Log>>,
    ear: Ear<Log>,
    player: Player,
    sounds: BTreeSet<u8>,
    starts: usize,
}

impl Rig {
    fn new(mut b: Bench) -> Self {
        b.topic("scale", major(0));
        b.topic("own.play", json!({"playing": true, "beat": 4.0, "tempo": 120.0, "pos": null}));
        let hands = Arc::new(Hands::new(Log::default()));
        let ear = Ear::new(hands.clone());
        let mut r = Self { b, hands, ear, player: Player::default(), sounds: BTreeSet::new(), starts: 0 };
        r.on(Msg::Tick);
        r
    }

    fn on(&mut self, m: Msg) {
        self.b.on(m);
        self.pass_on();
    }

    fn pass_on(&mut self) {
        for t in std::mem::take(&mut self.b.tables) {
            self.hands.put(t);
        }
        for p in std::mem::take(&mut self.b.parts) {
            self.player.put(p);
        }
        self.player.run(self.b.now, &self.hands);
        self.listen();
    }

    fn listen(&mut self) {
        for (note, velocity) in self.hands.log().notes() {
            if velocity > 0 {
                self.sounds.insert(note);
                self.starts += 1;
            } else {
                self.sounds.remove(&note);
            }
        }
    }

    fn pad(&mut self, col: u8, row: u8, velocity: u8) {
        self.ear.hear(NOTE_ON, [0, 36 + (7 - row) * 8 + col, velocity, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        self.on(Msg::Input(Input::Pad { col, row, velocity }));
    }

    fn press(&mut self, b: Button) {
        self.on(Msg::Input(b.into()));
        self.on(Msg::Input(Input::Release(b)));
    }

    /// The player as in its thread.
    fn wait(&mut self, ms: u64) {
        for _ in 0..ms {
            self.b.now += Duration::from_millis(1);
            self.player.run(self.b.now, &self.hands);
        }
        self.listen();
    }

    fn topic(&mut self, name: &str, data: Value) {
        self.on(Msg::Live(LiveMsg::Line(json!({"topic": name, "data": data}))));
    }
}

/// Two of them are the same note.
const HELD: [(u8, u8); 4] = [(3, 7), (0, 6), (1, 5), (2, 7)];

type Act = (&'static str, bool, fn(&mut Rig));

/// What can happen while pads are held. True: from then on nothing may sound.
const ACTS: [Act; 21] = [
    ("nothing", false, |_| {}),
    ("layout", false, |r| r.press(Button::Layout)),
    ("octave", false, |r| r.press(Button::Octave(Dir::Up))),
    ("root", false, |r| {
        r.press(Button::Scale);
        r.press(Button::Lower(0));
    }),
    ("in key", false, |r| {
        r.press(Button::Scale);
        r.press(Button::Lower(2));
    }),
    ("repeat", false, |r| r.press(Button::Repeat)),
    ("repeat twice", false, |r| {
        r.press(Button::Repeat);
        r.wait(130);
        r.press(Button::Repeat);
    }),
    ("accent", false, |r| r.press(Button::Accent)),
    ("grid", false, |r| r.press(Button::Scene(1))),
    ("a held button that makes drums silent", false, |r| r.on(Msg::Input(Button::Mute.into()))),
    ("live stops", false, |r| r.topic("own.play", json!({"playing": false, "beat": 4.5, "tempo": 120.0, "pos": null}))),
    ("the devices are others", false, |r| r.topic("own.track", own_track(2, json!({"drum_rack": 70})))),
    ("track", true, |r| r.press(Button::Lower(6))),
    ("arrow", true, |r| r.press(Button::Arrow(Dir::Left))),
    ("mode", true, |r| r.press(Button::Session)),
    ("the track is deleted", true, |r| {
        r.topic("tracks", selected(5));
        r.topic("own.track", Value::Null);
    }),
    ("the track has no notes any more", true, |r| r.topic("own.track", own_track(2, json!({"kind": "audio"})))),
    ("user mode", true, |r| r.press(Button::User)),
    ("a track with the browser open", true, |r| {
        r.press(Button::Browse);
        r.press(Button::Arrow(Dir::Left));
        r.press(Button::Mix);
        r.press(Button::Lower(6));
    }),
    ("live is gone", true, |r| r.on(Msg::Live(LiveMsg::Lost))),
    ("unplugged, or the end", true, |r| r.on(Msg::Unplugged)),
];

fn benches() -> Vec<(&'static str, Bench)> {
    let make = |saved: Value, more: Value| Bench::plays(&saved, more).0;
    let mut slices = make(json!({}), json!({}));
    let simpler = json!({"devices": [{"id": 6, "name": "Loop", "class": "OriginalSimpler"}]});
    let sent = slices.all(Msg::Live(LiveMsg::Line(json!({"topic": "own.track", "data": own_track(2, simpler)}))));
    slices.answer(Bench::asked(&sent, "slices")[0], json!({"playback_mode": 2, "slices": (0..64).collect::<Vec<_>>()}));
    vec![
        ("keys", make(json!({}), json!({}))),
        ("chords", make(json!({"keys": "chords"}), json!({}))),
        ("drums", make(json!({}), json!({"drum_rack": 77}))),
        ("64", make(json!({"drums": "64"}), json!({"drum_rack": 77}))),
        ("velocities", make(json!({"drums": "velocities"}), json!({"drum_rack": 77}))),
        ("slices", slices),
    ]
}

#[test]
fn whatever_happens_while_pads_are_held() {
    for repeat in [false, true] {
        for (what, silent, act) in ACTS {
            for (layout, b) in benches() {
                let name = format!("{layout}, {what}, repeat {repeat}");
                let mut r = Rig::new(b);
                if repeat {
                    r.press(Button::Repeat);
                }
                HELD.iter().for_each(|(col, row)| r.pad(*col, *row, 90));
                r.wait(130);
                assert!(r.starts > 0, "{name}");
                act(&mut r);
                if silent {
                    assert!(r.sounds.is_empty(), "{name}: {:?}", r.sounds);
                    r.starts = 0;
                    r.wait(300);
                    assert_eq!(r.starts, 0, "{name}: it goes on");
                }
                r.wait(130);
                HELD.iter().for_each(|(col, row)| r.pad(*col, *row, 0));
                assert!(r.sounds.is_empty(), "{name}: {:?}", r.sounds);
                r.starts = 0;
                r.wait(600);
                assert_eq!((r.starts, r.sounds.len()), (0, 0), "{name}: after the end");
            }
        }
    }
}

/// The end of the press comes between the act and all others.
#[test]
fn let_go_before_the_main_loop_knows() {
    let mut r = Rig::new(benches().remove(0).1);
    r.press(Button::Repeat);
    r.pad(3, 7, 90);
    r.wait(130);
    r.ear.hear(NOTE_ON, [0, 36 + 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    r.listen();
    assert!(r.sounds.is_empty());
    r.starts = 0;
    r.wait(500); // the main loop draws a very large picture
    assert_eq!(r.starts, 0);
}
