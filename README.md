# Push 2

An add-on for Ableton Push 3 Standalone. Plug a Push 2 into the USB-A port, and it controls the same Live, with a view
of its own. For example, you play one track on the Push 2 and another one on the Push 3.

![The Device page: the filter of Operator](docs/device.png)

This is an unofficial add-on. Ableton does not support it.

## What you need

- Push 3 Standalone with PushForward 1.2.0 or newer.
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
| Stop all clips | **Shift + Stop Clip**. Or hold **Stop Clip**, press a scene button |
| Mute or solo a track | Hold **Mute** or **Solo**, tap a pad of the track |
| See other tracks and scenes | Arrows. With **Shift**: 8 at a time |
| See the whole Set | Hold **Session**. A pad is 8 x 8 clips. White: you are here. Green: clips play. Tap a pad to go there |
| Pick a clip, but not start it | Hold **Select**, tap the pad. An empty pad: **Record** starts there |
| Pick what your track has in a scene | Hold **Select**, press the scene button |
| Delete a clip or a scene | Hold **Delete**, tap the pad or press the scene button |
| Copy a clip | Hold **Duplicate**, tap the clip, then tap where the copy goes. The arrows move the pads while you look for the place. A clip that is there is replaced |
| Copy a clip to the next free pad | Hold **Duplicate**, tap the clip, let go |
| Copy a scene | Hold **Duplicate**, press the scene button |
| Quantize a clip | Hold **Quantize**, tap the pad. If the page of Quantize opened, it closes when you let go |

Tap an empty pad: a new clip records there. The Push 2 goes to its track and arms it first. The pad blinks until it starts. Tap it
again: the recording ends, and the clip plays, without overdub. If another track records too, overdub stays on until that one ends.
**Fixed Length** counts here too. The empty pads of an armed track are red, as on the Push 3.

The track stays armed for the next clip. When you tap an empty pad of another track, the arm goes there. A track that records, or that
you armed yourself, stays armed.

The Push 2 has its own place in the Set. The Push 3 does not move with it.

### Your track

One track is **your track** on the Push 2. At the start it is the track that is selected on the Push 3 at that moment. After
that it changes only when you pick another one on the Push 2. Its first device is your device until you pick another one.

Do you want both Pushes on the same track? Turn **Keep apart** off in **Setup**. Then each track that you select on the Push 3 is
your track too, and each track that you pick on the Push 2 is selected on the Push 3. A recording is not ended by that: the other
Push stays on its track, and the screen says `YOUR TRACK RECORDS: IT STAYS` or `THE PUSH 3 RECORDS: IT STAYS`.

- If Live stands still for some seconds, for example while a big plugin loads, all this stays.
- After a restart of Live, or with another Set, it starts again with the track that is selected then.
- If your track is deleted, the track beside it is yours. The screen says `YOUR TRACK IS GONE`. If your device is deleted,
  the next one on the track is yours: `YOUR DEVICE IS GONE`.
- While your track records, you can go to **Session** and the recording goes on. If you pick another track, the pads play
  that one. The screen says `NO MORE NOTES INTO THE CLIP ON` and the name of the track.
- Both Pushes can record at the same time. One case ends the recording of the Push 2: the Push 3 is in **Note**, and you press
  the button of another MIDI track on it. This is a rule of the Push 3, and it ends its own recording in the same way. In
  **Session** on the Push 3 you can change tracks freely.

### Your clip

One clip is the **own clip** of the Push 2: the one you picked, or else the one that plays on your track. After **Stop Clip**
it is still the one that played last: steps go into it, and **Record** starts it again with overdub. For a new clip, press
**New**. The pad of the own clip is white for a moment each second.

| Button | What it does with the own clip |
|---|---|
| **Record** | On an empty pad that you picked: records a new clip. On a MIDI clip: overdub on and off. Without a clip: records in the Session. The track must be armed. For a MIDI track, press **Note** first. For an audio track, press the button below its name twice, or **Shift + Record** |
| **Fixed Length** | On: a new clip gets a fixed length. Hold it to choose from 1 beat to 32 bars with the buttons below the screen, on each page |
| **New** | Stops the track and picks its next empty pad for **Record** |
| **Duplicate** | Copies it to the next free pad |
| **Double Loop** | Makes the loop twice as long, with its notes |
| **Quantize** | Quantizes it. Hold it for half a second: a page with grid, amount and quantize while you record. It also shows the count-in |
| **Convert** | A page with what Live can make of it, see "Convert" |
| **Automate** | Records automation, on and off. With **Shift**: brings back automation that you changed by hand. With **Delete**: deletes all automation of the clip when you let go. If you touch or turn a knob before, only its automation is deleted. If you tap a pad before, only that clip is deleted |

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
- The drum pad that you picked: a track of its own. If you did not pick one, it is the pad that is selected in Live. The screen
  shows its name.
- A Simpler with slices on your track: a Drum Rack.

Live can need some seconds. The screen says the name of the new track.

## Notes

Press **Note**. The pads play [your track](#your-track), if it is a MIDI track.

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
| Second pedal | Record, with all pads. **Setup** can switch it off |

**Layout**, **Octave**, **Accent** and **Repeat** work only in Note. In Session the screen says `ONLY IN NOTE`.

Hold **Accent** or **Repeat** for longer to have it only so long. You can also press the button below the name of a track to
play that one. **Session** shows the clips again.

### Keys and chords

The key note has the colour of the track. The other notes of the scale are grey. Notes you play are green.

Press **Scale** to choose the root and the scale of the Set, and how the keys lie:

- **In Key**: only notes of the scale. Off: all notes.
- **Fixed**: the lowest pad is always near C. Off: it is the root.
- **Rows**: from one row to the next it is a fourth, a third, or 8 pads (**Sequent**).

**Layout** goes through four layouts: keys, keys and [steps](#steps), steps, and chords of the scale. In the chords,
each column is a step of the scale. The rows from below: chord, two inversions, seventh chord. The upper four rows are
single notes.

### Drums

**Layout** goes through three layouts:

- 16 pads at the lower left, the [steps](#steps) of the picked pad in the upper half, and the loop of the clip at the lower
  right. Each pad there is a bar. Tap one: the steps show this part, and stay there. Tap it again: they follow what plays.
  Hold one and tap another: the loop goes from the first to the last. Tap one twice: only this bar.
- 64 pads.
- 16 pads, 16 velocities of the picked pad, and its steps.

| Hold | Tap a drum pad |
|---|---|
| Nothing | Plays it, and picks it |
| **Select** | Picks it without a sound |
| **Mute**, **Solo** | Mutes it, plays only it |
| **Delete** | Deletes its notes in the clip. The sound stays. With **Shift**: deletes the sound, the notes stay |
| **Quantize** | Quantizes its notes in the clip |
| **Duplicate** | Copies it to the pad that you tap next. What was there is replaced |

A pad that is on solo is blue, a muted one is dark yellow.

The picked pad is the one that you tapped last on the Push 2, for each drum rack. Before that, it is the one that is
selected in Live. If you select another pad on the Push 3, the steps on the Push 2 stay.

### Steps

![The screen while a step is held: the notes, and four values](docs/steps.png)

With steps you make a pattern without playing it. **Layout** goes to them. Time goes from left to right, then to the next row
below.

- Drums: the upper half is the picked pad.
- Keys and steps: the upper half is the note or the chord that you hold, or played last.
- Steps: each row is a note of the scale, with 8 steps. **Octave** moves the rows.

| What | How |
|---|---|
| Set a note | Press an empty step. Press harder for a louder note. **Accent**: as loud as can be |
| Remove it | Press the step shortly. Or hold **Delete** and press it |
| Change it | Hold the step, turn one of the first four knobs: velocity, length (in steps), nudge, chance. Hold more steps to change them all |
| Make it longer | Hold the step for a moment, then press a later empty one in the same row. The note ends after that one |
| Mute it | Hold **Mute**, press the step. Again: it is back |
| See its values | Hold **Select**, press the step. Nothing is removed |
| Step length | The buttons on the right: 1/4 at the bottom, 1/32t at the top. While **Repeat** is on, they belong to Repeat. Triplets have six steps in a row |
| Another part of the clip | **Shift** + arrow left or right. The steps stay there. The page buttons do the same, if the page on the screen does not need them (Mix and Devices do) |
| Follow what plays | **Shift** + arrow up. **Shift** + arrow down: stay |

The step that plays is green. A muted step is dark yellow. A dark step is the rest of a long note. The grey steps are the
beats. Behind the end of the clip all is dark. **Double Loop** makes the clip longer.

Is there no clip on the track? The first step makes one, in the slot that you picked or in the first empty one. It is one bar
long, or as long as **Fixed Length** says. If Live plays and the track is silent, the new clip starts. If not, start it
in Session.

A note that you played by hand is shown at the nearest step. It stays exactly where it is until you nudge it. If a step has
two notes, you change both. The Clip page shows the part on the pads as a white line below the notes. If you add or remove steps, each one
is one **Undo**. A turn of a knob is one, too.

While you play, the input of the track in Live is `Push 2 Pads`. After that, the track gets its old input back.

You can play the same track on both Pushes: select it on the Push 3. Its input is `All Ins` as long as it is selected there, so
other keyboards reach it too. This needs a PushForward newer than 1.2.0. With 1.2.0, the pads of the Push 3 are dark on that track.

## Mix

![The Mix page: eight tracks with their volume](docs/mix.png)

Press **Mix**. The 8 knobs belong to the 8 tracks above the pads.

| You want to | Do this |
|---|---|
| Choose volume, pan or a send | Buttons above the screen. **Page** shows more sends |
| See the return tracks | The last button above the screen. Again: the other tracks |
| Have volume, pan and all sends of one track | **Mix** again. **Page** shows more sends. **Mix** once more: 8 tracks |

## Devices

![The Device page: the bank Filter of Operator](docs/device.png)

Press **Device**. The 8 knobs turn 8 parameters of a device. **Page** left and right show the next ones. The screen shows
the way to the device: track, rack, chain, device.

Many of Live's own devices have banks with names, the same ones as on a Push from Ableton. The screen shows the name and the
number, for example `FILTER 3/9`. A knob with nothing above it does nothing here. All other parameters are
behind them, on `MORE 1`, `MORE 2` and so on. Plugins, racks and other devices have pages of 8 with all their parameters, for example `BANK 1/25`. A rack shows as many
macros as Live does. Each device stays at the bank where you left it.

The knobs stay on your device, whatever you select on the Push 3. Only after **Shift + Device** they go to the device that is
selected on the Push 3, on the track of the Push 2. The screen then says **FOLLOWS PUSH 3**.

| You want to | Do this |
|---|---|
| Pick a device of this track | The button above its name |
| Pick the first device of another track | The button below the name of the track |
| Let the knobs follow the Push 3 | **Shift + Device**: the device that is selected in Live on your track. Your track and the pads stay. Pick a device to end it |
| Go into a rack | Press the button of the picked rack again. You see its chains, the knobs are its macros |
| Go into a chain | Press its button, then press it again |
| Go out again | The first button, `< BACK` |
| Go into a drum rack | The same. You get the devices of the drum pad that is picked |
| Mute or solo a chain | Hold **Mute** or **Solo**, press the button of the chain. A device has no mute: switch it off |
| Switch a device off and on | **Shift** + the button above its name |
| Move a device | Pick it, hold **Duplicate**, press the left or right arrow. If you took a clip in Session with **Duplicate**, the arrows move the pads |
| Delete a device | Hold **Delete**, press the button above its name. **Undo** brings it back |
| See more than 8 devices or chains | **Shift + Page** left and right |

Your device stays the picked one when it or its track is moved or gets a new name.

A yellow square beside a knob: its automation plays. An empty square: you changed the value by hand, and the automation is
off. **Shift + Automate** brings it back. The screen shows what the squares mean.

## Tracks and values

These work on the Mix page and on the Device page. The buttons below the screen do the same on the Clip page.

| You want to | Do this |
|---|---|
| Pick a track | The button below its name |
| Arm or disarm a track | Press the button below its name twice, quickly. As on the Push 3 |
| Mute, solo or stop a track | Hold **Mute**, **Solo** or **Stop Clip**, press the button below its name. **M** at a name: muted. **S**: solo |
| Mute, solo or stop the picked track | Press **Mute**, **Solo** or **Stop Clip** short and alone |
| Fold or unfold a group in Live | **Shift** + the button below its name. The Push 2 always shows all tracks |
| Pick the master | **Master**. Again: back to the track from before |
| Pick a return track | Hold **Master**, press the button below its name |
| Bring back the start value | Hold **Delete**, touch the knob. If its automation plays in the clip of the picked track, only the automation is deleted. This is also so for volume, pan and sends of the picked track. Touch again for the value |
| Delete only the automation | Hold **Delete**, then **Automate** too, and touch the knob. Only for the picked track. The value stays |

The Push 2 does not delete tracks or chains. Do that on the Push 3.

## Browser

![The Browse page: folders from left to right, and what Load does](docs/browse.png)

| Press | What you pick is loaded |
|---|---|
| **Browse** | In place of the picked device, if both are of the same kind: instrument, audio effect or MIDI effect. If not, it goes beside the device or on the track. An effect never takes the place of an instrument. A new instrument takes the place of the old one of the track. If you picked a drum pad on the Push 2: onto that pad. **Shift + Browse**: not onto the pad |
| **Add Device** | After the picked device. **Shift + Add Device**: before it. No device: on the track |
| **Add Track** | On a new track. First press the button below **MIDI**, **AUDIO** or **RETURN**. The track stays, also when you load nothing |

The folders are beside each other. On the right of the picked folder you see what is in it. Each list has two knobs:

| Control | What it does |
|---|---|
| Left knob of a list | One line at a time |
| Right knob of a list | Ten lines at a time |
| Arrows up and down | One line. With **Shift**: ten |
| Arrow right, arrow left | Into the folder, and out of it |
| Buttons above a list | Go to this list |
| Buttons below the screen | **PREVIEW**, **CLOSE**, **LOAD**, **LOAD + STAY** |

- A drum kit never goes onto a pad. It takes the place of the instrument of the track.
- Only a kit or a drum rack takes the place of a drum rack. For one sound, the screen says `HIT A PAD FIRST`: hit the pad that
  shall get it. **LOAD** does nothing before.
- Live does not say what a plugin or some presets are. If it can be an instrument, you see `MAY REPLACE` and the name of the
  instrument that can go away. After the load, the screen says if it did. **Undo** brings it back.
- On an audio track, a sample becomes a clip in the next empty slot. It is your clip then.
- A sample never takes the place of a whole rack. An instrument or another rack can.
- Live Sets are not loaded here. Open them on the Push 3.
- To the left of **LOAD** you see what it does, for example `REPLACE Operator` or `AFTER EQ Eight`. If the track does not take
  what you picked, you see why.
- **LOAD** closes the page. **LOAD + STAY** goes to the next line, so that you can try sounds. The next one replaces the one you
  loaded before.
- **PREVIEW** plays the picked sound when you stop turning. It is off until you turn it on.
- The button that opened the page closes it too. Each of the three buttons keeps its own place in the folders until the
  add-on ends.
- **Undo** takes a load back.

## On all pages

| Control | What it does |
|---|---|
| **Play** | Starts and stops Live. With **Shift**: plays from the start |
| **Record** | See "Clips". With **Shift**: arms or disarms your track, so that you can record audio too. While you hold **Shift**, the button is red if the track is armed. Hold **Master**, press **Record**: records in the arrangement |
| **Undo** | With **Shift**: redo |
| **Metronome**, **Tap Tempo** | As on the Push 3 |
| Tempo knob | 1 BPM a step. With **Shift**: 0.1 |
| Knob at the top right | Volume of the master |

**Scale**, **Setup** and **Convert** close their page when you press them again. The page from before comes back.

Hold **Shift** to turn the 8 knobs and the master volume in small steps. Put a finger on a knob to see its value large.

## Setup

Press **Setup**. The buttons above and below a list go through it, its knob too. All of it stays after a restart.

| List | What it does |
|---|---|
| Lights, Screen | How bright. **Full** is the most that the power allows |
| Curve | **Soft**: loud notes with little force. **Hard**: you need more force |
| Sensitivity | How easily a pad reacts at all |
| Pressure | One value for each pad, one for all pads, or none |
| Strip | Pitch bend or modulation |
| Pedal 2 | What the pedal in the second socket does |
| Keep apart | On: each Push has its own track, and the one of the Push 3 does not hear the pads of the Push 2. Off: when you go to another track on one Push, the other one goes there too |

The line below shows the versions of the add-on and of the script, and where the power comes from.

If other tracks in Live hear the pads too, the screen says `ALSO PLAYS` and their names.

## User mode

Press **User**. Now all controls go to the User Port of the Push 2, and you can use them for your own MIDI mapping in
Live. In the MIDI settings of Live, switch on **Remote** for `Ableton Push 2 User Port`. The pads play no notes of the
add-on, and it sets no lights. **User** again: back.

## Power

The USB-A port of the Push 3 cannot feed all lights of a Push 2. If they take too much, the Push 2 switches off for a
moment and comes back. **The cure is the power supply of the Push 2**: then you have full light, and none of this happens.

Without it, the lights are dim, and the screen says `DIM: USB POWER ONLY` for 5 seconds. If the Push 2 still switches off,
the add-on goes down one step each time:

| Step | When | What you see |
|---|---|---|
| Low | It switched off twice in 10 minutes | Lights and screen are as low as possible. The screen says `LOW: USB POWER ONLY` for 5 seconds |
| Lights off | Once more | No lights. The screen says `LIGHTS OFF: PLUG IN ITS POWER SUPPLY` |
| No picture | Once more | No lights and a black screen. Pads, buttons and knobs still work. **Press Setup to try again**: the picture comes back, with low light |
| Hands off | Once more | The add-on leaves the Push 2 alone: nothing works. After 1 minute it tries again without lights and picture, then after 5 minutes, then every 15 minutes. **To try at once, pull out the USB cable, wait half a minute, and plug it in again**. This works once, and again after 10 minutes without a problem. Then **Setup** brings the picture back |

After 10 minutes without a problem, one more switch-off alone changes nothing. The add-on never goes up again by itself.
It starts again with normal light when:

- you plug in the power supply of the Push 2. It takes a few seconds. If it was in already, that is no new start, see below. In
  "Hands off": pull out the USB cable too, as above
- you change **Lights** or **Screen** in Setup
- the add-on starts again, for example with the Push 3.

If it switches off with its power supply in, the steps are the same, but the screen says
`LIGHTS OFF: CHECK THE USB CABLE AND ITS PLUGS`. Try another USB cable.

The Setup page shows the step, for example `LOW: USB POWER`.

## What it does not do

- The slices of a Simpler have no steps.
- An empty pad does nothing on a track that cannot be armed, and never stops the clip of its track.
- It shows the count-in, but cannot set it: Live does not let an add-on do that. Set it on the Push 3.

## Build it

You need Docker for the program and Rust for the tests.

```bash
make            # the program for the Push
make test
make package    # push2.tar.gz
cargo test pages -- --ignored    # draws all pages to target/pages/
```

To add a page or a pad mode, see [BUILDING.md](BUILDING.md).
