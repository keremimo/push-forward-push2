//! Shows what the Push 2 would show, on any computer, with the real Live. Not part of the add-on. Pads make no sound.
//!
//!   ssh -N -L 17704:127.0.0.1:7704 root@push.local &     stop the add-on on the Push first
//!   cargo run --example look -- 127.0.0.1:17704 FOLDER < FILE
//!
//! Lines of the file: `p 49 50` presses buttons together, by their numbers. `d 49` holds, `u 49` lets go. `t 71 3 5` turns
//! by 3, 5 times. `n 36 100` hits a pad, 0 lets go. `f 0 1` a finger on a knob, by its note. `w 500` waits. `s NAME` saves
//! the picture, `l` prints the lights, `# ...` prints the line.

use push_app::live::{LiveMsg, Sender, run};
use push_app::script::ToLive;
use push_draw::{Canvas, FRAME_H, FRAME_W};
use push2::keys::{control, note};
use push2::lights::Lights;
use push2::paint::paint;
use push2::power::Power;
use push2::ui::{Msg, Out, Ui};
use push2::view::View;
use serde_json::Value;
use std::fs::File;
use std::io::{BufWriter, stdin};
use std::sync::mpsc::{Receiver, channel};
use std::thread::spawn;
use std::time::{Duration, Instant};

struct Look {
    ui: Ui,
    start: Instant,
    live: Sender,
    news: Receiver<LiveMsg>,
    view: Option<View>,
    lights: Option<Lights>,
    said: Option<String>,
    /// All lines to Live too.
    talk: bool,
}

impl Look {
    fn on(&mut self, m: Msg) {
        for out in self.ui.on(m, self.start.elapsed()) {
            match out {
                Out::Live(ToLive::Line(v)) => {
                    if self.talk {
                        println!("    > {v}");
                    }
                    self.live.send(&v);
                }
                Out::Live(ToLive::HangUp) => {
                    println!("  HANG UP");
                    self.live.hang_up();
                }
                Out::Frame(v) => {
                    if v.said != self.said {
                        self.said = v.said.clone();
                        println!("  says {:?}", self.said);
                    }
                    self.view = Some(*v);
                }
                Out::Lights(l) => self.lights = Some(l),
                _ => {}
            }
        }
    }

    fn wait(&mut self, ms: u64) {
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end {
            while let Ok(m) = self.news.try_recv() {
                if let (true, LiveMsg::Line(v)) = (self.talk, &m) {
                    println!("    < {}", v.to_string().chars().take(300).collect::<String>());
                }
                self.on(Msg::Live(m));
            }
            self.on(Msg::Tick);
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    fn save(&self, file: &str) {
        let mut c = Canvas::new(FRAME_W, FRAME_H);
        paint(&mut c, self.view.as_ref().expect("a view"));
        let to = BufWriter::new(File::create(file).unwrap());
        let mut e = png::Encoder::new(to, FRAME_W as u32, FRAME_H as u32);
        e.set_color(png::ColorType::Rgba);
        let bytes: Vec<u8> = c.pixels().iter().flat_map(|p| [p.r, p.g, p.b, p.a]).collect();
        e.write_header().unwrap().write_image_data(&bytes).unwrap();
    }

    fn print_lights(&self) {
        let Some(l) = &self.lights else { return };
        for row in l.pads.chunks(8).rev() {
            println!("  {}", row.iter().map(|c| format!("{c:4}")).collect::<String>());
        }
        let lit: Vec<_> = l.buttons.iter().filter(|b| b.1 > 0).map(|b| format!("{}:{}", b.0, b.1)).collect();
        println!("  {}", lit.join(" "));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (addr, folder) = (args[0].parse().expect("an address"), &args[1]);
    std::fs::create_dir_all(folder).unwrap();
    let (tx, news) = channel();
    let live = Sender::default();
    let theirs = live.clone();
    spawn(move || run(addr, &theirs, Duration::from_secs(1), |m| tx.send(m).is_ok()));
    let mut l = Look {
        ui: Ui::new(&Value::Null),
        start: Instant::now(),
        live,
        news,
        view: None,
        lights: None,
        said: None,
        talk: std::env::var_os("TALK").is_some(),
    };
    l.on(Msg::Plugged);
    l.on(Msg::Power(Power::Own));
    l.wait(1500);
    for line in stdin().lines() {
        let line = line.unwrap();
        let w: Vec<&str> = line.split_whitespace().collect();
        let n = |i: usize| w.get(i).and_then(|v| v.parse::<i32>().ok()).unwrap_or(1);
        let key = |l: &mut Look, i: usize, v: u8| l.on(Msg::Input(control(n(i) as u8, v).expect("a control")));
        match w.first().copied() {
            Some("p") => {
                (1..w.len()).for_each(|i| key(&mut l, i, 127));
                l.wait(50);
                (1..w.len()).rev().for_each(|i| key(&mut l, i, 0));
                l.wait(250);
            }
            Some("d") => key(&mut l, 1, 127),
            Some("u") => key(&mut l, 1, 0),
            Some("t") => {
                for _ in 0..n(3) {
                    key(&mut l, 1, (n(2) & 127) as u8);
                    l.wait(25);
                }
            }
            Some("n") => l.on(Msg::Input(note(n(1) as u8, n(2) as u8).expect("a pad"))),
            Some("f") => l.on(Msg::Input(note(n(1) as u8, n(2) as u8 * 127).expect("a knob"))),
            Some("w") => l.wait(n(1) as u64),
            Some("s") => l.save(&format!("{folder}/{}.png", w[1])),
            Some("l") => l.print_lights(),
            Some("#") => println!("{line}"),
            None => {}
            Some(_) => panic!("{line}"),
        }
    }
    l.on(Msg::Unplugged);
}
