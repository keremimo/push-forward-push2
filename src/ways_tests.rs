use super::*;
use std::sync::MutexGuard;
use std::sync::atomic::AtomicBool;
use std::thread;

/// Takes down what goes to Live.
#[derive(Default)]
pub struct Log(Mutex<Vec<(u8, [u8; 12])>>);

pub struct Said(Vec<(u8, [u8; 12])>);

impl Said {
    /// Note and velocity.
    pub fn notes(&self) -> Vec<(u8, u8)> {
        self.0.iter().filter(|e| e.0 == kind::NOTE_ON).map(|e| (e.1[1], e.1[2])).collect()
    }

    /// Kind, channel, number, value.
    fn others(&self) -> Vec<(u8, u8, u8, i32)> {
        self.0.iter().filter(|e| e.0 != kind::NOTE_ON).map(|e| (e.0, e.1[0], e.1[4], value(e.1))).collect()
    }
}

impl Sink for Log {
    fn send(&self, kind: u8, data: [u8; 12]) {
        self.0.lock().unwrap().push((kind, data));
    }
}

impl Hands<Log> {
    /// Since the last time.
    pub fn log(&self) -> Said {
        let mut l: MutexGuard<Vec<_>> = self.out.0.lock().unwrap();
        Said(std::mem::take(&mut *l))
    }
}

/// Track 1 hears the pads. Pad n plays note n + 40.
fn table() -> Table {
    Table { owner: Some(1), ..Table::new(std::array::from_fn(|i| Some(i as u8 + 40)), Curve::Even) }
}

pub fn playing() -> Hands<Log> {
    let h = Hands::new(Log::default());
    h.put(table());
    h
}

fn both() -> (Arc<Hands<Log>>, Ear<Log>) {
    let h = Arc::new(playing());
    (h.clone(), Ear::new(h))
}

fn note(pad: u8, velocity: u8) -> [u8; 12] {
    [0, pad + 36, velocity, 0, 0, 0, 0, 0, 0, 0, 0, 0]
}

const ON: u8 = kind::NOTE_ON;
const OFF: u8 = kind::NOTE_OFF;

#[test]
fn a_pad_plays_its_note_and_ends_it() {
    let (h, mut e) = both();
    e.hear(ON, note(3, 77));
    e.hear(OFF, note(3, 0));
    e.hear(ON, note(4, 1));
    e.hear(ON, note(4, 0)); // the other way to say it
    assert_eq!(h.log().notes(), [(43, 77), (43, 0), (44, 1), (44, 0)]);
    // knobs are no pads
    assert!(!e.hear(ON, [0, 5, 127, 0, 0, 0, 0, 0, 0, 0, 0, 0]));
    e.hear(OFF, note(3, 0));
    assert!(h.log().notes().is_empty());
}

#[test]
fn a_note_ends_with_the_number_it_was_started_with() {
    let (h, mut e) = both();
    e.hear(ON, note(3, 77));
    let up = Table { notes: std::array::from_fn(|i| Some(i as u8 + 52)), channel: 5, ..table() };
    h.put(up);
    e.hear(ON, note(4, 77));
    e.hear(OFF, note(3, 0));
    let log = h.log();
    assert_eq!(log.notes(), [(43, 77), (56, 77), (43, 0)]);
    assert_eq!(log.0.iter().map(|l| l.1[0]).collect::<Vec<_>>(), [0, 5, 0]);
    // a table without the note
    h.put(Table { notes: [None; PADS], ..up });
    e.hear(OFF, note(4, 0));
    e.hear(ON, note(4, 9));
    assert_eq!(h.log().notes(), [(56, 0)]);
}

#[test]
fn another_track_or_none_ends_all() {
    for next in [Table { owner: Some(2), ..table() }, Table::silent()] {
        let (h, mut e) = both();
        e.hear(ON, note(3, 77));
        e.hear(ON, note(5, 77));
        h.log();
        h.put(next);
        assert_eq!(h.log().notes(), [(43, 0), (45, 0)]);
        e.hear(OFF, note(3, 0));
        assert!(h.log().notes().is_empty()); // not twice
    }
}

#[test]
fn nothing_sounds_without_a_track() {
    let (h, mut e) = both();
    h.put(Table { owner: None, ..table() });
    h.log();
    e.hear(ON, note(3, 77));
    e.hear(kind::PITCH_BEND, with_value(0, 0, 900));
    e.hear(kind::CONTROLLER, with_value(0, CC_SUSTAIN, 127));
    assert!(h.log().0.is_empty());
}

/// In fourths each note is there more than once.
#[test]
fn the_same_note_on_two_pads_has_one_end_for_each_start() {
    let (h, mut e) = both();
    h.put(Table { notes: [Some(60); PADS], ..table() });
    e.hear(ON, note(0, 10));
    e.hear(ON, note(1, 20));
    e.hear(OFF, note(0, 0));
    assert_eq!(h.log().notes(), [(60, 10), (60, 0), (60, 20)]);
    e.hear(OFF, note(1, 0));
    assert_eq!(h.log().notes(), [(60, 0)]);
}

#[test]
fn how_hard_it_was_hit() {
    let (h, mut e) = both();
    let mut hit = |t: Table, v: u8| {
        h.put(t);
        e.hear(ON, note(0, v));
        e.hear(OFF, note(0, 0));
        h.log().notes()[0].1
    };
    let curve = |c| Table { owner: Some(1), ..Table::new([Some(60); PADS], c) };
    assert_eq!([1, 64, 127].map(|v| hit(table(), v)), [1, 64, 127]);
    assert!(hit(curve(Curve::Soft), 64) > 75 && hit(curve(Curve::Hard), 64) < 50);
    assert_eq!([Curve::Soft, Curve::Hard].map(|c| (hit(curve(c), 1) > 0, hit(curve(c), 127))), [(true, 127); 2]);
    assert_eq!(hit(Table { accent: true, ..table() }, 3), 127);
}

#[test]
fn quiet_pads_only_tell_the_others() {
    let (h, mut e) = both();
    e.hear(ON, note(1, 77));
    h.put(Table { quiet: true, ..table() });
    assert_eq!(h.log().notes(), [(41, 77), (41, 0)]);
    e.hear(ON, note(0, 77));
    e.hear(OFF, note(1, 0)); // from before
    assert!(h.log().notes().is_empty());
}

#[test]
fn pressure_for_each_key_or_for_all() {
    let (h, mut e) = both();
    let one = |v| [0, 36 + 3, v, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    e.hear(kind::KEY_PRESS, one(50)); // it does not sound
    e.hear(ON, note(3, 77));
    h.log();
    assert!(e.hear(kind::KEY_PRESS, one(50))); // the main loop has no work with it
    let log = h.log();
    assert_eq!((log.0[0].0, log.0[0].1[1], log.0[0].1[2], log.0.len()), (kind::KEY_PRESS, 43, 50, 1));
    e.hear(kind::CHANNEL_PRESS, with_value(0, 0, 60)); // the Push 2 did not change yet
    assert!(h.log().0.is_empty());
    h.put(Table { pressure: Pressure::Channel, tell_pressure: true, channel: 2, ..table() });
    assert!(!e.hear(kind::CHANNEL_PRESS, with_value(0, 0, 60)));
    e.hear(kind::KEY_PRESS, one(50));
    e.hear(kind::CHANNEL_PRESS, with_value(0, 0, 0));
    assert_eq!(h.log().others(), [(kind::CHANNEL_PRESS, 2, 0, 60), (kind::CHANNEL_PRESS, 2, 0, 0)]);
}

#[test]
fn the_strip_bends_or_modulates() {
    let (h, mut e) = both();
    assert!(e.hear(kind::PITCH_BEND, with_value(0, 0, -8192)));
    assert!(e.hear(kind::PITCH_BEND, with_value(0, 0, 0)));
    assert_eq!(h.log().others(), [(kind::PITCH_BEND, 0, 0, -8192), (kind::PITCH_BEND, 0, 0, 0)]);
    h.put(Table { strip: Strip::Mod, ..table() });
    e.hear(kind::PITCH_BEND, with_value(0, 0, 500));
    e.hear(kind::CONTROLLER, with_value(0, CC_STRIP, 99));
    assert_eq!(h.log().others(), [(kind::CONTROLLER, 0, CC_STRIP, 99)]);
    h.put(Table { strip: Strip::Off, ..table() });
    assert!(!e.hear(kind::PITCH_BEND, with_value(0, 0, 500))); // it is for page and pads
    assert!(h.log().0.is_empty());
}

#[test]
fn bend_and_pedal_come_back_to_rest() {
    let (h, mut e) = both();
    e.hear(kind::PITCH_BEND, with_value(0, 0, 500));
    e.hear(kind::CONTROLLER, with_value(0, CC_SUSTAIN, 127));
    h.log();
    h.put(Table { strip: Strip::Mod, ..table() });
    e.hear(kind::PITCH_BEND, with_value(0, 0, 0)); // it is another table, but it was bent
    assert_eq!(h.log().others(), [(kind::PITCH_BEND, 0, 0, 0)]);
    h.put(Table::silent());
    assert_eq!(h.log().others(), [(kind::CONTROLLER, 0, CC_SUSTAIN, 0)]);
    h.silence();
    assert!(h.log().0.is_empty());
}

/// The Push 2 itself changes what its strip sends. In the middle of a bend, its way back to rest never comes.
#[test]
fn a_bend_ends_when_the_strip_becomes_another_one() {
    let (h, mut e) = both();
    e.hear(kind::PITCH_BEND, with_value(0, 0, 500));
    h.log();
    h.put(Table { strip: Strip::Mod, ..table() });
    assert_eq!(h.log().others(), [(kind::PITCH_BEND, 0, 0, 0)]);
    // or the finger is gone
    h.put(table());
    e.hear(kind::PITCH_BEND, with_value(0, 0, 500));
    h.log();
    e.hear(OFF, [0, 12, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(h.log().others(), [(kind::PITCH_BEND, 0, 0, 0)]);
}

#[test]
fn pressure_for_all_ends_when_it_becomes_one_for_each_key() {
    let (h, mut e) = both();
    let channel = Table { pressure: Pressure::Channel, ..table() };
    for next in [table(), Table { quiet: true, ..channel }] {
        h.put(channel);
        e.hear(kind::CHANNEL_PRESS, with_value(0, 0, 60));
        h.log();
        h.put(next);
        assert_eq!(h.log().others(), [(kind::CHANNEL_PRESS, 0, 0, 0)]);
    }
}

/// Repeat was switched on: the notes that are held go on as repeated ones.
#[test]
fn held_notes_end_when_the_pads_get_quiet() {
    let (h, mut e) = both();
    e.hear(ON, note(3, 77));
    h.log();
    h.put(Table { quiet: true, ..table() });
    assert_eq!(h.log().notes(), [(43, 0)]);
    e.hear(OFF, note(3, 0));
    assert!(h.log().notes().is_empty());
}

#[test]
fn quiet_pads_send_no_pressure() {
    let (h, mut e) = both();
    h.put(Table { quiet: true, tell_pressure: true, ..table() });
    e.hear(ON, note(3, 77));
    h.start_held(3, 0, 43, 77, Some(1));
    h.log();
    assert!(!e.hear(kind::KEY_PRESS, [0, 36 + 3, 50, 0, 0, 0, 0, 0, 0, 0, 0, 0])); // the main loop needs it
    h.put(Table { quiet: true, pressure: Pressure::Channel, ..table() });
    e.hear(kind::CHANNEL_PRESS, with_value(0, 0, 60));
    assert!(h.log().0.is_empty());
}

#[test]
fn a_repeated_note_ends_with_its_pad_and_never_starts_after_it() {
    let (h, mut e) = both();
    h.put(Table { quiet: true, ..table() });
    e.hear(ON, note(3, 77));
    h.start_held(slot(3, 0), 0, 43, 77, Some(1));
    h.start_held(slot(3, 2), 0, 50, 77, Some(1));
    assert_eq!(h.log().notes(), [(43, 77), (50, 77)]);
    e.hear(OFF, note(3, 0));
    assert_eq!(h.log().notes(), [(43, 0), (50, 0)]);
    h.start_held(slot(3, 0), 0, 43, 77, Some(1)); // the player did not hear of it yet
    h.start_held(slot(3, 2), 0, 50, 77, Some(1));
    assert!(h.log().notes().is_empty());
    // the end of the press was lost
    e.hear(ON, note(3, 77));
    h.silence();
    h.start_held(slot(3, 0), 0, 43, 77, Some(1));
    assert!(h.log().notes().is_empty());
}

#[test]
fn a_chord_starts_and_ends_as_one() {
    let (h, mut e) = both();
    let mut t = Table { notes: [None; PADS], ..table() };
    (t.notes[0], t.more[0]) = (Some(60), [Some(64), Some(67), None]);
    (t.notes[1], t.more[1]) = (Some(64), [Some(67), None, Some(71)]);
    h.put(t);
    e.hear(ON, note(0, 80));
    assert_eq!(h.log().notes(), [(60, 80), (64, 80), (67, 80)]);
    e.hear(kind::KEY_PRESS, [0, 36, 50, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(
        h.log().0.iter().map(|l| (l.0, l.1[1], l.1[2])).collect::<Vec<_>>(),
        [60, 64, 67].map(|n| (kind::KEY_PRESS, n, 50))
    );
    e.hear(ON, note(1, 90)); // two notes are in both
    e.hear(OFF, note(0, 0));
    assert_eq!(h.log().notes(), [(64, 0), (64, 90), (67, 0), (67, 90), (71, 90), (60, 0)]);
    h.put(table()); // another layout
    e.hear(OFF, note(1, 0));
    assert_eq!(h.log().notes(), [(64, 0), (67, 0), (71, 0)]);
}

#[test]
fn some_pads_have_a_velocity_of_their_own() {
    let (h, mut e) = both();
    let mut t = table();
    t.fixed[1] = 24;
    h.put(t);
    e.hear(ON, note(0, 99));
    e.hear(ON, note(1, 99));
    assert_eq!(h.log().notes(), [(40, 99), (41, 24)]);
    h.put(Table { accent: true, ..t });
    e.hear(ON, note(1, 99));
    assert_eq!(h.log().notes()[1], (41, 127));
}

/// Pads and the main loop at the same time, as fast as they can. At the end of all, each note that was started has ended.
#[test]
fn no_note_hangs_whatever_comes_between() {
    let h = Arc::new(playing());
    let stop = Arc::new(AtomicBool::new(false));
    let pads = {
        let (h, stop) = (h.clone(), stop.clone());
        thread::spawn(move || {
            let mut e = Ear::new(h);
            for i in 0..60_000_u32 {
                let pad = (i % 7) as u8;
                e.hear(ON, note(pad, 100));
                if i % 3 != 0 {
                    e.hear(OFF, note(pad, 0));
                }
            }
            stop.store(true, SeqCst);
        })
    };
    let player = {
        let (h, stop) = (h.clone(), stop.clone());
        thread::spawn(move || {
            while !stop.load(SeqCst) {
                h.start(PADS + 1, 0, 42, 90, Some(1));
                h.stop(PADS + 1);
                h.start_held(slot(2, 1), 0, 42, 90, Some(1));
            }
        })
    };
    let mut n = 0_u64;
    while !stop.load(SeqCst) {
        n += 1;
        h.put(Table { owner: [Some(1), None, Some(2)][(n % 3) as usize], quiet: n % 4 == 1, ..table() });
    }
    pads.join().unwrap();
    player.join().unwrap();
    h.put(Table::silent());
    let mut sounds = [false; 128];
    for (n, v) in h.log().notes() {
        sounds[usize::from(n)] = v > 0;
    }
    assert!(sounds.iter().all(|s| !s));
}

/// Does something in the middle of the first note that goes out: what another thread can do then.
#[derive(Default)]
struct Between(Log, Mutex<Option<Box<dyn FnOnce() + Send>>>);

impl Sink for Between {
    fn send(&self, kind: u8, data: [u8; 12]) {
        self.0.send(kind, data);
        let then = self.1.lock().unwrap().take();
        if let Some(then) = then {
            then();
        }
    }
}

impl Hands<Between> {
    fn between(&self, f: impl FnOnce() + Send + 'static) {
        *self.out.1.lock().unwrap() = Some(Box::new(f));
    }

    fn sounding(&self) -> Vec<u8> {
        let all = Said(self.out.0.0.lock().unwrap().clone()).notes();
        let last = |n: &u8| all.iter().rev().find(|e| e.0 == *n).is_some_and(|e| e.1 > 0);
        (0..128).filter(last).collect()
    }
}

/// Repeat comes on after the first note of a chord went out: the ear still has the old table for the second.
#[test]
fn a_chord_ends_when_the_pads_get_quiet_in_the_middle_of_it() {
    let h = Arc::new(Hands::new(Between::default()));
    let mut t = table();
    t.more[0][0] = Some(100);
    h.put(t);
    let (theirs, quiet) = (h.clone(), Table { quiet: true, ..t });
    h.between(move || theirs.put(quiet));
    Ear::new(h.clone()).hear(ON, note(0, 90));
    assert_eq!(h.sounding(), [0; 0]);
}

/// The player starts the note of a held pad, and the pad is let go right before it.
#[test]
fn a_repeated_note_ends_when_its_pad_is_let_go_in_between() {
    let h = Arc::new(Hands::new(Between::default()));
    h.put(Table { quiet: true, ..table() });
    let mut ear = Ear::new(h.clone());
    ear.hear(ON, note(0, 90));
    h.start(PADS, 0, 40, 90, Some(1)); // the same note, so that its end goes out first
    h.between(move || _ = ear.hear(OFF, note(0, 0)));
    h.start_held(0, 0, 40, 90, Some(1));
    h.stop(PADS);
    assert_eq!(h.sounding(), [0; 0]);
}
