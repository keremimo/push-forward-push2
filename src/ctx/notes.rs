//! Edits of single notes in the own clip. Each counts at once: it is put into [`super::Set::notes`], and again when Live
//! says how the notes are before it did the edit. A note that we added has a number of our own until Live gave it one. An
//! edit of such a note waits for that.

use super::{Ask, Ctx, Told};
use crate::model::Note;
use push_app::script::Refused;
use serde_json::{Value, json};
use std::time::Duration;

/// Numbers from here on are ours.
const OURS: u64 = 1 << 63;
const LOST: Duration = Duration::from_secs(5);

#[derive(Clone, Debug)]
enum Edit {
    Add(Vec<Note>),
    /// One value of these notes. The names are those of `clip.edit_notes`.
    Change(&'static str, Vec<(u64, f64)>),
    Remove(Vec<u64>),
    /// The turn is over: what comes is another Undo.
    End,
}

struct Open {
    clip: u64,
    edit: Edit,
    /// Of a knob: all of one turn is one Undo.
    turn: bool,
    /// Our number for the answer, and when it went out.
    sent: Option<(u64, Duration)>,
}

/// In the order they were made. An edit leaves when Live answered.
#[derive(Default)]
pub(super) struct NoteEdits {
    count: u64,
    all: Vec<Open>,
}

impl Edit {
    fn ids(&self) -> Vec<u64> {
        match self {
            Self::Add(n) => n.iter().map(|n| n.id).collect(),
            Self::Change(_, v) => v.iter().map(|v| v.0).collect(),
            Self::Remove(ids) => ids.clone(),
            Self::End => vec![],
        }
    }

    fn put(&self, notes: &mut Vec<Note>) {
        match self {
            Self::Add(new) => notes.extend(new),
            Self::Change(name, values) => {
                for n in notes {
                    if let Some((_, v)) = values.iter().find(|v| v.0 == n.id) {
                        match *name {
                            "start" => n.start = *v,
                            "length" => n.length = *v,
                            "velocity" => n.velocity = *v,
                            "chance" => n.chance = *v,
                            _ => n.mute = *v > 0.5,
                        }
                    }
                }
            }
            Self::Remove(ids) => notes.retain(|n| !ids.contains(&n.id)),
            Self::End => {}
        }
    }

    /// Without this note, or with its new number.
    fn rename(&mut self, old: u64, new: Option<u64>) {
        match self {
            Self::Change(_, values) => {
                values.retain(|v| v.0 != old || new.is_some());
                values.iter_mut().filter(|v| v.0 == old).for_each(|v| v.0 = new.unwrap_or(old));
            }
            Self::Remove(ids) => {
                ids.retain(|id| *id != old || new.is_some());
                ids.iter_mut().filter(|id| **id == old).for_each(|id| *id = new.unwrap_or(old));
            }
            Self::Add(_) | Self::End => {}
        }
    }

    fn json(&self) -> Value {
        match self {
            Self::Add(notes) => {
                let note = |n: &Note| json!({"pitch": n.pitch, "start": round(n.start), "length": round(n.length), "velocity": n.velocity});
                json!({"add": notes.iter().map(note).collect::<Vec<_>>()})
            }
            Self::Change(name, values) => {
                let one = |(id, v): &(u64, f64)| {
                    let v = if *name == "mute" { json!(*v > 0.5) } else { json!(round(*v)) };
                    json!({"id": id, *name: v})
                };
                json!({"change": values.iter().map(one).collect::<Vec<_>>()})
            }
            Self::Remove(ids) => json!({"remove": ids}),
            Self::End => Value::Null,
        }
    }
}

fn round(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

/// Live knows it by this number.
pub(super) fn is_known(id: u64) -> bool {
    id < OURS
}

impl Ctx {
    /// The notes of the own clip, as far as Live told of them and as we changed them since.
    pub fn notes(&self) -> &[Note] {
        self.set.notes.get().filter(|n| Some(n.clip) == self.clip_id()).map_or(&[], |n| &n.notes)
    }

    fn edit_notes(&mut self, clip: u64, edit: Edit, turn: bool) {
        if let Told::Is(n) = &mut self.set.notes
            && n.clip == clip
        {
            edit.put(&mut n.notes);
        }
        self.edits.all.push(Open { clip, edit, turn, sent: None });
    }

    /// Their numbers do not count.
    pub fn add_notes(&mut self, clip: u64, mut notes: Vec<Note>) {
        for n in &mut notes {
            n.id = OURS + self.edits.count;
            self.edits.count += 1;
        }
        self.edit_notes(clip, Edit::Add(notes), false);
    }

    /// One value of notes, by number.
    pub fn change_notes(&mut self, clip: u64, name: &'static str, values: Vec<(u64, f64)>, turn: bool) {
        // while Live still does the last one, only the newest value waits
        let same = |o: &&mut Open| matches!(&o.edit, Edit::Change(n, v) if *n == name && v.iter().map(|v| v.0).eq(values.iter().map(|v| v.0)));
        let waits = self.edits.all.iter_mut().rev().take_while(|o| matches!(o.edit, Edit::Change(..)) && o.sent.is_none());
        match waits.filter(|o| turn && o.turn && o.clip == clip).find(same) {
            Some(o) => {
                o.edit = Edit::Change(name, values);
                if let (Told::Is(n), true) = (&mut self.set.notes, turn) {
                    o.edit.put(&mut n.notes);
                }
            }
            None => self.edit_notes(clip, Edit::Change(name, values), turn),
        }
    }

    pub fn remove_notes(&mut self, clip: u64, ids: Vec<u64>) {
        self.edit_notes(clip, Edit::Remove(ids), false);
    }

    /// The hand left the knob.
    pub fn end_turn(&mut self) {
        self.edits.all.push(Open { clip: 0, edit: Edit::End, turn: false, sent: None });
    }

    pub(super) fn send_notes(&mut self) {
        let now = self.now;
        if self.edits.all.iter().any(|o| o.sent.is_some_and(|s| now > s.1 + LOST)) {
            self.edits.all.clear();
            self.look_again();
        }
        let mut turns = self.edits.all.iter().any(|o| o.turn && o.sent.is_some());
        let mut late = false; // one waits
        let mut i = 0;
        while let Some(o) = self.edits.all.get_mut(i) {
            if o.sent.is_some() {
                i += 1;
                continue;
            }
            if matches!(o.edit, Edit::End) {
                if late {
                    return;
                }
                self.edits.all.remove(i);
                self.ask("undo", "end", json!({}));
                continue;
            }
            let ids = o.edit.ids();
            let new = matches!(o.edit, Edit::Add(_));
            if (o.turn && turns) || (!new && ids.iter().any(|id| !is_known(*id))) {
                (late, i) = (true, i + 1);
                continue;
            }
            self.edits.count += 1;
            let n = self.edits.count;
            (o.sent, turns) = (Some((n, now)), turns || o.turn);
            let mut more = o.edit.json();
            more["clip_id"] = o.clip.into();
            if o.turn {
                more["turn"] = true.into();
            }
            self.ask_as(Ask::Notes(n), "clip", "edit_notes", more);
            i += 1;
        }
    }

    pub(super) fn notes_edited(&mut self, n: u64, data: Result<Value, Refused>) {
        let Some(i) = self.edits.all.iter().position(|o| o.sent.is_some_and(|s| s.0 == n)) else {
            return;
        };
        let done = self.edits.all.remove(i);
        let ours = if let Edit::Add(notes) = &done.edit { notes.iter().map(|n| n.id).collect() } else { vec![] };
        let new: Vec<_> = data.iter().flat_map(|d| d["added"].as_array()).flatten().filter_map(Value::as_u64).collect();
        let named = data.is_ok() && new.len() == ours.len();
        for (i, old) in ours.iter().enumerate() {
            let new = new.get(i).copied().filter(|_| named);
            self.edits.all.iter_mut().for_each(|o| o.edit.rename(*old, new));
            let notes = self.set.notes.get_mut().into_iter().flat_map(|n| &mut n.notes);
            notes.filter(|n| n.id == *old).for_each(|n| n.id = new.unwrap_or(*old));
        }
        self.edits.all.retain(|o| matches!(o.edit, Edit::End) || !o.edit.ids().is_empty());
        if !named {
            self.look_again();
        }
        match data {
            Err(no) if no.code == "bad_note" => self.say("THE NOTES ARE OTHERS BY NOW"),
            Err(no) => self.say_no(&no),
            Ok(_) => {}
        }
    }

    /// What we show is not what Live has: it tells it once more.
    fn look_again(&mut self) {
        self.own.sent.remove("notes");
    }

    /// Live said how the notes are. What it did not do yet comes on top.
    pub(super) fn edit_again(&mut self) {
        if let Told::Is(n) = &mut self.set.notes {
            self.edits.all.iter().filter(|o| o.clip == n.clip).for_each(|o| o.edit.put(&mut n.notes));
        }
    }
}
