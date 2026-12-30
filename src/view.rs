//! What the screen shows. Pages make it, `paint` draws it. It is compared with the one before: only a new one is drawn.

use crate::pages::browse::BrowseView;
use crate::pages::{
    choices::ChoicesView, clip::ClipView, device::DeviceView, mix::MixView, row::RowView, setup::SetupView, steps::StepsView,
};

#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub body: Body,
    /// Of the knob that a finger is on, and its column. None: the knobs at the sides.
    pub big: Option<(Knob, Option<usize>)>,
    pub master: Option<Knob>,
    pub tempo: f64,
    /// The scene of the top row.
    pub scene: usize,
    /// About the Push 2 itself.
    pub note: Option<&'static str>,
    /// One line that goes away, for example what Live refused.
    pub said: Option<String>,
}

/// One for each page.
#[derive(Clone, Debug, PartialEq)]
pub enum Body {
    /// Nothing else can be shown.
    Say(&'static str),
    Mix(MixView),
    Device(DeviceView),
    Choices(ChoicesView),
    Browse(BrowseView),
    Setup(SetupView),
    Row(RowView),
    Clip(ClipView),
    /// In place of all while a step is held.
    Steps(StepsView),
}

/// A track in the row below.
#[derive(Clone, Debug, PartialEq)]
pub struct Name {
    pub text: String,
    pub color: u32,
    pub mute: bool,
    pub solo: bool,
    pub picked: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Knob {
    pub name: String,
    pub text: String,
    /// From 0 to 1.
    pub at: f64,
    /// Starts in the middle, as pan does.
    pub middle: bool,
    /// Can be turned.
    pub on: bool,
}
