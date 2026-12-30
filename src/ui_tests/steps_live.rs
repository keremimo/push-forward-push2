//! A made-up Live that keeps the notes of one clip, answers when it is told to, and speaks of them as the real one.

use super::notes::{major, own_track};
use super::*;

pub const CLIP: u64 = 1001;
/// The first track that `Bench::plays` has.
const TRACK_2: u64 = 102;

/// `[id, pitch, start, length, velocity, mute, chance]`
pub fn note(id: u64, pitch: u8, start: f64) -> Value {
    json!([id, pitch, start, 0.25, 100.0, false, 1.0])
}

/// The topic `own.clip` of the own track, so many beats long.
pub fn clip(beats: f64) -> Value {
    let mut c = own_clip(true);
    (c["track"], c["length"], c["loop_end"], c["end"]) = (2.into(), beats.into(), beats.into(), beats.into());
    c
}

pub fn rack() -> Value {
    let pad = |note: u8, name: &str| json!({"note": note, "name": name, "mute": false, "solo": false, "color": 0x31_ADFF, "chain_id": 900 + u32::from(note)});
    json!({"device_id": 77, "selected": 36, "pads": [pad(36, "Kick"), pad(37, "Snare"), pad(38, "Hat")]})
}

pub struct Seq {
    pub b: Bench,
    /// The clip as Live has it.
    pub notes: Vec<Value>,
    /// Edits that wait for their answer.
    pub open: Vec<(u64, Value)>,
    /// All that went out but `own.set` and these.
    pub others: Vec<Value>,
    next: u64,
}

impl Seq {
    fn new(saved: Value, more: Value, notes: Vec<Value>, beats: f64) -> Self {
        let mut more = more;
        more["clip_id"] = CLIP.into();
        let b = Bench::plays(&saved, more).0;
        let mut s = Self { b, notes, open: vec![], others: vec![], next: 5000 };
        s.topic("scale", major(0));
        s.topic("own.clip", clip(beats));
        s.wait(25);
        s
    }

    /// A drum rack, and a clip with these notes.
    pub fn drums(notes: Vec<Value>, beats: f64) -> Self {
        let mut s = Self::new(json!({}), json!({"drum_rack": 77}), notes, beats);
        s.topic("own.drums", rack());
        s
    }

    /// Keys, with this layout.
    pub fn keys(layout: &str, notes: Vec<Value>) -> Self {
        Self::new(json!({"keys": layout}), json!({}), notes, 16.)
    }

    /// The own track has no clip.
    pub fn empty(saved: Value) -> Self {
        let mut b = Bench::plays(&saved, json!({"drum_rack": 77, "clip_id": null})).0;
        b.topic("own.clip", Value::Null);
        b.topic("own.drums", rack());
        b.wait(25);
        Self { b, notes: vec![], open: vec![], others: vec![], next: 5000 }
    }

    /// Returns the edits that went out now.
    pub fn on(&mut self, m: Msg) -> Vec<Value> {
        let looks = self.b.looks;
        let sent = self.b.all(m);
        let mut edits = vec![];
        for (id, v) in sent {
            if v["cmd"] == "edit_notes" {
                edits.push(v.clone());
                self.open.push((id, v));
            } else {
                self.others.push(v);
            }
        }
        if self.b.looks != looks {
            edits.extend(self.tell());
        }
        edits
    }

    pub fn press(&mut self, i: impl Into<Input>) -> Vec<Value> {
        self.on(Msg::Input(i.into()))
    }

    pub fn release(&mut self, b: Button) -> Vec<Value> {
        self.press(Input::Release(b))
    }

    pub fn up(&mut self, col: u8, row: u8) -> Vec<Value> {
        self.press(Input::Pad { col, row, velocity: 0 })
    }

    /// Down and up at once.
    pub fn tap(&mut self, col: u8, row: u8) -> Vec<Value> {
        let mut sent = self.press(pad(col, row));
        sent.extend(self.up(col, row));
        sent
    }

    pub fn topic(&mut self, name: &str, data: Value) -> Vec<Value> {
        self.on(Msg::Live(LiveMsg::Line(json!({"topic": name, "data": data}))))
    }

    pub fn wait(&mut self, ms: u64) -> Vec<Value> {
        self.b.now += Duration::from_millis(ms);
        self.on(Msg::Tick)
    }

    /// Live speaks of the notes in the part that it was asked for.
    pub fn tell(&mut self) -> Vec<Value> {
        let part = &self.b.own["notes"];
        let (from, to) = (part["from"].as_f64().unwrap(), part["to"].as_f64().unwrap());
        let has = |n: &&Value| (from..to).contains(&n[2].as_f64().unwrap());
        let notes: Vec<_> = self.notes.iter().filter(has).cloned().collect();
        self.topic("own.notes", json!({"clip_id": CLIP, "from": from, "to": to, "notes": notes}))
    }

    fn edit(&mut self, v: &Value) -> Result<Value, Value> {
        let list = |k: &str| v[k].as_array().cloned().unwrap_or_default();
        let number = |x: &Value| x["id"].as_u64().or(x.as_u64()).unwrap();
        let ids: Vec<_> = list("change").iter().chain(&list("remove")).map(number).collect();
        let gone: Vec<_> = ids.iter().filter(|id| !self.notes.iter().any(|n| n[0] == **id)).collect();
        if !gone.is_empty() {
            return Err(json!({"ids": gone}));
        }
        assert!(["add", "change", "remove"].iter().any(|k| !list(k).is_empty()));
        self.notes.retain(|n| !list("remove").contains(&n[0]));
        for c in list("change") {
            let n = self.notes.iter_mut().find(|n| n[0] == c["id"]).unwrap();
            for (i, k) in ["id", "pitch", "start", "length", "velocity", "mute", "chance"].iter().enumerate() {
                if !c[*k].is_null() {
                    n[i] = c[*k].clone();
                }
            }
        }
        let mut added = vec![];
        for a in list("add") {
            self.next += 1;
            added.push(self.next);
            self.notes.push(json!([self.next, a["pitch"], a["start"], a["length"], a["velocity"], false, 1.0]));
        }
        Ok(json!({"added": added}))
    }

    /// Answers the oldest edit.
    pub fn serve(&mut self) -> Vec<Value> {
        let (id, v) = self.open.remove(0);
        let line = match self.edit(&v) {
            Ok(data) => json!({"id": id, "ok": true, "data": data}),
            Err(data) => json!({"id": id, "ok": false, "error": "bad_note", "data": data}),
        };
        self.on(Msg::Live(LiveMsg::Line(line)))
    }

    /// Until nothing is open, and Live said how it is.
    pub fn settle(&mut self) {
        while !self.open.is_empty() {
            self.serve();
        }
        self.tell();
        assert!(self.open.is_empty());
    }

    pub fn play(&mut self, pos: f64) {
        self.topic("own.play", json!({"playing": true, "beat": 100.0 + pos, "tempo": 120.0, "pos": pos}));
    }

    pub fn said(&self) -> String {
        self.b.said()
    }

    pub fn lit(&self, col: usize, row: usize) -> bool {
        // the grey of a beat, and what plays, are no notes
        ![0, dim(dim(WHITE)), dim(GREEN)].contains(&self.b.pad(col, row))
    }

    /// The first note's number, start, length, velocity, mute and chance.
    pub fn first(&self) -> &Value {
        &self.notes[0]
    }

    /// Track 2 has that clip in its first slot now.
    pub fn clip_comes(&mut self, scene: usize) -> Vec<Value> {
        let mut w = window(&self.b.own["window"], 12, 10);
        let first = self.b.own["window"]["scene"].as_u64().unwrap() as usize;
        w["grid"][scene - first][2] = json!({"id": CLIP, "name": "", "color": 1, "midi": true});
        let mut sent = self.topic("own.window", w);
        assert_eq!(self.b.own["clip_id"], CLIP);
        sent.extend(self.topic("own.clip", clip(4.)));
        sent.extend(self.wait(25));
        sent
    }

    pub fn track(&mut self, more: Value) {
        self.topic("own.track", own_track((TRACK_2 - 100) as usize, more));
    }
}

/// `clip.edit_notes` with that.
pub fn edits(more: Value) -> Value {
    let mut v = line("clip", "edit_notes", json!({"clip_id": CLIP}));
    v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    v
}

pub fn add(pitch: u8, start: f64, length: f64, velocity: u8) -> Value {
    edits(json!({"add": [{"pitch": pitch, "start": start, "length": length, "velocity": f64::from(velocity)}]}))
}
