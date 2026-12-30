//! Plays notes in time, for Repeat: a list of them, once or again and again, on Live's beat. In a thread of its own, for
//! the main loop is too slow and too busy for that.

use crate::clock::Line;
use crate::ways::{Hands, PADS, PLAYER, Sink};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// Seconds. A note that is later than that is left out: too late is worse than not at all.
const LATE: f64 = 0.03;
/// Beats. The clock is put right a bit now and then. More than this back is a jump of Live.
const BACK: f64 = 0.1;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cue {
    /// From the start of the song, or of the pattern.
    pub beat: f64,
    pub note: u8,
    pub velocity: u8,
    /// In beats.
    pub length: f64,
    /// From `ways::slot`: a pad that is held plays it, and it ends at once when the pad is let go.
    pub slot: Option<usize>,
}

/// What shall be played.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Score {
    pub cues: Vec<Cue>,
    /// All of it again after so many beats, on the beats of the song that this divides. None: once.
    pub every: Option<f64>,
}

/// And for whom, and when.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    pub(crate) owner: Option<u64>,
    pub(crate) channel: u8,
    pub score: Score,
    /// None: Live does not play, so it is silent.
    pub line: Option<Line>,
}

struct Sound {
    slot: usize,
    note: u8,
    ends: Duration,
}

pub struct Player {
    part: Part,
    /// By note: up to this beat all is done. None: it is new.
    done: [Option<f64>; 128],
    sounds: Vec<Sound>,
}

impl Default for Player {
    fn default() -> Self {
        Self { part: Part::default(), done: [None; 128], sounds: vec![] }
    }
}

impl Player {
    pub fn put(&mut self, part: Part) {
        if part.owner != self.part.owner {
            self.done = [None; 128];
        }
        self.part = part;
    }

    /// Plays what is due. Then: when it has to be called again. None: not before the next part.
    pub fn run<S: Sink>(&mut self, now: Duration, hands: &Hands<S>) -> Option<Duration> {
        let Some(line) = self.part.line.filter(|_| self.part.owner.is_some()) else {
            self.silence(hands);
            return None;
        };
        let mut there = [false; 128];
        self.part.score.cues.iter().for_each(|c| there[usize::from(c.note & 127)] = true);
        self.sounds.retain(|s| {
            let stays = there[usize::from(s.note & 127)] && s.ends > now;
            if !stays {
                hands.stop(s.slot);
            }
            stays
        });
        let beat = line.beat(now);
        let late = LATE * line.tempo / 60.;
        let mut next: Option<f64> = None;
        let mut due = vec![];
        for cue in &self.part.score.cues {
            let from = match self.done[usize::from(cue.note & 127)].filter(|d| *d < beat + BACK) {
                Some(done) => done.max(beat - late),
                // a finger that is late, but not so late that the next one comes right behind it
                None if cue.slot.is_some() => beat - late.min(cue.length / 4.),
                None => beat - late,
            };
            let mut at = after(cue.beat, self.part.score.every, from);
            while let Some(b) = at.filter(|b| *b <= beat) {
                due.push(*cue);
                at = after(cue.beat, self.part.score.every, b);
            }
            next = [next, at].into_iter().flatten().reduce(f64::min);
        }
        for (done, there) in self.done.iter_mut().zip(there) {
            // done until now, but a small step back of the clock is none
            *done = there.then(|| done.filter(|d| *d < beat + BACK).map_or(beat, |d| d.max(beat)));
        }
        for cue in due {
            self.start(cue, &line, now, hands);
        }
        let cue = next.map(|b| line.when(b).max(now + Duration::from_micros(100)));
        self.sounds.iter().map(|s| s.ends).chain(cue).min()
    }

    fn start<S: Sink>(&mut self, cue: Cue, line: &Line, now: Duration, hands: &Hands<S>) {
        // that of the pad, a free one, else the one that ends first
        let ends = |slot: usize| self.sounds.iter().find(|s| s.slot == slot).map(|s| s.ends);
        let slot = cue.slot.unwrap_or_else(|| (PADS..PADS + PLAYER).min_by_key(|s| ends(*s)).unwrap_or(PADS));
        self.sounds.retain(|s| s.slot != slot);
        let length = Duration::try_from_secs_f64((cue.length * 60. / line.tempo).max(0.001)).unwrap_or(Duration::ZERO);
        self.sounds.push(Sound { slot, note: cue.note, ends: now + length });
        if cue.slot.is_some() {
            hands.start_held(slot, self.part.channel, cue.note, cue.velocity, self.part.owner);
        } else {
            hands.start(slot, self.part.channel, cue.note, cue.velocity, self.part.owner);
        }
    }

    fn silence<S: Sink>(&mut self, hands: &Hands<S>) {
        self.done = [None; 128];
        self.sounds.drain(..).for_each(|s| hands.stop(s.slot));
    }
}

/// The first time after `from` that a note at `beat` comes.
fn after(beat: f64, every: Option<f64>, from: f64) -> Option<f64> {
    match every.filter(|e| *e > 0.001) {
        None => Some(beat).filter(|b| *b > from),
        Some(every) => {
            let n = ((from - beat) / every).floor() + 1.;
            let at = beat + n * every;
            Some(if at > from { at } else { at + every }) // rounding
        }
    }
}

/// The thread. Ends with the other side. `start`: time 0 of all times.
pub fn play<S: Sink>(parts: &Receiver<Part>, hands: &Arc<Hands<S>>, start: Instant) {
    let mut p = Player::default();
    let mut next = None;
    loop {
        let part = match next {
            None => parts.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(at) => parts.recv_timeout(Duration::saturating_sub(at, start.elapsed())),
        };
        match part {
            Ok(part) => p.put(part),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return p.silence(hands),
        }
        next = p.run(start.elapsed(), hands);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ways::tests::{Log, playing};
    use crate::ways::{Curve, Ear, Table};

    const fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    /// 120 BPM: half a second a beat. Beat 0 is at 0 ms.
    const LINE: Line = Line { at: ms(0), beat: 0., tempo: 120. };

    fn part(cues: &[(f64, u8)], every: Option<f64>) -> Part {
        let cues =
            cues.iter().map(|(beat, note)| Cue { beat: *beat, note: *note, velocity: 90, length: 0.2, slot: None }).collect();
        Part { owner: Some(1), channel: 0, score: Score { cues, every }, line: Some(LINE) }
    }

    /// Runs it as its thread does, from `from` to `to`. When and what went out.
    fn run(p: &mut Player, h: &Hands<Log>, from: u64, to: u64) -> Vec<(u64, u8, u8)> {
        let (mut now, mut out) = (ms(from), vec![]);
        while now <= ms(to) {
            let next = p.run(now, h);
            out.extend(h.log().notes().into_iter().map(|(n, v)| (now.as_micros().div_ceil(1000) as u64, n, v)));
            match next {
                Some(at) => {
                    assert!(at > now, "it would never sleep");
                    now = at;
                }
                None => break,
            }
        }
        out
    }

    #[test]
    fn a_list_is_played_once_and_each_note_ends() {
        let h = playing();
        let mut p = Player::default();
        p.put(part(&[(1., 60), (1.5, 62), (0.5, 50)], None));
        // beat 0.5 is long gone
        assert_eq!(run(&mut p, &h, 400, 5000), [(500, 60, 90), (600, 60, 0), (750, 62, 90), (850, 62, 0)]);
    }

    #[test]
    fn a_pattern_goes_on_and_a_chord_is_one_moment() {
        let h = playing();
        let mut p = Player::default();
        p.put(part(&[(0., 60), (0., 64)], Some(0.5)));
        let out = run(&mut p, &h, 0, 600);
        let starts: Vec<_> = out.iter().filter(|n| n.2 > 0).map(|n| (n.0, n.1)).collect();
        assert_eq!(starts, [(0, 60), (0, 64), (250, 60), (250, 64), (500, 60), (500, 64)]);
        assert_eq!(out.iter().filter(|n| n.2 == 0).count(), 6);
    }

    #[test]
    fn a_new_part_in_the_middle_plays_nothing_two_times() {
        let h = playing();
        let mut p = Player::default();
        p.put(part(&[(0., 60)], Some(0.5)));
        run(&mut p, &h, 240, 250);
        let mut next = part(&[(0., 60)], Some(0.5));
        next.line = Some(Line { beat: -0.01, ..LINE }); // the clock was put right: that note is to come again
        p.put(next);
        p.run(ms(251), &h); // something else woke it up
        let out = run(&mut p, &h, 251, 520);
        assert_eq!(out.iter().filter(|n| n.2 > 0).map(|n| n.0).collect::<Vec<_>>(), [505]);
    }

    #[test]
    fn it_follows_when_live_jumps() {
        let h = playing();
        let mut p = Player::default();
        p.put(part(&[(0., 60), (8., 61)], None));
        assert_eq!(run(&mut p, &h, 3990, 4110), [(4000, 61, 90), (4100, 61, 0)]);
        let mut back = part(&[(0., 60), (8., 61)], None);
        back.line = Some(Line { at: ms(4200), beat: 0., tempo: 120. });
        p.put(back);
        assert_eq!(run(&mut p, &h, 4201, 4400), [(4201, 60, 90), (4301, 60, 0)]);
    }

    #[test]
    fn a_note_that_would_be_late_is_left_out() {
        let h = playing();
        let mut p = Player::default();
        p.put(part(&[(0., 60)], Some(0.5)));
        run(&mut p, &h, 0, 10);
        // the thread had no processor for a second: 4 notes are missing, none comes in a heap
        p.run(ms(1100), &h);
        assert_eq!(h.log().notes(), [(60, 0)]);
    }

    /// As Repeat makes it: a sixteenth, again and again, for pads that are held.
    fn repeat(pads: &[(usize, u8)]) -> Part {
        let cue = |(pad, note): &(usize, u8)| Cue { beat: 0., note: *note, velocity: 90, length: 0.2, slot: Some(*pad) };
        Part { score: Score { cues: pads.iter().map(cue).collect(), every: Some(0.25) }, ..part(&[], None) }
    }

    /// Pads in the way that the Push 2 says it.
    fn ear() -> (Arc<Hands<Log>>, impl FnMut(u8, bool)) {
        let h = Arc::new(playing());
        h.put(Table { quiet: true, owner: Some(1), ..Table::new([Some(60); PADS], Curve::Even) });
        let mut e = Ear::new(h.clone());
        (h, move |pad, down| _ = e.hear(push_midi::kind::NOTE_ON, [0, 36 + pad, u8::from(down) * 99, 0, 0, 0, 0, 0, 0, 0, 0, 0]))
    }

    #[test]
    fn a_held_note_starts_on_the_grid_and_ends_with_the_pad() {
        let (h, mut hit) = ear();
        let mut p = Player::default();
        hit(3, true);
        p.put(repeat(&[(3, 60)]));
        assert_eq!(run(&mut p, &h, 60, 260), [(125, 60, 90), (225, 60, 0), (250, 60, 90)]);
        hit(3, false);
        assert_eq!(h.log().notes(), [(60, 0)]); // at once, though the player knows nothing yet
        assert_eq!(run(&mut p, &h, 260, 600), []);
        p.put(Part::default());
        assert_eq!(p.run(ms(601), &h), None);
        assert!(h.log().notes().is_empty());
    }

    /// Fingers of a chord are never exact, and each of them wakes the player up.
    #[test]
    fn a_finger_that_is_a_bit_late_still_plays_but_never_two_times() {
        let (h, mut hit) = ear();
        let mut p = Player::default();
        (3..6).for_each(|pad| hit(pad, true));
        p.put(repeat(&[(3, 60)]));
        assert_eq!(run(&mut p, &h, 120, 126), [(125, 60, 90)]);
        p.put(repeat(&[(3, 60), (4, 64)]));
        assert_eq!(run(&mut p, &h, 140, 141), [(140, 64, 90)]); // 15 ms late
        p.put(repeat(&[(3, 60), (4, 64), (5, 67)]));
        let out = run(&mut p, &h, 160, 251); // 35 ms late: the next time
        assert_eq!(out.iter().filter(|n| n.2 > 0).map(|n| (n.0, n.1)).collect::<Vec<_>>(), [(250, 60), (250, 64), (250, 67)]);
        // a short grid: the late one must not come right before the next one
        let mut short = repeat(&[(3, 72)]);
        (short.score.every, short.score.cues[0].length) = (Some(1. / 12.), 0.07); // 42 ms
        p.put(short);
        assert_eq!(run(&mut p, &h, 312, 320).iter().filter(|n| n.2 > 0).count(), 0); // 20 ms after it
    }

    #[test]
    fn a_note_that_is_no_more_in_the_part_ends_at_once() {
        let h = playing();
        let mut p = Player::default();
        p.put(part(&[(0., 60), (0., 64)], Some(0.5)));
        p.run(ms(0), &h);
        h.log();
        p.put(part(&[(0., 64)], Some(0.5)));
        p.run(ms(10), &h);
        assert_eq!(h.log().notes(), [(60, 0)]);
    }

    /// Only its velocity is another one, as pressure makes it.
    #[test]
    fn the_same_note_harder_does_not_start_again() {
        let (h, mut hit) = ear();
        let mut p = Player::default();
        hit(3, true);
        p.put(repeat(&[(3, 60)]));
        p.run(ms(0), &h);
        let mut hard = repeat(&[(3, 60)]);
        hard.score.cues[0].velocity = 120;
        p.put(hard);
        assert_eq!(run(&mut p, &h, 5, 130), [(5, 60, 90), (100, 60, 0), (125, 60, 120)]);
    }

    #[test]
    fn when_live_stops_the_notes_end() {
        let h = playing();
        let mut p = Player::default();
        p.put(part(&[(0., 60)], Some(0.5)));
        p.run(ms(0), &h);
        assert_eq!(h.log().notes(), [(60, 90)]);
        p.put(Part { line: None, ..part(&[(0., 60)], Some(0.5)) });
        assert_eq!(p.run(ms(10), &h), None);
        assert_eq!(h.log().notes(), [(60, 0)]);
    }

    #[test]
    fn a_part_for_another_track_is_silent() {
        let h = playing();
        let mut p = Player::default();
        p.put(Part { owner: Some(2), ..part(&[(0., 60)], Some(0.5)) });
        p.run(ms(0), &h);
        let out = h.log().notes();
        assert!(out.iter().filter(|n| n.1 > 0).count() == out.iter().filter(|n| n.1 == 0).count());
        p.put(Part::default());
        assert_eq!(p.run(ms(1), &h), None);
    }

    #[test]
    fn more_notes_than_slots_still_all_end() {
        let h = playing();
        let mut p = Player::default();
        let cues: Vec<_> = (0..40).map(|n| (0., 40 + n)).collect();
        p.put(part(&cues, None));
        let out = run(&mut p, &h, 0, 1000);
        for n in 40..80 {
            let of: Vec<_> = out.iter().filter(|o| o.1 == n).map(|o| o.2).collect();
            assert_eq!(of, [90, 0], "{n}");
        }
    }

    #[test]
    fn the_thread_plays_and_ends() {
        let h = Arc::new(playing());
        let (tx, rx) = std::sync::mpsc::channel();
        let theirs = h.clone();
        let start = Instant::now();
        let t = std::thread::spawn(move || play(&rx, &theirs, start));
        tx.send(Part { score: part(&[(0., 60)], Some(0.05)).score, ..part(&[], None) }).unwrap();
        std::thread::sleep(ms(200));
        drop(tx);
        t.join().unwrap();
        let out = h.log().notes();
        assert!(out.len() > 4, "{out:?}");
        assert_eq!(out.iter().filter(|n| n.1 > 0).count(), out.iter().filter(|n| n.1 == 0).count());
    }
}
