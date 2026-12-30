//! A body for up to 8 things to pick with the buttons below them.

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RowView {
    pub title: String,
    /// What it is for, or why there is nothing.
    pub line: String,
    pub options: Vec<String>,
    pub picked: Option<usize>,
}
