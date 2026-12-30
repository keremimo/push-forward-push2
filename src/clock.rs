//! Live's beat at any moment, from answers that come ten times a second and are never exact: 90 % are within 8 ms.

use std::time::Duration;

/// So much of an error is taken over at once. The first answers count more.
const TAKE: f64 = 0.1;
/// Seconds. More than this is no noise: Live jumped, or one answer was very late. The next one says which.
const FAR: f64 = 0.08;
/// Two answers that agree so well say the same.
const AGREE: f64 = 0.03;
/// One answer cannot say more than that.
const MOST: f64 = 0.015;
/// Without a word from Live for so long it does not run any more.
const SILENT: Duration = Duration::from_secs(2);

/// Beat over time, straight on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub at: Duration,
    pub beat: f64,
    /// Beats in a minute, more than 0.
    pub tempo: f64,
}

impl Line {
    pub fn beat(&self, now: Duration) -> f64 {
        self.beat + (now.as_secs_f64() - self.at.as_secs_f64()) * self.tempo / 60.
    }

    /// When this beat comes, or came.
    pub fn when(&self, beat: f64) -> Duration {
        let s = self.at.as_secs_f64() + (beat - self.beat) * 60. / self.tempo;
        Duration::try_from_secs_f64(s.max(0.)).unwrap_or(Duration::MAX)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Clock {
    line: Option<Line>,
    /// Answers since the start or the last jump.
    n: u32,
    heard: Duration,
    /// How far off the last answer was, if that was a lot. In beats.
    far: Option<f64>,
}

impl Clock {
    /// Live said it. `now`: when that came.
    pub fn heard(&mut self, beat: f64, tempo: f64, playing: bool, now: Duration) {
        if !playing || tempo <= 0. || !beat.is_finite() || !tempo.is_finite() {
            *self = Self::default();
            return;
        }
        let Some(old) = self.line.filter(|_| now < self.heard + SILENT) else {
            *self = Self { line: Some(Line { at: now, beat, tempo }), n: 1, heard: now, far: None };
            return;
        };
        self.heard = now;
        if old.tempo != tempo {
            self.n = self.n.min(2); // it changed some time since the last answer
        }
        let mut line = Line { at: now, beat: old.beat(now), tempo };
        let off = beat - line.beat;
        let seconds = |beats: f64| beats * 60. / tempo;
        if seconds(off).abs() > FAR {
            if self.far.is_some_and(|f| seconds(f - off).abs() < AGREE) {
                (line.beat, self.n, self.far) = (beat, 1, None);
            } else {
                self.far = Some(off);
            }
        } else {
            self.far = None;
            self.n = self.n.saturating_add(1);
            let part = (1. / f64::from(self.n)).max(TAKE);
            let most = if self.n > 5 { MOST * tempo / 60. } else { f64::INFINITY };
            line.beat += off.clamp(-most, most) * part;
        }
        self.line = Some(line);
    }

    /// None: Live does not play.
    pub fn line(&self, now: Duration) -> Option<Line> {
        self.line.filter(|_| now < self.heard + SILENT)
    }

    pub fn beat(&self, now: Duration) -> Option<f64> {
        self.line(now).map(|l| l.beat(now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    /// Off by -8 to 8 ms, the same each time.
    fn noise(i: u64) -> f64 {
        ((i * 7919) % 17) as f64 - 8.
    }

    /// Hears `n` answers from `from` on, one each 100 ms. `truth`: beat at a time in seconds.
    fn hear(c: &mut Clock, from: u64, n: u64, tempo: f64, truth: impl Fn(f64) -> f64) {
        for i in 0..n {
            let t = from + i * 100;
            c.heard(truth((t as f64 + noise(i)) / 1000.), tempo, true, ms(t));
        }
    }

    fn off_ms(c: &Clock, t: u64, tempo: f64, truth: impl Fn(f64) -> f64) -> f64 {
        (c.beat(ms(t)).unwrap() - truth(t as f64 / 1000.)) * 60_000. / tempo
    }

    #[test]
    fn it_is_closer_than_the_answers_and_runs_between_them() {
        let mut c = Clock::default();
        let truth = |s: f64| s * 2.;
        hear(&mut c, 1000, 50, 120., truth);
        for t in [5901, 5950, 5999, 6500] {
            assert!(off_ms(&c, t, 120., truth).abs() < 3., "{}", off_ms(&c, t, 120., truth));
        }
    }

    #[test]
    fn it_never_jumps_by_more_than_the_ear_hears() {
        let mut c = Clock::default();
        hear(&mut c, 1000, 20, 120., |s| s * 2.);
        for i in 20..80 {
            let t = 1000 + i * 100;
            let before = c.beat(ms(t)).unwrap();
            c.heard((t as f64 + noise(i)) / 500., 120., true, ms(t));
            assert!((c.beat(ms(t)).unwrap() - before).abs() * 500. < 2.);
        }
    }

    #[test]
    fn a_new_tempo_counts_at_once() {
        let mut c = Clock::default();
        hear(&mut c, 1000, 30, 120., |s| s * 2.);
        let truth = |s: f64| 4. * 2. + (s - 4.) * 3.;
        hear(&mut c, 4050, 10, 180., truth);
        assert!(off_ms(&c, 5000, 180., truth).abs() < 5., "{}", off_ms(&c, 5000, 180., truth));
    }

    #[test]
    fn one_late_answer_is_no_jump_but_two_are() {
        let mut c = Clock::default();
        let truth = |s: f64| s * 2.;
        hear(&mut c, 1000, 30, 120., truth);
        c.heard(truth(3.7), 120., true, ms(4000)); // 300 ms late
        assert!(off_ms(&c, 4000, 120., truth).abs() < 3.);
        c.heard(truth(4.1), 120., true, ms(4100));
        assert!(off_ms(&c, 4100, 120., truth).abs() < 3.);
        // Live's loop: from beat 8.4 back to 0
        let looped = |s: f64| (s - 4.2) * 2.;
        c.heard(looped(4.2), 120., true, ms(4200));
        c.heard(looped(4.3), 120., true, ms(4300));
        assert!(off_ms(&c, 4300, 120., looped).abs() < 1.);
    }

    #[test]
    fn it_stops_with_live() {
        let mut c = Clock::default();
        assert_eq!(c.beat(ms(0)), None);
        hear(&mut c, 0, 5, 120., |s| s * 2.);
        assert!(c.beat(ms(2399)).is_some());
        assert_eq!(c.beat(ms(2400)), None); // no word for 2 s
        hear(&mut c, 3000, 5, 120., |s| s * 2.);
        c.heard(9., 120., false, ms(3500));
        assert_eq!((c.beat(ms(3500)), c.line(ms(3500))), (None, None));
        for (beat, tempo) in [(1., 0.), (f64::NAN, 120.), (1., f64::INFINITY)] {
            c.heard(beat, tempo, true, ms(3600));
            assert_eq!(c.beat(ms(3600)), None);
        }
    }

    #[test]
    fn a_line_goes_both_ways() {
        let l = Line { at: ms(1000), beat: 4., tempo: 120. };
        assert_eq!((l.beat(ms(1500)), l.when(5.), l.when(3.), l.when(-99.)), (5., ms(1500), ms(500), ms(0)));
    }
}
