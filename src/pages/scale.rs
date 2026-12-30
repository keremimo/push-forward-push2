//! Scale: root and scale of the Set, and how the keys lie. The rest of the page is only for the Push 2.

use super::Page;
use super::choices::{Choice, ChoicesView, Hand};
use crate::ctx::Ctx;
use crate::keys::{Button, Input};
use crate::lights::Lamps;
use crate::model::{SCALES, Scale};
use crate::pads::play::keep_text;
use crate::view::Body;

const ROOTS: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
/// The name in the settings, and on the screen.
const ROWS: [(&str, &str); 3] = [("", "Fourths"), ("thirds", "Thirds"), ("sequent", "Sequent")];

#[derive(Default)]
pub struct ScalePage {
    hand: Hand,
}

/// Our own settings.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rows {
    pub chromatic: bool,
    pub fixed: bool,
    pub rows: usize,
}

pub fn view(scale: Option<&Scale>, r: Rows) -> ChoicesView {
    let (root, name) = scale.map_or_else(
        || (Choice::new("Root", &["-"], 0), Choice::new("Scale", &["-"], 0)),
        |s| {
            let known = SCALES.iter().position(|k| k.0 == s.name);
            let mut names: Vec<_> = SCALES.iter().map(|s| s.0).collect();
            if known.is_none() {
                names.push(&s.name); // one of the user
            }
            (Choice::new("Root", &ROOTS, s.root.into()), Choice::new("Scale", &names, known.unwrap_or(SCALES.len())))
        },
    );
    let rows = Choice::new("Rows", &ROWS.map(|r| r.1), r.rows);
    ChoicesView { lists: vec![root, name, Choice::switch("In Key", !r.chromatic), Choice::switch("Fixed", r.fixed), rows] }
}

fn now(ctx: &Ctx) -> ChoicesView {
    let text = |name| ctx.kept.text(name);
    let rows = ROWS.iter().position(|r| r.0 == text("rows")).unwrap_or(0);
    view(ctx.set.scale.as_ref(), Rows { chromatic: text("in_key") == "off", fixed: text("fixed") == "on", rows })
}

impl Page for ScalePage {
    fn button(&self) -> Button {
        Button::Scale
    }

    fn aside(&self) -> bool {
        true
    }

    fn name(&self) -> &'static str {
        "scale"
    }

    fn topics(&self) -> &'static [&'static str] {
        &["scale"]
    }

    fn input(&mut self, ctx: &mut Ctx, i: Input) -> bool {
        let v = now(ctx);
        let Some((list, n)) = self.hand.input(&v, i) else {
            return false;
        };
        match list {
            _ if n == v.lists[list].picked => {}
            0 => ctx.set_root(n as u8),
            1 => ctx.set_scale(n),
            2 => keep_text(ctx, "in_key", if n == 0 { "off" } else { "" }),
            3 => keep_text(ctx, "fixed", if n == 1 { "on" } else { "" }),
            _ => keep_text(ctx, "rows", ROWS[n].0),
        }
        true
    }

    fn body(&self, ctx: &Ctx) -> Body {
        Body::Choices(now(ctx))
    }

    fn lamps(&self, ctx: &Ctx, l: &mut Lamps) {
        now(ctx).lamps(l);
    }
}
