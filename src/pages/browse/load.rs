//! What the page has Live do: load, play a preview, make a track. And Live's answers.

use super::place::{self, Kind, Mine, New, Place};
use super::{Browse, PlaceView, Tone, Way, shown};
use crate::ctx::{Answer, Ctx, Going, track_ref};
use crate::model;
use crate::pages::browse::lists::Question;
use push_app::script::{Refused, State};
use serde_json::{Value, json};
use std::time::Duration;

/// So long the hand rests before a preview plays.
const LISTEN: Duration = Duration::from_millis(300);
pub const TRACKS: [(&str, &str); 3] = [("MIDI", "midi"), ("AUDIO", "audio"), ("RETURN", "return")];
/// For the settings.
const PREVIEW: &str = "preview";

/// A question that Live did not answer yet.
pub enum Ask {
    Open(Question),
    Load(Load),
    Preview,
    /// Makes a track. The own one was this.
    Track(Option<u64>),
}

pub struct Load {
    wish: Wish,
    /// The own track then.
    track: u64,
    item: u64,
    name: String,
    kind: Option<Kind>,
    /// In place of this device.
    old: Option<String>,
    /// This one can go away for it.
    may_go: Option<Going>,
}

#[derive(Clone, Copy)]
pub struct Wish {
    stay: bool,
    /// Live had forgotten the line once already.
    again: bool,
}

impl Browse {
    /// First which kind of track.
    pub(super) fn choosing(&self) -> bool {
        self.way == Way::AddTrack && !self.made
    }

    /// Loads, or makes a track: nothing else then.
    pub(super) fn busy(&self) -> bool {
        self.wish.is_some() || self.asks.iter().any(|a| matches!(a.1, Ask::Load(_) | Ask::Track(_)))
    }

    /// Another line is picked, by hand.
    pub(super) fn moved(&mut self, now: Duration) {
        self.wish = None;
        self.listen = Some(now + LISTEN);
    }

    /// The picked line.
    fn new_one(&self) -> Option<New> {
        let at = self.lists.at();
        Some(New::of(&self.lists.path(at), self.lists.root(at), self.lists.line()?))
    }

    fn kind(&self) -> Option<Kind> {
        self.new_one()?.kind
    }

    /// Why the picked line does not go on the own track.
    pub(super) fn refusal(&self, ctx: &Ctx) -> Option<String> {
        let new = self.new_one()?;
        place::refusal(new.kind, &ctx.track()?.kind).or_else(|| {
            self.lists.line().filter(|l| l.loadable).and(place::keeps(ctx, self.way, self.other, new)).map(Into::into)
        })
    }

    fn place(&self, ctx: &Ctx) -> Option<Place> {
        place::place(ctx, self.way, self.other, self.mine, self.new_one()?)
    }

    fn may_go(&self, ctx: &Ctx) -> Option<Going> {
        place::may_go(ctx, self.way, self.other, self.new_one()?)
    }

    pub(super) fn can_load(&self, ctx: &Ctx) -> bool {
        !self.busy() && self.lists.line().is_some_and(|l| l.loadable) && self.refusal(ctx).is_none()
    }

    pub(super) fn place_view(&self, ctx: &Ctx) -> PlaceView {
        let busy = |what: &str, name: &str| PlaceView { text: format!("{what} {}", shown(name)), tone: Tone::Busy };
        for (_, a) in &self.asks {
            match a {
                Ask::Load(l) => return busy("LOADING", &l.name),
                Ask::Track(_) => return busy("MAKING", "THE TRACK"),
                _ => {}
            }
        }
        let Some(line) = self.lists.line().filter(|_| !self.choosing()) else {
            return PlaceView::default();
        };
        if self.wish.is_some() {
            return busy("LOADING", &line.name);
        }
        if let Some(why) = self.refusal(ctx) {
            return PlaceView { text: why, tone: Tone::No };
        }
        if !line.loadable {
            return PlaceView::default();
        }
        let Some(place) = self.place(ctx) else {
            return PlaceView { text: "...".into(), tone: Tone::No };
        };
        self.may_go(ctx).map_or(place.view(), |old| PlaceView { text: format!("MAY REPLACE {}", old.name), tone: Tone::Care })
    }

    /// `stay`: goes on to the next line, for trying sounds.
    pub(super) fn press_load(&mut self, ctx: &mut Ctx, stay: bool) {
        if !self.busy() {
            self.load(ctx, Wish { stay, again: false });
        }
    }

    fn load(&mut self, ctx: &mut Ctx, wish: Wish) {
        let Some(line) = self.lists.line().filter(|l| l.loadable) else {
            return;
        };
        if let Some(why) = self.refusal(ctx) {
            ctx.say(&why);
            return;
        }
        let (Some(track), Some(place), true) = (ctx.track_id(), self.place(ctx), self.lists.fresh()) else {
            self.wish = Some(wish); // when Live said the rest
            return;
        };
        let mut more = place.json();
        (more["item"], more["track"]) = (line.item.into(), track_ref(track).into());
        let old = if let Place::Replace(_, name) = place { Some(name) } else { None };
        let load =
            Load { wish, track, item: line.item, name: line.name.clone(), kind: self.kind(), old, may_go: self.may_go(ctx) };
        self.quiet(ctx);
        self.asks.push((ctx.ask("browser", "load_on", more), Ask::Load(load)));
    }

    pub(super) fn try_wish(&mut self, ctx: &mut Ctx) {
        if let Some(w) = self.wish.take() {
            self.load(ctx, w);
        }
    }

    fn loaded(&mut self, ctx: &mut Ctx, l: &Load, data: &Value) {
        let device = data["device_id"].as_u64();
        let track = data["track_id"].as_u64().unwrap_or(l.track);
        let (name, elsewhere) = (shown(&l.name), data["placed"] == false);
        ctx.say(&match &l.old {
            _ if track != l.track => format!("LOADED {name} ON A NEW TRACK"),
            Some(old) if elsewhere => format!("LOADED {name}, BUT AT ANOTHER PLACE. {old} STAYS"),
            None if elsewhere => format!("LOADED {name}, BUT AT ANOTHER PLACE"),
            Some(old) if device.is_none() => format!("LOADED {name}, {old} STAYS"), // a plugin that comes later
            _ => format!("LOADED {name}"),
        });
        ctx.watch(l.may_go.clone().filter(|_| track == l.track), device);
        if ctx.track_id() == Some(l.track) {
            if track != l.track {
                ctx.pick_track(track);
            }
            if let Some(id) = device {
                ctx.pick_device(id);
                self.mine = Some(Mine { id, kind: l.kind });
            }
            if let Some(id) = data["clip_id"].as_u64() {
                ctx.pick_clip(Some(id));
            }
        }
        if !self.open {
            return;
        }
        if !l.wish.stay {
            ctx.leave();
        } else if self.lists.line().is_some_and(|x| x.item == l.item) {
            // no preview: it would sound over the new one
            self.lists.go(self.lists.at(), 1, ctx.now);
            self.listen = None;
        }
    }

    pub(super) fn make_track(&mut self, ctx: &mut Ctx, n: u8) {
        if let (Some((_, kind)), false) = (TRACKS.get(usize::from(n)), self.busy()) {
            let own = ctx.track_id();
            let after = own.map_or("master".into(), track_ref); // after the master: at the end
            self.asks.push((ctx.ask("track", "create", json!({"kind": kind, "after": after})), Ask::Track(own)));
        }
    }

    pub(super) fn previews(ctx: &Ctx) -> bool {
        ctx.kept.is(PREVIEW)
    }

    pub(super) fn switch_preview(&mut self, ctx: &mut Ctx) {
        let on = !Self::previews(ctx);
        ctx.kept.set(PREVIEW, if on { true.into() } else { Value::Null });
        self.quiet(ctx);
        self.listen = on.then_some(ctx.now);
    }

    /// Plays the picked line, once the hand rests.
    pub(super) fn preview(&mut self, ctx: &mut Ctx) {
        if self.busy() || !self.lists.fresh() || self.listen.is_none_or(|at| ctx.now < at) {
            return;
        }
        self.listen = None;
        // a device alone makes no sound
        let line = self.lists.line().filter(|l| Self::previews(ctx) && l.loadable && !l.device);
        match line.map(|l| l.item) {
            Some(item) => {
                self.asks.push((ctx.ask("browser", "preview", json!({"item": item})), Ask::Preview));
                self.sounds = true;
            }
            None => self.quiet(ctx),
        }
    }

    pub(super) fn quiet(&mut self, ctx: &mut Ctx) {
        self.listen = None;
        if std::mem::take(&mut self.sounds) && ctx.state() == State::Ready {
            ctx.ask("browser", "preview_stop", json!({}));
        }
    }

    /// True: it was ours, and the screen need not say it.
    pub(super) fn hear(&mut self, ctx: &mut Ctx, a: &Answer) -> bool {
        let Some(i) = self.asks.iter().position(|(id, _)| *id == a.id) else {
            return false;
        };
        let gone = |no: &Refused| no.code == "gone";
        match (self.asks.remove(i).1, &a.data) {
            (Ask::Open(q), Ok(data)) => {
                let same = self.lists.answer(&q, model::folder(data));
                if !same && self.wish.take().is_some() {
                    ctx.say("IT IS NOT THERE ANY MORE");
                }
            }
            (Ask::Open(_), Err(no)) if gone(no) => self.lists.forget(),
            (Ask::Open(q), Err(_)) => {
                self.lists.refused(&q);
                self.wish = None;
                return false;
            }
            (Ask::Load(l), Ok(data)) => self.loaded(ctx, &l, data),
            (Ask::Load(l), Err(no)) if gone(no) && !l.wish.again && self.open => {
                self.lists.forget();
                if self.lists.line().is_some_and(|x| x.item == l.item) {
                    self.wish = Some(Wish { again: true, ..l.wish });
                }
            }
            (Ask::Load(_), Err(_)) => return false,
            (Ask::Track(own), Ok(data)) => {
                if let (Some(id), true) = (data["id"].as_u64(), ctx.track_id() == own) {
                    ctx.pick_track(id);
                    self.made = self.open;
                }
            }
            (Ask::Track(_), Err(_)) => return false,
            (Ask::Preview, Err(no)) if gone(no) => {
                self.lists.forget();
                self.listen = Some(ctx.now);
            }
            (Ask::Preview, _) => {}
        }
        true
    }
}
