//! The program: threads that bring news, one that plays notes in time, and one loop that has the `Ui`, the lights and the
//! screen. Notes of the pads go out in the thread that hears them.
#![forbid(unsafe_code)]

mod listen;
mod outside;
mod program;

use listen::{In, Notes, Quiet, port};
use outside::{PUSH_2, World, usb_device};
use program::{News, Program};
use push_app::live::{self, LiveMsg};
use push_app::store;
use push2::ctx::PADS;
use push2::player;
use push2::ui::Ui;
use push2::ways::Hands;
use serde_json::Value;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

/// Between two looks for a Push 2.
const LOOK: Duration = Duration::from_secs(1);
/// Before the next try to reach Live, and between two times that the settings are written.
const LIVE_PAUSE: Duration = Duration::from_secs(2);
const SAVE_PAUSE: Duration = Duration::from_secs(1);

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
    let settled = push_midi::wait_settled();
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
    let wrong = |port, e: &std::io::Error| push2::log(format_args!("no port {port}: {e}"));
    let open = |port| push_midi::Out::open(&settled, port).inspect_err(|e| wrong(port, e)).ok();
    let lamps = open("Push 2 Out");
    let hands = Arc::new(Hands::new(Notes(open(PADS))));
    let _quiet = Quiet(hands.clone());
    let ear = In::open(settled.kernel(), hands.clone(), tx).inspect_err(|e| wrong("Push 2 In", e)).ok();
    let start = Instant::now();
    let (parts, rx_parts) = channel();
    let theirs = hands.clone();
    thread::spawn(move || player::play(&rx_parts, &theirs, start));
    let world = World { start, lamps, ear, to_live };
    Program::new(ui, world, save, hands, parts).run(&rx);
}

/// `service stop` and Ctrl-C: the lights go off first.
fn ends(tx: Sender<News>) {
    use signal_hook::consts::{SIGINT, SIGTERM};
    match signal_hook::iterator::Signals::new([SIGINT, SIGTERM]) {
        Ok(mut signals) => _ = thread::spawn(move || signals.forever().try_for_each(|_| tx.send(News::End))),
        Err(e) => push2::log(format_args!("signals: {e}")),
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn given(a: &[&str]) -> Option<Args> {
        args(a.iter().map(|a| a.to_string()))
    }

    /// Without this they would end the tests too.
    #[test]
    fn a_stop_and_ctrl_c_come_as_news() {
        use signal_hook::consts::{SIGINT, SIGTERM};
        let (tx, rx) = channel();
        ends(tx);
        for signal in [SIGTERM, SIGINT] {
            signal_hook::low_level::raise(signal).unwrap();
            assert!(matches!(rx.recv_timeout(Duration::from_secs(5)), Ok(News::End)));
        }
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
