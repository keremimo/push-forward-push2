//! The main loop: it has the `Ui`, the lights and the screen.

use crate::listen::{Ear, Notes};
use push_app::live::{self, LiveMsg};
use push_draw::{Canvas, encode, new_frame};
use push_midi::{Addr, Settled};
#[cfg(target_os = "linux")]
pub use push_screen::{PUSH_2, Usb, usb_device};
use push2::keys::Input;
use push2::lights::{Light, Lights};
use push2::paint::paint;
use push2::player::Part;
use push2::plug::{Change, Plug};
use push2::power::{ASK, Power, Setup, limits, live_or_user, modes, pads};
use push2::ui::{Msg, Out, Ui};
use push2::view::View;
use push2::ways::{Hands, Pressure, Strip};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

const TICK: Duration = Duration::from_millis(25);
/// Between two questions about its power: the supply can be plugged in at any time.
const POWER: Duration = Duration::from_secs(5);

pub enum News {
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

pub struct Program {
    pub ui: Ui,
    pub tx: Sender<News>,
    pub settled: Arc<Settled>,
    pub to_live: live::Sender,
    pub save: Sender<Value>,
    pub lamps: Option<push_midi::Out>,
    /// What the pads play. The listener and the player have it too.
    pub hands: Arc<Hands<Notes>>,
    pub parts: Sender<Part>,
    /// What the Push 2 was told to send.
    pub modes: (Pressure, Strip),
    pub plug: Plug<Usb>,
    /// Where the lights go.
    pub port: Option<Addr>,
    pub ear: Option<Ear>,
    pub ears: u64,
    /// What shall be lit, and what the Push 2 shows. None: we do not know.
    pub lights: Option<Lights>,
    pub lit: Option<Lights>,
    /// Not drawn yet.
    pub view: Option<View>,
    pub power: Power,
    pub asked: Instant,
    pub dark: bool,
    pub setup: Setup,
    pub canvas: Canvas,
    pub start: Instant,
}

impl Program {
    pub fn run(mut self, rx: &Receiver<News>) {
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
pub use elsewhere::{PUSH_2, Usb, usb_device};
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
