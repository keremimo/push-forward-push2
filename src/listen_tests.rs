//! The listener on a made-up kernel. The bytes are as the kernel gives them.

use super::*;
use crate::program::tests::{Said, playing};
use push_midi::kernel::Request;
use push2::keys::Button;
use push2::power::Power;
use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;

const PUSH: Addr = Addr { client: 24, port: 0 };
/// `SNDRV_SEQ_EVENT_PORT_UNSUBSCRIBED` in the kernel's asequencer.h.
const GONE: u8 = 67;
const FULL: i32 = 28; // ENOSPC: events were lost
const BUSY: i32 = 16;
const EMPTY: i32 = if cfg!(target_os = "linux") { 11 } else { 35 };

#[derive(Default)]
struct State {
    /// What the next reads give, or an error.
    reads: VecDeque<Result<Vec<u8>, i32>>,
    ports: Vec<String>,
    links: Vec<[u8; 4]>,
    /// The end comes when nothing is left to read.
    end: bool,
}

#[derive(Clone, Default)]
struct Fake(Arc<Mutex<State>>);

impl Kernel for Fake {
    type File = ();

    fn open(&self, _: &str) -> io::Result<()> {
        Ok(())
    }

    fn ioctl(&self, _: &(), request: Request, bytes: &mut [u8]) -> io::Result<()> {
        let mut s = self.0.lock().unwrap();
        match request {
            Request::ClientId => bytes[0] = 129,
            Request::CreatePort => {
                let name = bytes[2..66].iter().take_while(|b| **b != 0).map(|b| char::from(*b)).collect();
                s.ports.push(name);
            }
            Request::SubscribePort => {
                let link = [bytes[0], bytes[1], bytes[2], bytes[3]];
                if s.links.contains(&link) {
                    return Err(io::Error::from_raw_os_error(BUSY));
                }
                s.links.push(link);
            }
            Request::GetClientInfo | Request::SetClientInfo => {}
        }
        Ok(())
    }

    fn no_block(&self, _: &()) -> io::Result<()> {
        Ok(())
    }

    fn read(&self, _: &(), buf: &mut [u8]) -> io::Result<usize> {
        let next = self.0.lock().unwrap().reads.pop_front().unwrap_or(Err(EMPTY));
        let bytes = next.map_err(io::Error::from_raw_os_error)?;
        buf[..bytes.len()].copy_from_slice(&bytes);
        Ok(bytes.len())
    }

    fn write(&self, _: &(), _: &[u8]) -> io::Result<()> {
        Ok(())
    }

    fn wait(&self, _: Option<&()>, _: &Stop, time: Duration) -> Woken {
        let s = self.0.lock().unwrap();
        match (s.reads.is_empty(), s.end) {
            (false, _) => Woken::Data,
            (true, true) => Woken::Stop,
            _ => {
                drop(s);
                thread::sleep(time.min(Duration::from_millis(1)));
                Woken::Time
            }
        }
    }

    fn list(&self) -> String {
        String::new()
    }

    fn now(&self) -> Duration {
        Duration::ZERO
    }
}

fn event(kind: u8, from: Addr, data: [u8; 12]) -> Vec<u8> {
    let head = [kind, 0, 0, 253, 0, 0, 0, 0, 0, 0, 0, 0, from.client, from.port, 129, 0];
    [&head[..], &data].concat()
}

fn pad(note: u8, velocity: u8) -> Vec<u8> {
    event(kind::NOTE_ON, PUSH, [0, note, velocity, 0, 0, 0, 0, 0, 0, 0, 0, 0])
}

fn button(cc: u8, value: u8) -> Vec<u8> {
    event(kind::CONTROLLER, PUSH, [0, 0, 0, 0, cc, 0, 0, 0, value, 0, 0, 0])
}

fn sysex(bytes: &[u8]) -> Vec<u8> {
    let mut e = event(kind::SYSEX, PUSH, [bytes.len() as u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    e[1] = 4;
    e.extend(bytes);
    e.resize(28 + bytes.len().next_multiple_of(28), 0xAA);
    e
}

/// As the kernel tells our port that the port of the Push 2 is gone: from its own client 0.
fn unplugged() -> Vec<u8> {
    event(GONE, Addr { client: 0, port: 1 }, [PUSH.client, PUSH.port, 129, 0, 0, 0, 0, 0, 0, 0, 0, 0])
}

fn fake(reads: impl IntoIterator<Item = Result<Vec<u8>, i32>>, end: bool) -> Fake {
    Fake(Arc::new(Mutex::new(State { reads: reads.into_iter().collect(), end, ..State::default() })))
}

/// Pad 36 is down since before. All of these come one after the other: which notes go out, and what the main loop gets.
fn heard(reads: impl IntoIterator<Item = Result<Vec<u8>, i32>>) -> (Vec<(u8, u8)>, Vec<News>) {
    let (hands, notes) = playing();
    let (tx, rx) = channel();
    let mut ear = Ear { pads: ways::Ear::new(hands.clone()), hands, plug: Arc::new(AtomicU64::new(7)), tx };
    let client = Client::open(fake(reads, true)).unwrap();
    read(&client, &Stop::new().unwrap(), |e| ear.hear(e));
    (notes(), rx.try_iter().collect())
}

fn wait_for<T>(mut f: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(t) = f() {
            return t;
        }
        assert!(start.elapsed() < Duration::from_secs(5), "it never came");
        thread::sleep(Duration::from_millis(1));
    }
}

fn open(kernel: &Fake) -> (In<Fake>, Said, Receiver<News>) {
    let (hands, notes) = playing();
    let (tx, rx) = channel();
    (In::open(kernel.clone(), hands, tx).unwrap(), notes, rx)
}

#[test]
fn notes_go_out_and_the_rest_goes_to_the_main_loop() {
    let answer = [0xF0, 0x00, 0x21, 0x1D, 0x01, 0x01, 0x1A, 1, 1, 1, 0, 0, 0, 0, 0xF7];
    let (notes, news) = heard([Ok([sysex(&answer), pad(37, 50), button(85, 127)].concat()), Ok(pad(37, 0))]);
    assert_eq!(notes, [(37, 50), (37, 0)]);
    let [News::Power(7, Power::Own), News::Input(7, down), News::Input(7, play), News::Input(7, up)] = news[..] else {
        panic!("{}", news.len());
    };
    assert_eq!(
        [down, play, up],
        [Input::Pad { col: 1, row: 7, velocity: 50 }, Button::Play.into(), Input::Pad { col: 1, row: 7, velocity: 0 }]
    );
}

/// The end of a press can be among them.
#[test]
fn lost_events_end_all_notes() {
    let (notes, news) = heard([Err(FULL)]);
    assert_eq!(notes, [(36, 0)]);
    assert!(matches!(news[..], [News::Holes(7)]));
    // the one after it is heard
    let (notes, _) = heard([Err(FULL), Ok(pad(36, 90))]);
    assert_eq!(notes, [(36, 0), (36, 90)]);
}

/// The Push 2 falls off USB with a pad held. The look for it is only each second.
#[test]
fn a_note_ends_at_once_when_the_cable_is_pulled() {
    let (notes, news) = heard([Ok(unplugged())]);
    assert_eq!(notes, [(36, 0)]);
    assert!(news.is_empty()); // the look says the rest
}

#[test]
fn one_port_for_all_plugs() {
    let kernel = fake([], false);
    let (ear, _, rx) = open(&kernel);
    for plug in 1..4 {
        ear.connect(PUSH, plug).unwrap();
        ear.connect(PUSH, plug).unwrap(); // we are
        kernel.0.lock().unwrap().reads.push_back(Ok(button(85, 127)));
        assert!(matches!(wait_for(|| rx.try_recv().ok()), News::Input(n, _) if n == plug));
        let mut s = kernel.0.lock().unwrap();
        assert_eq!(std::mem::take(&mut s.links), [[24, 0, 129, 0]]);
        s.reads.push_back(Ok(unplugged()));
    }
    assert_eq!(kernel.0.lock().unwrap().ports, ["Push 2 In"]);
}

#[test]
fn the_end_of_the_thread_ends_all_notes() {
    let kernel = fake([], false);
    let (_ear, notes, _rx) = open(&kernel);
    kernel.0.lock().unwrap().end = true;
    assert_eq!(wait_for(|| Some(notes()).filter(|n| !n.is_empty())), [(36, 0)]);
}

#[test]
fn whoever_drops_quiet_ends_all_notes_for_good() {
    let (hands, notes) = playing();
    drop(Quiet(hands.clone()));
    assert_eq!(notes(), [(36, 0)]);
    ways::Ear::new(hands).hear(kind::NOTE_ON, [0, 40, 90, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(notes(), []);
}
