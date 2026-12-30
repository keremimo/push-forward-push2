//! The thread that hears the Push 2. Notes of the pads go out in it, the main loop gets the rest.

use crate::program::News;
use push_midi::{Addr, Event, Got, Names, Settled, Source, Stop, kind};
use push2::keys::{self, Input};
use push2::power::power;
use push2::ways::{self, Hands, Sink};
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::thread;

/// Live takes the other one, "User Port".
const PORT: &str = "Ableton Push 2 Live Port";
/// All who are connected to our port, as the kernel has it.
const ALL: Addr = Addr { client: 254, port: 253 };

/// The port that Live takes as the input of the own track. None: it could not be opened.
pub struct Notes(pub Option<push_midi::Out>);

impl Sink for Notes {
    fn send(&self, kind: u8, data: [u8; 12]) {
        if let Some(out) = &self.0 {
            let _ = out.event(ALL, kind, &data);
        }
    }
}

/// Also when the main loop ends by a mistake of ours: no note hangs.
pub struct Quiet(pub Arc<Hands<Notes>>);

impl Drop for Quiet {
    fn drop(&mut self) {
        self.0.put(ways::Table::silent());
        self.0.silence();
    }
}

pub fn port() -> Option<Addr> {
    push_midi::ports().ok()?.into_iter().find(|p| p.name == PORT).map(|p| p.addr)
}

/// Listens to the Push 2 in a thread of its own until it is dropped.
pub struct Ear(Arc<Stop>);

impl Drop for Ear {
    fn drop(&mut self) {
        self.0.stop();
    }
}

impl Ear {
    pub fn new(n: u64, settled: Arc<Settled>, hands: Arc<Hands<Notes>>, tx: Sender<News>) -> std::io::Result<Self> {
        let stop = Arc::new(Stop::new()?);
        let theirs = stop.clone();
        thread::spawn(move || {
            let me = Names { client: Some("Push 2 add-on"), port: "Push 2 In" };
            let mut connected = false;
            let mut pads = ways::Ear::new(hands.clone());
            push_midi::listen(&settled, me, Source::Named { name: PORT, or: None }, &theirs, |got| {
                if !matches!(got, Got::Event(_)) {
                    hands.silence(); // the end of a press can be lost
                }
                let news = match got {
                    // the note first: it is on its way before anybody else gets to know
                    Got::Event(Event::Fixed { kind, data, .. }) if pads.hear(kind, data) => None,
                    Got::Connected { .. } if std::mem::replace(&mut connected, true) => Some(News::Holes(n)),
                    Got::Connected { .. } => Some(News::Listens(n)),
                    Got::Event(Event::SysEx { bytes, .. }) => power(bytes).map(|p| News::Power(n, p)),
                    Got::Event(e) => hear(e).map(|i| News::Input(n, i)),
                    Got::Lost => None,
                };
                if let Some(news) = news {
                    let _ = tx.send(news);
                }
            });
            hands.silence();
        });
        Ok(Self(stop))
    }
}

fn hear(e: Event) -> Option<Input> {
    let Event::Fixed { kind, data, .. } = e else {
        return None;
    };
    match kind {
        kind::NOTE_ON => keys::note(data[1], data[2]),
        kind::NOTE_OFF => keys::note(data[1], 0),
        kind::KEY_PRESS => keys::pressure(data[1], data[2]),
        kind::CHANNEL_PRESS => Some(Input::PressureAll(data[8] & 0x7F)),
        kind::PITCH_BEND => Some(keys::strip(i32::from_le_bytes([data[8], data[9], data[10], data[11]]))),
        kind::CONTROLLER => keys::control(data[4], data[8] & 0x7F),
        _ => None,
    }
}
