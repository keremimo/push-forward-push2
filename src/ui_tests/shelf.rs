//! A made-up browser of Live, that answers as `ns/browse.py` of the script does, and a `Bench` with it.

use super::*;
use crate::pages::browse::BrowseView;

#[derive(Clone)]
pub(super) struct Item {
    pub name: String,
    inside: Vec<Item>,
    loadable: bool,
    device: bool,
    /// What the script says of it. Of a root: its name in every language.
    pub kind: Option<&'static str>,
}

const ROOTS: [(&str, &str); 10] = [
    ("Sounds", "sounds"),
    ("Drums", "drums"),
    ("Instruments", "instruments"),
    ("Audio Effects", "audio_effects"),
    ("MIDI Effects", "midi_effects"),
    ("Max for Live", "max_for_live"),
    ("Plug-Ins", "plugins"),
    ("Samples", "samples"),
    ("Packs", "packs"),
    ("User Library", "user_library"),
];
const ENDINGS: [(&str, &str); 6] =
    [("adg", "preset"), ("adv", "preset"), ("wav", "sample"), ("alc", "clip"), ("mid", "midi_file"), ("als", "set")];

pub(super) fn folder(name: &str, inside: Vec<Item>) -> Item {
    let kind = ROOTS.iter().find(|r| r.0 == name).map(|r| r.1);
    Item { name: name.into(), inside, loadable: false, device: false, kind }
}

pub(super) fn file(name: &str) -> Item {
    let kind = ENDINGS.iter().find(|e| name.ends_with(e.0)).map(|e| e.1);
    Item { name: name.into(), inside: vec![], loadable: true, device: false, kind }
}

pub(super) fn a_device(name: &str, kind: &'static str, presets: &[&str]) -> Item {
    let inside = presets.iter().map(|p| file(p)).collect();
    Item { name: name.into(), inside, loadable: true, device: true, kind: Some(kind) }
}

fn many(n: usize) -> Vec<Item> {
    (0..n).map(|i| file(&format!("s{i}.wav"))).collect()
}

pub(super) struct Shop {
    pub roots: Vec<Item>,
    next: u64,
    /// Number of the first one, and what is there.
    pages: Vec<(u64, Vec<Item>)>,
    /// So many pages it remembers.
    pub room: usize,
}

impl Shop {
    pub fn new() -> Self {
        let bass = folder("Bass", vec![file("Deep.adg"), file("Warm.adg"), file("Wobble.adg")]);
        let roots = vec![
            folder("Sounds", vec![bass, folder("Pads", vec![file("Air.adg")]), folder("Void", vec![])]),
            folder("Drums", vec![file("808 Core Kit.adg")]),
            folder(
                "Instruments",
                vec![
                    a_device("Analog", "instrument", &["Fat.adv"]),
                    a_device("Operator", "instrument", &["Bell.adv", "Bright.adv"]),
                ],
            ),
            folder(
                "Audio Effects",
                vec![a_device("Echo", "audio_effect", &[]), a_device("Reverb", "audio_effect", &["Hall.adv"])],
            ),
            folder("MIDI Effects", vec![a_device("Arpeggiator", "midi_effect", &[])]),
            folder("Max for Live", vec![folder("Max Audio Effect", vec![file("LFO.amxd")]), folder("Max Instrument", vec![])]),
            folder("Samples", many(350)),
            folder("Packs", vec![folder("A", vec![folder("B", vec![folder("C", vec![folder("D", vec![file("E.adg")])])])])]),
        ];
        Self { roots, next: 1, pages: vec![], room: 512 }
    }

    fn item(&self, n: &Value) -> Option<Item> {
        let n = n.as_u64()?;
        let page = self.pages.iter().find(|p| (p.0..p.0 + p.1.len() as u64).contains(&n))?;
        Some(page.1[(n - page.0) as usize].clone())
    }

    /// All numbers it gave until now.
    pub fn forget(&mut self) {
        self.pages.clear();
    }

    pub fn name(&self, n: &Value) -> String {
        self.item(n).map_or("?".into(), |i| i.name)
    }

    fn open(&mut self, ask: &Value) -> Result<Value, &'static str> {
        let (name, inside) = if ask["item"].is_null() {
            (String::new(), self.roots.clone())
        } else {
            self.item(&ask["item"]).map(|i| (i.name, i.inside)).ok_or("gone")?
        };
        let n = |k: &str| ask[k].as_u64().unwrap() as usize;
        assert!(n("count") <= 100);
        let part: Vec<_> = inside.iter().skip(n("offset")).take(n("count")).cloned().collect();
        let first = self.next;
        self.next += part.len().max(1) as u64;
        let line = |(i, x): (u64, &Item)| {
            let mut v = json!({"item": first + i, "name": x.name, "folder": !x.loadable || (x.device && !x.inside.is_empty()),
                   "loadable": x.loadable, "device": x.device});
            if let Some(kind) = x.kind {
                v[if ask["item"].is_null() { "key" } else { "kind" }] = kind.into();
            }
            v
        };
        let items: Vec<_> = (0..).zip(&part).map(line).collect();
        self.pages.push((first, part));
        if self.pages.len() > self.room {
            self.pages.remove(0);
        }
        Ok(json!({"item": ask["item"], "name": name, "total": inside.len(), "items": items}))
    }
}

/// The own track has these devices: number, name, type as in Live.
pub(super) fn own(kind: &str, devices: &[(u64, &str, u8)]) -> Value {
    let devices: Vec<_> = devices.iter().map(|d| json!({"id": d.0, "name": d.1, "type": d.2, "on": true})).collect();
    json!({"id": TRACK, "kind": kind, "name": "1-Track", "color": RED, "devices": devices})
}

pub(super) struct Shelf {
    pub b: Bench,
    pub shop: Shop,
    /// What went to Live, but for `browser.open`. Those are in `opened`: name, offset.
    pub log: Vec<Value>,
    pub opened: Vec<(String, u64)>,
    pub open: Vec<(u64, Value)>,
    /// Live answers no `browser.open`.
    pub slow: bool,
}

impl Shelf {
    /// The own track is the one selected on the Push 3, with these devices, the first of them selected.
    pub fn with(button: Button, kind: &str, devices: &[(u64, &str, u8)]) -> Self {
        let mut b = Bench::ready();
        let mut t = tracks(12, 2);
        t["selected"] = 0.into();
        t["tracks"][0]["kind"] = kind.into();
        b.topic("tracks", t);
        b.topic("own.track", own(kind, devices));
        let mut s = Self { b, shop: Shop::new(), log: vec![], opened: vec![], open: vec![], slow: false };
        s.press(button);
        let first =
            devices.first().map_or(Value::Null, |d| json!({"id": d.0, "name": d.1, "type": d.2, "path": [], "params": []}));
        s.b.topic("own.device", first);
        s
    }

    pub fn new() -> Self {
        Self::with(Button::Browse, "midi", &[(7, "Operator", 1), (8, "EQ Eight", 2)])
    }

    pub fn hear(&mut self, sent: Vec<(u64, Value)>) {
        for (id, v) in sent {
            if v["ns"] == "browser" && v["cmd"] == "open" {
                let name = if v["item"].is_null() { "/".into() } else { self.shop.name(&v["item"]) };
                self.opened.push((name, v["offset"].as_u64().unwrap()));
                self.open.push((id, v));
            } else if !v["ns"].is_null() {
                self.log.push(v.clone());
                self.open.push((id, v));
            }
        }
    }

    pub fn press(&mut self, i: impl Into<Input>) {
        let sent = self.b.press_all(i);
        self.hear(sent);
    }

    pub fn answer(&mut self, id: u64, data: Result<Value, &str>) {
        let line = match data {
            Ok(data) => json!({"id": id, "ok": true, "data": data}),
            Err(code) => json!({"id": id, "ok": false, "error": code}),
        };
        let sent = self.b.all(Msg::Live(LiveMsg::Line(line)));
        self.hear(sent);
    }

    /// Live answers what is open.
    pub fn serve(&mut self) {
        let (now, later) = std::mem::take(&mut self.open).into_iter().partition(|(_, v)| v["cmd"] == "open" && !self.slow);
        self.open = later;
        for (id, v) in now {
            let v: Value = v;
            let data = self.shop.open(&v);
            self.answer(id, data);
        }
    }

    pub fn run(&mut self, ms: u64) {
        for _ in 0..ms.div_ceil(25) {
            self.serve();
            let sent = self.b.wait_all(25);
            self.hear(sent);
        }
    }

    pub fn place(&self) -> &str {
        &self.page().place.text
    }

    pub fn page(&self) -> &BrowseView {
        match &self.b.view.as_ref().unwrap().body {
            Body::Browse(v) => v,
            other => panic!("{other:?}"),
        }
    }

    pub fn is_open(&self) -> bool {
        matches!(self.b.view.as_ref().unwrap().body, Body::Browse(_))
    }

    /// The picked lines from the left, the one with the hand on it in [].
    pub fn picked(&self) -> String {
        let p = self.page();
        let line = |(i, l): (usize, &crate::pages::browse::ListView)| {
            let text = l.picked.and_then(|n| l.lines.get(n)).map_or("-", |x| x.text.as_str());
            if i == p.on { format!("[{text}]") } else { text.to_string() }
        };
        p.lists.iter().enumerate().map(line).collect::<Vec<_>>().join(" > ")
    }

    pub fn arrow(&mut self, d: Dir) {
        self.press(Button::Arrow(d));
    }

    /// One line is 4 steps.
    pub fn turn(&mut self, knob: u8, lines: i8) {
        self.press(Input::Turn(Enc::N(knob), lines * 4));
    }

    /// Goes to this place with the arrows, from the first line of all.
    pub fn walk(&mut self, path: &[&str]) {
        self.run(100);
        for (i, name) in path.iter().enumerate() {
            if i > 0 {
                self.arrow(Dir::Right);
                self.run(100);
            }
            for _ in 0..400 {
                if self.picked().contains(&format!("[{name}]")) {
                    break;
                }
                self.arrow(Dir::Down);
                self.run(25);
            }
        }
        self.run(300);
        assert!(self.picked().contains(&format!("[{}]", path.last().unwrap())), "{}", self.picked());
    }
}
