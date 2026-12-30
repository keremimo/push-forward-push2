use super::{DIM, Pen, choices};
use crate::pages::setup::SetupView;

/// The lists are short: there is room below them.
pub fn draw(p: &mut Pen, s: &SetupView) {
    choices::draw(p, &s.lists);
    p.left(6, 152, &s.about, 135, DIM);
}
