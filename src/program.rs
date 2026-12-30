//! The main loop: it has the `Ui`, the lights and the screen.

use crate::outside::Outside;
use push_app::live::LiveMsg;
use push_draw::{Canvas, FRAME_H, FRAME_W, encode, new_frame};
use push_midi::Addr;
use push2::keys::Input;
use push2::lights::{Light, Lights};
use push2::paint::paint;
use push2::player::Part;
use push2::plug::{Change, Plug};
use push2::power::{ASK, Power, Setup, Stage, limits, live_or_user, modes, pads};
use push2::ui::{Msg, Out, Ui};
use push2::view::View;
use push2::ways::{Hands, Pressure, Sink, Strip};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

const TICK: Duration = Duration::from_millis(25);
/// Between two questions about its power: its supply can be plugged in at any time.
const POWER: Duration = Duration::from_secs(5);
/// Until the first answer, and with its own supply: if that is pulled out, there is too much light.
const SOON: Duration = Duration::from_secs(1);

pub enum News {
    /// USB, and its MIDI port.
    Seen(Option<PathBuf>, Option<Addr>),
    Live(LiveMsg),
    /// With the number of the plug, so that what was on its way from the one before does not count.
    Input(u64, Input),
    Power(u64, Power),
    /// The kernel lost events, the end of a press can be among them.
    Holes(u64),
    End,
}

pub struct Program<O: Outside, S> {
    ui: Ui,
    outside: O,
    save: Sender<Value>,
    /// What the pads play. The listener and the player have it too.
    hands: Arc<Hands<S>>,
    parts: Sender<Part>,
    /// What the Push 2 was told to send.
    modes: (Pressure, Strip),
    plug: Plug<O::Screen>,
    /// Counts the plugs.
    plugs: u64,
    /// The Push 2.
    port: Option<Addr>,
    /// What shall be lit, and what the Push 2 shows. None: we do not know.
    lights: Option<Lights>,
    lit: Option<Lights>,
    /// Not drawn yet.
    view: Option<View>,
    power: Power,
    asked: Duration,
    stage: Stage,
    /// What went wrong at the last plug, so that the log gets it once.
    wrong: String,
    setup: Setup,
    canvas: Canvas,
}

impl<O: Outside, S: Sink> Program<O, S> {
    pub fn new(ui: Ui, outside: O, save: Sender<Value>, hands: Arc<Hands<S>>, parts: Sender<Part>) -> Self {
        Self {
            ui,
            outside,
            save,
            hands,
            parts,
            modes: (Pressure::Off, Strip::Off),
            plug: Plug::default(),
            plugs: 0,
            port: None,
            lights: None,
            lit: None,
            view: None,
            power: Power::Usb,
            asked: Duration::ZERO,
            stage: Stage::default(),
            wrong: String::new(),
            setup: Setup::default(),
            canvas: Canvas::new(FRAME_W, FRAME_H),
        }
    }

    pub fn run(mut self, rx: &Receiver<News>) {
        let mut tick = self.outside.now();
        loop {
            // without a Push 2 there is nothing to do until news comes
            let news = if self.plug.screen().is_none() {
                rx.recv().map_err(|_| RecvTimeoutError::Disconnected)
            } else {
                rx.recv_timeout(tick.saturating_sub(self.outside.now()))
            };
            match news {
                Ok(News::End) | Err(RecvTimeoutError::Disconnected) => return self.end(),
                Ok(news) => self.hear(news),
                Err(RecvTimeoutError::Timeout) => {}
            }
            let now = self.outside.now();
            if now >= tick && self.plug.screen().is_some() {
                tick = now + TICK;
                self.tick();
            }
        }
    }

    fn tick(&mut self) {
        self.tell(Msg::Tick);
        self.show();
    }

    fn hear(&mut self, news: News) {
        match news {
            News::Live(m) => self.tell(Msg::Live(m)),
            News::Input(plug, i) if plug == self.plugs => {
                self.plug.input(i, self.outside.now());
                self.tell(Msg::Input(i));
            }
            News::Power(plug, p) if plug == self.plugs => {
                let first = !self.plug.answered();
                self.power = p;
                self.plug.power(p);
                self.stage();
                self.limit(); // each time: right after a plug it can be lost
                if first {
                    self.tell_setup(); // these too
                    self.tell_modes();
                }
                self.tell(Msg::Power(p));
            }
            News::Holes(plug) if plug == self.plugs => {
                self.tell(Msg::Unplugged);
                self.tell(Msg::Plugged);
            }
            News::Seen(device, port) => {
                // gone and back since the last look: both at once
                while self.look(device.clone(), port) == Change::Unplugged {}
            }
            News::Input(..) | News::Power(..) | News::Holes(_) | News::End => {} // of the plug before
        }
    }

    fn look(&mut self, device: Option<PathBuf>, port: Option<Addr>) -> Change {
        let now = self.outside.now();
        let change = self.plug.look(device, port.is_some(), now, || self.outside.claim());
        if change == Change::Unplugged {
            self.port = None; // first: the next one can have the same number, and hands off means nothing at all
        }
        self.stage();
        match change {
            Change::None => {}
            Change::Plugged => {
                (self.port, self.lit) = (port, None);
                self.plugs += 1;
                self.power = Power::Usb; // until it says more
                self.ask_power();
                self.tell_setup();
                self.tell_modes();
                self.tell(Msg::Plugged);
            }
            Change::Unplugged => {
                self.view = None;
                self.tell(Msg::Unplugged);
            }
        }
        change
    }

    fn wrong(&mut self, line: String) {
        if self.wrong != line {
            push2::log(format_args!("{line}"));
            self.wrong = line;
        }
    }

    /// The stage can be another one by now.
    fn stage(&mut self) {
        let stage = self.plug.stage();
        if self.stage != stage {
            self.stage = stage;
            self.limit();
            self.tell(Msg::Stage(stage));
        }
    }

    fn tell(&mut self, m: Msg) {
        for out in self.ui.on(m, self.outside.now()) {
            match out {
                Out::Table(t) => {
                    self.hands.put(*t);
                    if self.modes != (t.pressure, t.strip) {
                        self.modes = (t.pressure, t.strip);
                        self.tell_modes();
                    }
                }
                Out::Part(p) => _ = self.parts.send(p),
                Out::Live(line) => self.outside.live(line),
                Out::Frame(v) => self.view = Some(*v),
                Out::Lights(l) => self.lights = Some(l),
                Out::Setup(s) => self.set_up(s),
                Out::Save(v) => _ = self.save.send(v),
            }
        }
    }

    fn sysex(&self, bytes: &[u8]) {
        if let Some(push) = self.port {
            self.outside.sysex(push, bytes);
        }
    }

    fn limit(&self) {
        limits(self.power, self.stage, self.setup.lights, self.setup.screen).iter().for_each(|m| self.sysex(m));
    }

    fn set_up(&mut self, s: Setup) {
        let was = std::mem::replace(&mut self.setup, s);
        if (was.lights, was.screen) != (s.lights, s.screen) {
            self.plug.afresh(); // the user wants to try it
        }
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

    fn ask_power(&mut self) {
        self.asked = self.outside.now();
        // before the question, else nobody hears the answer
        if let Some(push) = self.port
            && let Err(e) = self.outside.connect(push, self.plugs)
        {
            self.wrong(format!("not connected yet: {e}"));
        }
        if !self.plug.answered() {
            self.limit(); // on the same way before the question: with the answer we know that it has them
        }
        self.sysex(&ASK);
    }

    /// The newest picture and lights, at most once in a tick.
    fn show(&mut self) {
        let dim = self.plug.answered() && self.power == Power::Usb;
        if self.outside.now() >= self.asked + if dim { POWER } else { SOON } {
            self.ask_power();
        }
        self.stage();
        if let Some(screen) = self.plug.picture()
            && let Some(v) = self.view.take()
        {
            paint(&mut self.canvas, &v);
            let mut f = new_frame();
            encode(&self.canvas, &mut f);
            self.outside.show(screen, &f);
        }
        if !self.setup.user {
            self.relight();
        }
    }

    fn relight(&mut self) {
        let Some(want) = self.lights.as_ref().filter(|_| self.plug.answered()) else { return };
        let want = if self.stage >= Stage::Dark { want.off() } else { want.clone() };
        self.light(want);
    }

    fn light(&mut self, want: Lights) {
        let Some(push) = self.port else {
            return;
        };
        let sent = want.since(self.lit.as_ref()).try_for_each(|l| match l {
            Light::Pad(note, v) => self.outside.pad(push, note, v),
            Light::Button(cc, v) => self.outside.button(push, cc, v),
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

#[cfg(test)]
#[path = "program_tests.rs"]
pub mod tests;
