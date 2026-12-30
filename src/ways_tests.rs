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
    e.hear(ON, note(0, 77));
    assert_eq!(h.log().notes(), [(41, 77)]);
    e.hear(OFF, note(1, 0)); // from before
    assert_eq!(h.log().notes(), [(41, 0)]);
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
            }
        })
    };
    let mut n = 0_u64;
    while !stop.load(SeqCst) {
        n += 1;
        h.put(Table { owner: [Some(1), None, Some(2)][(n % 3) as usize], ..table() });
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
