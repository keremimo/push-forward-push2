# Add a page or a pad mode

A **page** is what the screen shows, with the knobs and the buttons at it. A **pad mode** is what the 64 pads do. They
never call each other. Both only know `Ctx` (`src/ctx.rs`).

## Where a file goes

| New | Do this |
|---|---|
| Page | `src/pages/NAME.rs` with `impl Page`, and a line in `pages::all`. What it shows: a struct, a line in `view::Body`, `src/paint/NAME.rs`, and a line in `paint::paint` |
| Page with lists to choose from | The same, but its body is `ChoicesView`, and `choices::Hand` reads the buttons and knobs. No painter needed |
| Page with up to 8 things to pick | Its body is `RowView`: the buttons below the screen pick. No painter needed |
| Pad mode | `src/pads/NAME.rs` with `impl Pads`, and a line in `pads::all`. With `fits` it says for which own track it is. The first one that fits is on |
| Value for a knob | A line in `ctx::What`. The compiler says where it is missing |

The traits are in `src/pages/mod.rs` and `src/pads/mod.rs`, with a comment on each function. Smallest examples:
`pages/mix.rs`, `pads/keys.rs`.

## Who gets an input

The page, then the pads, then `edit.rs` (the own clip), then `ui.rs`. Only the lengths of a held Fixed Length come before the page. Pads, pressure and scene buttons skip the page. `input` returns `true` if it was for
you: then nobody else gets it. Presses and releases both come. After a short press that nobody used, `Input::Short` comes too.

A page that is there only for a moment says so with `passing`. After `ctx.leave()` the page before it comes back. `close` is the
place to stop what plays or waits. An answer from Live comes to its page also after that. `pages/browse` is an example.

To open a page without its button, set `ctx.open` to that button.

Held buttons are in `ctx.held`. `is` only looks. `with` also marks the button as used, so that letting it go does nothing.

Return the value for a knob in `Page::knob`. Turning it, showing it large and sending it is done for you.

## Ask Live

- What Live says by itself is in `ctx.set`. For `own.device`, `own.play`, `own.notes`, `own.drums`, `own.slices` and `scale`, name the topic in `topics()`.
  `Told::Waiting` is not `Told::Nothing`: show "none" only for the second.
- `ctx.ask("clip", "double", json!({"clip_id": id}))` sends a command. The number it returns comes back in `News::Answer`. If you do not
  take a "no", the screen says it.
- Name tracks, clips, devices and parameters by `id` (`track_ref(id)`), never by place. The place can be another one by now.
- Notes of the own clip: `ctx.look_at_notes(part)` in each `tick`, then `ctx.notes()`. Change them with `ctx.add_notes`,
  `ctx.change_notes` and `ctx.remove_notes`. Each counts at once, and waits by itself for the number that Live gives a new note.
- For edits of clips there are functions in `ctx/clips.rs`, for example `ctx.record()`. They also say what Live did.
- Pick with `pick_track`, `pick_device`, `pick_clip`. The commands are in the PushHack documentation of PushForward.

Delete with a knob, automation, and a finger on the knob work by themselves for each `ctx::What`. `Ctx::wipe` knows which
command brings back its start value: a new value that has one gets a line there.

What the user can choose in Setup is one line in `pages/setup.rs`: name, key in `ctx.kept`, options, start. If it is not
in the settings, the start value counts. What the Push 2 itself has to know is in `power::Setup` and goes out as `Out::Setup`.

## Notes

Return a `ways::Table` from `Pads::notes`. The listening thread plays it, without you. For other notes, return another
table: notes that sound still end right. Notes that play by themselves (Repeat): return a `Score`, name the topic `own.play`, and
set `quiet` in the table.

What all modes of the button Note share is in `src/pads/play.rs`: Accent, Repeat, strip, pressure, pedals and arrows. A new
layout: a line in `KEYS` or `DRUMS` there, and in `Pads::fits` ask for it with `DRUMS.is(ctx, "steps")`. Put it
into `pads::all` before `Keys`, which always fits. Call `play::hit` for each pad that plays, then a held note ends right. Add
the layout to `src/ui_tests/hang.rs`. Pads that are steps: `src/pads/steps.rs`, with `key_steps.rs` as the example. Test them
with `Seq` in `src/ui_tests/steps_live.rs`, a made-up Live that keeps notes and answers late.

## Tests

Write the test first and see it fail. `src/ui_tests/mod.rs` has `Bench`, a made-up Live: `b.press(...)` returns what goes to Live,
`b.topic(...)` and `b.answer(...)` are Live's words, `b.view`, `b.pad(...)`, `b.tables` are what came out. Add your file there.
`unused()` fails if a control does nothing on every page and with all pads.

The program around it: `src/outside.rs` is all that it reaches outside (the Push 2, Live, the clock). `src/program_tests.rs`
has a made-up one and takes down what goes out, in its order. `src/listen_tests.rs` has a made-up kernel for the listener.

    make test
    cargo test pages -- --ignored    # pictures in target/pages/. Add yours in src/paint/tests/samples.rs and tests.rs, and look at it

## Do not

- No text on the screen beyond ASCII. Names from Live: `model::ascii`.
- No waiting, no file, no thread in a page or a pad mode. `tick` comes each 25 ms: keep it cheap.
- No memory, no lock that can wait, no log in `ways.rs`.
- Not many bright pads: the USB port cannot feed them. Use `lights::dim`, and set lights only through `Lamps`.
- No `unsafe`, no new crate. No file over 500 lines.
- No new thing in the settings without `ctx.kept`, and only when it is not the start value.
