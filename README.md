# Push 2

An add-on for Ableton Push 3 Standalone. Plug a Push 2 into the USB-A port, and it controls the same Live, with a view
of its own. For example, you play one track on the Push 2 and another one on the Push 3.

![The Device page: eight parameters of EQ Eight](docs/device.png)

This is an unofficial add-on. Ableton does not support it.

## What you need

- Push 3 Standalone with PushForward.
- The PushHack Remote Script 0.7.0 or newer, turned on in Live. It comes with PushForward. If it is too old, the Push 2 shows
  `UPDATE PUSHFORWARD, THEN RESTART LIVE`.
- A Push 2 and a USB cable. Its own power supply is better, see "Power".

You open nothing. The add-on starts when you plug in the Push 2, and rests when you pull it out. After you switch on the
Push 3, wait about 30 seconds.

## Clips

Press **Session**. The pads show 8 tracks and 8 scenes.

| You want to | Do this |
|---|---|
| Start a clip | Tap its pad. It blinks until it plays |
| Start a scene | Press the button to the right of its row |
| Stop a track | Hold **Stop Clip**, tap a pad of the track |
| Stop all clips | **Shift + Stop Clip** |
| See other tracks and scenes | Arrows. With **Shift**: 8 at a time |

The Push 2 has its own place in the Set. The Push 3 does not move with it.

## Notes

Press **Note**. The pads play the track that is picked on the Push 2, a MIDI track. It stays this track when you select
another one on the Push 3.

What the pads are depends on the track:

| Track | Pads |
|---|---|
| With a drum rack | Drums |
| With a Simpler that plays slices | One pad for each slice |
| Another MIDI track | Keys |
| Audio, group, return or master | Dark. The screen says that the track plays no notes |

A Simpler inside a rack gets keys.

| Control | What it does |
|---|---|
| **Layout** | The next layout, see below |
| **Octave** | Moves the pads. With **Shift**: by one note, or by 4 drum pads |
| Arrows left, right | Another track |
| Arrows up, down | Another clip of the track. It does not start |
| **Accent** | All notes as loud as can be |
| **Repeat** | Held notes repeat. The buttons on the right pick how fast: 1/4 at the bottom, 1/32t at the top. Press harder for louder notes |
| Swing knob | Swing of the Set. Repeat uses it at 1/8, 1/16 and 1/32 |
| Touch strip | Pitch bend. With **Shift**: modulation |
| First pedal | Sustain |
| Second pedal | Record, with all pads |

Hold **Accent** or **Repeat** for longer to have it only so long. You can also press the button below the name of a track to
play that one. **Session** shows the clips again.

### Keys and chords

The key note has the colour of the track. The other notes of the scale are grey. Notes you play are green.

Press **Scale** to choose the root and the scale of the Set, and how the keys lie:

- **In Key**: only notes of the scale. Off: all notes.
- **Fixed**: the lowest pad is always near C. Off: it is the root.
- **Rows**: from one row to the next it is a fourth, a third, or 8 pads (**Sequent**).

**Layout** changes to chords of the scale. Each column is a step of the scale. The rows from below: chord, two inversions,
seventh chord. The upper four rows are single notes.

### Drums

**Layout** goes through three layouts:

- 16 pads at the lower left, and the loop of the clip at the lower right. Each pad there is a bar. Hold one and tap another:
  the loop goes from the first to the last. Tap one twice: only this bar.
- 64 pads.
- 16 pads, and 16 velocities of the picked pad.

| Hold | Tap a drum pad |
|---|---|
| Nothing | Plays it, and picks it |
| **Select** | Picks it without a sound |
| **Mute**, **Solo** | Mutes it, plays only it |
| **Delete** | Deletes its notes in the clip. The sound stays |
| **Quantize** | Quantizes its notes in the clip |
| **Duplicate** | Copies it to the pad that you tap next. What was there is replaced |

A pad that is on solo is blue, a muted one is dark yellow.

While you play, the input of the track in Live is `Push 2 Pads`. After that, the track gets its old input back.

## Mix

![The Mix page: eight tracks with their volume](docs/mix.png)

Press **Mix**. The 8 knobs belong to the 8 tracks above the pads.

| You want to | Do this |
|---|---|
| Choose volume, pan or a send | Buttons above the screen |
| Mute a track | Hold **Mute**, press the button below its name |
| Solo a track | Hold **Solo**, press the button below its name |

There are buttons for the first 6 sends.

## Devices

Press **Device**. The 8 knobs turn 8 parameters of a device. **Page** left and right show the next ones.

- **FOLLOWS PUSH 3**: the knobs belong to the device that you select on the Push 3.
- **LOCKED**: the knobs stay on one device, whatever you select on the Push 3.

| You want to | Do this |
|---|---|
| Lock a device of this track | The button above its name |
| Lock the first device of another track | The button below the name of the track |
| Follow the Push 3 again | **Shift + Device** |

The lock stays when the device or its track is moved or gets a new name. It ends when one of them is deleted, and when
Live restarts. A device in a rack or on a return track is shown when you select it on the Push 3.

## On both pages

| Control | What it does |
|---|---|
| **Play** | Starts and stops Live |
| **Record** | Records in the Session. With **Shift**: in the arrangement |
| **Undo** | With **Shift**: redo |
| **Metronome**, **Tap Tempo** | As on the Push 3 |
| Tempo knob | 1 BPM a step. With **Shift**: 0.1 |
| Knob at the top right | Volume of the master |

Hold **Shift** to turn the 8 knobs and the master volume in small steps. Put a finger on a knob to see its value large.

## Power

The USB-A port of the Push 3 cannot feed all lights of a Push 2. If they take too much, the Push 2 switches off for a
moment.

- **With the power supply of the Push 2**: full light.
- **Without it**: the lights are dim, and the screen says `DIM: USB POWER ONLY` for 5 seconds.
- If it still switches off twice in 30 seconds, all lights stay off for a minute. The screen says
  `LIGHTS OFF: PLUG IN ITS POWER SUPPLY`. The buttons and knobs still work.

You can plug in the power supply at any time. The lights get bright a few seconds later.

## What it does not do

- It has no step sequencer and no browser.
- It does not open racks: you cannot go to a device in a rack with the buttons of the Push 2.
- It makes no new clips. An empty pad does nothing.

## Build it

You need Docker for the program and Rust for the tests.

```bash
make            # the program for the Push
make test
make package    # push2.tar.gz
cargo test pages -- --ignored    # draws all pages to target/pages/
```

To add a page or a pad mode, see [BUILDING.md](BUILDING.md).
