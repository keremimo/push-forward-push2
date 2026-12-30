//! The whole program, with a made-up Push 2, Live and clock. What goes out is taken down in its order.

use super::*;
use push_app::script::ToLive;
use push_draw::Frame;
use push_midi::kind;
use push2::keys::Button;
use push2::ways::Ear;
use serde_json::json;
use std::io;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::channel;

const PORT: Addr = Addr { client: 24, port: 0 };

#[derive(Clone, Debug, PartialEq)]
enum Did {
    Claim,
    Connect(u64),
    Sysex(Vec<u8>),
    /// Its place and its light, or a button.
    Lamp(u8, u8),
    Show,
    Live(Value),
    /// A note to Live, 0: its end.
    Note(u8, u8),
}
use Did::*;

/// All that goes out, and the time in ms.
#[derive(Clone, Default)]
pub struct Fake(Arc<(Mutex<Vec<Did>>, AtomicU64)>);

impl Fake {
    fn did(&self, d: Did) {
        self.0.0.lock().unwrap().push(d);
    }
}

impl Outside for Fake {
    type Screen = ();

    fn now(&self) -> Duration {
        Duration::from_millis(self.0.1.load(SeqCst))
    }

    fn claim(&self) -> io::Result<()> {
        self.did(Claim);
        Ok(())
    }

    fn show(&self, _: &(), _: &Frame) {
        self.did(Show);
    }

    fn connect(&self, push: Addr, plug: u64) -> io::Result<()> {
        assert_eq!(push, PORT);
        self.did(Connect(plug));
        Ok(())
    }

    fn pad(&self, _: Addr, note: u8, value: u8) -> io::Result<()> {
        self.did(Lamp(note, value));
        Ok(())
    }

    fn button(&self, _: Addr, cc: u8, value: u8) -> io::Result<()> {
        self.did(Lamp(cc, value));
        Ok(())
    }

    fn sysex(&self, _: Addr, bytes: &[u8]) {
        self.did(Sysex(bytes.to_vec()));
    }

    fn live(&self, line: ToLive) {
        if let ToLive::Line(v) = line {
            self.did(Live(v));
        }
    }
}

impl Sink for Fake {
    fn send(&self, kind: u8, data: [u8; 12]) {
        assert_eq!(kind, kind::NOTE_ON);
        self.did(Note(data[1], data[2]));
    }
}

struct Bench {
    p: Program<Fake, Fake>,
    out: Fake,
    number: u8,
    _ends: (Receiver<Value>, Receiver<Part>),
}

impl Bench {
    /// Live is there, and the pads play a track as soon as a Push 2 comes.
    fn new() -> Self {
        let out = Fake::default();
        let ((save, a), (parts, b)) = (channel(), channel());
        let ui = Ui::new(&json!({"pads": "note"}));
        let p = Program::new(ui, out.clone(), save, Arc::new(Hands::new(out.clone())), parts);
        let mut b = Self { p, out, number: 1, _ends: (a, b) };
        b.wait(100_000);
        b.p.hear(News::Live(LiveMsg::Up("0.7.0".into())));
        b
    }

    /// And it said where its power comes from.
    fn ready() -> Self {
        let mut b = Self::new();
        b.look();
        b.answer(Power::Usb);
        b.tick();
        b.did();
        b
    }

    /// Ready, and it dropped so often, 10 s between them. It did not answer since.
    fn dropped(times: u8) -> Self {
        let mut b = Self::ready();
        for n in 0..times {
            b.wait(10_000);
            if n > 0 {
                b.answer(Power::Usb);
                b.tick();
            }
            b.did();
            b.fall();
        }
        b
    }

    fn wait(&self, ms: u64) {
        self.out.0.1.fetch_add(ms, SeqCst);
    }

    /// As the thread does it each second.
    fn look(&mut self) {
        let device = format!("/dev/bus/usb/001/{:03}", self.number).into();
        self.p.hear(News::Seen(Some(device), Some(PORT)));
    }

    /// Gone and back between two looks.
    fn fall(&mut self) {
        self.number += 1;
        self.look();
    }

    fn answer(&mut self, p: Power) {
        self.p.hear(News::Power(self.p.plugs, p));
    }

    fn tick(&mut self) {
        if self.p.plug.screen().is_some() {
            self.p.tick();
        }
    }

    /// So many ms, with a look each second and a tick each 100 ms.
    fn run(&mut self, ms: u64) {
        for t in 0..ms / 100 {
            self.wait(100);
            if t % 10 == 9 {
                self.look();
            }
            self.tick();
        }
    }

    fn did(&self) -> Vec<Did> {
        std::mem::take(&mut *self.out.0.0.lock().unwrap())
    }

    fn topic(&mut self, name: &str, data: Value) {
        self.p.hear(News::Live(LiveMsg::Line(json!({"topic": name, "data": data}))));
    }

    /// The pads play track 101, and one of them is down.
    fn plays() -> (Self, Ear<Fake>) {
        let mut b = Self::ready();
        b.topic("tracks", json!({"selected": 0, "tracks": [{"ref": 0, "id": 101, "name": "Bass"}]}));
        b.topic("own.track", json!({"id": 101, "kind": "midi", "name": "Bass", "devices": []}));
        let did = b.did();
        let take = did.iter().find_map(|d| if let Live(v) = d { (v["cmd"] == "take").then(|| v["id"].clone()) } else { None });
        let answer = json!({"id": take.unwrap(), "ok": true, "data": {"track": 0, "id": 101}});
        b.p.hear(News::Live(LiveMsg::Line(answer)));
        b.tick();
        b.did();
        let mut ear = Ear::new(b.p.hands.clone());
        ear.hear(kind::NOTE_ON, [0, 36, 90, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(b.did(), [Note(36, 90)]);
        (b, ear)
    }
}

/// The notes that went out since the last time.
pub type Said = Box<dyn Fn() -> Vec<(u8, u8)>>;

/// For the tests of the listener: a pad is down, and its note sounds.
pub fn playing() -> (Arc<Hands<Fake>>, Said) {
    let (b, _) = Bench::plays();
    let (hands, out) = (b.p.hands.clone(), b.out.clone());
    let said = move || {
        let did = std::mem::take(&mut *out.0.0.lock().unwrap());
        did.into_iter().filter_map(|d| if let Note(n, v) = d { Some((n, v)) } else { None }).collect()
    };
    (hands, Box::new(said))
}

fn limit(p: Power, stage: Stage) -> [Did; 2] {
    limits(p, stage, Setup::default().lights, Setup::default().screen).map(Sysex)
}

fn at(did: &[Did], what: &Did) -> usize {
    did.iter().position(|d| d == what).unwrap_or_else(|| panic!("no {what:?} in {did:?}"))
}

fn lamps(did: &[Did]) -> Vec<u8> {
    did.iter().filter_map(|d| if let Lamp(_, v) = d { Some(*v) } else { None }).collect()
}

fn asked(did: &[Did]) -> usize {
    did.iter().filter(|d| **d == Sysex(ASK.to_vec())).count()
}

fn told(did: &[Did], cmd: &str) -> Option<usize> {
    did.iter().position(|d| matches!(d, Live(v) if v["cmd"] == cmd))
}

#[test]
fn a_plug_first_gets_its_limits_then_the_question_and_nothing_bright() {
    let mut b = Bench::new();
    for plug in 1..3 {
        b.did();
        b.look();
        let did: Vec<_> = b.did().into_iter().filter(|d| !matches!(d, Live(_))).collect();
        assert_eq!(did[..2], [Claim, Connect(plug)]);
        assert_eq!(did[2..4], limit(Power::Usb, Stage::All));
        assert_eq!(did[4], Sysex(ASK.to_vec()));
        assert!(lamps(&did).is_empty());
        b.wait(500);
        b.tick();
        assert_eq!(b.did(), []);
        // its answer: once more the limits, and what it is set to, then the lights
        b.answer(Power::Usb);
        let did = b.did();
        assert_eq!(did[..2], limit(Power::Usb, Stage::All));
        for m in [live_or_user(false), pads(0)].into_iter().chain(modes(b.p.modes.0, b.p.modes.1)) {
            at(&did, &Sysex(m));
        }
        assert!(lamps(&did).is_empty());
        b.tick();
        let did = b.did();
        assert!(lamps(&did).len() > 64 && lamps(&did).iter().any(|v| *v > 0));
        assert_eq!(did.iter().filter(|d| **d == Show).count(), 1);
        b.answer(Power::Usb);
        assert_eq!(b.did(), limit(Power::Usb, Stage::All));
        b.wait(700_000); // long after: the next drop changes nothing
        b.number += 1;
    }
}

#[test]
fn it_is_asked_each_second_until_it_answers_and_then_each_5() {
    let mut b = Bench::new();
    b.look();
    b.did();
    b.run(5000);
    let did = b.did();
    assert_eq!((asked(&did), did.iter().filter(|d| **d == Connect(1)).count()), (5, 5));
    assert_eq!(did[1..3], limit(Power::Usb, Stage::All));
    b.answer(Power::Usb);
    b.did();
    b.run(20_000);
    assert_eq!(asked(&b.did()), 4);
}

/// Its supply can be pulled out at full light.
#[test]
fn with_its_own_supply_it_is_asked_each_second() {
    let mut b = Bench::ready();
    b.answer(Power::Own);
    b.did();
    b.run(10_000);
    assert_eq!(asked(&b.did()), 10);
    b.answer(Power::Usb);
    assert_eq!(b.did()[..2], limit(Power::Usb, Stage::All));
}

#[test]
fn each_stage_reaches_the_push_2_and_the_screen() {
    for (drops, stage, note) in [
        (1, Stage::All, Some("DIM: USB POWER ONLY")),
        (2, Stage::Low, Some("LOW: USB POWER ONLY")),
        (3, Stage::Dark, Some("LIGHTS OFF: PLUG IN ITS POWER SUPPLY")),
        (4, Stage::Bare, Some("LIGHTS OFF: PLUG IN ITS POWER SUPPLY")),
    ] {
        let mut b = Bench::dropped(drops);
        let did = b.did();
        assert_eq!(b.p.stage, stage);
        let first = did.iter().position(|d| matches!(d, Sysex(_))).unwrap();
        assert_eq!(did[first..first + 2], limit(Power::Usb, stage));
        assert!(at(&did, &Claim) < first && lamps(&did).is_empty());
        b.answer(Power::Usb);
        assert_eq!(b.p.view.as_ref().unwrap().note, note);
        b.tick();
        let did = b.did();
        assert!(lamps(&did).len() > 64); // it can come back with lights of its own
        assert_eq!(lamps(&did).iter().any(|v| *v > 0), stage <= Stage::Low, "{stage:?}");
        assert_eq!(did.contains(&Show), stage <= Stage::Dark, "{stage:?}");
    }
}

#[test]
fn hands_off_means_nothing_at_all_and_then_one_try() {
    let mut b = Bench::dropped(5);
    let did = b.did();
    assert_eq!(b.p.stage, Stage::Off);
    assert!(did.iter().all(|d| matches!(d, Live(_))), "{did:?}");
    b.run(59_000);
    let did = b.did();
    assert!(did.iter().all(|d| matches!(d, Live(_))), "{did:?}");
    b.run(2000);
    let did = b.did();
    assert_eq!(did.iter().filter(|d| **d == Claim).count(), 1);
    at(&did, &Connect(b.p.plugs));
    assert!(limit(Power::Usb, Stage::Bare).iter().all(|l| at(&did, l) > at(&did, &Claim)));
    assert!(!did.contains(&Show) && lamps(&did).is_empty());
    // the way out
    b.answer(Power::Usb);
    b.p.hear(News::Input(b.p.plugs, Input::Press(Button::Setup)));
    b.tick();
    assert!(b.did().contains(&Show));
}

#[test]
fn pulled_out_the_note_ends_before_live_gets_its_track_back() {
    let (mut b, _ear) = Bench::plays();
    b.p.hear(News::Seen(None, None));
    let did = b.did();
    assert!(at(&did, &Note(36, 0)) < told(&did, "give").unwrap(), "{did:?}");
    assert!(did.iter().all(|d| matches!(d, Note(..) | Live(_)))); // nobody is there
}

/// SIGTERM comes as `End`.
#[test]
fn at_the_end_notes_then_live_then_lights() {
    let (b, _ear) = Bench::plays();
    let (tx, rx) = channel();
    tx.send(News::End).unwrap();
    let out = b.out.clone();
    b.p.run(&rx);
    let did = std::mem::take(&mut *out.0.0.lock().unwrap());
    let (note, give) = (at(&did, &Note(36, 0)), told(&did, "give").unwrap());
    let first = did.iter().position(|d| matches!(d, Lamp(..))).expect("lights off");
    assert!(note < give && give < first, "{did:?}");
    assert!(lamps(&did).len() > 10 && lamps(&did).iter().all(|v| *v == 0));
}

/// Without a Push 2 the loop waits for news, with one it ticks.
#[test]
fn the_loop_hears_news_and_ticks() {
    let b = Bench::new();
    b.did();
    let (tx, rx) = channel();
    tx.send(News::Seen(Some("/dev/bus/usb/001/001".into()), Some(PORT))).unwrap();
    tx.send(News::Power(1, Power::Usb)).unwrap();
    let out = b.out.clone();
    std::thread::spawn(move || {
        while !out.0.0.lock().unwrap().contains(&Show) {
            out.0.1.fetch_add(25, SeqCst);
            std::thread::sleep(Duration::from_millis(1));
        }
        tx.send(News::End)
    });
    let out = b.out.clone();
    b.p.run(&rx);
    let did = std::mem::take(&mut *out.0.0.lock().unwrap());
    assert!(at(&did, &Claim) < at(&did, &Show));
    assert_eq!(lamps(&did).last(), Some(&0));
}

#[test]
fn news_from_the_plug_before_is_not_heard() {
    let (mut b, _ear) = Bench::plays();
    b.fall();
    let old = b.p.plugs - 1;
    b.did();
    b.p.hear(News::Power(old, Power::Own));
    b.p.hear(News::Input(old, Input::Press(Button::Session)));
    b.p.hear(News::Holes(old));
    b.tick();
    assert_eq!(b.did(), []);
}

#[test]
fn after_lost_events_all_begins_anew() {
    let (mut b, _ear) = Bench::plays();
    b.p.hear(News::Holes(b.p.plugs));
    let did = b.did();
    assert!(at(&did, &Note(36, 0)) < told(&did, "give").unwrap());
    b.tick();
    assert!(b.p.view.is_none() && b.did().contains(&Show));
}
