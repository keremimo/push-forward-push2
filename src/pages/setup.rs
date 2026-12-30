//! Setup: what stays until the next start, and what is what.

use super::Page;
use super::choices::{Choice, ChoicesView, Hand};
use crate::ctx::{Ctx, Kept};
use crate::keys::{Button, Input};
use crate::lights::Lamps;
use crate::power::{Level, Power, Setup, Stage};
use crate::view::Body;
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct SetupView {
    pub lists: ChoicesView,
    /// Versions and power.
    pub about: String,
}

struct List {
    name: &'static str,
    /// In the settings.
    key: &'static str,
    /// In the settings, and on the screen.
    options: &'static [(&'static str, &'static str)],
    /// It counts if there is nothing in the settings.
    start: usize,
}

const LEVELS: &[(&str, &str)] = &[("low", "Low"), ("medium", "Medium"), ("full", "Full")];

const fn list(name: &'static str, key: &'static str, options: &'static [(&'static str, &'static str)], start: usize) -> List {
    List { name, key, options, start }
}

const LISTS: [List; 8] = [
    list("Lights", "lights", LEVELS, 2),
    list("Screen", "screen", LEVELS, 2),
    list("Curve", "curve", &[("soft", "Soft"), ("even", "Even"), ("hard", "Hard")], 1),
    list("Sensitivity", "sensitivity", &[("normal", "Normal"), ("less", "Less"), ("least", "Least")], 0),
    list("Pressure", "pressure", &[("poly", "Each pad"), ("channel", "One"), ("off", "Off")], 0),
    list("Strip", "strip", &[("bend", "Bend"), ("mod", "Mod")], 0),
    list("Pedal 2", "pedal", &[("record", "Record"), ("nothing", "Nothing")], 0),
    list("Keep apart", "apart", &[("off", "Off"), ("on", "On")], 1),
];

fn picked(kept: &Kept, l: &List) -> usize {
    l.options.iter().position(|o| o.0 == kept.text(l.key)).unwrap_or(l.start)
}

/// What the Push 2 itself has to know.
pub fn setup(kept: &Kept, user: bool) -> Setup {
    let level = |i: usize| [Level::Low, Level::Medium, Level::Full][picked(kept, &LISTS[i])];
    Setup { lights: level(0), screen: level(1), pads: picked(kept, &LISTS[3]) as u8, user }
}

#[derive(Default)]
pub struct SetupPage(Hand);

fn lists(ctx: &Ctx) -> ChoicesView {
    let choice = |l: &List| Choice::new(l.name, &l.options.iter().map(|o| o.1).collect::<Vec<_>>(), picked(&ctx.kept, l));
    ChoicesView { lists: LISTS.iter().map(choice).collect() }
}

impl Page for SetupPage {
    fn button(&self) -> Button {
        Button::Setup
    }

    fn aside(&self) -> bool {
        true
    }

    fn name(&self) -> &'static str {
        "setup"
    }

    fn input(&mut self, ctx: &mut Ctx, i: Input) -> bool {
        let Some((n, option)) = self.0.input(&lists(ctx), i) else {
            return false;
        };
        let l = &LISTS[n];
        ctx.kept.set(l.key, if option == l.start { Value::Null } else { l.options[option].0.into() });
        true
    }

    fn body(&self, ctx: &Ctx) -> Body {
        let power = match (ctx.stage, ctx.power) {
            (Stage::All, None) => "POWER: NOT KNOWN YET",
            (Stage::All, Some(Power::Usb)) => "POWER: USB ONLY, SO THE LIGHTS ARE DIM",
            (Stage::All, Some(Power::Own)) => "POWER: ITS OWN SUPPLY",
            (Stage::Low, Some(Power::Own)) => "LOW: CHECK THE USB CABLE",
            (Stage::Dark, Some(Power::Own)) => "LIGHTS OFF: CHECK THE USB CABLE",
            (Stage::Bare | Stage::Off, Some(Power::Own)) => "NO PICTURE: CHECK THE USB CABLE",
            (Stage::Low, _) => "LOW: USB POWER",
            (Stage::Dark, _) => "LIGHTS OFF: USB POWER",
            (Stage::Bare | Stage::Off, _) => "NO PICTURE: USB POWER",
        };
        let about = format!("ADD-ON {}   PUSHHACK SCRIPT {}   {power}", env!("CARGO_PKG_VERSION"), ctx.script_version());
        Body::Setup(SetupView { lists: lists(ctx), about })
    }

    fn lamps(&self, ctx: &Ctx, l: &mut Lamps) {
        lists(ctx).lamps(l);
    }
}
