//! Which notes the pads of keys and chords have: the scale of the Set, and how they lie.

use crate::ctx::Ctx;

/// Bottom left without a shift: C1, as Push has it.
const LOWEST: i32 = 36;
const MAJOR: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];

pub struct Tune {
    /// The notes of one octave, over C1.
    notes: Vec<i32>,
    /// From a pad to the one above it.
    pub up: i32,
    root: u8,
    steps: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Root,
    InScale,
    Other,
}

impl Tune {
    /// As the page SCALE says.
    pub fn new(ctx: &Ctx) -> Self {
        let (root, steps) = scale(ctx);
        let text = |name| ctx.kept.text(name);
        let fixed = text("fixed") == "on";
        // before Live told us the scale, and one without notes: all of them
        let in_key = text("in_key") != "off" && !steps.is_empty();
        let up = match (text("rows"), in_key) {
            ("sequent", _) => 8,
            ("thirds", true) => 2,
            ("thirds", false) => 4,
            (_, true) => 3,
            (_, false) => 5,
        };
        let first = if fixed { 0 } else { i32::from(root) };
        let has = |n: &i32| !in_key || steps.contains(&((n + 12 - i32::from(root)) % 12).try_into().unwrap_or(0));
        let notes = (first..first + 12).filter(has).collect();
        Self { notes, up, root, steps }
    }

    /// For chords: only the scale, and it starts with the root.
    pub fn chords(ctx: &Ctx) -> Self {
        let (root, mut steps) = scale(ctx);
        if steps.is_empty() {
            steps = MAJOR.to_vec();
        }
        let notes = steps.iter().map(|s| i32::from(root) + i32::from(*s)).collect();
        Self { notes, up: 0, root, steps }
    }

    /// Notes in an octave.
    pub fn len(&self) -> i32 {
        self.notes.len() as i32
    }

    /// The `i`th note from the lowest one, moved as the octave buttons say. None: there is no such note.
    pub fn note(&self, ctx: &Ctx, i: i32) -> Option<u8> {
        let (len, i) = (self.len(), i + ctx.playing.step);
        let n = LOWEST + (ctx.playing.octave + i.div_euclid(len)) * 12 + self.notes[i.rem_euclid(len) as usize];
        u8::try_from(n).ok().filter(|n| *n < 128)
    }

    pub fn role(&self, note: u8) -> Role {
        match (note + 12 - self.root) % 12 {
            0 => Role::Root,
            n if self.steps.contains(&n) => Role::InScale,
            _ => Role::Other,
        }
    }
}

/// Root, and the half tones over it from low to high.
fn scale(ctx: &Ctx) -> (u8, Vec<u8>) {
    ctx.set.scale.as_ref().map_or((0, vec![]), |s| {
        let mut steps: Vec<_> = s.steps.iter().copied().filter(|n| *n < 12).collect();
        steps.sort_unstable();
        steps.dedup();
        (s.root, steps)
    })
}
