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
| See the whole Set | Hold **Session**. A pad is 8 x 8 clips. White: you are here. Green: clips play. Tap a pad to go there |
| Pick a clip, but not start it | Hold **Select**, tap the pad. An empty pad: **Record** starts there |
| Pick what your track has in a scene | Hold **Select**, press the scene button |
| Delete a clip or a scene | Hold **Delete**, tap the pad or press the scene button |
| Copy a clip | Hold **Duplicate**, tap the clip, then tap where the copy goes. A clip that is there is replaced |
| Copy a clip to the next free pad | Hold **Duplicate**, tap the clip, let go |
| Copy a scene | Hold **Duplicate**, press the scene button |
| Quantize a clip | Hold **Quantize**, tap the pad |

The Push 2 has its own place in the Set. The Push 3 does not move with it.

One clip is the **own clip** of the Push 2: the one you picked, or else the one that plays on your track. Its pad is white
for a moment each second.

| Button | What it does with the own clip |
|---|---|
| **Record** | On an empty pad that you picked: records a new clip. On a MIDI clip: overdub on and off. Without a clip: records in the Session. The track must be armed: press **Note** first for a MIDI track |
| **Fixed Length** | On: a new clip gets a fixed length. Hold it to choose from 1 beat to 32 bars with the buttons below the screen |
| **New** | Stops the track and picks its next empty pad for **Record** |
| **Duplicate** | Copies it to the next free pad |
| **Double Loop** | Makes the loop twice as long, with its notes |
| **Quantize** | Quantizes it. Hold it for half a second: a page with grid, amount, quantize while you record, and count-in |
| **Convert** | A page with what Live can make of it, see "Convert" |
| **Automate** | Records automation, on and off. With **Shift**: brings back automation that you changed by hand. With **Delete**: deletes all automation of the clip when you let go |

## The Clip page

![The Clip page: notes, start, end, loop, transpose and velocity](docs/clip.png)

Press **Clip**. The picture shows the notes, the loop and where the clip plays. One step of a knob is a beat. With **Shift**:
a sixteenth.

- **Clip**: start, end, and the start and length of the loop. **Loop** turns the loop on and off.
- MIDI clip: **Transpose** moves all notes. **Velocity** makes all notes in the picture louder or softer. One turn is one Undo.
- Audio clip: gain, pitch, fine pitch and warp mode. **Warp** turns warp on and off.
- **Launch**: how the clip starts, its quantization, legato, and its color.

## Convert

Press **Convert**, then a button below the screen.

- An audio clip: a new track with its harmony, melody or drums as notes, or with the clip in a Simpler or a Drum Rack.
- The selected pad of a drum rack on your track: a track of its own.
- A Simpler with slices on your track: a Drum Rack.

Live can need some seconds. The screen says the name of the new track.

## Notes

Press **Note**. The pads play the track that is picked on the Push 2, a MIDI track. It stays this track when you select
another one on the Push 3.

- A pad to the right is one half tone higher, a pad up is five.
- The key note of the Set's scale has the colour of the track. The other notes of the scale are grey. Notes you play are green.
- **Octave** up and down move the pads.
- Pads send velocity, and pressure for each key. The touch strip is pitch bend. A pedal in the first socket is sustain.

To play another track, press the button below its name. **Session** shows the clips again.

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
| **Play** | Starts and stops Live. With **Shift**: plays from the start |
| **Record** | See "Clips". With **Shift**: records in the arrangement |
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

- It has no step sequencer, no drum layout, no Repeat and no browser.
- It does not open racks: you cannot go to a device in a rack with the buttons of the Push 2.
- An empty pad does nothing until you pick it with **Select**.
- The count-in is only shown if this Live does not let the add-on set it.
- The swing knob and the second pedal do nothing.

## Build it

You need Docker for the program and Rust for the tests.

```bash
make            # the program for the Push
make test
make package    # push2.tar.gz
cargo test pages -- --ignored    # draws all pages to target/pages/
```

To add a page or a pad mode, see [BUILDING.md](BUILDING.md).
