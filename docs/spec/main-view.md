# Main, Group/Arrange, H_Multi, View, Block Moves, Tempo Track

Source: printed pp. 39–70 (PDF 52–84).

## Main Screen (shown at startup)
```
╔═══════════════════════════════════ Main ═════════════════════════════════════╗
║Song BEBOP                                                  [STOP]  Mem 84608 ║
║Tk  11 Sax Solo           BPM 112    CK:INTERNAL            1:0               ║
╟──────────────────────────────────────────────────────────────────────────────╢
║Trk Name                 Pt Ch Gp Prg Trans Quant Loop Mute Offset  Vol  Pan  ║
║  1 Click                 1 10 A  49  ----- ---   ON   ---- ------   .    0   ║
║  2 Hihat                 1  8 A  49  0:1↑  ---   ON   ---- ------  +27   .   ║
║  3 Drums                 1 11 A  49  -----   8   ON   ---- ------   .    .   ║
║  6 Bass                  1  6 C   6  0:1↓  ---   ---  ---- ------  +10   .   ║
║  7 High Brass            1 16 D   6  ----- 16t   ---  MUTE 0:1 →   10    .   ║
║  9 Tenor                 2  5 D  62  ----- ---   ---  ---- 0:1 ←   43    .   ║
║[11]Sax Solo              1  9 E  62  ----- ---   ---  SOLO ------   .    .   ║
║ 13 --------------------  1  1 .   .  ----- ---   ---  ---- ------   .    .   ║
╟───────────────────────────────── Main Menu ──────────────────────────────────╢
║Beat-learn Chase Delete Loop Mute Name Quit Record Solo Tempo EDIT            ║
║FILES GROUP H_MULTI OPTIONS PUNCH-IN VIEW XSETUP                              ║
╚══════════════════════════════════════════════════════════════════════════════╝
```

### Status line 1
- `Song <name>`. With no song loaded it reads `NEW-SONG`.
- `SOLO n`, flashing while a solo is active.
- The `[STOP]` / `[PLAY]` / `[REC]` box. REC flashes while armed and goes solid once recording.
- `Mem n`:
  - while playing: free memory for the song;
  - while recording: free memory for the track.
- `RANGE ON` and `LOOP ACTIVE` appear when Play Range is in use.

### Status line 2
- `Tk n name`
- `BPM n`
- `CK:INTERNAL|SMPTE|NO SPP|SONG PTR|MTC`
- `bar:beat`. During lead-in it counts up from negative numbers or 0:0. Recording begins at 1:1.

### Work area
- 16 rows by default (more on tall screens); scrolls through all 64 tracks.
- Track number shows `T` for the tempo-reference track.
- Empty tracks show a name of 20 dashes, Pt 1, Ch 1, Gp `.`, Prg `.`, and dashes in the other fields.

### Columns
| Col | Range / display |
|---|---|
| Trk | 1–64 (more with /tk) |
| Name | Up to 20 characters. New recordings are named "New Track" |
| Pt | 1..number of ports. Cannot be changed while playing. Ctrl-O |
| Ch | 1–16. Cannot be changed while playing. Ctrl-C |
| Gp | A–Z or `.` |
| Prg | 0–127 or `.`. Sent once at the start of play. Ctrl-P. Remake addition: a changed Prg is also sent at once (only when Options Programs is On), for browsing presets |
| Trans | `oct:semi` plus `↑` or `↓`, e.g. `1:0↑`, `0:6↑`, `2:8↓`. `-----` = none. Applied at playback only. `+ -` move a semitone, `[ ]` an octave. A Chromatic display mode (e.g. `M3`) is chosen in Config |
| Quant | `---`, 4 8 16 32 64, 4t 8t 16t 32t 64t. Applied at playback only |
| Loop | `ON` / `----` |
| Mute | `MUTE` / `SOLO` / `----` |
| Offset | `quarters:clicks` plus `→` (later) or `←` (earlier), e.g. `0:112→`. `------` = none. Applied at playback only |
| Vol | `Enter` toggles between two modes:<br>• **MIDI Volume** (CC7), 0–127 or `.`<br>• **Velocity Scaling**, ±127, added to note velocity and clamped<br>Toggling converts the value (e.g. 100 becomes about +72) |
| Pan | CC10 shown signed: 0 = centre, ±64 = hard left or right. `.` = none |

Vol and Pan are sent at the start of the song (when played from Main) or whenever they change. Tracks that share a port and channel share Prg, Vol and Pan.

### Main menu
| Key | Cmd | Behaviour |
|---|---|---|
| B | Beat-learn | Builds a tempo map from a tape click. Hardware-only in the original |
| C | Chase | Same as F9: wait for external sync |
| D | Delete | Deletes the current track. `D` then `A` deletes all tracks |
| L | Loop | Toggles loop; allowed while playing. Turning loop on after a track has ended takes effect at the next restart |
| M | Mute | Toggles mute. Muting during play keeps the song playing until Space is pressed |
| N | Name | Name of up to 20 characters |
| Q | Quit | Q again to confirm |
| R | Record | Arms recording. Space starts it from the beginning of the song and **replaces** the track |
| S | Solo | Toggles solo. Pressing S twice on another track moves the solo there |
| T | Tempo | 16–255 BPM, default 120. Allowed while playing |
| E F G H O P V X | screens | EDIT, FILES, GROUP, H_MULTI, OPTIONS, PUNCH-IN, VIEW, XSETUP |

Other keys on Main:
- `Space` plays or records from the start of the song, or stops.
- `Tab` / `Shift-Tab` move to the next or previous track that has data.

## Group / Arrange Menu (G from Main)
`Assign Backup Close EndSolo GSort Hide Jump Mute Open Rename Solo Un-mute`

| Key | Cmd | Behaviour |
|---|---|---|
| A | Assign | Move the cursor up or down and type a letter to set each track's group |
| B | Backup | Copy a track to an empty track number. Never overwrites a track |
| C | Close | Remove a blank track; the tracks below move up |
| E | EndSolo | Restore the mute states saved before a group solo |
| G | GSort | Sort tracks by group, then ask whether to insert blank tracks between groups |
| H | Hide | Move the track to the highest empty slot, mute it, and set its group to `.` |
| J | Jump | Move a track to an empty slot |
| M | Mute | Mute every track in a group (`*` = all groups) |
| O | Open | Insert a blank track; the tracks below move down |
| R | Rename | Change a group's letter (X becomes Y) |
| S | Solo | Save mute states, then mute every track not in the group |
| U | Un-mute | Un-mute every track in a group |

The group commands work while playing.

## H_Multi (H): Multi Channel Rec Menu
The menu has one command, `Fix/Float` (F).
- The status area lists the tracks in the block and shows FIXED or FLOAT. Mem shows free memory in the smallest track.
- **Fixed**:
  - Every track in the block must have its own channel.
  - Recording comes from port 1.
  - Incoming data goes to the track whose channel matches.
- **Float**:
  - Channels are assigned first-come-first-served from both input ports.
  - Tracks recorded from port 2 get "(p2)" added to the name.
  - At most 16 tracks.
- From View, recording starts at the cursor measure; any gap before it is filled with empty measures.

## View Screen (V from Main)
```
╔═══════════════════════════════════ View ═════════════════════════════════════╗
║ (same status area as Main)                                                   ║
╟────────────────────────────────────┬─────────────────────────────────────────╢
║Trk Name           Pt Ch Gp Prg│Bars→   ↓8      ↓16     ↓24     ↓32            ║
║[1] Click           1 10 A  49 │ 1 ■■■■■■■■■■■■■■■■■■■■■■■■■■-----------→      ║
║  4 Piano           2 12 B  12 │ 4 --■■■■■■■■■■■■■■■■■■■■■■--■■■■■■■■■■→      ║
║ 11 Sax Solo        1  9 E  62 │11 ------------------------■■■■■■■■■.......    ║
║ 13 -------------   1  1 .   . │13 ........:.......:.......:.......:.....      ║
╟───────────────────────────────── View Menu ──────────────────────────────────╢
║Add Copy Delete Goto-bar Insert Loop Mute Name Replace Solo Width             ║
║Zap BLOCK EDIT FILES H_MULTI OPTIONS PUNCH-IN TEMPO XFORMS                    ║
╚══════════════════════════════════════════════════════════════════════════════╝
```
- One character per measure. Every 8th measure is highlighted and numbered in the ruler.
- Glyphs:
  - `·` not recorded
  - `■` has data
  - `-` recorded but empty
  - `→` continues past the screen edge
  - `M` at the start of a muted track (only dots are shown)
  - `L` at the end of a looped track
- Width (W) hides the left columns so more bars fit.
- The marker ruler can show Bars, Markers or Both (Markers window).

### View menu
| Key | Cmd | Behaviour |
|---|---|---|
| A | Add | Insert N blank bars, prompting for a time signature |
| C | Copy | Copy a range of bars into a buffer |
| D | Delete | Cut a range into a buffer; later bars move left |
| G | Goto-bar | Type the bar number and press Enter. Entering the current bar centres it |
| I | Insert | Paste a buffer (`0`–`9` or `Temp`) × a repeat count at the cursor; later bars move right |
| L M N S | | Loop, Mute, Name, Solo (as on Main) |
| R | Replace | Overwrite a range with a buffer |
| W | Width | Show or hide the left columns |
| Z | Zap | Copy a range into a buffer and leave empty bars behind |
| B E F H O P T X | screens | BLOCK, EDIT, FILES, H_MULTI, OPTIONS, PUNCH-IN, TEMPO, XFORMS |

For Copy, Delete and Zap:
1. Press the letter.
2. Move the cursor to cover the range.
3. Press Enter.
4. Type the buffer (`0`–`9` or `T`).
5. Press Enter.

Buffers are saved with the song.

### View keys
| Key | Function |
|---|---|
| Arrows | Move the cursor |
| Ctrl-← / Ctrl-→ | Move 8 bars |
| Home / End | Scroll one screen left / right |
| Ctrl-Home / Ctrl-End | Start / end of the track |
| PgUp / PgDn | Scroll one screen up / down |
| Ctrl-PgUp / Ctrl-PgDn | First / last track |
| Tab / Shift-Tab | Next / previous track with data |
| Ins | Insert an empty bar. Past the end of the track, fills with empty bars up to the cursor |
| Del | Delete the bar at the cursor |
| Backspace | Delete the bar to the left |
| Space | Play from the cursor bar; the cursor follows playback |
| Ctrl-R, then Space | Record from the cursor bar. **Erases the rest of the track** |
| E | Edit the bar at the cursor |

## Block Moves Menu (B from View)
`Copy Delete Goto-bar Insert Replace Zap` work on a rectangle of tracks × bars. They do **not** use the buffers.

| Cmd | Behaviour |
|---|---|
| Copy | Insert the source N times at the target; existing data moves right |
| Delete | Remove the rectangle; later bars move left |
| Insert | Insert empty bars using the time signature from the Options time-sig source |
| Replace | The source overwrites the target |
| Zap | Erase the rectangle, leaving empty bars |

Procedure for Copy:
1. Press `B`.
2. Move the cursor to the source's upper-left corner.
3. Press `C`.
4. Move the cursor to the lower-right corner.
5. Press Enter.
6. Move the cursor to the target's upper-left corner.
7. Press Enter.
8. Type the repeat count.
9. Press Enter or `Y` to execute, or `N` to cancel.

While you select:
- `R` resets the range to the cursor.
- `K` keeps the last range.
- The status area shows the range, e.g. "COPY:", with the corner bars and tracks.

## Tempo Track Window (T from View)
```
┌──────────────────────TEMPO TRACK (track 1)───────────────────────┐
│█·······:·······:·······:·······:·······:·······:·······:·······  │
│ON      Tempo 112     Bar 1   (4/4)                                │
└───────────────────────────────────────────────────────────────────┘
Tempo Track Menu: Add Delete Goto-bar Insert Loop On-Off Remove
```

| Key | Cmd | Behaviour |
|---|---|---|
| A | Add | Add blank bars |
| D | Delete | Delete the tempo change at the cursor |
| G | Goto-bar | Go to a bar |
| I | Insert | Insert or replace a tempo change at the cursor bar |
| L | Loop | Loop the tempo track |
| O | On-Off | Turn the tempo track on or off |
| R | Remove | Remove all tempo changes |
| Ins / Del / Bksp | | Same measure operations as in View |

- Any track can hold Tempo events. Options `Tempo-trk` picks which one is in effect; its notes do not play.
- Tempo changes in the middle of a bar are entered in MIDI Edit, class Tempo.

## Beat-Learn (p.70)
- In the original, Beat-Learn needs a V-24s hardware click detector.
- The clone only models it: it records taps or clicks into a reference track, then runs Tap-Tempo on that track.

## Record modes
| Mode | Behaviour |
|---|---|
| Main | R then Space: records from bar 1 and replaces the track |
| View | Ctrl-R then Space: records from the cursor bar with lead-in; erases everything after it |
| Punch-In window | Records between bar boundaries; keeps OLD and NEW takes |
| H_Multi | Records up to 16 tracks at once |
| Overdub | None. Record to a new track, then use the Merge transform |

## Memory and limits
- 64 tracks by default (`/tk:`).
- About 65K per track (about 10,000 notes).
- About 50,000 notes per song.
