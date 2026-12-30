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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    /// From the start of the song, or of the pattern.
    pub beat: f64,
    pub note: u8,
    pub velocity: u8,
    /// In beats.
    pub length: f64,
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

#[derive(Default)]
pub struct Player {
    part: Part,
    /// Up to this beat all is done. None: not started.
    done: Option<f64>,
    /// When the note in this slot ends.
    ends: [Option<Duration>; PLAYER],
}

impl Player {
    pub fn put(&mut self, part: Part) {
        if part.owner != self.part.owner {
            self.done = None;
        }
        self.part = part;
    }

    /// Plays what is due. Then: when it has to be called again. None: not before the next part.
    pub fn run<S: Sink>(&mut self, now: Duration, hands: &Hands<S>) -> Option<Duration> {
        let Some(line) = self.part.line.filter(|_| self.part.owner.is_some()) else {
            self.silence(hands);
            return None;
        };
        for (i, end) in self.ends.iter_mut().enumerate() {
            if end.is_some_and(|e| e <= now) {
                *end = None;
                hands.stop(PADS + i);
            }
        }
        let beat = line.beat(now);
        let oldest = beat - LATE * line.tempo / 60.;
        // done until now, but not more than a bit ago, and not before a jump back
        let from = self.done.filter(|d| *d < beat + BACK).map_or(oldest, |d| d.max(oldest));
        let mut next: Option<f64> = None;
        let mut due = vec![];
        for cue in &self.part.score.cues {
            let mut at = after(cue.beat, self.part.score.every, from);
            while let Some(b) = at.filter(|b| *b <= beat) {
                due.push(*cue);
                at = after(cue.beat, self.part.score.every, b);
            }
            next = [next, at].into_iter().flatten().reduce(f64::min);
        }
        self.done = Some(from.max(beat));
        for cue in due {
            self.start(cue, &line, now, hands);
        }
        let cue = next.map(|b| line.when(b).max(now + Duration::from_micros(100)));
        self.ends.iter().flatten().copied().chain(cue).min()
    }

    fn start<S: Sink>(&mut self, cue: Cue, line: &Line, now: Duration, hands: &Hands<S>) {
        // a free slot, else the one that ends first
        let i = (0..PLAYER).min_by_key(|i| self.ends[*i]).unwrap_or(0);
        let length = Duration::try_from_secs_f64((cue.length * 60. / line.tempo).max(0.001)).unwrap_or(Duration::ZERO);
        self.ends[i] = Some(now + length);
        hands.start(PADS + i, self.part.channel, cue.note, cue.velocity, self.part.owner);
    }

    fn silence<S: Sink>(&mut self, hands: &Hands<S>) {
        self.done = None;
        for (i, end) in self.ends.iter_mut().enumerate() {
            if end.take().is_some() {
                hands.stop(PADS + i);
            }
        }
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

    const fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    /// 120 BPM: half a second a beat. Beat 0 is at 0 ms.
    const LINE: Line = Line { at: ms(0), beat: 0., tempo: 120. };

    fn part(cues: &[(f64, u8)], every: Option<f64>) -> Part {
        let cues = cues.iter().map(|(beat, note)| Cue { beat: *beat, note: *note, velocity: 90, length: 0.2 }).collect();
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
