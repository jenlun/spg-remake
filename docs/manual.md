# SPG Remake manual

SPG Remake is a keyboard-driven MIDI sequencer for macOS, modelled on Voyetra's Sequencer Plus Gold 4.x for DOS. This manual covers what SPG Remake does. It leaves out the original's DOS, disk, sound-card and SMPTE-hardware material.

If you know the original, most of this will be familiar: the screens, menu words and keys are the same. The [differences from the original](#differences-from-the-original) are listed at the end.

**Contents**
1. [Getting started](#getting-started)
2. [How the screens work](#how-the-screens-work)
3. [Main screen](#main-screen)
4. [Recording and playing](#recording-and-playing)
5. [Group / Arrange](#group--arrange)
6. [View screen](#view-screen)
7. [Edit screens](#edit-screens)
8. [Transforms](#transforms)
9. [Files](#files)
10. [Windows](#windows)
11. [Universal Librarian](#universal-librarian)
12. [MIDI Data Analyzer](#midi-data-analyzer)
13. [Key reference](#key-reference)
14. [Differences from the original](#differences-from-the-original)

---

## Getting started

### Install and first start
1. Download the `.dmg` from [Releases](https://github.com/jenlun/spg-remake/releases), open it and drag **SPG Remake** to Applications.
2. Start it. On first start it creates these folders in `~/Documents/SPG Remake/`:

| Folder | For |
|---|---|
| Songs | Songs (`.SPG`) |
| MIDI Files | Standard MIDI Files (`.MID`) |
| Librarian | Librarian setups and bank files; `Instruments` holds your own instrument definitions |
| Analyzer | MIDI Data Analyzer recordings (`.MDI`) |
| Notes | Notepad pages (`.TXT`) |
| Original Files | Optional files from your own copy of the original (below) |
| Reports | PDFs from the Librarian's Report and All-print |

You can change each folder in the Configuration window (**F4**).

### Files from the original (optional)
If you own Sequencer Plus Gold 4.x, copy these two files from its folder into `Original Files`:
- **BASHELP.SEQ:** the help texts shown with `/` and `?` in any menu.
- **INSTMENT.LIB:** the Librarian's 144 instrument definitions.

SPG Remake works without them. Menu help is then empty, and the Librarian lists only its built-in instruments.

### Connect your MIDI gear
Press **F3**, then **H** to open Hardware Configuration. It lists every CoreMIDI destination and source the Mac can see.
- **Output ports 1–16:** select a port with ↑ ↓ and choose its destination with `+ -`. A port can also be the virtual **SPG Out** port, which other apps can receive from while SPG Remake runs.
- **Inputs:** each input can be all sources, one source, SPG Remake's virtual input, or none.
- **Refresh** re-reads the device list after you plug something in. **Save** stores the table. **Esc** applies it and closes the window.

For soft synths, a bus of the Mac's **IAC Driver** (Audio MIDI Setup → Window → Show MIDI Studio → IAC Driver) works as a permanent virtual port. Anything sent to an IAC bus also comes back as input on that bus, so turn MIDI Thru off (or don't route it to that port) if notes start doubling.

### The window
- The screen is 80 columns wide. Make the window taller to see more tracks and more pitches in Edit (like the original's 43- and 50-line modes).
- **Ctrl-Cmd-F** toggles full screen. **Cmd-Q** and the close button ask before quitting, the same as **F10**.
- You can also use the mouse (see [Mouse](#mouse)).

### Mac keys
| PC key | On a Mac |
|---|---|
| Alt | Option |
| Ins | Help key, or Ctrl-N |
| Home / End / PgUp / PgDn | Fn + ← → ↑ ↓ |
| Ctrl + arrows | Ctrl + arrows. Turn off Mission Control's Ctrl-← / Ctrl-→ shortcuts in System Settings → Keyboard → Keyboard Shortcuts |

### Running in a terminal
The same program also runs in a terminal of 80×25 or larger:
```
"/Applications/SPG Remake.app/Contents/MacOS/spg-remake" --tty [SONG]
```
[iterm2-setup.md](iterm2-setup.md) has the key settings a terminal needs. Command-line options:

| Option | Meaning |
|---|---|
| `SONG` | A `.SPG`, `.MID` or `.SNG` file to load at start |
| `/tk:n` | Number of tracks (default 64) |
| `/keep` | Keep a track's Main settings when it is deleted |
| `/grp` | New tracks start in group A |
| `/nm` | No mouse |
| `--window` / `--tty` | Force the window or the terminal |
| `--list-ports` | Print the CoreMIDI ports and exit |
| `--test-out N` | Play a C major scale on port N and exit |

---

## How the screens work

Every screen has the same three parts:
- the **status area** at the top: song name, transport state, current track, tempo, clock source and position (`bar:beat`);
- the **work area** in the middle;
- the **menu area** at the bottom, with two lines. The first line holds the **commands** (Capitalised words). The second holds the **screens and windows** you can go to (ALL CAPS words).

### Commands and prompts
- Press a word's **first letter** to run it. Case doesn't matter. A few screens use another letter, shown highlighted (for example `H` for H_MULTI and `X` for XSETUP on Main).
- **Esc** goes back: it cancels a prompt, closes a window, or returns to the previous screen. Pressing Esc repeatedly always gets you to Main.
- Prompts appear in the menu area. There are two kinds:
  - **choices:** press the first letter of an option, or highlight it and press Enter;
  - **numbers:** type the value and press Enter, or step it with `+ -` (by 1) and `] [` (by 10).
- Confirmations take **Enter** or **Y** to go ahead, and **N** to cancel.
- A prompt remembers its last answer and offers it next time.
- **/** shows help for the menu, and **?** help for the highlighted command (needs BASHELP.SEQ).

### Value keys
| Key | Effect |
|---|---|
| `+` `-` | Up / down by one; in windows, step through a list |
| `]` `[` | Up / down by 10; in Edit, by an octave or 4 time units |
| `>` `<` | In Edit, start or length by one click |
| `.` | "No setting" (Prg, Vol, Pan, Gp) |
| `*` | All groups (in group prompts) |
| Digits + Enter | Type a value |

### Time and pitch formats
| Format | Used for |
|---|---|
| `bar:beat` | Position in the status area |
| `quarters:clicks` | Durations and amounts, e.g. `1:0` = one quarter note |
| `units:±clicks` | Note start and length in the edit screens, e.g. `6:+8` |
| `NOTE OCTAVE` | Pitch. Middle C (MIDI 60) is C 5 |

A click is 1/192 of a quarter note (or 1/96 if you set PPQ to 96 in the Sync window).

### Undo
**Ctrl-U** undoes the last change to the song (up to 50 steps). It works when playback is stopped. This is an addition: the original had no undo.

---

## Main screen

Main is the start screen. Each row is a track; each column is a setting that applies when the track plays.

| Column | What it holds |
|---|---|
| Trk | Track number. `T` marks the tempo track |
| Name | Up to 20 characters. New recordings are called "New Track" |
| Pt | Output port, 1–16 (Ctrl-O). Can't change while playing |
| Ch | MIDI channel, 1–16 (Ctrl-C). Can't change while playing |
| Gp | Group, A–Z or `.` |
| Prg | Program change sent when play starts, 0–127 or `.` (Ctrl-P) |
| Trans | Transpose at playback, e.g. `1:0↑` = up an octave. `+ -` move a semitone, `] [` an octave |
| Quant | Quantize at playback: 4, 8, 16, 32, 64, or triplets 4t…64t |
| Loop | `ON`: the track repeats until the song ends |
| Mute | `MUTE`, `SOLO` or `----` |
| Offset | Shift at playback, `quarters:clicks` and `→` (later) or `←` (earlier) |
| Vol | MIDI volume 0–127, or velocity scaling ±127. **Enter** switches between the two |
| Pan | Pan, 0 = centre, ±64 = hard left / right |

Trans, Quant, Offset and Vol (velocity scaling) change only what is played; the recorded data stays as it is. Tracks that share a port and channel share their program, volume and pan.

Move with the arrow keys. **Tab** / **Shift-Tab** jump to the next or previous track that has data. Ctrl-G goes to a track by number.

### Main menu
| Key | Command | What it does |
|---|---|---|
| B | Beat-learn | Not available (it needed a tape click detector) |
| C | Chase | Wait for external MIDI clock, same as F9 |
| D | Delete | Delete the current track's data. **D** then **A** deletes all tracks |
| L | Loop | Loop on or off; works while playing |
| M | Mute | Mute on or off |
| N | Name | Name the track |
| Q | Quit | **Q** again to quit |
| R | Record | Arm recording; Space starts it from bar 1, replacing the track |
| S | Solo | Solo on or off. **S** twice on another track moves the solo there |
| T | Tempo | Song tempo, 16–255 BPM; works while playing |
| E F G H O P V X | | EDIT, FILES, GROUP, H_MULTI, OPTIONS, PUNCH-IN, VIEW, XSETUP (the Librarian) |

### Track keys (any screen with tracks)
| Key | Function |
|---|---|
| Ctrl-B | Backup: copy the track to an empty track |
| Ctrl-C | Set the channel |
| Ctrl-G | Go to a track |
| Ctrl-J | Jump: move the track to an empty track |
| Ctrl-O | Set the port |
| Ctrl-P | Set the program |
| Ctrl-R | Record (in View: from the cursor bar) |
| Shift-F8 | Solo the current track |

---

## Recording and playing

- **Space** starts and stops playback. From Main it plays from the start (or from the Play Range); from View it plays from the cursor bar, and the cursor follows.
- **Ways to record:**

| Where | How | What happens |
|---|---|---|
| Main | **R**, then Space | Records from bar 1 and replaces the track |
| View | **Ctrl-R**, then Space | Records from the cursor bar (after the lead-in) and **erases everything after it** |
| Punch-In window | **P** | Records between two bars and keeps the old take, so you can compare and choose |
| H_Multi | **H** | Records up to 16 tracks at once, split by channel |
| Step Record | **K** in Edit | Enters notes one step at a time from a MIDI keyboard |
| QWERTY Synth | **Shift-F1** | Plays and records from the computer keyboard |

- There is no overdub. To add to a track, record to a new track and use the **Merge** transform.
- REC flashes while armed and turns solid when recording starts.
- The metronome (**F2** toggles it) and the lead-in (Options) help you start in time.

### H_Multi: multi-channel recording
H from Main or View. Select the tracks with the cursor; **F** switches between:
- **Fixed:** each track in the block has its own channel. Incoming notes go to the track with the matching channel.
- **Float:** tracks get channels first-come, first-served, up to 16 tracks.

From View, recording starts at the cursor bar.

### Punch-In (P)
Set the punch-in and punch-out bars (**I**, **O**, or **C** for the current bar), then **R** to record. The new take replaces the bars between the punch points. **S** swaps between the OLD and NEW takes; **K** keeps the one you hear. You can't punch into bars that were never recorded.

---

## Group / Arrange

**G** from Main. Groups (letters A–Z) let you mute, solo and move sets of tracks together. All group commands work while playing.

| Key | Command | What it does |
|---|---|---|
| A | Assign | Move up and down and type a letter to set each track's group |
| B | Backup | Copy a track to an empty track |
| C | Close | Remove a blank track; the tracks below move up |
| E | EndSolo | Restore the mutes from before a group solo |
| G | GSort | Sort the tracks by group, optionally with blank tracks between groups |
| H | Hide | Move the track to the last empty slot, mute it and clear its group |
| J | Jump | Move a track to an empty slot |
| M | Mute | Mute a group (`*` = all) |
| O | Open | Insert a blank track; the tracks below move down |
| R | Rename | Change a group's letter |
| S | Solo | Mute every track that is not in the group |
| U | Un-mute | Un-mute a group |

---

## View screen

**V** from Main. View shows each track as a row of bars, one character per bar:

| Glyph | Meaning |
|---|---|
| `■` | The bar has data |
| `-` | Recorded but empty |
| `·` | Not recorded |
| `→` | The track continues past the right edge |
| `M` | Muted track |
| `L` | Looped track |

Every 8th bar is highlighted and numbered in the ruler. The ruler can also show markers (Markers window, **V**).

### Moving
| Key | Function |
|---|---|
| Arrows | Move a bar or a track |
| Ctrl-← / Ctrl-→ | Move 8 bars |
| Home / End | Scroll a screen left / right |
| Ctrl-Home / Ctrl-End | Start / end of the track |
| PgUp / PgDn | Scroll a screen up / down |
| Ctrl-PgUp / Ctrl-PgDn | First / last track |
| Tab / Shift-Tab | Next / previous track with data |
| Shift-0…9 | Jump to a marker |

### Editing bars
| Key | Function |
|---|---|
| Ins | Insert an empty bar. Past the end of a track, it fills with empty bars up to the cursor |
| Del | Delete the bar at the cursor |
| Backspace | Delete the bar to the left |
| E | Edit the bar at the cursor |

### View menu
| Key | Command | What it does |
|---|---|---|
| A | Add | Add empty bars, with a time signature |
| C | Copy | Copy bars into a buffer |
| D | Delete | Cut bars into a buffer; later bars move left |
| G | Goto-bar | Go to a bar (entering the current one centres it) |
| I | Insert | Paste a buffer at the cursor, a number of times; later bars move right |
| R | Replace | Overwrite bars with a buffer |
| W | Width | Hide the left columns to show more bars |
| Z | Zap | Copy bars into a buffer and leave empty bars behind |
| L M N S | | Loop, Mute, Name, Solo, as on Main |
| B E F H O P T X | | BLOCK, EDIT, FILES, H_MULTI, OPTIONS, PUNCH-IN, TEMPO, XFORMS |

**Buffers.** There are 10 numbered buffers (0–9) and a Temp buffer. Buffers are saved with the song. To use Copy, Delete or Zap:
1. Press the letter.
2. Move the cursor to the end of the range and press Enter.
3. Type the buffer number (or `T`) and press Enter.

### Block Moves (B)
Block Moves work on a rectangle of tracks × bars, without using the buffers: **Copy**, **Delete**, **Insert** (empty bars), **Replace**, **Zap** and **Goto-bar**.
1. Put the cursor on the top-left corner and press the command letter.
2. Move to the bottom-right corner and press Enter.
3. For Copy and Replace, move to the target's top-left corner and press Enter, then give the repeat count.
4. Confirm with Enter or **Y**.

While selecting, **R** resets the range to the cursor and **K** keeps the previous range.

### Tempo track (T)
The tempo track window shows tempo changes bar by bar on the track chosen as the tempo track (Options, Tempo-trk). Its menu: **Add** (bars), **Delete** (the change at the cursor), **Goto-bar**, **Insert** (a tempo change at the cursor bar), **Loop**, **On-Off** and **Remove** (all changes). Ins, Del and Backspace work as in View.

Any track can hold tempo events; the one chosen in Options is the one that plays, and its notes are silent. Tempo changes inside a bar are entered in MIDI Edit (class Tempo).

---

## Edit screens

**E** from Main or View opens Edit on the cursor's bar. Edit leads to three more screens: **Note Edit** (N), **Step Record** (K) and **MIDI Edit** (M).

### Moving in all edit screens
| Key | Function |
|---|---|
| ↑ ↓ | Up / down a semitone |
| ← → | One time unit |
| Ctrl-← / Ctrl-→ | Four time units |
| Home / End | Next / previous bar |
| Ctrl-Home / Ctrl-End | Start / end of the track |
| PgUp / PgDn | Scroll an octave |
| Ctrl-PgUp / Ctrl-PgDn | Find the next note above / below the visible pitches |
| Tab / Shift-Tab | Highlight the next / previous note |
| Esc | Back; while an edited note still flashes, Esc cancels that edit |

### Edit (piano roll)
One row per semitone, one bar wide; each dot is a 64th note, and each beat is marked. Notes are bars of `█`; the highlighted note flashes. The third status line shows the time signature, bar, octave and what you are editing.

| Key | Command | What it does |
|---|---|---|
| P | Pitch | Change the note's pitch: `+ -` a semitone, `] [` an octave |
| S | Start | Move the note: `+ -` a unit, `] [` 4 units, `< >` a click |
| L | Length | Change the length, with the same keys |
| U | Units | Time unit: 4, 8, 16, 32, 64, triplets, or HIGH (single clicks) |
| T | Track | Edit another track at the same bar |
| G | Goto-Bar | Go to a bar |
| A | Add | Add empty bars before or after this one |
| C D I R Z | | Copy, Delete, Insert, Replace, Zap bars with the buffers, as in View |
| K M N O | | KBD_ENTRY (Step Record), MIDI, NOTE, OPTIONS |

An edit is final when you move on, insert a note, or play.

**Inserting notes.** **Ins** inserts a note at the cursor with the values of the **Insert Note Buffer** (length, velocity, off-velocity). **Del** deletes the highlighted note. Keypad `*` copies the highlighted note's values into the buffer. Ctrl keys set a preset length first:

| Key | Length |
|---|---|
| Ctrl-W | Whole |
| Ctrl-D | Dotted half |
| Ctrl-H | Half |
| Ctrl-Q | Quarter |
| Ctrl-E | Eighth |
| Ctrl-S | Sixteenth |
| Ctrl-T | Thirty-second |

You can change the presets with Durations in Note Edit.

### Note Edit (N)
Shows the highlighted note's values: pitch, start, length, velocity and off-velocity. With no note highlighted, it shows and edits the Insert Note Buffer instead.

| Key | Command | What it does |
|---|---|---|
| V | Velocity | 1–127 |
| O | Off-vel | 0–127 |
| S | Start | As `units:±clicks`, e.g. `6:+8` |
| A | Accidentals | Show pitches as a keyboard, sharps, flats or MIDI numbers |
| D | Durations | Change a Ctrl-key preset length |
| F | Freeze | Keep the same pitch range when moving between bars |
| N | Note-trig | Play each note as it is highlighted |
| H | Hit-point | Go to an SMPTE time |
| G L P T U | | Goto-Bar, Length, Pitch, Track, Units, as in Edit |

### Step Record (K)
Enter notes from a MIDI keyboard, one step at a time. **M** selects the mode:
- **Step entry:** play a note or chord; when you release all keys, the cursor moves one step. A rest is the damper pedal or →. Striking a key again while the chord is held removes that note.
- **Edit Existing:** playing a key replaces the highlighted note's pitch and velocity. Tab or the damper pedal moves to the next note.
- **Preserve Rhythm:** like Edit Existing, but it moves on by itself when you release the key. For single-note lines.

Other settings: **U** step size, **A** articulation (note length as 1–100 % of the step), **V** and **O** velocity and off-velocity (from the keyboard, or a fixed value).

### MIDI Edit (M)
Edits everything except notes, shown on the MIDI line under the piano roll:

| Symbol | Class |
|---|---|
| P | Program change |
| C | Controller (with its number, the Type) |
| B | Pitch bend (−8192…8191) |
| A | Channel aftertouch |
| K | Key aftertouch (with a pitch) |
| T | Tempo |

**C** chooses the class, **T** the controller number (named for the common ones: MOD WHEEL, MAIN VOLUME, PAN POSITION, DAMPER SWITCH…), **V** the value and **S** the start. **M** switches the MIDI line between one class and all. **Ins** and **Del** insert and delete events. Two events of the same class and type can't share a start time.

---

## Transforms

Transforms change the recorded data permanently (Ctrl-U undoes them).
1. Press **X** in View. NORMAL TRANSFORMS opens; **PgDn** switches to MIDI/TEMPO TRANSFORMS and **PgUp** back.
2. Highlight a transform and press Enter. The menu area describes it.
3. Select the tracks and bars with the cursor. **R** resets the range, **K** keeps the last one, and **S** / **E** set start and end offsets inside the first and last bar (`quarters:clicks`).
4. Press Enter, answer the prompts, and confirm.

Split, Merge and the ReBars work on one track. Each prompt remembers its last answer.

### Normal transforms
**Time**
| Transform | What it does |
|---|---|
| Quantize | Moves notes toward a grid by a percentage (50 % halves the distance). If two notes of the same pitch land together, one is kept |
| Super-Quant | Opens Super Quantize (below) |
| Quant-Dur | Moves note lengths toward multiples of a unit |
| Set-Dur | Sets every length |
| Adjust-Dur | Adds to or subtracts from every length (minimum one click; a note stops where the next note of the same pitch starts) |
| Retrograde | Reverses the notes in time, or only their start times |
| Offset | Moves notes earlier or later, optionally with other MIDI data |
| CompEx | Compresses or expands timing by a ratio, optionally lengths and MIDI data too |

**Pitch**
| Transform | What it does |
|---|---|
| Transpose | By octaves and semitones, up or down |
| Harmonic-Xsp | Transposes by scale steps in the key from KEYSIG |
| Inversion | Mirrors pitches around a note |
| Harmonic-Inv | Inversion that stays in the key |
| Map | Changes one pitch to another (useful for drums) |

**Velocity**
| Transform | What it does |
|---|---|
| Set / Adjust | Sets velocities, or adds to them (kept within 1–127) |
| Crescendo | Ramps velocity from a start to an end value; either replacing velocities or adding to them |
| Set-NoteOff / Adjust-NoteOff | The same for off-velocity |
| CompEx | Pushes velocities away from (or toward) their average |

**Split** (moves matching notes to another track)
| Transform | Moves |
|---|---|
| Pitch | Notes between a low and a high pitch |
| Quantize | Notes within a tolerance of a grid |
| Velocity | Notes between a low and a high velocity |
| Duration | Notes at least a given length |
| Modulus | Every Nth note, starting from a given one |

Swing recipe: quantize to 16ths; split-quantize at 8ths with 1–2 % tolerance; offset the original track by 12 clicks.

**Random / Misc**
| Transform | What it does |
|---|---|
| Random Pitch / Start Time / Velocity / Duration | Randomises by 1–100 %. Random Pitch stays in the KEYSIG key |
| Merge | Copies another track into this one |
| Track ReBar | Copies another track's time signatures, without changing timing |
| Range ReBar | Gives bars a new time signature without changing timing (4/4 → 3/4 + 1/4) |

### MIDI / Tempo transforms
These first ask for the event class (and controller number).

| Group | Transforms |
|---|---|
| Time | Retrograde, Offset, CompEx |
| Value | Scale (ratio), Shift (add), Invert, Map (one class or controller to another), Map-Programs |
| Ins/Del | **Fill** (a ramp from a start to an end value, with events per beat and a curve from −100 to 100), **Crescendo** (a volume ramp), **Thin** (keep at most N events per beat), **Elim-Dupes** (drop repeats of the same value) |
| Tempo | **Accelerando** (a tempo ramp), Scale, Shift, Thin, Elim-Dupes, **Tap-Tempo** |

**Tap-Tempo** fits the bar lines to a freely played performance. Play the part without the metronome, and record a reference track with one note on every beat. Run Tap-Tempo on the part and give the reference track: the part is re-timed onto the beats, and tempo events are written so it still plays back as you played it.

### KEYSIG (K)
Sets the key used by Harmonic-Xsp, Harmonic-Inv and Random Pitch: a root (C…B) and a mode (Major, Dorian, Phrygian, Lydian, Mixolydian, Minor, Lochrian). **A** switches between sharps and flats. The key is saved with the song.

### SUPER_QUANTIZE (S)
| Setting | Meaning |
|---|---|
| Interval | Grid: 4th … 64th, or triplets |
| Swing | 50 % = straight; higher pushes every second grid point later |
| Grid offset | Moves the grid by ± clicks |
| Q-Strength | How far notes move toward the grid, 0–100 % |
| PresDur | YES moves whole notes; NO moves only the start |
| Sensitivity / Mode | Only notes within (NORMAL) or outside (OUTSIDE) a window around each grid point move |
| Tuples | N notes in the space of M (5 in 1 = quintuplets) |
| Reset | Back to the defaults |

---

## Files

**F** from Main or View. The left column lists folders, then files; the list continues in further columns. **Enter** opens a folder (`..` goes up). The folder you open becomes that mode's folder in the Configuration window.

| Key | Command | What it does |
|---|---|---|
| L | Load | Load the highlighted file |
| S | Save | Save under a name; saving over a file asks first |
| M | Mode | SPG songs, MIDI files, or SNG (original songs, load only) |
| E | Extension | Filter by extension; `*` shows everything |
| P | Path | Type a folder (`~` = your home folder) |
| Q | Quick-find | Find a file by typing its name |
| R | Rename | Rename the highlighted file |
| D | Delete | Delete the file (or an empty folder) after a confirm |
| C | Create-dir | Make a folder |
| B | Buffers-clear | Clear one buffer, or all |
| F | Free | Free disk space |
| N | New | Re-read the folder |
| J | Jukebox | Play the songs in order from the highlighted one |
| A | All-print | (From the Bank Arranger) print every bank of the instrument |

**Song formats**
- **SPG** is SPG Remake's own format. It keeps everything: tracks, settings, buffers, markers, notepad, Librarian setup.
- **MID** (Standard MIDI File, type 0, 1 or 2). Loading **merges** into the current song, so delete all tracks first (Main **D**, **A**) for a clean start. You're asked whether to take the file's tempo and time signatures; multi-channel tracks are split by channel. Saving asks four questions: type 0 or 1; which tracks (All, Group, Single or Tempo); whether to apply the playback settings (transpose, quantize, programs, mutes); and how much extra data to write.
- **SNG** (the original's songs) can be loaded, not saved.

**Jukebox.** Space skips to the next song; Esc stops. A song whose name ends in `_` pauses afterwards until you press Space.

---

## Windows

Windows open over any screen. Esc closes them.

### Options (F3, or O)
| Key | Setting | Values |
|---|---|---|
| M | Metronome | On / off |
| L | Lead-in | 0–4 bars before recording starts |
| S | Source | Where the time signature comes from: current track, fixed track, default, or SMART (current track, else the longest) |
| D | Default | Default time signature |
| F | Fixed | Track used by the fixed-track source |
| T | Tempo-trk | Which track is the tempo track, or NONE |
| B | Bender | Record pitch bend and pressure: Recorded, No Press, or Ignored |
| X | Xped | On stop, send damper up and centre the pitch bend |
| P | Prgrms | Send program changes: On, Off, or Dynamic (only those inside tracks) |
| C | Clock | Clock source (see Sync) |
| A | Auto | Automatic channel assignment |
| I | In-chan | Record from all channels, or one |
| V | Velocity | Add a fixed amount to recorded velocities |
| K | Kill-controllers | Reset modulation, volume, pedals, bend and pressure on all channels |
| O | Omni-off | Send Omni Off |
| H | HARDWARE | Hardware Configuration ([Connect your MIDI gear](#connect-your-midi-gear)) |

Each bar keeps its own time signature once recorded.

### Configuration (F4)
- **Folders:** Files (songs), MIDI files, Help (BASHELP.SEQ and INSTMENT.LIB), Librarian, Note page, MIDI Analyzer.
- **File display** (which columns), **Sort criteria** (name, extension, size, date, none) and **Sort order**.
- **Edit size** (normal or expanded) and **Xpose display** (numbers or intervals).
- **Printer:** PDF (opens in Preview) or PRINTER (sends the PDF to the Mac's default printer).
- **Reset-Interface** sends All Notes Off on every port and channel.
- **S** saves the configuration, **U** loads the saved one. Settings you don't save are lost when you quit.

### Sync (F6)
| Setting | Values |
|---|---|
| Clock Source | INTERNAL, NO SPP (follow MIDI clock; Continue counts as Start) or SONG PTR (follow MIDI clock and Song Position Pointer) |
| PPQ Rate | 192 or 96 (changing it converts the song) |
| Real Time out | Send MIDI clock: ON, OFF, or NO SPP |
| Sync Out / Sync In port | Which ports clock goes to and comes from |

With Real Time out on, starting from bar 1 sends Start; starting elsewhere sends a Song Position Pointer and Continue. Alt-I and Alt-S pick INTERNAL and SONG PTR from any screen. **F9** (Chase) waits for external clock until you press a key.

### Play Range (F5)
Plays (and loops) a range of whole bars: **S** start bar, **E** end bar, **C** the current bar, **L** loop, **O** on / off. The status area shows RANGE ON and LOOP ACTIVE.

### Markers (Shift-F4)
Ten markers with a name and a position (`bar:beat:click`). **Shift-0…9** jumps to a marker in View and the edit screens. **C** sets a marker to the current position; **M** sorts them; **D** deletes one (**D A** all); **V** chooses what View's ruler shows.

### Metronome (Shift-F2; F2 turns it on and off)
Output to the Mac's speaker, to MIDI, or both. Accented (first beat) and unaccented clicks each have a frequency (speaker), note and velocity (MIDI) and duration. MIDI clicks go to the chosen port and channel.

### MIDI Thru (Shift-F9)
- **Off.**
- **Current:** everything you play goes to the current track's port, re-channelled to its channel if Rechannel is on.
- **Map:** a matrix from the inputs to the output ports, set with `+ -` at each crossing, with an optional channel per output.

### QWERTY Synth (Shift-F1)
Play from the computer keyboard: `Z S X D C V G B H N J M` is the lower octave, `Q 2 W 3 E R 5 T 6 Y 7 U I` the upper one. Set the octave, note length and velocity. It plays one note at a time; when recording, the notes go into the current track.

### Other windows
| Key | Window |
|---|---|
| F1 | Function key help |
| F7 | Notepad: a page of text saved with the song (or as `.TXT`). Ctrl-B inserts the current bar number, Ctrl-F opens Files, Ctrl-Y deletes a line, Ctrl-Z deletes to the end of the line, Ins switches insert / overwrite |
| F8 | Bar Number: the position in big digits |
| Shift-F6 | Display Setup: colours for each kind of text, with presets (Blue-color, Color, Hybrid, LCD, Monochrome, Reverse) |
| Shift-F7 | Check Bar Sync: the first bar where tracks' time signatures disagree |
| Shift-F10 | DDL calculator: delay times in ms for each note value at a tempo |

---

## Universal Librarian

The Librarian receives, stores, arranges and sends your instruments' sounds as SysEx. **X** (XSETUP) from Main opens it.

### Instruments
The Instrument window lists:
- the 144 instruments of the original's **INSTMENT.LIB**, if it is in `Original Files`;
- SPG Remake's built-in ones: Roland JV-1080 and JD-990, E-mu Proteus 2000, Yamaha TX816, Nord Lead A1, Elektron Digitakt and Digitone, Moog Slim Phatty and Minitaur;
- **GENERIC** (any SysEx dump) and **NAMES ONLY** (a list of names, for instruments with no dump);
- your own definitions from `Librarian/Instruments` ([instruments.md](instruments.md) describes the format).

### Setup screen
A setup is a list of up to 32 instruments. Each line has an **Instrument**, its **Pt** (port) and **Ch** (channel), a **Bank** file, and a **Prog#** with its program name. ← → choose a field; `+ -` change it or open its list.

| Key | Command | What it does |
|---|---|---|
| I | Instrument | Choose the line's instrument |
| B | Bank | Choose a bank file for the instrument (from the Librarian folder) |
| P | Program | Choose a program from the bank; its number goes in Prog# |
| D | Delete | Delete the line (**D A**: all) |
| L | Link-prog | Tie Prog# to the matching track's Prg on Main |
| S | Single | Send this line: its bank, then its program change |
| T | Transmit | Send every line. A PAUSE line waits for a key |
| R | Report | Print the line's bank as a list of programs |
| F | FILES | Load and save setups (`.STP`). Setups are also saved with the song |
| A | ARRANGER | Open the Bank Arranger for this line |
| M | MIDI-ANALYZER | Open the MIDI Data Analyzer |

Choosing a program only sets Prog#; nothing is sent until Single or Transmit. **Single and Transmit write the bank into the instrument's memory**, replacing what is there.

**Shift-F5** opens the program list from any screen except the Notepad, for the setup line that matches the current track's port and channel.

### Bank Arranger
Shows two banks side by side for the line's instrument; ← → switch sides, ↑ ↓ PgUp PgDn move.

| Key | Command | What it does |
|---|---|---|
| R | Receive | Get a bank from the instrument (see below) |
| T | Transmit | Send the bank to the instrument, replacing its memory |
| A | Audition | Send the highlighted program to the instrument's edit buffer, to hear it without storing |
| N | Name | Rename the highlighted program |
| B | Block-select | Switch between the instrument's kinds of data (e.g. patches and performances) |
| C S E | Copy, Swap, Erase | Select a range, then (for Copy and Swap) where it goes, also on the other side |
| D | Delete | Remove the bank from the screen |
| F | FILES | Load and save bank files |
| O | OPTIONS | LIB OPTIONS (also **Shift-F3** here) |
| Space | | Play the trigger note on the instrument |

**Receiving.** Depending on the instrument, SPG Remake either asks for the dump itself, or waits for you to start the dump on the instrument's front panel ("Start the SysEx dump on the instrument"). Enter ends receiving, Esc cancels. For front-panel dumps, receiving fills the bank from the highlighted program onward. Receiving never changes the instrument. For the Moog Minitaur, which has no SysEx, a "program" is a snapshot of its knobs: move the controls while receiving, and Audition or Transmit sends them back as controller messages.

**LIB OPTIONS.**

| Key | Setting |
|---|---|
| T | Trigger note on / off; **P**, **D**, **V**: its pitch, length and velocity |
| I | Input port to receive from |
| A, C | Automatic audition and Program changes: can be set but have no effect yet |

**Bank files** go in the Librarian folder, with the instrument's extension (for example `.J99` for the JD-990). They are plain SysEx files, except GENERIC, NAMES ONLY and front-panel instruments, which use JSON so their names are kept.

**Reports.** Setup **R** prints one bank; Files **A** (from the Bank Arranger) prints all banks of the instrument. They become PDFs in `Reports`, opened in Preview or printed, depending on Config Printer.

---

## MIDI Data Analyzer

Shows the MIDI coming in, records it, and sends it back. **M** from the Librarian Setup screen.

| Key | Command | What it does |
|---|---|---|
| D | Display | Grid (per channel), Formatted trace (one message per line) or Bulk hex |
| C | Clock-en | Show or hide clock and active-sense messages |
| H | History | Freeze the display on the recorded buffer; PgUp / PgDn move through it |
| R | Reset | Clear the display |
| A | ALL-Reset | Clear the display and the buffer |
| T | Transmit | Send the buffer out of the current track's port |
| P | Panic | Note off for every note on every channel |
| F | FILES | Load and save the buffer (`.MDI`) |
| M | MIDI-TIMECODE | Show incoming MIDI time code; **T** there sends a test time code |
| 0–9 | | Send output string 1–10 |
| Shift-0…9 | | Define an output string (up to 22 hex bytes) |

The buffer holds 10,000 bytes (up to 32,000 with `history_size` in the configuration file).

---

## Key reference

### Function keys
| Key | Function | With Shift |
|---|---|---|
| F1 | Function key help | QWERTY Synth |
| F2 | Metronome on / off | Metronome window |
| F3 | Options | LIB OPTIONS (in the Bank Arranger) |
| F4 | Configuration | Markers |
| F5 | Play Range | Program Name |
| F6 | Sync | Display Setup |
| F7 | Notepad | Check Bar Sync |
| F8 | Bar Number | Solo the current track |
| F9 | Chase | MIDI Thru |
| F10 | Quit | DDL calculator |

### Other keys
| Key | Function |
|---|---|
| Space | Play / stop (record when armed) |
| Esc | Back / cancel |
| Ctrl-U | Undo |
| Ctrl-B C G J O P R | Backup, Channel, Go to track, Jump, Port, Program, Record |
| Alt-I / Alt-S | Clock INTERNAL / SONG PTR |
| Shift-0…9 | Go to a marker (View and edit screens) |
| Cmd-Q | Quit (asks first) |
| Ctrl-Cmd-F | Full screen |

### Mouse
- Click to place the cursor, or click a menu word to run that command.
- Double-click to go deeper (Main → View → Edit). In Edit, a double-click inserts or deletes a note.
- The right button works as Esc.
- The scroll wheel moves up and down.
- In Edit, drag a note with the left button to move it, or with the right button to change its length.
- `/nm` on the command line turns the mouse off.

---

## Differences from the original

**Added**
- A Mac app with its own window, and folders in Documents.
- CoreMIDI: up to 16 output ports, mapped to any device or to the virtual SPG Out port, in Hardware Configuration.
- Undo (Ctrl-U).
- Printing as PDF.
- Newer instruments in the Librarian, and your own definition files.

**Changed**
- Songs are saved as `.SPG`; original `.SNG` songs can be loaded but not saved.
- Librarian bank files are plain SysEx (or JSON), not the original's own wrapper; the original's bank files can't be read yet.
- The Configuration is saved in `~/.config/spg/config.toml`.

**Not available**
- SMPTE and MTC sync (they needed sync hardware), Beat-learn (it needed a tape click detector), and the Sync window's tape settings.
- Zsave (the version 2 format) and Vmp-save.
- Sound-card features: FM drum mode (Alt-D), the FM voice editor, Sound Blaster switching (Alt-X).
- The Librarian's Xchange and Open-mem.
