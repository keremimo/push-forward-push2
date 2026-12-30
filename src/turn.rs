//! Knobs that are turned: the new value shows at once, Live gets only the newest one, and what Live says counts again
//! when the hand has stopped.

use crate::model::Param;
use std::time::Duration;

/// Live tells us old values for a while.
const OURS: Duration = Duration::from_millis(600);
/// The answer is lost. Live answers nothing while it loads a plugin, and a first Windows plugin takes seconds.
const LOST: Duration = Duration::from_secs(10);
/// From one end to the other.
const STEPS: f64 = 200.;
const FINE_STEPS: f64 = 1000.;
/// For one whole value. Fewer, and a switch jumps when the hand shakes.
const STEPS_FOR_ONE: i32 = 8;

struct Turn<K> {
    k: K,
    v: f64,
    /// Steps that did not make a whole value yet.
    rest: i32,
    turned: Duration,
    unsent: bool,
    asked: Option<Duration>,
}

impl<K> Turn<K> {
    fn ours(&self, now: Duration) -> bool {
        // while Live did not take it, its old value would be a jump
        self.unsent || self.asked.is_some() || now < self.turned + OURS
    }
}

/// `K`: which value.
pub struct Turns<K>(Vec<Turn<K>>);

impl<K> Default for Turns<K> {
    fn default() -> Self {
        Self(vec![])
    }
}

impl<K: Copy + Eq> Turns<K> {
    /// `p`: as Live said last.
    pub fn turn(&mut self, k: K, p: &Param, steps: i8, fine: bool, now: Duration) {
        if p.whole {
            self.change(k, p, now, |t| {
                t.rest += i32::from(steps);
                let whole = t.rest / STEPS_FOR_ONE;
                t.rest %= STEPS_FOR_ONE;
                f64::from(whole)
            });
        } else {
            self.add(k, p, f64::from(steps) * (p.max - p.min) / if fine { FINE_STEPS } else { STEPS }, now);
        }
    }

    /// To the next multiple of `size`, and on, one for each `per` steps.
    pub fn jump(&mut self, k: K, p: &Param, steps: i8, (size, per): (f64, i32), now: Duration) {
        self.change(k, p, now, |t| {
            t.rest += i32::from(steps);
            let n = t.rest / per;
            t.rest %= per;
            let at = t.v / size;
            match n {
                0 => 0.,
                1.. => ((at + 1e-6).floor() + f64::from(n)) * size - t.v,
                _ => ((at - 1e-6).ceil() + f64::from(n)) * size - t.v,
            }
        });
    }

    pub fn add(&mut self, k: K, p: &Param, by: f64, now: Duration) {
        self.change(k, p, now, |_| by);
    }

    fn change(&mut self, k: K, p: &Param, now: Duration, by: impl FnOnce(&mut Turn<K>) -> f64) {
        if !p.enabled {
            return;
        }
        let i = self.0.iter().position(|t| t.k == k).unwrap_or_else(|| {
            self.0.push(Turn { k, v: p.v, rest: 0, turned: Duration::ZERO, unsent: false, asked: None });
            self.0.len() - 1
        });
        let t = &mut self.0[i];
        if !t.ours(now) {
            (t.v, t.rest) = (p.v, 0);
        }
        let v = (t.v + by(t)).clamp(p.min, p.max);
        t.unsent |= v != t.v;
        t.v = v;
        t.turned = now;
    }

    /// The value to show: ours while it is new, else `live`.
    pub fn shown(&self, k: K, live: f64, now: Duration) -> f64 {
        self.0.iter().find(|t| t.k == k && t.ours(now)).map_or(live, |t| t.v)
    }

    /// What goes to Live now: one open question for each value, at most.
    pub fn send(&mut self, now: Duration) -> Vec<(K, f64)> {
        let mut out = vec![];
        for t in &mut self.0 {
            if t.asked.is_some_and(|a| now >= a + LOST) {
                t.asked = None;
            }
            if t.unsent && t.asked.is_none() {
                (t.unsent, t.asked) = (false, Some(now));
                out.push((t.k, t.v));
            }
        }
        self.0.retain(|t| t.asked.is_some() || t.ours(now));
        out
    }

    pub fn answered(&mut self, k: K) {
        if let Some(t) = self.0.iter_mut().find(|t| t.k == k) {
            t.asked = None;
        }
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// Forgets the others.
    pub fn retain(&mut self, keep: impl Fn(K) -> bool) {
        self.0.retain(|t| keep(t.k));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn param(min: f64, max: f64) -> Param {
        let v = (min + max) / 2.;
        Param { v, min, max, enabled: true, ..Param::default() }
    }

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} is not {b}");
    }

    #[test]
    fn a_step_is_a_part_of_the_range() {
        let mut t = Turns::default();
        t.turn(1, &param(0., 100.), 1, false, ms(0));
        close(t.shown(1, 50., ms(0)), 50.5);
        t.turn(1, &param(0., 100.), -3, true, ms(0));
        close(t.shown(1, 50., ms(0)), 50.2);
        close(t.shown(2, 7., ms(0)), 7.); // another one
    }

    #[test]
    fn a_jump_ends_on_a_multiple() {
        let mut t = Turns::default();
        let p = Param { v: 0.37, ..param(-8., 8.) };
        t.jump(1, &p, 3, (1., 4), ms(0));
        close(t.shown(1, 9., ms(0)), 0.37); // too few steps
        t.jump(1, &p, 1, (1., 4), ms(0));
        close(t.shown(1, 9., ms(0)), 1.);
        t.jump(1, &p, -4, (0.25, 4), ms(0));
        close(t.shown(1, 9., ms(0)), 0.75);
        t.jump(2, &p, -4, (1., 4), ms(0));
        close(t.shown(2, 9., ms(0)), 0.);
        t.jump(2, &p, 100, (1., 4), ms(0));
        close(t.shown(2, 9., ms(0)), 8.);
    }

    #[test]
    fn add_is_as_far_as_you_say() {
        let mut t = Turns::default();
        t.add(1, &param(20., 999.), 1., ms(0));
        close(t.shown(1, 0., ms(0)), 510.5);
        t.add(1, &param(20., 999.), 1e9, ms(0));
        assert_eq!(t.send(ms(0)), [(1, 999.)]);
    }

    #[test]
    fn it_stays_in_the_range() {
        let mut t = Turns::default();
        let p = param(-1., 1.);
        for _ in 0..5 {
            t.turn(1, &p, 63, false, ms(0));
        }
        close(t.shown(1, 0., ms(0)), 1.);
        t.turn(1, &p, -1, false, ms(0));
        close(t.shown(1, 0., ms(0)), 0.99); // back at once, not after the way it went too far
    }

    #[test]
    fn a_switch_needs_eight_steps_and_is_always_whole() {
        let mut t = Turns::default();
        let p = Param { v: 1., whole: true, ..param(0., 3.) };
        t.turn(1, &p, 7, false, ms(0));
        close(t.shown(1, 1., ms(0)), 1.);
        assert_eq!(t.send(ms(0)), []); // nothing new yet
        t.turn(1, &p, 1, false, ms(0));
        close(t.shown(1, 1., ms(0)), 2.);
        assert_eq!(t.send(ms(0)), [(1, 2.)]);
        t.turn(1, &p, -8, false, ms(0));
        close(t.shown(1, 1., ms(0)), 1.);
        t.turn(1, &p, 63, false, ms(0));
        close(t.shown(1, 1., ms(0)), 3.);
    }

    #[test]
    fn one_open_question_and_the_newest_value() {
        let mut t = Turns::default();
        let p = param(0., 200.);
        t.turn(1, &p, 1, false, ms(0));
        t.turn(1, &p, 1, false, ms(0));
        assert_eq!(t.send(ms(0)), [(1, 102.)]);
        t.turn(1, &p, 1, false, ms(1));
        t.turn(1, &p, 1, false, ms(2));
        assert_eq!(t.send(ms(2)), []);
        t.answered(1);
        assert_eq!(t.send(ms(3)), [(1, 104.)]);
        t.answered(1);
        assert_eq!(t.send(ms(4)), []);
    }

    #[test]
    fn a_lost_answer_does_not_stop_the_knob() {
        let mut t = Turns::default();
        let p = param(0., 200.);
        t.turn(1, &p, 1, false, ms(0));
        t.send(ms(0));
        t.turn(1, &p, 1, false, ms(10));
        assert_eq!(t.send(ms(9999)), []);
        assert_eq!(t.send(ms(10_000)), [(1, 102.)]);
    }

    /// Not before it answered: its old value was a jump under the hand while Live was busy with a plugin.
    #[test]
    fn live_counts_again_after_the_hand_stopped_and_live_has_it() {
        let mut t = Turns::default();
        t.turn(1, &param(0., 200.), 1, false, ms(100));
        t.send(ms(100));
        close(t.shown(1, 7., ms(700)), 101.);
        t.answered(1);
        close(t.shown(1, 7., ms(699)), 101.);
        close(t.shown(1, 7., ms(700)), 7.);
        // the next turn starts from Live's value, not from our old one
        t.turn(1, &Param { v: 7., ..param(0., 200.) }, 1, false, ms(800));
        close(t.shown(1, 7., ms(800)), 8.);
        t.turn(1, &param(0., 200.), 1, false, ms(801));
        close(t.shown(1, 7., ms(5000)), 9.); // not with Live yet
    }

    #[test]
    fn what_live_has_locked_does_not_turn() {
        let mut t = Turns::default();
        t.turn(1, &Param { enabled: false, ..param(0., 1.) }, 5, false, ms(0));
        assert_eq!(t.send(ms(0)), []);
        close(t.shown(1, 0.5, ms(0)), 0.5);
    }

    #[test]
    fn retain_forgets_the_others() {
        let mut t = Turns::default();
        t.turn(1, &param(0., 200.), 1, false, ms(0));
        t.turn(2, &param(0., 200.), 1, false, ms(0));
        t.retain(|k| k == 2);
        assert_eq!(t.send(ms(0)), [(2, 101.)]);
    }

    #[test]
    fn clear_forgets_all() {
        let mut t = Turns::default();
        t.turn(1, &param(0., 1.), 5, false, ms(0));
        t.clear();
        assert_eq!(t.send(ms(0)), []);
        close(t.shown(1, 0.5, ms(0)), 0.5);
    }
}
