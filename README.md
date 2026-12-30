# Push 2

An add-on for Ableton Push 3 Standalone. Plug a Push 2 into the USB-A port, and it controls the same Live, with a view
of its own. For example, the Push 2 shows your clips and the mixer while you play notes on the Push 3.

![The Device page: eight parameters of EQ Eight](docs/device.png)

This is an unofficial add-on. Ableton does not support it.

## What you need

- Push 3 Standalone with PushForward.
- The PushHack Remote Script, turned on in Live. It comes with PushForward. If it is too old, the Push 2 shows
  `UPDATE PUSHFORWARD, THEN RESTART LIVE`.
- A Push 2 and a USB cable. Its own power supply is better, see "Power".

You open nothing. The add-on starts when you plug in the Push 2, and rests when you pull it out. After you switch on the
Push 3, wait about 30 seconds.

## Clips

The pads always show 8 tracks and 8 scenes.

| You want to | Do this |
|---|---|
| Start a clip | Tap its pad. It blinks until it plays |
| Start a scene | Press the button to the right of its row |
| Stop a track | Hold **Stop Clip**, tap a pad of the track |
| Stop all clips | **Shift + Stop Clip** |
| See other tracks and scenes | Arrows. With **Shift**: 8 at a time |

The Push 2 has its own place in the Set. The Push 3 does not move with it.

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

The lock ends by itself when the device or its track is moved, renamed or deleted, and when Live restarts. It also ends
when you delete or move something in front of it. So a knob does not turn the wrong device.

## On both pages

| Control | What it does |
|---|---|
| **Play** | Starts and stops Live |
| **Record** | Records in the Session. With **Shift**: in the arrangement |
| **Undo** | With **Shift**: redo |
| **Metronome**, **Tap Tempo** | As on the Push 3 |
| Tempo knob | 1 BPM a step. With **Shift**: 0.1 |
| Knob at the top right | Volume of the master |

Hold **Shift** to turn the 8 knobs and the master volume in small steps.

## Power

The USB-A port of the Push 3 cannot feed all lights of a Push 2. If they take too much, the Push 2 switches off for a
moment.

- **With the power supply of the Push 2**: full light.
- **Without it**: the lights are dim, and the screen says `DIM: USB POWER ONLY` for 5 seconds.
- If it still switches off twice in 30 seconds, all lights stay off for a minute. The screen says
  `LIGHTS OFF: PLUG IN ITS POWER SUPPLY`. The buttons and knobs still work.

You can plug in the power supply at any time. The lights get bright a few seconds later.

## What it does not do

- It plays no notes, and it has no step sequencer and no browser.
- It shows no device inside a rack, on a return track or on the master. The screen says `NOT HERE`.
- It makes no new clips. An empty pad does nothing.
- It shows the first 24 tracks and 40 scenes. If the Set has more, the screen says `MORE IN LIVE`.
- The touch strip and the swing knob do nothing.

## Build it

You need Docker for the program and Rust for the tests.

```bash
make            # the program for the Push
make test
make package    # push2.tar.gz
cargo test pages -- --ignored    # draws all pages to target/pages/
```
