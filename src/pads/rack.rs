//! What Live says of the drum rack or the Simpler of the own track. It does not tell it by itself, so we ask: when the
//! track is another one, after a change of ours, and now and then.

use crate::ctx::{Answer, Ctx, Rack, Told};
use crate::model::{self, DrumPad, OwnTrack};
use serde_json::{Value, json};
use std::time::Duration;

const AGAIN: Duration = Duration::from_secs(2);
/// The answer is lost.
const LOST: Duration = Duration::from_secs(5);
const NAME: usize = 18;
/// Live hears of a picked pad when the hand has a rest.
const REST: Duration = Duration::from_millis(150);

/// The first one on the track itself.
pub fn simpler(t: &OwnTrack) -> Option<u64> {
    t.devices.iter().find(|d| d.class == "OriginalSimpler").map(|d| d.id)
}

/// Asks what is due. Cheap if nothing is.
pub fn look(ctx: &mut Ctx) {
    let Some(t) = ctx.track() else {
        (ctx.playing.rack, ctx.drum_pad) = Default::default();
        return;
    };
    let (device, drums) = (t.drum_rack.or(simpler(t)).unwrap_or(0), t.drum_rack.is_some());
    if ctx.playing.rack.device != device {
        (ctx.playing.rack, ctx.drum_pad) = (Rack { device, ..Rack::default() }, None);
    }
    if device == 0 {
        return;
    }
    let (now, picked, r) = (ctx.now, picked(ctx), &mut ctx.playing.rack);
    if r.tell.is_some_and(|at| now >= at) {
        (r.tell, r.asked) = (None, None); // an answer that is on its way still has the one before
        ctx.ask("notes", "select_drum_pad", json!({"device_id": device, "note": picked}));
    }
    let r = &mut ctx.playing.rack;
    if now >= r.next + if r.asked.is_some() { LOST } else { Duration::ZERO } {
        ask(ctx, device, drums);
    }
}

fn ask(ctx: &mut Ctx, device: u64, drums: bool) {
    let id = if drums {
        ctx.ask("notes", "drum_pads", json!({"device_id": device, "filled": true}))
    } else {
        ctx.ask("notes", "slices", json!({"device_id": device}))
    };
    let next = ctx.now + AGAIN;
    let r = &mut ctx.playing.rack;
    (r.asked, r.next) = (Some(id), next);
}

/// True: it was ours.
pub fn answer(ctx: &mut Ctx, a: &Answer) -> bool {
    let drums = ctx.track().is_some_and(|t| t.drum_rack.is_some());
    let r = &mut ctx.playing.rack;
    if r.asked != Some(a.id) {
        return false;
    }
    r.asked = None;
    match &a.data {
        Ok(v) if drums => {
            r.drums = model::drum_pads(v);
            // Live says nothing of an empty one: it stays
            if let (None, Some(p)) = (r.tell, r.drums.iter().find(|p| p.selected)) {
                ctx.drum_pad = Some((r.device, p.note));
            }
        }
        Ok(v) => r.slices = model::slices(v).map_or(Told::Nothing, Told::Is),
        // it is gone, and `own.track` will say so
        Err(_) => (r.drums, r.slices, ctx.drum_pad) = (vec![], Told::Nothing, None),
    }
    true
}

pub fn drum(ctx: &Ctx, note: u8) -> Option<&DrumPad> {
    ctx.playing.rack.drums.iter().find(|p| p.note == note)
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

/// Changes the rack, and looks what became of it.
fn change(ctx: &mut Ctx, cmd: &str, mut more: Value) {
    let device = ctx.playing.rack.device;
    more["device_id"] = device.into();
    ctx.ask("notes", cmd, more);
    ask(ctx, device, true);
}

/// Mute, or solo. Counts at once.
pub fn switch(ctx: &mut Ctx, note: u8, solo: bool) {
    let Some(p) = ctx.playing.rack.drums.iter_mut().find(|p| p.note == note) else {
        ctx.say(&name(ctx, note));
        return;
    };
    let (what, state) = if solo { ("solo", &mut p.solo) } else { ("mute", &mut p.mute) };
    *state = !*state;
    let on = *state;
    let mut more = json!({"note": note});
    more[what] = on.into();
    change(ctx, "set_drum_pad", more);
}

pub fn copy(ctx: &mut Ctx, from: u8, to: u8) {
    ctx.say(&format!("COPIED: {}", name(ctx, from)));
    change(ctx, "copy_drum_pad", json!({"from": from, "to": to}));
}
