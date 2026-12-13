# Edit, Note Edit, Step Record, MIDI Edit

Source: printed pp. 71–93 (PDF 84–106).

## Common cursor keys (all edit screens, p.73)
| Key | Function |
|---|---|
| ↑ / ↓ | Up or down a semitone |
| ← / → | Move one time unit |
| Ctrl-← / Ctrl-→ | Move 4 time units |
| Home / End | Next / previous measure (as the manual says) |
| Ctrl-Home / Ctrl-End | Start / end of the track |
| PgUp / PgDn | Scroll an octave |
| Ctrl-PgUp / Ctrl-PgDn | Find the next note above / below the displayed range |
| Tab / Shift-Tab | Highlight the next / previous note |
| Esc | Back. While a note is still flashing after an edit, Esc cancels that edit |

## Edit Screen (E from Main or View)
```
──────────────────────────────── Edit ──────────────────────────────────────────
Song BEBOP                                               [STOP]   Mem 62547
Tk   3 Piano                    BPM 112    CK:INTERNAL   8:0
────────────────────────────────────────────────────────────────────────────────
     4/4        BAR  8       OCTAVE  5                 EDIT CURRENT PITCH
 f │ │ ················■···············■···············■················
 ▓ │ │ ··········███████████████·······■···············■················
 e │ │ ················■···············■········█████████████████·······
 C │ │ ················■···············■···············■·····██████████·
 B │ │ ···█████████████■···············■···············■················
──────────────────────────────── Edit Menu ─────────────────────────────────────
Add  Copy  Delete  Goto-Bar  Insert  Length  Pitch  Start  Track  Units
Replace  Zap  KBD_ENTRY  MIDI  NOTE  OPTIONS
```
- `Mem` shows memory left for the current track.
- The third header line shows the time signature, `BAR n`, `OCTAVE n`, and the edit mode (`EDIT CURRENT PITCH`, `LENGTH` or `START`).
- One row per semitone. Note names follow Accidentals:
  - Names are uppercase in the middle-C octave and lowercase above it.
  - Black keys are drawn as `▓` in keyboard mode.
- The screen is one measure wide, and one dot is one 64th note. A 4/4 bar is therefore 64 columns.
- A `■` column marks each beat after the first.
- Notes are drawn as `█` runs. The highlighted note flashes.
- After a buffer command, a Buffer Contents Line appears at the bottom of the work area.

### Edit Menu
| Key | Cmd | Behaviour |
|---|---|---|
| A | Add | Insert blank measures before or after the current one |
| C | Copy | Copy a range of measures into a buffer |
| D | Delete | Cut a range of measures into a buffer; later measures shift left |
| G | Goto-Bar | Cannot go past the track's last measure |
| I | Insert | Insert a buffer before or after the current measure |
| L | Length | `+ -` change by 1 unit, `] [` by 4 units, `< >` by 1 click |
| P | Pitch | `+ -` change by a semitone, `] [` by an octave |
| S | Start | `+ -` change by 1 unit, `] [` by 4 units, `< >` by 1 click |
| T | Track | Type a number + Enter, or `+ -`. Stays on the same measure number |
| U | Units | `4 8 16 32 64` plus triplets (`4T` … `64T`), or HIGH (single clicks) |
| R | Replace | Replace a range with a buffer |
| Z | Zap | Copy a range to a buffer and leave empty measures behind |
| K | KBD_ENTRY | Open Step Record |
| M | MIDI | Open MIDI Edit |
| N | NOTE | Open Note Edit |
| O | OPTIONS | Open the Options window |

- Edits become permanent at the next Ins, cursor move, or playback.
- Esc cancels an edit while the note is still flashing.

### Note insertion and deletion
- **Insert Note Buffer** holds the duration, velocity and off-velocity for new notes.
  - Keypad `*` copies the highlighted note's values into the buffer.
  - `Ins` inserts a note at the cursor using the buffer's values.
- Preset durations:

  | Key | Duration |
  |---|---|
  | Ctrl-W | Whole |
  | Ctrl-D | Dotted half |
  | Ctrl-H | Half |
  | Ctrl-Q | Quarter |
  | Ctrl-E | Eighth |
  | Ctrl-S | Sixteenth |
  | Ctrl-T | Thirty-second |

  These presets can be changed with Durations and are saved in CONFIG.
- `Del` deletes the highlighted note.

## Note Edit Screen (N from Edit)
```
Environment                         │CURRENT NOTE        Units: 32nd   Fine
Time Sig:    4/4     Keyboard       │Pitch:     A# 5     Start:    6   + 0
Time Units:  32nd                   │Velocity:    56     Length:  10   + 6
Freeze:      OFF     Note-trig: ON  │Off Vel:     64
               BAR  11       OCTAVE  5
 (about 7 rows of the piano roll)
Note Menu: Accidentals Durations Freeze Goto-Bar Hit-point Length Note-trig
           Off-vel Pitch Start Track Units Velocity
```
- The panel header reads CURRENT NOTE when a note is highlighted. Otherwise it reads INSERT NOTE, and edits go to the Insert Note Buffer.
- Start and Length are shown as `units ± clicks`.

| Key | Cmd | Behaviour |
|---|---|---|
| A | Accidentals | Cycle keyboard → sharps → flats → MIDI number. Flats are written `e-` |
| D | Durations | Press `D`, then a Ctrl key, then type `quarters:clicks` |
| F | Freeze | ON keeps the same pitch range when you move between measures |
| H | Hit-point | Jump the cursor to an SMPTE time `HH:MM:SS:FF:SF` |
| N | Note-trig | Play each note as it is highlighted |
| O | Off-vel | 0–127 |
| V | Velocity | 1–127 |
| S | Start | Enter as `units:±clicks`, e.g. `6:+8` or `10:-11` |
| G L P T U | | Goto-Bar, Length, Pitch, Track and Units, as in Edit |

## Step Record (K from Edit)
```
Step Settings                       │*INSERT NOTE*       Units: 32nd   Fine
Mode:        Step entry             │Pitch:     A# 5     Start:    7     0
Time Units:  32nd, 75%              │*Velocity:   78     *Length: 11   - 6
Velocity:    64                     │*Off Vel:    64
Off-vel:     64                     │
Step Record Menu: Articulation Durations Goto-Bar Length Mode Off-vel Pitch Start
                  Track Units Velocity
```

| Key | Cmd | Behaviour |
|---|---|---|
| A | Articulation | Note length as 1–100% of the step unit |
| M | Mode | Cycle Step entry → Edit Existing → Preserve Rhythm |
| V | Velocity | `Y` = take velocity from the keyboard; `N` + value = constant |
| O | Off-vel | `Y` = take off-velocity from the keyboard; `N` + value = constant |
| U | Units | Step size |

Modes:
- **Step entry**
  - Keys held together form a chord.
  - When all keys are released, the cursor advances one unit.
  - A rest is the damper pedal or →.
  - Striking a key again while the chord is held removes that note.
- **Edit Existing**
  - Playing a key replaces the highlighted note's pitch and velocity.
  - Tab or the damper pedal moves to the next note.
- **Preserve Rhythm**
  - Same as Edit Existing, but the cursor advances automatically when the key is released.
  - For monophonic parts.

## MIDI Edit (M from Edit)
```
MIDI Line:   ALL CLASSES           │MIDI EVENT                 Units: 32nd  Fine
Time Units:  32nd                  │[Class:]  [Program Change] Start:     6     0
                                   │                           Value:  0
     4/4        BAR  3       OCTAVE  6
 (piano roll, view only)
ML:  ▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯                    ▯                    ▯▯▯
MIDI Menu: Class Goto-Bar MIDI-Line Pitch Start Type Units Value
```
- Event classes, with their symbol on the MIDI line:

  | Symbol | Class |
  |---|---|
  | `P` | Program Change |
  | `A` | Aftertouch |
  | `B` | Bender (−8192..8191) |
  | `T` | Tempo |
  | `K` | Key Aftertouch (has a pitch) |
  | `C` | Controller (has a Type, the controller number) |

- When events are too close to draw separately, the MIDI line shows an overlap symbol.
- An event cannot share a start time with another event of the same class and type.
- Keys:
  - `M` toggles the MIDI line between one class and all classes.
  - `T` scrolls the controller type with `+ - [ ]`.
  - In `V` (Value), the bender's `[ ]` keys step by 128.
  - Ins / Del insert and delete events. The manual implies this rather than stating it.
- Named controllers:

  | No. | Name |
  |---|---|
  | 1 | MOD WHEEL |
  | 2 | BREATH |
  | 4 | FOOT PEDAL |
  | 5 | PORTAMENTO TIME |
  | 6 | DATA SLIDER |
  | 7 | MAIN VOLUME |
  | 8 | CONTINUOUS RELEASE |
  | 9 | PARAMETER NUMBER |
  | 10 | PAN POSITION |
  | 64 | DAMPER SWITCH |
  | 65 | PORTAMENTO SWITCH |
  | 66 | SOSTENUTO SWITCH |
  | 67 | SOFT SWITCH |
  | 68 | 2ND RELEASE SWITCH |
  | 96 | DATA PLUS |
  | 97 | DATA MINUS |
  | 122 | LOCAL CONTROL |
  | 123 | ALL NOTES OFF |
  | 124 | OMNI MODE OFF |
  | 125 | OMNI MODE ON |
  | 126 | MONO MODE ON |
  | 127 | POLY MODE ON |

  Controllers 64–95 and 122 are switches: their value is 0 or 127.

## Time formats
- Status bar: `bar:beat`.
- Note start and length: `units:±clicks`.
- Durations and amounts: `quarters:clicks`.
- Pitch: `NOTE:OCTAVE`. Middle C (MIDI 60) is C5.
- SMPTE: `HH:MM:SS:FF:SF`.
- One click is 1/192 or 1/96 of a quarter note.
