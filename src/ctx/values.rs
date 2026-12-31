//! All values that a knob or a button can change, in one place: what Live says of them, and what we send. A new one: one
//! more line in `What` or `Switch`, and the compiler says where it is missing.

use super::clip_values::{Field, RECORD_GRIDS};
use super::own::track_ref;
use super::{Ask, Ctx};
use crate::model::{Chain, Param, Track};
use crate::view::Knob;
use serde_json::{Value, json};

/// What a knob turns. The numbers are Live's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Tempo,
    Swing,
    Master,
    Volume(u64),
    Pan(u64),
    /// Track, and which send.
    Send(u64, usize),
    /// Of the own device.
    Param(u64),
    /// Of the own clip.
    Clip(u64, Field),
    /// Out of [`RECORD_GRIDS`].
    RecordQuantize,
}

/// What a button turns on and off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    Mute(u64),
    Solo(u64),
    Arm(u64),
    /// The tracks of a group are hidden.
    Fold(u64),
    Metronome,
    SessionRecord,
    RecordMode,
    /// On the own track, or beside the own device.
    Device(u64),
    /// Chains of the own rack.
    ChainMute(u64),
    ChainSolo(u64),
    Automation,
}

fn bpm(v: f64) -> String {
    format!("{v:.2} BPM")
}

fn percent(v: f64) -> String {
    format!("{} %", (v * 1000.).round() / 10.)
}

/// Live's own words for a value it did not tell us yet, as Live 13 writes them. None: we do not know them.
fn words(what: What, v: f64) -> Option<String> {
    let db = |zero: f64| (v >= 0.4).then(|| format!("{:.1} dB", (v - zero) * 40. + 0.)); // + 0.: no "-0.0"
    match what {
        What::Tempo => Some(bpm(v)),
        What::Param(_) | What::Clip(..) | What::RecordQuantize => None,
        What::Swing => Some(percent(v)),
        What::Master | What::Volume(_) => db(0.85),
        What::Send(..) => db(1.),
        What::Pan(_) => Some(match (v * 50.).round() as i32 {
            0 => "C".into(),
            n if n < 0 => format!("{}L", -n),
            n => format!("{n}R"),
        }),
    }
}

impl Ctx {
    /// Any track, by Live's number.
    pub fn find_track(&self, id: u64) -> Option<&Track> {
        let t = &self.set.tracks;
        t.tracks.iter().chain(&t.returns).chain(&t.master).find(|t| t.id == id)
    }

    fn find_mut(&mut self, id: u64) -> Option<&mut Track> {
        let t = &mut self.set.tracks;
        t.tracks.iter_mut().chain(&mut t.returns).chain(&mut t.master).find(|t| t.id == id)
    }

    /// What Live says of it. None: not there.
    pub fn param(&self, what: What) -> Option<Param> {
        match what {
            What::Tempo => {
                let v = Some(self.set.transport.tempo).filter(|t| *t > 0.)?;
                Some(Param { v, min: 20., max: 999., text: bpm(v), enabled: true, ..Param::default() })
            }
            What::Swing => {
                let v = self.set.transport.swing;
                Some(Param { v, max: 1., name: "Swing".into(), text: percent(v), enabled: true, ..Param::default() })
            }
            What::Master => self.set.tracks.master.as_ref()?.volume.clone(),
            What::Volume(t) => self.find_track(t)?.volume.clone(),
            What::Pan(t) => self.find_track(t)?.pan.clone(),
            What::Send(t, i) => self.find_track(t)?.sends.iter().find(|s| s.index == i).cloned(),
            What::Param(id) => self.set.device.get()?.params.iter().find(|p| p.id == id).cloned(),
            What::Clip(id, f) => self.clip_param(id, f),
            What::RecordQuantize => Some(self.setting(what, self.set.transport.record_quantize, RECORD_GRIDS.len())),
        }
    }

    /// One of a list of Live's.
    fn setting(&self, what: What, n: usize, count: usize) -> Param {
        let (v, max) = (n.min(count - 1) as f64, (count - 1) as f64);
        Param { v, max, text: self.clip_words(what, v).unwrap_or_default(), whole: true, enabled: true, ..Param::default() }
    }

    /// Sets it to this value, as a knob would.
    pub fn put(&mut self, what: What, v: f64) {
        if let Some(p) = self.param(what) {
            self.turns.add(what, &p, v - self.shown(what, p.v), self.now);
        }
    }

    /// How it is called when it stands alone.
    pub(super) fn label(&self, what: What) -> String {
        let track = |id| self.find_track(id).map_or("", |t| t.name.as_str());
        match what {
            What::Tempo => "TEMPO".into(),
            What::Swing => "SWING".into(),
            What::Master => "MASTER".into(),
            What::Volume(t) => format!("{} VOLUME", track(t)),
            What::Pan(t) => format!("{} PAN", track(t)),
            What::Send(t, i) => format!("{} SEND {}", track(t), char::from(b'A' + (i % 26) as u8)),
            _ => self.param(what).map_or_else(String::new, |p| p.name),
        }
    }

    pub fn turn(&mut self, what: What, steps: i8) {
        let fine = self.held.is(crate::keys::Button::Shift);
        let Some(p) = self.param(what) else {
            return;
        };
        if self.turn_clip(what, &p, steps) {
            return;
        }
        if what == What::Tempo {
            self.turns.add(what, &p, f64::from(steps) * if fine { 0.1 } else { 1. }, self.now);
        } else if what == What::Swing {
            self.turns.add(what, &p, f64::from(steps) * if fine { 0.001 } else { 0.01 }, self.now);
        } else {
            self.turns.turn(what, &p, steps, fine, self.now);
        }
    }

    /// The newest value: from the hand, else from Live.
    pub fn shown(&self, what: What, live: f64) -> f64 {
        self.turns.shown(what, live, self.now)
    }

    /// For the screen.
    pub fn knob(&self, what: What) -> Option<Knob> {
        let p = self.param(what)?;
        let v = self.shown(what, p.v);
        let item = || p.items.get((v - p.min).round() as usize).cloned();
        let new = || self.clip_words(what, v).or_else(item).or_else(|| words(what, v));
        let text = if v == p.v { None } else { new() };
        Some(Knob {
            name: p.name,
            text: text.unwrap_or(p.text),
            at: if p.max > p.min { (v - p.min) / (p.max - p.min) } else { 0. },
            middle: p.min == -p.max,
            on: p.enabled,
        })
    }

    /// For the screen, alone on it.
    pub fn big_knob(&self, what: What) -> Option<Knob> {
        Some(Knob { name: self.label(what), ..self.knob(what)? })
    }

    pub(super) fn send_turns(&mut self) {
        for (what, v) in self.turns.send(self.now) {
            self.asked.retain(|a| !matches!(a.1, Ask::Turn(w, _) if w == what)); // an answer that is late must not count for this one
            let v = (v * 1e5).round() / 1e5;
            let mixer = |track: String, more: Value| {
                let mut m = json!({"track": track, "turn": true});
                m.as_object_mut().into_iter().for_each(|m| m.extend(more.as_object().cloned().unwrap_or_default()));
                ("track", "set", m)
            };
            let (ns, cmd, more) = match what {
                What::Tempo => ("transport", "set_tempo", json!({"v": v})),
                What::Swing => ("transport", "set", json!({"swing": v})),
                What::Master => mixer("master".into(), json!({"volume": v})),
                What::Volume(t) => mixer(track_ref(t), json!({"volume": v})),
                What::Pan(t) => mixer(track_ref(t), json!({"pan": v})),
                What::Send(t, i) => mixer(track_ref(t), json!({"send": {"index": i, "value": v}})),
                What::Param(id) => ("device", "set_param", json!({"param_id": id, "value": v, "turn": true})),
                What::Clip(id, f) => match self.clip_set(id, f, v) {
                    Some(m) => ("clip", "set", m),
                    None => {
                        self.turns.answered(what);
                        continue;
                    }
                },
                What::RecordQuantize => ("transport", "set", json!({"record_quantize": v as i64})),
            };
            self.ask_as(Ask::Turn(what, v), ns, cmd, more);
        }
    }

    /// Live has this value now. Its next word about it can be 2 s away, and the hand goes on from here.
    pub(super) fn took(&mut self, what: What, v: f64, answer: &Value) {
        let p = match what {
            What::Tempo => {
                self.set.transport.tempo = v;
                return;
            }
            What::Param(id) => {
                let p = self.set.device.get_mut().and_then(|d| d.params.iter_mut().find(|p| p.id == id));
                p.into_iter().for_each(|p| p.v = v); // if the answer does not say it
                return self.was_reset(what, answer);
            }
            What::Clip(id, f) => return self.clip_took(id, f, v),
            What::RecordQuantize => return self.set.transport.record_quantize = v as usize,
            What::Swing => return self.set.transport.swing = v,
            What::Master => self.set.tracks.master.as_mut().and_then(|m| m.volume.as_mut()),
            What::Volume(t) => self.find_mut(t).and_then(|t| t.volume.as_mut()),
            What::Pan(t) => self.find_mut(t).and_then(|t| t.pan.as_mut()),
            What::Send(t, i) => self.find_mut(t).and_then(|t| t.sends.iter_mut().find(|s| s.index == i)),
        };
        if let Some(p) = p {
            p.v = v;
            p.text = words(what, v).unwrap_or_else(|| p.text.clone());
        }
    }

    /// Of a parameter Live says the new value and its words. Of the mixer it says them with the next topic.
    pub(super) fn was_reset(&mut self, what: What, answer: &Value) {
        let What::Param(id) = what else { return };
        let p = self.set.device.get_mut().and_then(|d| d.params.iter_mut().find(|p| p.id == id));
        if let (Some(p), Some(new)) = (p, crate::model::param(answer)) {
            *p = Param { id, index: p.index, ..new };
        }
    }

    /// None: not there.
    fn is_on(&mut self, what: Switch) -> Option<&mut bool> {
        Some(match what {
            Switch::Mute(t) => &mut self.find_mut(t)?.mute,
            Switch::Solo(t) => &mut self.find_mut(t)?.solo,
            Switch::Arm(t) => &mut self.find_mut(t)?.arm,
            Switch::Fold(t) => self.find_mut(t)?.folded.as_mut()?,
            Switch::Metronome => &mut self.set.transport.metronome,
            Switch::SessionRecord => &mut self.set.transport.session_record,
            Switch::RecordMode => &mut self.set.transport.record_mode,
            Switch::Device(id) => return self.states_of(id).into_iter().next(),
            Switch::ChainMute(id) => &mut self.chain_mut(id)?.mute,
            Switch::ChainSolo(id) => &mut self.chain_mut(id)?.solo,
            Switch::Automation => &mut self.set.transport.automation,
        })
    }

    fn chain_mut(&mut self, id: u64) -> Option<&mut Chain> {
        self.set.device.get_mut()?.chains.iter_mut().find(|c| c.id == id)
    }

    /// Live tells of a device in more than one place.
    fn states_of(&mut self, id: u64) -> Vec<&mut bool> {
        let on_track = self.set.track.get_mut().into_iter().flat_map(|t| &mut t.devices);
        let beside = self.set.device.get_mut().into_iter().flat_map(|d| &mut d.siblings);
        on_track.chain(beside).filter(|d| d.id == id).map(|d| &mut d.on).collect()
    }

    pub(super) fn set_switch(&mut self, what: Switch, on: bool) {
        if let Switch::Device(id) = what {
            self.states_of(id).into_iter().for_each(|state| *state = on);
        } else if let Some(state) = self.is_on(what) {
            *state = on;
        }
    }

    /// Counts at once, so that a second press takes it back.
    pub fn switch(&mut self, what: Switch) {
        let Some(state) = self.is_on(what) else {
            return;
        };
        let on = !*state;
        self.set_switch(what, on);
        if matches!(what, Switch::Arm(t) if self.clips.armed == Some(t)) {
            self.clips.armed = None; // the user's from now on
        }
        let chain = |id: u64, more: &str| ("device", "set_chain", json!({"chain_id": id, more: on}));
        let (ns, cmd, more) = match what {
            Switch::Mute(t) => ("track", "set", json!({"track": track_ref(t), "mute": on})),
            Switch::Solo(t) => ("track", "set", json!({"track": track_ref(t), "solo": on})),
            Switch::Arm(t) => ("track", "set", json!({"track": track_ref(t), "arm": on})),
            Switch::Fold(t) => ("track", "set", json!({"track": track_ref(t), "fold": on})),
            Switch::Metronome => ("transport", "set", json!({"metronome": on})),
            Switch::SessionRecord => ("transport", "set", json!({"session_record": on})),
            Switch::RecordMode => ("transport", "set", json!({"record_mode": on})),
            Switch::Device(id) => ("device", "set_active", json!({"device_id": id, "on": on})),
            Switch::ChainMute(id) => chain(id, "mute"),
            Switch::ChainSolo(id) => chain(id, "solo"),
            Switch::Automation => ("transport", "set", json!({"automation": on})),
        };
        self.ask_as(Ask::Switch(what, on), ns, cmd, more);
    }

    /// Live said something that can be from before it had our presses.
    pub(super) fn switch_again(&mut self) {
        let open: Vec<_> = self.asked.iter().map(|a| a.1).collect();
        for ask in open {
            if let Ask::Switch(what, on) = ask {
                self.set_switch(what, on);
            }
        }
    }
}
