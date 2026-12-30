//! The program: threads that bring news, one that plays notes in time, and one loop that has the `Ui`, the lights and the
//! screen. Notes of the pads go out in the thread that hears them.
#![forbid(unsafe_code)]

use push_app::live::{self, LiveMsg};
use push_app::store;
use push_draw::{Canvas, FRAME_H, FRAME_W, encode, new_frame};
use push_midi::{Addr, Event, Got, Names, Settled, Source, Stop, kind};
#[cfg(target_os = "linux")]
use push_screen::{PUSH_2, Usb, usb_device};
use push2::ctx::PADS;
use push2::keys::{self, Input};
use push2::lights::{Light, Lights};
use push2::paint::paint;
use push2::player::{self, Part};
use push2::plug::{Change, Plug};
use push2::power::{ASK, Power, Setup, limits, live_or_user, modes, pads, power};
use push2::ui::{Msg, Out, Ui};
use push2::view::View;
use push2::ways::{self, Hands, Pressure, Sink, Strip};
use serde_json::Value;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

/// Live takes the other one, "User Port".
const PORT: &str = "Ableton Push 2 Live Port";
const TICK: Duration = Duration::from_millis(25);
/// Between two looks for a Push 2.
const LOOK: Duration = Duration::from_secs(1);
/// Between two questions about its power: the supply can be plugged in at any time.
const POWER: Duration = Duration::from_secs(5);
/// Before the next try to reach Live, and between two times that the settings are written.
const LIVE_PAUSE: Duration = Duration::from_secs(2);
const SAVE_PAUSE: Duration = Duration::from_secs(1);
/// All who are connected to our port, as the kernel has it.
const ALL: Addr = Addr { client: 254, port: 253 };

enum News {
    /// USB, and its MIDI port.
    Seen(Option<PathBuf>, Option<Addr>),
    Live(LiveMsg),
    /// The listener with this number is connected.
    Listens(u64),
    /// From this one.
    Input(u64, Input),
    Power(u64, Power),
    /// The kernel lost events, the end of a press can be among them.
    Holes(u64),
    End,
}

/// The port that Live takes as the input of the own track. None: it could not be opened.
struct Notes(Option<push_midi::Out>);

impl Sink for Notes {
    fn send(&self, kind: u8, data: [u8; 12]) {
        if let Some(out) = &self.0 {
            let _ = out.event(ALL, kind, &data);
        }
    }
}

/// Also when the main loop ends by a mistake of ours: no note hangs.
struct Quiet(Arc<Hands<Notes>>);

impl Drop for Quiet {
    fn drop(&mut self) {
        self.0.put(ways::Table::silent());
        self.0.silence();
    }
}

struct Args {
    live: SocketAddr,
    data: PathBuf,
}

/// As all add-ons: `-version`, `-config` with the path of `hack.json`, and for tests `-live` with an address.
/// None: only the version was asked for.
fn args(mut args: impl Iterator<Item = String>) -> Option<Args> {
    let mut at = Args { live: SocketAddr::from(([127, 0, 0, 1], 7704)), data: "/data/push-hack/data/push2".into() };
    while let Some(a) = args.next() {
        match a.trim_start_matches('-') {
            "version" => return None,
            "live" => at.live = args.next().and_then(|v| v.parse().ok()).unwrap_or(at.live),
            // FOLDER/hacks/push2/hack.json, and data/ is beside hacks/
            "config" => {
                if let Some(top) = args.next().as_deref().and_then(|f| Path::new(f).ancestors().nth(3)) {
                    at.data = top.join("data/push2");
                }
            }
            _ => {}
        }
    }
    Some(at)
}

fn main() {
    let Some(at) = args(std::env::args().skip(1)) else {
        return println!("{}", env!("CARGO_PKG_VERSION"));
    };
    let ui = Ui::new(&store::load(&at.data));
    let (tx, rx) = channel();
    // not before 30 s after power on: see push-midi, "USB-A"
    let settled = Arc::new(push_midi::wait_settled());
    ends(tx.clone()); // before that, a stop ends us at once
    let (to_live, t) = (live::Sender::default(), tx.clone());
    let sender = to_live.clone();
    thread::spawn(move || {
        live::run(at.live, &sender, LIVE_PAUSE, |m| {
            match &m {
                LiveMsg::Up(v) => push2::log(format_args!("live: PushHack {v}")),
                LiveMsg::Lost => push2::log(format_args!("live: gone")),
                LiveMsg::Line(_) => {}
            }
            t.send(News::Live(m)).is_ok()
        });
    });
    let t = tx.clone();
    thread::spawn(move || {
        while t.send(News::Seen(usb_device(PUSH_2), port())).is_ok() {
            thread::sleep(LOOK);
        }
    });
    let (save, values) = channel();
    thread::spawn(move || keep(&at.data, &values));
    let open = |port| push_midi::Out::open(&settled, port).inspect_err(|e| push2::log(format_args!("no port {port}: {e}"))).ok();
    let lamps = open("Push 2 Out");
    let hands = Arc::new(Hands::new(Notes(open(PADS))));
    let _quiet = Quiet(hands.clone());
    let start = Instant::now();
    let (parts, rx_parts) = channel();
    let theirs = hands.clone();
    thread::spawn(move || player::play(&rx_parts, &theirs, start));
    Program {
        ui,
        tx,
        settled,
        to_live,
        save,
        lamps,
        hands,
        parts,
        modes: (Pressure::Off, Strip::Off),
        plug: Plug::default(),
        port: None,
        ear: None,
        ears: 0,
        lights: None,
        lit: None,
        view: None,
        power: Power::Usb,
        asked: Instant::now(),
        dark: false,
        setup: Setup::default(),
        canvas: Canvas::new(FRAME_W, FRAME_H),
        start,
    }
    .run(&rx);
}

/// `service stop` and Ctrl-C: the lights go off first.
fn ends(tx: Sender<News>) {
    use signal_hook::consts::{SIGINT, SIGTERM};
    match signal_hook::iterator::Signals::new([SIGINT, SIGTERM]) {
        Ok(mut signals) => _ = thread::spawn(move || signals.forever().try_for_each(|_| tx.send(News::End))),
        Err(e) => push2::log(format_args!("signals: {e}")),
    }
}

fn port() -> Option<Addr> {
    push_midi::ports().ok()?.into_iter().find(|p| p.name == PORT).map(|p| p.addr)
}

/// The first value at once, then the newest after each pause.
fn keep(folder: &Path, values: &Receiver<Value>) {
    while let Ok(mut v) = values.recv() {
        while let Ok(newer) = values.try_recv() {
            v = newer;
        }
        if let Err(e) = store::save(folder, &v) {
            push2::log(format_args!("settings: {}: {e}", folder.display()));
        }
        thread::sleep(SAVE_PAUSE);
    }
}

/// Listens to the Push 2 in a thread of its own until it is dropped.
struct Ear(Arc<Stop>);

impl Drop for Ear {
    fn drop(&mut self) {
        self.0.stop();
    }
}

impl Ear {
    fn new(n: u64, settled: Arc<Settled>, hands: Arc<Hands<Notes>>, tx: Sender<News>) -> std::io::Result<Self> {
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

struct Program {
    ui: Ui,
    tx: Sender<News>,
    settled: Arc<Settled>,
    to_live: live::Sender,
    save: Sender<Value>,
    lamps: Option<push_midi::Out>,
    /// What the pads play. The listener and the player have it too.
    hands: Arc<Hands<Notes>>,
    parts: Sender<Part>,
    /// What the Push 2 was told to send.
    modes: (Pressure, Strip),
    plug: Plug<Usb>,
    /// Where the lights go.
    port: Option<Addr>,
    ear: Option<Ear>,
    ears: u64,
    /// What shall be lit, and what the Push 2 shows. None: we do not know.
    lights: Option<Lights>,
    lit: Option<Lights>,
    /// Not drawn yet.
    view: Option<View>,
    power: Power,
    asked: Instant,
    dark: bool,
    setup: Setup,
    canvas: Canvas,
    start: Instant,
}

impl Program {
    fn run(mut self, rx: &Receiver<News>) {
        let mut tick = Instant::now();
        loop {
            // without a Push 2 there is nothing to do until news comes
            let news = if self.plug.screen().is_none() {
                rx.recv().map_err(|_| RecvTimeoutError::Disconnected)
            } else {
                rx.recv_timeout(tick.saturating_duration_since(Instant::now()))
            };
            match news {
                Ok(News::End) | Err(RecvTimeoutError::Disconnected) => return self.end(),
                Ok(news) => self.hear(news),
                Err(RecvTimeoutError::Timeout) => {}
            }
            let now = Instant::now();
            if now >= tick && self.plug.screen().is_some() {
                tick = now + TICK;
                self.tell(Msg::Tick);
                self.show();
            }
        }
    }

    fn hear(&mut self, news: News) {
        match news {
            News::Live(m) => self.tell(Msg::Live(m)),
            News::Input(ear, i) if ear == self.ears => self.tell(Msg::Input(i)),
            News::Listens(ear) if ear == self.ears => {
                self.ask_power();
                self.tell_setup();
                self.tell_modes(); // again: right after a plug it can be lost
            }
            News::Power(ear, p) if ear == self.ears => {
                self.power = p;
                self.limit(); // each time: right after a plug it can be lost
                if p == Power::Own {
                    self.plug.own_power();
                }
                self.tell(Msg::Power(p));
            }
            News::Holes(ear) if ear == self.ears => {
                self.tell(Msg::Unplugged);
                self.tell(Msg::Plugged);
            }
            News::Seen(device, port) => {
                // gone and back since the last look: both at once
                while self.look(device.clone(), port) == Change::Unplugged {}
            }
            News::Listens(_) | News::Input(..) | News::Power(..) | News::Holes(_) | News::End => {} // of an old listener
        }
    }

    fn look(&mut self, device: Option<PathBuf>, port: Option<Addr>) -> Change {
        let now = self.start.elapsed();
        let change = self.plug.look(device, port.is_some(), now, || Usb::claim(PUSH_2));
        match change {
            Change::None => {}
            Change::Plugged => {
                push2::log(format_args!("Push 2: here"));
                (self.port, self.lit) = (port, None);
                self.ears += 1;
                self.ear = Ear::new(self.ears, self.settled.clone(), self.hands.clone(), self.tx.clone())
                    .inspect_err(|e| push2::log(format_args!("no buttons: {e}")))
                    .ok();
                self.power = Power::Usb; // until it says more. First the limits, then the lights
                if let Err(e) = self.connect() {
                    push2::log(format_args!("no lights yet: {e}"));
                }
                self.limit();
                self.tell_modes();
                self.tell(Msg::Plugged);
            }
            Change::Unplugged => {
                push2::log(format_args!("Push 2: gone"));
                (self.port, self.ear, self.view) = (None, None, None);
                self.tell(Msg::Unplugged);
            }
        }
        change
    }

    fn tell(&mut self, m: Msg) {
        for out in self.ui.on(m, self.start.elapsed()) {
            match out {
                Out::Table(t) => {
                    self.hands.put(*t);
                    if self.modes != (t.pressure, t.strip) {
                        self.modes = (t.pressure, t.strip);
                        self.tell_modes();
                    }
                }
                Out::Part(p) => _ = self.parts.send(p),
                Out::Live(push_app::script::ToLive::Line(v)) => self.to_live.send(&v),
                Out::Live(push_app::script::ToLive::HangUp) => self.to_live.hang_up(),
                Out::Frame(v) => self.view = Some(*v),
                Out::Lights(l) => self.lights = Some(l),
                Out::Setup(s) => self.set_up(s),
                Out::Save(v) => _ = self.save.send(v),
            }
        }
    }

    fn sysex(&self, bytes: &[u8]) {
        if let (Some(to), Some(lamps)) = (self.port, &self.lamps) {
            let _ = lamps.sysex(to, bytes);
        }
    }

    fn limit(&self) {
        limits(self.power, self.setup.lights, self.setup.screen).iter().for_each(|m| self.sysex(m));
    }

    fn set_up(&mut self, s: Setup) {
        let was = std::mem::replace(&mut self.setup, s);
        self.limit();
        if s.user && !was.user {
            self.relight(); // the last ones it takes from us
        }
        self.tell_setup();
        if was.user && !s.user {
            self.tell_modes();
            self.lit = None; // somebody else had them
        }
    }

    fn tell_setup(&self) {
        self.sysex(&live_or_user(self.setup.user));
        self.sysex(&pads(self.setup.pads));
    }

    fn tell_modes(&self) {
        modes(self.modes.0, self.modes.1).iter().for_each(|m| self.sysex(m));
    }

    /// Nobody else uses its port: without this, nothing that we send arrives.
    fn connect(&self) -> std::io::Result<()> {
        match (self.port, &self.lamps) {
            (Some(to), Some(lamps)) => lamps.connect(to),
            _ => Ok(()),
        }
    }

    fn ask_power(&mut self) {
        self.asked = Instant::now();
        let _ = self.connect(); // again if it failed. It costs nothing if we are
        self.sysex(&ASK);
    }

    /// The newest picture and lights, at most once in a tick.
    fn show(&mut self) {
        if self.asked.elapsed() >= POWER {
            self.ask_power();
        }
        let dark = self.plug.dark(self.start.elapsed());
        if self.dark != dark {
            self.dark = dark;
            self.tell(Msg::Dark(dark));
        }
        if let (Some(screen), Some(v)) = (self.plug.screen(), self.view.take()) {
            paint(&mut self.canvas, &v);
            let mut f = new_frame();
            encode(&self.canvas, &mut f);
            screen.show(&f);
        }
        if !self.setup.user {
            self.relight();
        }
    }

    fn relight(&mut self) {
        let Some(want) = &self.lights else { return };
        let want = if self.dark { want.off() } else { want.clone() };
        self.light(want);
    }

    fn light(&mut self, want: Lights) {
        let (Some(to), Some(lamps)) = (self.port, &self.lamps) else {
            return;
        };
        let sent = want.since(self.lit.as_ref()).try_for_each(|l| match l {
            Light::Pad(note, v) => lamps.note(to, 0, note, v),
            Light::Button(cc, v) => lamps.cc(to, 0, cc, v.into()),
        });
        // else all of them again at the next tick
        self.lit = sent.is_ok().then_some(want);
    }

    /// Notes end first, then Live gets the track back, then the lights go off.
    fn end(mut self) {
        self.tell(Msg::Unplugged);
        if let Some(l) = self.lights.as_ref().map(Lights::off) {
            self.light(l);
        }
    }
}

/// So that the tests run on a Mac too. There is never a Push 2.
#[cfg(not(target_os = "linux"))]
use elsewhere::{PUSH_2, Usb, usb_device};
#[cfg(not(target_os = "linux"))]
mod elsewhere {
    use std::{io, path::PathBuf};

    pub const PUSH_2: u16 = 0;
    pub struct Usb;

    impl Usb {
        pub fn claim(_: u16) -> io::Result<Self> {
            Err(io::ErrorKind::Unsupported.into())
        }

        pub fn show(&self, _: &push_draw::Frame) {}
    }

    pub fn usb_device(_: u16) -> Option<PathBuf> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn given(a: &[&str]) -> Option<Args> {
        args(a.iter().map(|a| a.to_string()))
    }

    #[test]
    fn arguments_of_the_service_and_of_tests() {
        assert!(given(&["-version"]).is_none() && given(&["--version"]).is_none());
        assert_eq!(given(&[]).unwrap().data, Path::new("/data/push-hack/data/push2"));
        let at = given(&["-config", "/x/hacks/push2/hack.json", "-live", "127.0.0.1:9"]).unwrap();
        assert_eq!((at.data.as_path(), at.live.port()), (Path::new("/x/data/push2"), 9));
        for odd in [&["-config"][..], &["-config", "a"], &["-live", "x"], &["-port", "7711"]] {
            assert_eq!(given(odd).unwrap().live.port(), 7704, "{odd:?}");
        }
    }
}
