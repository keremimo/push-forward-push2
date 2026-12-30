//! The drum rack of the own track: the pad that is picked, mute, solo, and what is done with a sound.

use crate::ctx::{Change, Ctx, News, Rack, Told};
use crate::model::{DrumPad, DrumRack};
use serde_json::{Value, json};
use std::time::Duration;

const NAME: usize = 18;
/// Live hears of a picked pad when the hand has a rest.
const REST: Duration = Duration::from_millis(150);

/// Another rack: all of the old one is over. And Live hears what is picked.
pub fn look(ctx: &mut Ctx) {
    let device = ctx.track().and_then(|t| t.drum_rack).unwrap_or(0);
    if ctx.playing.rack.device != device {
        (ctx.playing.rack, ctx.drum_pad) = (Rack { device, ..Rack::default() }, None);
    }
    if ctx.playing.rack.tell.is_some_and(|at| ctx.now >= at) {
        let more = json!({"device_id": device, "note": picked(ctx)});
        (ctx.playing.rack.tell, ctx.playing.rack.told) = (None, Some(ctx.ask("notes", "select_drum_pad", more)));
    }
}

/// Nobody hears the answers while the pads show something else.
pub fn open(ctx: &mut Ctx) {
    (ctx.playing.rack.changes, ctx.playing.rack.told) = Default::default();
    look(ctx);
}

/// True: an answer for us.
pub fn news(ctx: &mut Ctx, n: &News) -> bool {
    look(ctx);
    match n {
        News::Topic(t) if t == "own.drums" => heard(ctx),
        News::Topic(_) => {}
        News::Answer(a) => {
            if ctx.playing.rack.told == Some(a.id) {
                ctx.playing.rack.told = None;
                return a.data.is_ok();
            }
            let Some(i) = ctx.playing.rack.changes.iter().position(|c| c.id == a.id) else {
                return false;
            };
            let c = ctx.playing.rack.changes.remove(i);
            if a.data.is_err() {
                put(ctx, &Change { on: !c.on, ..c });
            }
            return a.data.is_ok();
        }
    }
    false
}

/// Live said how it is. What it did not take yet counts more.
fn heard(ctx: &mut Ctx) {
    let changes = std::mem::take(&mut ctx.playing.rack.changes);
    changes.iter().for_each(|c| put(ctx, c));
    ctx.playing.rack.changes = changes;
    if ctx.set.drums == Told::Nothing {
        ctx.drum_pad = None;
    }
    let r = &ctx.playing.rack;
    // Live says nothing of an empty one: it stays
    if let (None, None, Some(note)) = (r.tell, r.told, rack(ctx).and_then(|r| r.selected)) {
        ctx.drum_pad = Some((r.device, note));
    }
}

fn put(ctx: &mut Ctx, c: &Change) {
    let pads = ctx.set.drums.get_mut().into_iter().flat_map(|r| &mut r.pads);
    if let Some(p) = pads.into_iter().find(|p| p.note == c.note) {
        *if c.solo { &mut p.solo } else { &mut p.mute } = c.on;
    }
}

/// The rack that Live told of, if it is still the one of the track.
fn rack(ctx: &Ctx) -> Option<&DrumRack> {
    ctx.set.drums.get().filter(|r| r.id == ctx.playing.rack.device)
}

pub fn drum(ctx: &Ctx, note: u8) -> Option<&DrumPad> {
    rack(ctx)?.pads.iter().find(|p| p.note == note)
}

/// For the screen, short enough that there is room for more.
pub fn name(ctx: &Ctx, note: u8) -> String {
    match drum(ctx, note) {
        // names are ASCII
        Some(p) if p.name.len() > NAME => format!("{}..", p.name[..NAME].trim_end()),
        Some(p) if !p.name.is_empty() => p.name.clone(),
        Some(_) => format!("PAD {note}"),
        None => format!("PAD {note}: EMPTY"),
    }
}

/// By its note.
pub fn picked(ctx: &Ctx) -> Option<u8> {
    ctx.drum_pad.map(|p| p.1)
}

pub fn pick(ctx: &mut Ctx, note: u8) {
    if picked(ctx) != Some(note) {
        (ctx.drum_pad, ctx.playing.rack.tell) = (Some((ctx.playing.rack.device, note)), Some(ctx.now + REST));
        ctx.say(&name(ctx, note));
    }
}

fn ask(ctx: &mut Ctx, cmd: &str, mut more: Value) -> u64 {
    more["device_id"] = ctx.playing.rack.device.into();
    ctx.ask("notes", cmd, more)
}

/// Mute, or solo. Counts at once.
pub fn switch(ctx: &mut Ctx, note: u8, solo: bool) {
    let Some(p) = drum(ctx, note) else {
        return ctx.say(&name(ctx, note));
    };
    let (what, on) = if solo { ("solo", !p.solo) } else { ("mute", !p.mute) };
    let mut more = json!({"note": note});
    more[what] = on.into();
    let c = Change { id: ask(ctx, "set_drum_pad", more), note, solo, on };
    put(ctx, &c);
    ctx.playing.rack.changes.push(c);
}

/// The sound goes, its notes stay.
pub fn clear(ctx: &mut Ctx, note: u8) {
    if drum(ctx, note).is_none() {
        return ctx.say(&name(ctx, note));
    }
    ctx.say(&format!("SOUND DELETED: {}", name(ctx, note)));
    ask(ctx, "clear_drum_pad", json!({"note": note}));
}

pub fn copy(ctx: &mut Ctx, from: u8, to: u8) {
    ctx.say(&format!("COPIED: {}", name(ctx, from)));
    ask(ctx, "copy_drum_pad", json!({"from": from, "to": to}));
}
