//! A Push 2 on the USB port of a Push 3 Standalone, as a second surface with a view of its own.
#![forbid(unsafe_code)]

/// One line for the log. `eprintln!` ends the thread when the disk is full.
pub fn log(line: std::fmt::Arguments) {
    use std::io::Write;
    let _ = writeln!(std::io::stderr(), "{line}");
}

pub mod keys;
pub mod lights;
pub mod model;
pub mod paint;
pub mod plug;
pub mod power;
pub mod turn;
pub mod ui;
