//! Browse: goes through Live's browser and loads what is picked. One page for each way to open it, so each has its own
//! place in the folders.

mod lists;
mod load;
mod place;

use super::Page;
use crate::ctx::{Ctx, EIGHT, News};
use crate::keys::{Button, Dir, Enc, Input};
use crate::lights::{Lamps, WHITE};
use crate::view::Body;
use lists::{Lists, PAGE};
use load::{Ask, TRACKS, Wish};
use place::Mine;
use serde_json::json;
use std::time::Duration;

/// Lists on the screen, two columns for each.
const SHOWN: usize = 4;
/// Lines of a list. The picked one stays in the middle.
pub const LINES: usize = 7;
/// Steps of a knob for one line.
const STEPS: i32 = 4;
/// Lines for the right knob of a list, and for an arrow with Shift.
const FAR: isize = 10;
/// Lists do not move under a hand that turns a knob.
const STILL: Duration = Duration::from_millis(500);
/// Buttons below the screen.
const PREVIEW: u8 = 0;
const CLOSE: u8 = 3;
const LOAD: u8 = 6;
const STAY: u8 = 7;
/// Not shown: all of them are presets.
const PRESETS: [&str; 6] = [".adg", ".adv", ".amxd", ".vstpreset", ".aupreset", ".alc"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// In place of the picked device.
    Browse,
    /// Beside the picked device.
    AddDevice,
    /// On a new track.
    AddTrack,
}

impl Way {
    pub const ALL: [Self; 3] = [Self::Browse, Self::AddDevice, Self::AddTrack];
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BrowseView {
    /// 4 at most.
    pub lists: Vec<ListView>,
    /// The hand is on this one.
    pub on: usize,
    /// First which kind of track. No lists then.
    pub choose: bool,
    pub preview: bool,
    /// Where it goes, or why not.
    pub place: PlaceView,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlaceView {
    pub text: String,
    pub tone: Tone,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Plain,
    /// Something else goes away for it.
    Care,
    No,
    Busy,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ListView {
    pub name: String,
    /// For example 3/120.
    pub count: String,
    pub lines: Vec<LineView>,
    /// Which of the lines.
    pub picked: Option<usize>,
    /// In place of lines.
    pub note: Option<&'static str>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LineView {
    pub text: String,
    pub folder: bool,
    /// Not for this track.
    pub dim: bool,
}

pub struct Browse {
    way: Way,
    /// On the screen now.
    open: bool,
    /// Shift was held when it opened. Browse: not on the drum pad. Add Device: before, not after.
    other: bool,
    /// The new track is there.
    made: bool,
    lists: Lists,
    /// What it loaded since it opened: the next one goes there.
    mine: Option<Mine>,
    /// Load was pressed, but Live has to say something first.
    wish: Option<Wish>,
    /// A preview plays, and the next one starts then.
    sounds: bool,
    listen: Option<Duration>,
    asks: Vec<(u64, Ask)>,
    /// What is between two steps of the knobs.
    rest: [i32; EIGHT],
    /// On these knobs is a finger, and when the last one was turned.
    fingers: [bool; EIGHT],
    turned: Duration,
    /// The first list on the screen.
    first: usize,
    /// `Ctx::times` when Live told us the numbers.
    times: u32,
}

fn shown(name: &str) -> &str {
    let end = |e: &&str| name.get(name.len().saturating_sub(e.len())..).is_some_and(|n| n.eq_ignore_ascii_case(e));
    PRESETS.iter().find(|e| end(e)).map_or(name, |e| &name[..name.len() - e.len()])
}

impl Browse {
    pub fn new(way: Way) -> Self {
        Self {
            way,
            open: false,
            other: false,
            made: false,
            lists: Lists::new(),
            mine: None,
            wish: None,
            sounds: false,
            listen: None,
            asks: vec![],
            rest: [0; EIGHT],
            fingers: [false; EIGHT],
            turned: Duration::ZERO,
            first: 0,
            times: 0,
        }
    }

    /// So that the list after the one with the hand on it is on the screen too.
    fn settle(&mut self) {
        self.first = self.lists.at().saturating_sub(SHOWN - 2);
    }

    fn first(&self) -> usize {
        self.first.min(self.lists.at()) // a list can go while a finger is on a knob
    }

    /// Of a knob or a button at the screen. It may not be there.
    fn column(&self, n: u8) -> usize {
        self.first() + usize::from(n) / 2
    }

    fn knob(&mut self, ctx: &Ctx, n: u8, steps: i8) {
        let rest = &mut self.rest[usize::from(n)];
        *rest += i32::from(steps);
        let lines = (*rest / STEPS) as isize;
        *rest %= STEPS;
        self.turned = ctx.now;
        if lines != 0 {
            self.go(ctx, self.column(n), lines * if n % 2 == 1 { FAR } else { 1 });
        }
    }

    fn go(&mut self, ctx: &Ctx, column: usize, lines: isize) {
        if self.lists.go(column, lines, ctx.now) {
            self.moved(ctx.now);
        }
    }

    fn arrow(&mut self, ctx: &Ctx, d: Dir) {
        let (at, far) = (self.lists.at(), if ctx.held.is(Button::Shift) { FAR } else { 1 });
        match d {
            Dir::Up => self.go(ctx, at, -far),
            Dir::Down => self.go(ctx, at, far),
            Dir::Left if at > 0 => self.go(ctx, at - 1, 0),
            Dir::Left => {}
            Dir::Right => {
                self.lists.unfold();
                self.go(ctx, at + 1, 0);
            }
        }
        self.settle();
    }

    fn ask_for_lists(&mut self, ctx: &mut Ctx) {
        let open: Vec<_> =
            self.asks.iter().filter_map(|(_, a)| if let Ask::Open(q) = a { Some(q.column) } else { None }).collect();
        for q in self.lists.questions(&open, ctx.now) {
            let mut more = json!({"offset": q.page * PAGE, "count": PAGE});
            if let Some(item) = q.item {
                more["item"] = item.into();
            }
            self.asks.push((ctx.ask("browser", "open", more), Ask::Open(q)));
        }
    }

    /// Another Live, or it was away: its numbers are others.
    fn look_at_live(&mut self, ctx: &Ctx) {
        if self.times != ctx.times {
            self.asks.clear();
            self.lists.forget();
            (self.times, self.made, self.mine, self.wish, self.sounds) = (ctx.times, false, None, None, false);
        }
    }

    fn list(&self, ctx: &Ctx, column: usize, l: &lists::List) -> ListView {
        let (path, root) = (self.lists.path(column), self.lists.root(column));
        let track = ctx.track().map_or("", |t| &t.kind);
        let first = l.picked.saturating_sub(LINES / 2).min(l.total.saturating_sub(LINES));
        let line = |n: usize| {
            l.line(n).map_or_else(
                || LineView { text: "...".into(), ..LineView::default() },
                |x| {
                    let dim = place::refusal(place::New::of(&path, root, x).kind, track).is_some();
                    LineView { text: shown(&x.name).into(), folder: x.folder, dim }
                },
            )
        };
        ListView {
            name: shown(&l.name).into(),
            count: if l.total > 0 { format!("{}/{}", l.picked + 1, l.total) } else { String::new() },
            lines: (first..l.total.min(first + LINES)).map(line).collect(),
            picked: (l.total > 0).then_some(l.picked - first),
            note: (l.total == 0).then_some(if l.empty() { "EMPTY" } else { "..." }),
        }
    }
}

impl Page for Browse {
    fn button(&self) -> Button {
        match self.way {
            Way::Browse => Button::Browse,
            Way::AddDevice => Button::AddDevice,
            Way::AddTrack => Button::AddTrack,
        }
    }

    fn name(&self) -> &'static str {
        match self.way {
            Way::Browse => "browse",
            Way::AddDevice => "add device",
            Way::AddTrack => "add track",
        }
    }

    fn topics(&self) -> &'static [&'static str] {
        &["own.device"]
    }

    fn passing(&self) -> bool {
        true
    }

    /// The button of an open one closes it.
    fn open(&mut self, ctx: &mut Ctx) {
        let other = ctx.held.is(Button::Shift);
        if self.open && self.other == other {
            ctx.leave();
            return;
        }
        if !self.open {
            (self.open, self.made, self.mine) = (true, false, None);
        }
        self.other = other;
        self.tick(ctx);
    }

    fn close(&mut self, ctx: &mut Ctx) {
        self.quiet(ctx);
        (self.open, self.wish) = (false, None);
        self.fingers = [false; EIGHT];
    }

    fn input(&mut self, ctx: &mut Ctx, i: Input) -> bool {
        match i {
            Input::Press(Button::Lower(CLOSE)) => ctx.leave(),
            Input::Press(Button::Lower(n)) if self.choosing() => self.make_track(ctx, n),
            Input::Press(Button::Upper(_) | Button::Arrow(_)) | Input::Turn(Enc::N(_), _) if self.choosing() => {}
            Input::Press(Button::Lower(PREVIEW)) => self.switch_preview(ctx),
            Input::Press(Button::Lower(n @ (LOAD | STAY))) => self.press_load(ctx, n == STAY),
            Input::Press(Button::Lower(_)) => {}
            Input::Turn(Enc::N(n), steps) => self.knob(ctx, n, steps),
            Input::Touch(Enc::N(n), on) => {
                self.fingers[usize::from(n)] = on;
                return false;
            }
            Input::Press(Button::Upper(n)) => {
                self.go(ctx, self.column(n), 0);
                self.settle();
            }
            Input::Press(Button::Arrow(d)) => self.arrow(ctx, d),
            _ => return false,
        }
        if !self.choosing() {
            self.ask_for_lists(ctx);
        }
        true
    }

    fn news(&mut self, ctx: &mut Ctx, n: &News) -> bool {
        matches!(n, News::Answer(a) if self.hear(ctx, a))
    }

    fn tick(&mut self, ctx: &mut Ctx) {
        self.open = true; // also after a cable that was loose
        self.look_at_live(ctx);
        if !self.fingers.contains(&true) && ctx.now >= self.turned + STILL {
            self.settle();
        }
        if !self.choosing() {
            self.ask_for_lists(ctx);
            self.try_wish(ctx);
            self.preview(ctx);
        }
    }

    fn body(&self, ctx: &Ctx) -> Body {
        let first = self.first();
        Body::Browse(BrowseView {
            lists: if self.choosing() {
                vec![]
            } else {
                self.lists.all().iter().enumerate().skip(first).take(SHOWN).map(|(i, l)| self.list(ctx, i, l)).collect()
            },
            on: self.lists.at() - first,
            choose: self.choosing(),
            preview: Self::previews(ctx),
            place: self.place_view(ctx),
        })
    }

    fn lamps(&self, ctx: &Ctx, l: &mut Lamps) {
        l.can(Button::Lower(CLOSE), true);
        if self.choosing() {
            l.arrows([false; 4]);
            (0..TRACKS.len() as u8).for_each(|n| l.can(Button::Lower(n), !self.busy()));
            return;
        }
        let (lists, at) = (&self.lists, self.lists.at());
        for n in 0..EIGHT as u8 {
            l.can(Button::Upper(n), self.column(n) != at && self.column(n) < lists.all().len());
        }
        let list = lists.list();
        l.arrows([at > 0, lists.can_enter(), list.picked > 0, list.picked + 1 < list.total]);
        l.on(Button::Lower(PREVIEW), Self::previews(ctx), WHITE);
        for b in [LOAD, STAY] {
            l.can(Button::Lower(b), self.can_load(ctx));
        }
    }
}
