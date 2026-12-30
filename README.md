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

- It has no step sequencer, no drum layout, no Repeat and no browser.
- It does not open racks: you cannot go to a device in a rack with the buttons of the Push 2.
- It makes no new clips. An empty pad does nothing.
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
