//! What the program has outside of itself: the Push 2, Live and the clock. Tests have another one.

use crate::listen::In;
use push_app::live;
use push_app::script::ToLive;
use push_draw::Frame;
use push_midi::Addr;
use push_midi::kernel::Kernel;
#[cfg(target_os = "linux")]
pub use push_screen::{PUSH_2, Usb, usb_device};
use std::io;
use std::time::{Duration, Instant};

pub trait Outside {
    /// The screen of the Push 2. Dropped: anybody can have it.
    type Screen;
    /// Since the start.
    fn now(&self) -> Duration;
    fn claim(&self) -> io::Result<Self::Screen>;
    fn show(&self, screen: &Self::Screen, f: &Frame);
    /// Both ways. Without this nothing that we send arrives. What comes from it has the number of this plug. Costs
    /// nothing if we are connected.
    fn connect(&self, push: Addr, plug: u64) -> io::Result<()>;
    fn pad(&self, push: Addr, note: u8, value: u8) -> io::Result<()>;
    fn button(&self, push: Addr, cc: u8, value: u8) -> io::Result<()>;
    fn sysex(&self, push: Addr, bytes: &[u8]);
    fn live(&self, line: ToLive);
}

pub struct World<K: Kernel> {
    pub start: Instant,
    /// None: it could not be opened, and the log says why.
    pub lamps: Option<push_midi::Out>,
    pub ear: Option<In<K>>,
    pub to_live: live::Sender,
}

impl<K: Kernel> World<K> {
    fn lamps(&self) -> io::Result<&push_midi::Out> {
        self.lamps.as_ref().ok_or(io::ErrorKind::NotConnected.into())
    }
}

impl<K: Kernel> Outside for World<K> {
    type Screen = Usb;

    fn now(&self) -> Duration {
        self.start.elapsed()
    }

    fn claim(&self) -> io::Result<Usb> {
        Usb::claim(PUSH_2)
    }

    fn show(&self, screen: &Usb, f: &Frame) {
        screen.show(f);
    }

    fn connect(&self, push: Addr, plug: u64) -> io::Result<()> {
        let ear = self.ear.as_ref().map_or(Ok(()), |ear| ear.connect(push, plug));
        self.lamps()?.connect(push)?; // also when we cannot hear it
        ear
    }

    fn pad(&self, push: Addr, note: u8, value: u8) -> io::Result<()> {
        self.lamps()?.note(push, 0, note, value)
    }

    fn button(&self, push: Addr, cc: u8, value: u8) -> io::Result<()> {
        self.lamps()?.cc(push, 0, cc, value.into())
    }

    fn sysex(&self, push: Addr, bytes: &[u8]) {
        let _ = self.lamps().and_then(|l| l.sysex(push, bytes));
    }

    fn live(&self, line: ToLive) {
        match line {
            ToLive::Line(v) => self.to_live.send(&v),
            ToLive::HangUp => self.to_live.hang_up(),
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
