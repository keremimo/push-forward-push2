//! What pages and pads can count on, with ones made for this.

use super::*;
use crate::player::{Cue, Score};
use crate::ways::Curve;
use std::cell::RefCell;
use std::rc::Rc;

/// Takes the buttons in `takes`, and takes down all that comes.
#[derive(Default)]
struct Probe {
    takes: Vec<Input>,
    heard: Rc<RefCell<Vec<Input>>>,
    /// Asks Live this when it opens.
    asks: bool,
    asked: Option<u64>,
    /// Takes the answer to it.
    wants: bool,
}

impl Page for Probe {
    fn button(&self) -> Button {
        Button::Convert
    }

    fn name(&self) -> &'static str {
        "probe"
    }

    fn topics(&self) -> &'static [&'static str] {
        &["own.play"]
    }

    fn open(&mut self, ctx: &mut Ctx) {
        self.asked = self.asks.then(|| ctx.ask("clip", "double", json!({"clip_id": 7})));
    }

    fn input(&mut self, ctx: &mut Ctx, i: Input) -> bool {
        self.heard.borrow_mut().push(i);
        if i == Input::Press(Button::Clip) {
            ctx.held.with(Button::Quantize);
        }
        self.takes.contains(&i)
    }

    fn news(&mut self, _: &mut Ctx, n: &News) -> bool {
        matches!(n, News::Answer(a) if Some(a.id) == self.asked && self.wants)
    }

    fn body(&self, _: &Ctx) -> Body {
        Body::Say("PROBE")
    }

    fn lamps(&self, _: &Ctx, l: &mut Lamps) {
        l.on(Button::Browse, true, WHITE);
    }
}

/// Plays one note again and again.
struct Beat;

impl Pads for Beat {
    fn button(&self) -> Button {
        Button::Note
    }

    fn fits(&self, ctx: &Ctx) -> bool {
        ctx.track().is_some_and(|t| t.kind == "midi")
    }

    fn topics(&self) -> &'static [&'static str] {
        &["own.play"]
    }

    fn input(&mut self, _: &mut Ctx, _: Input) -> bool {
        false
    }

    fn lamps(&self, _: &Ctx, l: &mut Lamps) {
        l.pad(0, 0, GREEN);
    }

    fn notes(&self, _: &Ctx) -> Option<Table> {
        Some(Table { quiet: true, ..Table::new([Some(60); 64], Curve::Even) })
    }

    fn score(&self, _: &Ctx) -> Score {
        Score { cues: vec![Cue { beat: 0., note: 60, velocity: 90, length: 0.1 }], every: Some(0.25) }
    }
}

fn bench(p: Probe) -> Bench {
    let mut ctx = Ctx::new(&Value::Null);
    let mut pages = pages::all(&mut ctx);
    pages.push(Box::new(p));
    let mut pads = pads::all(&mut ctx);
    pads.insert(1, Box::new(Beat));
    Bench::with(Ui::with(ctx, pages, pads)).start()
}

fn take(heard: &Rc<RefCell<Vec<Input>>>) -> Vec<Input> {
    std::mem::take(&mut *heard.borrow_mut())
}

#[test]
fn a_page_comes_first_and_gets_all_but_the_pads() {
    let heard = Rc::default();
    let mut b = bench(Probe { takes: vec![Button::Play.into()], heard: Rc::clone(&heard), ..Probe::default() });
    assert_eq!(b.press(Button::Convert), [json!({"cmd": "subscribe", "topics": ["own.play"]})]);
    assert_eq!(b.view.as_ref().unwrap().body, Body::Say("PROBE"));
    assert_eq!(b.button(Button::Browse.cc()), 40);
    take(&heard);
    assert_eq!(b.press(Button::Play), [] as [Value; 0]); // taken
    assert_eq!(b.press(Button::Undo)[0]["cmd"], "undo"); // not taken
    b.press(PAD);
    b.press(Button::Scene(0));
    assert_eq!(take(&heard), [Input::Press(Button::Play), Input::Press(Button::Undo)]);
    b.press(Button::Mix);
    take(&heard);
    b.press(Button::Undo);
    assert!(take(&heard).is_empty()); // it is closed
}

#[test]
fn a_short_press_alone_comes_after_the_release() {
    let heard = Rc::default();
    let mut b = bench(Probe { heard: Rc::clone(&heard), ..Probe::default() });
    b.press(Button::Convert);
    let q = Button::Quantize;
    take(&heard);
    b.press(q);
    b.release(q);
    assert_eq!(take(&heard), [Input::Press(q), Input::Release(q), Input::Short(q)]);
    b.press(q);
    b.press(Button::Clip); // uses it
    b.release(q);
    assert_eq!(take(&heard)[2..], [Input::Release(q)]);
}

#[test]
fn what_live_refused_is_said_if_nobody_takes_it() {
    for wants in [false, true] {
        let mut b = bench(Probe { asks: true, wants, ..Probe::default() });
        let id = Bench::asked(&b.press_all(Button::Convert), "double")[0];
        b.live(error(id, "no_clip"));
        let said = b.view.as_ref().unwrap().said.clone();
        assert_eq!(said, (!wants).then(|| "NO CLIP".to_string()));
        b.wait(3000);
        assert_eq!(b.view.as_ref().unwrap().said, None);
    }
}

#[test]
fn a_finger_on_a_knob_shows_it_large() {
    let mut b = Bench::ready();
    let big = |b: &Bench| b.view.as_ref().unwrap().big.clone().map(|(k, c)| (k.name, k.text, c));
    b.press(Input::Touch(Enc::N(1), true));
    assert_eq!(big(&b), Some(("2-Track VOLUME".into(), "live says".into(), Some(1))));
    b.press(Input::Turn(Enc::N(1), 10));
    assert_eq!(big(&b).unwrap().1, "2.0 dB");
    b.press(Input::Touch(Enc::Master, true)); // the last one counts
    assert_eq!(big(&b).unwrap().0, "MASTER");
    b.press(Input::Touch(Enc::N(1), false));
    assert_eq!(big(&b).unwrap().2, None);
    b.press(Input::Touch(Enc::Master, false));
    assert_eq!(big(&b), None);
    b.press(Input::Touch(Enc::Tempo, true));
    assert_eq!(big(&b), Some(("TEMPO".into(), "120.00 BPM".into(), None)));
    b.on(Msg::Unplugged);
    b.on(Msg::Plugged);
    b.set(12, 10);
    assert_eq!(big(&b), None);
}

/// Which pads are on comes from the own track, and changes with it.
#[test]
fn pads_that_do_not_fit_make_room() {
    let mut b = bench(Probe::default());
    b.topic("tracks", selected(1));
    b.press(Button::Note);
    let own = |kind: &str| json!({"id": 101, "kind": kind, "name": "x", "devices": []});
    b.topic("own.track", own("audio"));
    assert_ne!(b.pad(0, 0), GREEN);
    b.topic("own.track", own("midi"));
    assert_eq!(b.pad(0, 0), GREEN);
}

#[test]
fn a_score_plays_on_lives_beat() {
    let mut b = bench(Probe::default());
    b.topic("tracks", selected(1));
    let id = Bench::asked(&b.press_all(Button::Note), "take")[0];
    let more = b.all(Msg::Live(LiveMsg::Line(json!({"topic": "own.track", "data": {"id": 101, "kind": "midi", "devices": []}}))));
    b.answer(*Bench::asked(&more, "take").first().unwrap_or(&id), json!({"id": 101}));
    let now = b.now;
    b.topic("own.play", json!({"playing": true, "beat": 4.0, "tempo": 120.0}));
    let p = b.parts.last().unwrap();
    assert_eq!((p.owner, p.score.cues.len()), (Some(101), 1));
    assert!((p.line.unwrap().beat(now) - 4.).abs() < 0.1);
    b.topic("own.play", json!({"playing": false, "beat": 4.1, "tempo": 120.0}));
    assert_eq!(b.parts.last().unwrap().line, None);
    b.press(Button::Session);
    assert_eq!(b.parts.last().unwrap(), &Part::default());
}

/// Together with Delete it means automation. It must not also switch the recording of automation.
#[test]
fn automate_does_nothing_by_itself_while_delete_is_held() {
    let heard = Rc::default();
    let mut b = bench(Probe { heard: Rc::clone(&heard), ..Probe::default() });
    b.press(Button::Convert);
    b.press(Button::Delete);
    take(&heard);
    b.press(Button::Automate);
    assert!(take(&heard).is_empty() && b.ui.ctx.held.is(Button::Automate));
    b.release(Button::Delete);
    b.press(Button::Automate);
    assert!(take(&heard).contains(&Button::Automate.into()));
}
