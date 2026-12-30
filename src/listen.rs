//! The thread that hears the Push 2. Notes of the pads go out in it, the main loop gets the rest.

use crate::program::News;
use push_midi::kernel::{Buffer, Client, Kernel, MIDI_APP, Read, SUBS_WRITE, WRITE, Woken};
use push_midi::{Addr, Event, Stop, events, kind};
use push2::keys::{self, Input};
use push2::power::power;
use push2::ways::{self, Hands, Sink};
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

/// Live takes the other one, "User Port".
const PORT: &str = "Ableton Push 2 Live Port";
/// Ours. It stays when the Push 2 goes, so that Live's list of ports does not change each time.
const IN: &str = "Push 2 In";
/// All who are connected to our port, as the kernel has it.
const ALL: Addr = Addr { client: 254, port: 253 };
/// The kernel does not wake us for lost events, only a read says so.
const LOST: Duration = Duration::from_secs(5);

/// The kernel tells our port right when one that was connected to it goes: "port unsubscribed" in its asequencer.h.
const UNSUBSCRIBED: u8 = 67;

/// The port that Live takes as the input of the own track. None: it could not be opened.
pub struct Notes(pub Option<push_midi::Out>);

impl Sink for Notes {
    fn send(&self, kind: u8, data: [u8; 12]) {
        if let Some(out) = &self.0 {
            let _ = out.event(ALL, kind, &data);
        }
    }
}

/// Also when a thread ends by a mistake of ours: no note hangs.
pub struct Quiet<S: Sink>(pub Arc<Hands<S>>);

impl<S: Sink> Drop for Quiet<S> {
    fn drop(&mut self) {
        self.0.put(ways::Table::silent());
        self.0.silence();
    }
}

pub fn port() -> Option<Addr> {
    push_midi::ports().ok()?.into_iter().find(|p| p.name == PORT).map(|p| p.addr)
}

/// Our port, and the thread that reads it until this is dropped.
pub struct In<K: Kernel> {
    client: Arc<Client<K>>,
    stop: Arc<Stop>,
    plug: Arc<AtomicU64>,
}

impl<K: Kernel> Drop for In<K> {
    fn drop(&mut self) {
        self.stop.stop();
    }
}

impl<K: Kernel<File: Send + Sync> + Send + Sync + 'static> In<K> {
    pub fn open<S: Sink + Send + Sync + 'static>(kernel: K, hands: Arc<Hands<S>>, tx: Sender<News>) -> io::Result<Self> {
        let mut client = Client::open(kernel)?;
        client.no_block()?;
        let _ = client.set_name("Push 2 add-on"); // only for people who look
        client.create_port(IN, WRITE | SUBS_WRITE, MIDI_APP)?;
        let (client, stop, plug) = (Arc::new(client), Arc::new(Stop::new()?), Arc::new(AtomicU64::new(0)));
        let mut ear = Ear { pads: ways::Ear::new(hands.clone()), hands: hands.clone(), plug: plug.clone(), tx };
        let (c, s) = (client.clone(), stop.clone());
        thread::spawn(move || {
            let _quiet = Quiet(hands);
            read(&c, &s, |e| ear.hear(e));
        });
        Ok(Self { client, stop, plug })
    }
}

impl<K: Kernel> In<K> {
    /// From now on the Push 2 at `from`. The kernel ends it when the Push 2 goes.
    pub fn connect(&self, from: Addr, plug: u64) -> io::Result<()> {
        self.plug.store(plug, SeqCst);
        match self.client.subscribe(from) {
            Err(e) if e.kind() == io::ErrorKind::ResourceBusy => Ok(()), // we are
            r => r,
        }
    }
}

/// Until `stop`. None: events were lost.
fn read<K: Kernel>(client: &Client<K>, stop: &Stop, mut on: impl FnMut(Option<Event>)) {
    let mut buf = Buffer::new();
    let (mut more, mut broken) = (false, false);
    loop {
        let woken = client.wait(stop, if more { Duration::ZERO } else { LOST });
        if woken == Woken::Stop {
            return;
        }
        more = match client.read(&mut buf, woken == Woken::Data) {
            Ok(Read::Bytes(bytes)) => {
                events(bytes).for_each(|e| on(Some(e)));
                true
            }
            Ok(Read::Overrun) => {
                on(None);
                true
            }
            Ok(Read::Again) => true,
            Ok(Read::Empty) => false,
            Err(e) => {
                if !std::mem::replace(&mut broken, true) {
                    push2::log(format_args!("{IN}: {e}"));
                }
                on(None);
                thread::sleep(LOST); // it can be so for ever
                false
            }
        };
    }
}

struct Ear<S> {
    pads: ways::Ear<S>,
    hands: Arc<Hands<S>>,
    plug: Arc<AtomicU64>,
    tx: Sender<News>,
}

impl<S: Sink> Ear<S> {
    fn hear(&mut self, e: Option<Event>) {
        let plug = self.plug.load(SeqCst);
        let news = match e {
            None => {
                self.hands.silence(); // the end of a press can be lost
                Some(News::Holes(plug))
            }
            // the Push 2 went with a pad held. The look for it comes later
            Some(Event::Fixed { kind: UNSUBSCRIBED, .. }) => {
                self.hands.silence();
                None
            }
            // the note first: it is on its way before anybody else gets to know
            Some(Event::Fixed { kind, data, .. }) if self.pads.hear(kind, data) => None,
            Some(Event::SysEx { bytes, .. }) => power(bytes).map(|p| News::Power(plug, p)),
            Some(e) => input(e).map(|i| News::Input(plug, i)),
        };
        if let Some(news) = news {
            let _ = self.tx.send(news);
        }
    }
}

fn input(e: Event) -> Option<Input> {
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

#[cfg(test)]
#[path = "listen_tests.rs"]
mod tests;
