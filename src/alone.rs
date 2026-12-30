//! Mute, Solo, Stop Clip and Master pressed alone, and short: for the own track. Held: for the track of a pad or a button.
//! And Shift with Record.

use crate::ctx::{Ctx, Switch, track_ref};
use crate::keys::Button;
use serde_json::json;

/// True: it was one of them.
pub fn short(ctx: &mut Ctx, b: Button) -> bool {
    match (b, ctx.track_id()) {
        (Button::Mute | Button::Solo, Some(_)) if ctx.on_master() => ctx.say("THE MASTER HAS NO MUTE AND NO SOLO"),
        (Button::Mute | Button::Solo, Some(id)) => switch(ctx, b, id),
        (Button::StopClip, Some(id)) => stop(ctx, id),
        (Button::Mute | Button::Solo | Button::StopClip, None) => {}
        (Button::Master, _) => ctx.toggle_master(),
        _ => return false,
    }
    true
}

pub fn word(b: Button) -> &'static str {
    if b == Button::Mute { "MUTE" } else { "SOLO" }
}

/// Mute or Solo, if one of them is held. It is used then.
pub fn held_switch(ctx: &mut Ctx) -> Option<Button> {
    [Button::Mute, Button::Solo].into_iter().find(|b| ctx.held.with(*b))
}

/// Mute or Solo of this track.
pub fn switch(ctx: &mut Ctx, b: Button, track: u64) {
    ctx.switch(if b == Button::Mute { Switch::Mute(track) } else { Switch::Solo(track) });
    let Some(t) = ctx.find_track(track) else {
        return;
    };
    let on = if b == Button::Mute { t.mute } else { t.solo };
    let line = format!("{}{}: {}", word(b), if on { "" } else { " OFF" }, t.name);
    ctx.say(&line);
}

/// So that Record records on it. The Push 3 arms the track that is selected there, not ours.
pub fn arm(ctx: &mut Ctx) {
    let Some(t) = ctx.track_id().and_then(|id| ctx.find_track(id)) else {
        return;
    };
    let line = format!("{}ARMED: {}", if t.arm { "NOT " } else { "" }, t.name);
    let (id, can) = (t.id, t.can_arm);
    if can {
        ctx.switch(Switch::Arm(id));
    }
    ctx.say(if can { &line } else { "THIS TRACK CANNOT BE ARMED" });
}

/// The clips of this track.
pub fn stop(ctx: &mut Ctx, track: u64) {
    if ctx.find_track(track).is_some_and(|t| matches!(t.kind.as_str(), "return" | "master")) {
        return ctx.say("THIS TRACK HAS NO CLIPS");
    }
    ctx.ask("track", "stop", json!({"track": track_ref(track)}));
}

pub fn stop_all(ctx: &mut Ctx) {
    ctx.ask("session", "stop_all", json!({}));
}
