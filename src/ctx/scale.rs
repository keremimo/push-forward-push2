//! The scale of the Set. A change counts at once, and when Live has done it we look what it is.

use super::{Ask, Ctx};
use crate::model::{self, SCALES, Scale};
use push_app::script::Refused;
use serde_json::{Value, json};

impl Ctx {
    pub fn set_root(&mut self, root: u8) {
        self.change_scale(json!({"root": root}), |s| s.root = root);
    }

    /// One of [`SCALES`].
    pub fn set_scale(&mut self, n: usize) {
        if let Some((name, steps)) = SCALES.get(n) {
            self.change_scale(json!({"name": name}), |s| (s.name, s.steps) = ((*name).into(), steps.to_vec()));
        }
    }

    fn change_scale(&mut self, more: Value, change: impl FnOnce(&mut Scale)) {
        if let Some(s) = &mut self.set.scale {
            change(s);
            self.ask_as(Ask::Scale, "notes", "set_scale", more);
        }
    }

    fn changing(&self) -> bool {
        self.asked.iter().any(|a| a.1 == Ask::Scale)
    }

    pub(super) fn hear_scale(&mut self, data: &Value) {
        self.scale_told = model::scale(data);
        if !self.changing() {
            self.set.scale = self.scale_told.clone();
        }
    }

    pub(super) fn scale_changed(&mut self, no: Option<Refused>) {
        if let Some(no) = no {
            self.say_no(&no);
            if !self.changing() {
                self.set.scale = self.scale_told.clone();
            }
        } else if !self.changing() {
            self.ask_as(Ask::LookAtScale, "notes", "scale", json!({}));
        }
    }
}
