//! Buttons that act on the own track: those that are pressed alone, and short, and Shift with Record.

use crate::ctx::{Ctx, Switch, track_ref};
use crate::keys::Button;
use serde_json::json;

/// True: it was one of them.
pub fn short(ctx: &mut Ctx, b: Button) -> bool {
    match b {
        Button::Mute => switch(ctx, "MUTE", Switch::Mute, |t| t.mute),
        Button::Solo => switch(ctx, "SOLO", Switch::Solo, |t| t.solo),
        Button::StopClip => stop(ctx),
        Button::Master => ctx.toggle_master(),
        _ => return false,
    }
    true
}

fn switch(ctx: &mut Ctx, word: &str, what: fn(u64) -> Switch, is_on: fn(&crate::model::Track) -> bool) {
    let Some(id) = ctx.track_id() else {
        return;
    };
    if ctx.on_master() {
        return ctx.say("THE MASTER HAS NO MUTE AND NO SOLO");
    }
    ctx.switch(what(id));
    if let Some(line) = ctx.find_track(id).map(|t| format!("{word}{}: {}", if is_on(t) { "" } else { " OFF" }, t.name)) {
        ctx.say(&line);
    }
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

fn stop(ctx: &mut Ctx) {
    let Some(id) = ctx.track_id() else {
        return;
    };
    if ctx.find_track(id).is_some_and(|t| matches!(t.kind.as_str(), "return" | "master")) {
        return ctx.say("THIS TRACK HAS NO CLIPS");
    }
    ctx.ask("track", "stop", json!({"track": track_ref(id)}));
}
