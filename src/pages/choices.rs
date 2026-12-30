//! A body for pages where things are chosen from lists, as SCALE and SETUP: up to 8 lists beside each other. The button
//! above a list and the one below it go up and down in it, its knob too.

use crate::ctx::EIGHT;
use crate::keys::{Button, Enc, Input};
use crate::lights::{Lamps, WHITE};

/// Steps of the knob for one line.
const STEPS: i32 = 4;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choice {
    pub name: String,
    pub options: Vec<String>,
    pub picked: usize,
}

impl Choice {
    pub fn new<S: ToString>(name: &str, options: &[S], picked: usize) -> Self {
        let options: Vec<_> = options.iter().map(S::to_string).collect();
        Self { name: name.into(), picked: picked.min(options.len().saturating_sub(1)), options }
    }

    /// Off and on.
    pub fn switch(name: &str, on: bool) -> Self {
        Self::new(name, &["Off", "On"], on.into())
    }
}

/// 8 at most. A page makes it new each time, from what it knows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChoicesView {
    pub lists: Vec<Choice>,
}

/// What is between two steps of the knobs. A page has one.
#[derive(Default)]
pub struct Hand([i32; EIGHT]);

impl Hand {
    /// None: that is not for the lists. Else the list, and the option that is picked now: do it, if it is another one.
    pub fn input(&mut self, v: &ChoicesView, i: Input) -> Option<(usize, usize)> {
        let (n, by) = match i {
            Input::Press(Button::Upper(n)) => (n, -1),
            Input::Press(Button::Lower(n)) => (n, 1),
            Input::Turn(Enc::N(n), steps) => {
                let rest = &mut self.0[usize::from(n)];
                *rest += i32::from(steps);
                let by = *rest / STEPS;
                *rest %= STEPS;
                (n, by)
            }
            _ => return None,
        };
        let n = usize::from(n);
        let c = v.lists.get(n)?;
        let last = c.options.len().saturating_sub(1);
        // with two of them, each button is the other one
        let button = matches!(i, Input::Press(_));
        let picked = if last == 1 && button { 1 - c.picked } else { c.picked.saturating_add_signed(by as isize).min(last) };
        Some((n, picked))
    }
}

impl ChoicesView {
    pub fn lamps(&self, l: &mut Lamps) {
        for (n, c) in (0..EIGHT as u8).zip(&self.lists) {
            let (last, two) = (c.options.len().saturating_sub(1), c.options.len() == 2);
            l.can(Button::Upper(n), c.picked > 0 || two);
            l.can(Button::Lower(n), c.picked < last || two);
            if two && c.picked == 1 {
                l.on(Button::Lower(n), true, WHITE);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::power::Power;

    fn view() -> ChoicesView {
        ChoicesView { lists: vec![Choice::new("Root", &["C", "D", "E", "F"], 1), Choice::switch("In Key", true)] }
    }

    #[test]
    fn buttons_and_knobs_go_through_a_list() {
        let (v, mut h) = (view(), Hand::default());
        assert_eq!(h.input(&v, Button::Upper(0).into()), Some((0, 0)));
        assert_eq!(h.input(&v, Button::Lower(0).into()), Some((0, 2)));
        assert_eq!(h.input(&v, Input::Turn(Enc::N(0), 3)), Some((0, 1))); // not yet
        assert_eq!(h.input(&v, Input::Turn(Enc::N(0), 1)), Some((0, 2)));
        assert_eq!(h.input(&v, Input::Turn(Enc::N(0), 60)), Some((0, 3))); // the end
        assert_eq!(h.input(&v, Input::Turn(Enc::N(0), -60)), Some((0, 0)));
        assert_eq!([Button::Upper(1), Button::Lower(1)].map(|b| h.input(&v, b.into())), [Some((1, 0)); 2]);
        assert_eq!(h.input(&v, Button::Lower(5).into()), None); // no list there
        assert_eq!(h.input(&v, Button::Play.into()), None);
        assert_eq!(h.input(&v, Input::Release(Button::Lower(0))), None);
    }

    #[test]
    fn only_buttons_that_do_something_are_lit() {
        let mut l = Lamps::new(Power::Usb);
        let mut v = view();
        v.lists[0].picked = 0;
        v.lamps(&mut l);
        let l = l.done();
        let lit = |b: Button| l.buttons.iter().any(|x| x.0 == b.cc() && x.1 > 0);
        assert_eq!([Button::Upper(0), Button::Lower(0), Button::Upper(1), Button::Lower(2)].map(lit), [false, true, true, false]);
        assert_eq!(Choice::new("x", &["a"], 9).picked, 0);
        assert_eq!(Choice::new::<&str>("x", &[], 9).picked, 0);
    }
}
