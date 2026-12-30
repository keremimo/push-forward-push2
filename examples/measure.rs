//! Measures on a Push what notes from the Push 2 need. Not part of the add-on.
//!
//!   measure delay          how long a note takes through a thread like ours, 1000 notes
//!   measure beat           how exact the beat is that Live tells. Live must play
//!   measure tap PORT SECONDS   a port of that name plays a note four times a second
//!   measure press CLIENT:PORT SECONDS   presses a pad of a Push: sends it to the port that its buttons feed
//!   measure play TRACK     the pads of the Push 2 play this track (0 = first), until SIGTERM. Stop the add-on first
//!
//! `play` changes the input of the track. The script gives it back: at the end, and 5 s after a kill.

use push_midi::{Addr, Event, Got, Names, Out, Settled, Source, Stop, kind, listen, ports, wait_settled};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Error, Result, Write};
use std::net::TcpStream;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::thread::{sleep, spawn};
use std::time::{Duration, Instant};

const PUSH_2: &str = "Ableton Push 2 Live Port";
const PADS: &str = "Push 2 Pads";
/// All who are connected to our port, as the kernel has it.
const ALL: Addr = Addr { client: 254, port: 253 };

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["delay"] => delay(),
        ["beat"] => beat(),
        ["tap", port, seconds] => tap(port, seconds.parse().map_err(Error::other)?),
        ["press", to, seconds] => {
            let bad = || Error::other("CLIENT:PORT");
            let (client, port) = to.split_once(':').ok_or_else(bad)?;
            let to = Addr { client: client.parse().map_err(Error::other)?, port: port.parse().map_err(Error::other)? };
            notes(&Out::open(&wait_settled(), "Measure Press")?, to, 60, seconds.parse().map_err(Error::other)?)
        }
        ["play", track] => play(track.parse().map_err(Error::other)?),
        _ => {
            println!("measure delay | beat | tap PORT SECONDS | press CLIENT:PORT SECONDS | play TRACK");
            Ok(())
        }
    }
}

fn hear(
    s: &Arc<Settled>,
    port: &'static str,
    from: &'static str,
    mut on: impl FnMut(u8, [u8; 12]) + Send + 'static,
) -> Result<Arc<Stop>> {
    let (stop, s) = (Arc::new(Stop::new()?), s.clone());
    let theirs = stop.clone();
    spawn(move || {
        listen(&s, Names { client: None, port }, Source::Named { name: from, or: None }, &theirs, |got| {
            if let Got::Event(Event::Fixed { kind, data, .. }) = got {
                on(kind, data);
            }
        });
    });
    Ok(stop)
}

fn delay() -> Result<()> {
    let s = Arc::new(wait_settled());
    let from = Out::open(&s, "Measure Pads")?;
    let relay = Out::open(&s, "Measure Relay")?;
    let sent = Arc::new(Mutex::new([Instant::now(); 128]));
    let (tx, rx) = channel();
    let mut ears = Vec::new();
    for (port, name, way) in [("Measure In 1", "Measure Pads", 0), ("Measure In 2", "Measure Relay", 1)] {
        let (sent, tx) = (sent.clone(), tx.clone());
        ears.push(hear(&s, port, name, move |_, data| {
            let took = sent.lock().unwrap()[usize::from(data[1] & 127)].elapsed();
            let _ = tx.send((way, took));
        })?);
    }
    // as the add-on will do it: in, out, nothing between
    ears.push(hear(&s, "Measure In 3", "Measure Pads", move |kind, data| _ = relay.event(ALL, kind, &data))?);
    sleep(Duration::from_secs(1));
    for i in 0..1000_u32 {
        let note = (i % 128) as u8;
        sent.lock().unwrap()[usize::from(note)] = Instant::now();
        from.note(ALL, 0, note, 100)?;
        sleep(Duration::from_millis(20));
    }
    sleep(Duration::from_millis(300));
    ears.iter().for_each(|e| e.stop());
    drop(tx);
    let mut took = [Vec::new(), Vec::new()];
    while let Ok((way, t)) = rx.recv_timeout(Duration::from_secs(1)) {
        let list: &mut Vec<Duration> = &mut took[way];
        list.push(t);
    }
    for (name, list) in ["straight", "through us"].iter().zip(&mut took) {
        list.sort();
        let at =
            |part: usize| list.get((list.len() * part / 1000).min(list.len().saturating_sub(1))).copied().unwrap_or_default();
        println!(
            "{name}: {} notes, middle {:?}, 99 % {:?}, 99.9 % {:?}, longest {:?}",
            list.len(),
            at(500),
            at(990),
            at(999),
            at(1000)
        );
    }
    Ok(())
}

fn tap(port: &str, seconds: u32) -> Result<()> {
    let out = Out::open(&wait_settled(), port)?;
    sleep(Duration::from_secs(2)); // Live finds the new port
    notes(&out, ALL, 60, seconds)
}

fn notes(out: &Out, to: Addr, note: u8, seconds: u32) -> Result<()> {
    for i in 0..seconds * 8 {
        out.note(to, 0, note, if i % 2 == 0 { 100 } else { 0 })?;
        sleep(Duration::from_millis(125));
    }
    Ok(())
}

/// One connection to the PushHack script.
struct Live(BufReader<TcpStream>);

impl Live {
    fn open() -> Result<Self> {
        let s = TcpStream::connect("127.0.0.1:7704")?;
        s.set_read_timeout(Some(Duration::from_secs(5)))?;
        s.set_nodelay(true)?;
        Ok(Self(BufReader::new(s)))
    }

    fn ask(&mut self, ns: &str, cmd: &str, more: Value) -> Result<Value> {
        let mut msg = json!({"id": 1, "ns": ns, "cmd": cmd});
        if let (Value::Object(m), Value::Object(more)) = (&mut msg, more) {
            m.extend(more);
        }
        self.0.get_mut().write_all(format!("{msg}\n").as_bytes())?;
        let mut line = String::new();
        if self.0.read_line(&mut line)? == 0 {
            return Err(Error::other("Live hung up"));
        }
        let v: Value = serde_json::from_str(&line)?;
        if v["ok"] == true { Ok(v["data"].clone()) } else { Err(Error::other(line)) }
    }
}

fn beat() -> Result<()> {
    let mut live = Live::open()?;
    let start = Instant::now();
    let (mut points, mut answers, mut tempo) = (Vec::new(), Vec::new(), 120.0);
    for _ in 0..400 {
        let before = start.elapsed();
        let v = live.ask("transport", "get", json!({}))?;
        let after = start.elapsed();
        if v["playing"] != true {
            return Err(Error::other("Live does not play"));
        }
        tempo = v["tempo"].as_f64().unwrap_or(tempo);
        answers.push(after - before);
        points.push(((before + after).as_secs_f64() / 2.0, v["beat"].as_f64().unwrap_or(0.0)));
        sleep(Duration::from_millis(43)); // no divider of Live's own steps
    }
    answers.sort();
    // Live counts at this tempo: only the start is not known
    let off = |(t, b): &(f64, f64)| b - t * tempo / 60.0;
    let mut offs: Vec<f64> = points.iter().map(off).collect();
    offs.sort_by(f64::total_cmp);
    let (mid, ms) = (offs[offs.len() / 2], 60_000.0 / tempo);
    println!("answer: middle {:?}, 99 % {:?}", answers[answers.len() / 2], answers[answers.len() * 99 / 100]);
    println!(
        "beat at {tempo} BPM, from the middle: {:.1} ms to {:.1} ms, 90 % within {:.1} to {:.1} ms",
        (offs[0] - mid) * ms,
        (offs[offs.len() - 1] - mid) * ms,
        (offs[offs.len() / 20] - mid) * ms,
        (offs[offs.len() * 19 / 20] - mid) * ms
    );
    let (first, last) = points.split_at(points.len() / 2);
    let mean = |p: &[(f64, f64)]| p.iter().map(off).sum::<f64>() / p.len() as f64;
    println!("drift in 10 s: {:.2} ms", (mean(last) - mean(first)) * ms);
    Ok(())
}

/// Fourths, as Push has it. Bottom left is C1.
fn pitch(pad: u8) -> Option<u8> {
    let n = pad.checked_sub(36).filter(|n| *n < 64)?;
    Some(36 + n / 8 * 5 + n % 8)
}

fn play(track: usize) -> Result<()> {
    let s = Arc::new(wait_settled());
    let out = Arc::new(Out::open(&s, PADS)?);
    sleep(Duration::from_secs(2)); // Live finds the new port
    let mut live = Live::open()?;
    let (tx, end) = channel();
    let mut signals = signal_hook::iterator::Signals::new([signal_hook::consts::SIGTERM, signal_hook::consts::SIGINT])?;
    spawn(move || signals.forever().try_for_each(|_| tx.send(())));
    let to = out.clone();
    let ear = hear(&s, "Push 2 Pads In", PUSH_2, move |kind, mut data| {
        if let (kind::NOTE_ON | kind::NOTE_OFF | kind::KEY_PRESS, Some(n)) = (kind, pitch(data[1])) {
            data[1] = n;
            let _ = to.event(ALL, kind, &data);
        }
    })?;
    let mut last = Value::Null;
    let done = loop {
        match live.ask("play", "take", json!({"track": track, "input": PADS})) {
            Ok(v) if v != last => {
                println!("plays: {v}");
                last = v;
            }
            Ok(_) => {}
            Err(e) => break Err(e),
        }
        if end.recv_timeout(Duration::from_secs(2)).is_ok() {
            break Ok(());
        }
    };
    ear.stop();
    for n in 36..=78 {
        out.note(ALL, 0, n, 0)?;
    }
    println!("gave back: {:?}", live.ask("play", "give", json!({})));
    println!("ports: {}", ports()?.len());
    done
}
