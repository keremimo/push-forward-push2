//! A page that goes away by itself, and what comes to a page that was left.

use super::*;
use std::cell::RefCell;
use std::rc::Rc;

/// Asks Live when it opens. Upper 1 closes it.
#[derive(Default)]
struct Guest {
    log: Rc<RefCell<Vec<&'static str>>>,
    asked: Option<u64>,
}

impl Page for Guest {
    fn button(&self) -> Button {
        Button::Convert
    }

    fn name(&self) -> &'static str {
        "guest"
    }

    fn passing(&self) -> bool {
        true
    }

    fn open(&mut self, ctx: &mut Ctx) {
        self.log.borrow_mut().push("open");
        self.asked = Some(ctx.ask("clip", "double", json!({"clip_id": 7})));
    }

    fn close(&mut self, _: &mut Ctx) {
        self.log.borrow_mut().push("close");
    }

    fn input(&mut self, ctx: &mut Ctx, i: Input) -> bool {
        let ours = i == Button::Upper(0).into();
        if ours {
            ctx.leave();
        }
        ours
    }

    fn news(&mut self, _: &mut Ctx, n: &News) -> bool {
        let ours = matches!(n, News::Answer(a) if Some(a.id) == self.asked);
        if ours {
            self.log.borrow_mut().push("answer");
        }
        ours
    }

    fn body(&self, _: &Ctx) -> Body {
        Body::Say("GUEST")
    }

    fn lamps(&self, _: &Ctx, l: &mut Lamps) {
        l.on(Button::Arrow(Dir::Left), true, WHITE);
    }
}

fn bench() -> (Bench, Rc<RefCell<Vec<&'static str>>>) {
    let mut ctx = Ctx::new(&Value::Null);
    let mut pages = pages::all(&mut ctx);
    let log = Rc::default();
    pages.push(Box::new(Guest { log: Rc::clone(&log), asked: None }));
    let pads = pads::all(&mut ctx);
    (Bench::with(Ui::with(ctx, pages, pads)).start(), log)
}

#[test]
fn a_passing_page_gives_the_screen_back() {
    let (mut b, log) = bench();
    let guest = |b: &Bench| b.view.as_ref().unwrap().body == Body::Say("GUEST");
    b.press(Button::Device);
    b.press(Button::Convert);
    assert!(guest(&b));
    b.press(Button::Upper(0));
    assert!(matches!(b.view.as_ref().unwrap().body, Body::Device(_)));
    assert_eq!(*log.borrow(), ["open", "close"]);
    // the next start does not begin with it
    assert!(b.saved.iter().all(|s| s["page"] != "guest"), "{:?}", b.saved);
}

#[test]
fn it_hears_when_another_page_opens_and_when_the_push_2_is_gone() {
    let (mut b, log) = bench();
    b.press(Button::Convert);
    b.press(Button::Mix);
    b.press(Button::Convert);
    b.on(Msg::Unplugged);
    assert_eq!(*log.borrow(), ["open", "close", "open", "close"]);
}

#[test]
fn an_answer_comes_to_a_page_that_was_left() {
    let (mut b, log) = bench();
    let id = Bench::asked(&b.press_all(Button::Convert), "double")[0];
    b.press(Button::Mix);
    b.live(error(id, "no_clip"));
    assert_eq!(*log.borrow(), ["open", "close", "answer"]);
    assert_eq!(b.view.as_ref().unwrap().said, None);
}

#[test]
fn the_page_has_the_last_word_about_lights_as_it_has_the_first_about_buttons() {
    let (mut b, _) = bench();
    b.press(Button::Convert);
    assert_eq!(b.button(Button::Arrow(Dir::Left).cc()), 40);
}

#[test]
fn another_live_is_another_time() {
    let mut b = Bench::ready();
    let before = b.ui.ctx.times;
    b.live(LiveMsg::Lost);
    b.live(LiveMsg::Up("0.7.0".into()));
    assert_ne!(b.ui.ctx.times, before);
}
