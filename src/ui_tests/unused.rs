//! Controls that do nothing yet. The list only gets shorter.

use super::*;
use crate::ways::{Pressure, Strip};

/// Does any page with any pads take it, or look at it while it is held?
fn used(i: Input) -> bool {
    let modes: [fn() -> Bench; 3] = [Bench::ready, Bench::keys, || Bench::plays(&json!({}), json!({"drum_rack": 77})).0];
    let pages: Vec<_> = Bench::ready().ui.pages.iter().map(|p| p.button()).collect();
    pages.iter().flat_map(|p| modes.map(|m| (*p, m))).any(|(page, mode)| {
        let mut b = mode();
        b.press(page);
        b.release(page);
        let table = b.tables.last().copied().unwrap_or(Table::silent());
        let plays = match i {
            Input::Pressure { .. } => table.pressure == Pressure::Poly,
            Input::PressureAll(_) => table.pressure == Pressure::Channel,
            Input::Strip(_) => table.strip != Strip::Off,
            Input::Pedal(0, _) => table.sustain,
            _ => false,
        };
        plays || b.ui.pass(i) || {
            let Input::Press(button) = i else {
                return false;
            };
            // held while something else is pressed
            [pad(0, 0), pad(0, 7), Button::Lower(0).into(), Button::Scene(0).into()].into_iter().any(|other| {
                b.ui.ctx.held.press(button, b.now);
                b.ui.pass(other);
                let used = b.ui.ctx.held.used(button);
                b.ui.ctx.held.release(button, b.now);
                used
            })
        }
    })
}

#[test]
fn unused() {
    let knobs = (0..8).map(Enc::N).chain([Enc::Tempo, Enc::Swing, Enc::Master]);
    let of_pads = [PAD, Input::Pressure { col: 0, row: 0, value: 9 }];
    let others = [Input::Strip(9), Input::StripTouch(true), Input::Pedal(0, 127), Input::Pedal(1, 127)];
    let all = Button::all()
        .map(Input::Press)
        .chain(knobs.clone().map(|e| Input::Turn(e, 1)))
        .chain(knobs.map(|e| Input::Touch(e, true)))
        .chain(of_pads)
        .chain(others);
    let names: Vec<_> = all.filter(|i| !used(*i)).map(|i| format!("{i:?}")).collect();
    let want = "\
        Press(Master) Press(Setup) Press(Convert) Press(AddDevice) Press(AddTrack) Press(User) Press(New) Press(Automate) \
        Press(FixedLength) Press(Browse) Press(Clip) Press(DoubleLoop)";
    assert_eq!(names.join(" "), want);
}
