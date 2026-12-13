# Files, Notepad, pop-up windows, appendix

Source: PDF 144–200 and 245–275 (in this range, printed page = PDF − 15).

## Files Screen (F)
```
╔══════════════════════════════════ Files ═══════════════════════════════════╗
║ NEW-SONG C:\SPG\                                                           ║
║ Mem 78672    Ext.SNG              BPM 112    CK:INTERNAL          1:0      ║
╟────────────────────────────────────┬───────────────────────────────────────╢
║ SONG          Size    Date    Time │ SONG          Size    Date    Time    ║
║[A:]                                │ BLUEMOON      9389 10/11/89  6:58     ║
║ ..           <DIR>  8/28/90 14:28  │                                       ║
║ SONGS        <DIR>  8/28/90 14:30  │                                       ║
║ AMAZGRAC      7325  5/28/85  7:16  │                                       ║
╟─────────────────────────────── Files Menu ─────────────────────────────────╢
║ All-print  Buffers-clear  Create-dir  Delete  Extension  Free  Jukebox     ║
║ Load  Mode  New  Path  Quick-find  Rename  Save  Zsave                     ║
╚════════════════════════════════════════════════════════════════════════════╝
```

Listing:
- Drives and directories are listed first and highlighted.
- When a column fills, the list continues in a new column.
- Enter opens a directory.
- A name starting with `!` sorts to the top.

Config settings that affect the listing:
- **Display level**: Name/Size/Date/Time, Name/Date/Time, Name/Size, or Name only.
- **Sort**: Name, Ext, Size, Date or None, in Ascending or Descending order.

### Commands
| Key | Cmd | Behaviour |
|---|---|---|
| B | Buffers-clear | Prompt for a buffer number, or `A` for all |
| C | Create-dir | Make a directory |
| D | Delete | Delete the highlighted entry; `Y` confirms. A directory is only deleted when empty |
| E | Extension | Type the extension filter; `*` lists everything |
| F | Free | Show free disk space |
| J | Jukebox | Play the songs in list order from the highlighted one, with a short gap between them |
| L | Load | `L` then Enter |
| M | Mode | Cycle SNG, TRK, MID, S, ROL |
| N | New | Re-read the directory |
| P | Path | Set the current path |
| Q | Quick-find | Incremental search |
| R | Rename | Rename the highlighted entry |
| S | Save | Type a name and press Enter. `S` + Enter overwrites after a confirm |
| Z | Zsave | Save in the old v2 format |

Jukebox details:
- A song whose name ends in `_` pauses afterwards until Space.
- Esc stops the jukebox; Space skips to the next song.

### Load and save rules
- **Loading SNG** replaces the current song.
- **Loading MID** (type 0, 1 or 2) **merges** into the current song:
  - Use Delete All first to start clean.
  - It prompts "accept both tempo and time sigs?".
  - Multi-channel chunks are split into one track per channel.
  - Tempo and time-signature data go to the highest empty track.
- **Saving MID** asks four questions:
  1. Type 0 or Type 1.
  2. Which data: All, Group, Single or Tempo.
  3. Use or Ignore the playback variables. Use applies quantize, transpose, programs, mute and solo; muted tracks are excluded.
  4. Verbose, Terse or MIDI Only.
- **TRK load** merges a single track into the cursor's track.

## Notepad (F7)
- One page of text, saved with the song or as a `.TXT` file.
- Overwrite by default; Ins toggles insert mode. There is no word wrap.

| Key | Function |
|---|---|
| ↑ ↓ ← → | Move the cursor |
| Ctrl-← / Ctrl-→ | Previous / next word |
| Home / End | Start / end of the line |
| Ctrl-Home / Ctrl-End | Start / end of the file |
| Ins | Insert or overwrite |
| Del | Delete the character at the cursor |
| Bksp | Delete the character before the cursor |
| Ctrl-Y | Delete the line |
| Ctrl-Z | Delete to the end of the line |
| Ctrl-T | Delete a word |
| Ctrl-F | Open Files |
| Ctrl-B | Insert the current bar number. Repeats while held during play |
| Tab | Insert 5 spaces |
| Esc / F7 | Exit |

## Pop-up windows

### Bar Number (F8)
- Big block digits for `bar : beat`, with an optional SMPTE line.
- Menu: `Beats Measures Smpte`. Each command toggles that part of the display.

### Configuration (F4)
- Fields:
  - EDIT Size: normal or expanded.
  - XPOSE Display: numeric or chromatic.
  - Printer.
  - Paths: FILES, HELP, LIBRARIAN, NOTE Page, MIDI ANALYZER, MIDI Files.
  - File DISPLAY, Sort CRITERIA, Sort ORDER.
- Menu: `Analyzer Criteria Display Edit Files Help Librarian MIDI Note Order Printer Reset-Interface Save Tune Upload Xpose-mode`.
- `S` then `Y` saves CONFIG.SEQ. `U` loads it.

### DDL Calculator (Shift-F10)
- Shows the delay time for each note value: 4th, 4T, 8th, 8T, 16th, 16T, 32nd, 32T, 64th, 64T.
- Formula: ms = 60000 / BPM × note fraction. Triplets are 2/3 of that.
- Results are **truncated** to 0.1 ms. At 160 BPM: 4th = 375.0, 16th = 93.7.
- The `Tempo` command sets the tempo used for the table.

### Display Setup (Shift-F6)
- Fields and what they colour:

  | Field | Used for |
  |---|---|
  | Text | Most text |
  | Sel Text | Highlighted text |
  | Acnt Text | Warnings, group and block menus |
  | Headings | Pop-up window names |
  | Labels | Screen names |
  | Flash | Warnings and errors |
  | Border | Frames |
  | Indicators | Octave markers in Edit |
  | Notes | Notes in Edit |
  | Sel Notes | The selected note |
  | Bars | Bars in View |
  | Sel Bars | Cursor bar or range in View |
  | Ind Bars | Every 8th bar in View |

- Each field has foreground and background colours (black, blue, green, cyan, red, magenta, brown, white), plus Bright and Blink.
- Menu: `Blue-color Color Draw-screen Hybrid LCD-C1 Monochrome Reverse-color Window-size`.
- Default Color preset:

  | Field | Foreground | Background | Bright | Blink |
  |---|---|---|---|---|
  | Text | white | black | | |
  | Sel Text | black | white | | |
  | Acnt Text | white | black | on | |
  | Headings | blue | black | | |
  | Labels | white | black | on | |
  | Flash | white | black | | on |
  | Border | white | black | | |
  | Indicators | white | black | on | |
  | Notes | white | black | | |
  | Sel Notes | white | black | on | |
  | Bars | white | black | | |
  | Sel Bars | black | white | | |
  | Ind Bars | white | black | on | |

### Hardware Configuration (F3, then H)
- The original shows the driver, hardware, number of inputs, output ports, IRQ, I/O address and SMPTE capabilities.
- **The clone shows CoreMIDI endpoints and the port mapping table here instead.**

### Markers (Shift-F4)
- Up to 10 markers. Each has a Name (20 characters), a Position (bar:beat:click), an SMPTE time, and a Follow setting (BARS or SMPTE).
- Menu: `Current-time Delete Follow Mark-sort Name Position Recalculate SMPTE`, plus `V` for View-display (Bars, Markers or Both).
- `D` then `A` deletes all markers.
- `Shift-<digit>` jumps to a marker. This works in View and Edit only.

### Metronome (Shift-F2; F2 toggles it)
```
Metronome OFF   Channel 1   Output Speaker|MIDI|Both   Port 1
                Frequency   Note   Velocity  Duration
Accented click  1569 Hz     G 5    90        60 ms
Unacentd click   523 Hz     C 5    64        40 ms
Menu: Accented Channel Duration Frequency Metronome Note Output Port Velocity Unaccented
```
- Ranges: frequency 100–5000 Hz, note 1–127, velocity 1–127, duration 5–999 ms.
- The accented click falls on beat 1 of each bar, using the time signature from the Options source.

### MIDI Thru (Shift-F9)
- Mode: Off, Current or Map. Rechannel: ON or OFF. A Clear command clears the matrix.
- **Current**: both inputs are merged and sent to the current track's port, rechannelled to the track's channel when Rechannel is ON.
- **Map**: a routing matrix from inputs 1–2 to outputs 1–8, set with `+ -` at each crosspoint.
  - Each output has a rechannel value; `--` means none.
  - Output glyphs: `◆` = tracks play on this port, `o` = none.
- Changing the thru setup sends note-offs for any notes still sounding.

### Options (F3, or O)
```
Metronome [OFF]           M BENDERS etc.   RECORDED
Lead-in   OFF             I X-PEDALS Up    ON
  ┌SOURCE  SMART          D PROGRAMS       ON
TS├DEFAULT 4/4              CLOCK Source   INTERNAL
  └FIXED Trk 1              AUTO chn assig ON
TEMPO track NONE            INPUT channel  ALL
                            VELOCITY offset OFF
Menu: Auto Bender Clock Default Fixed In-chan Kill-controllers Lead-in
      Metronome Omni-off Prgrms Source Tempo-trk Velocity Xped HARDWARE
```

| Cmd | Values and behaviour |
|---|---|
| Auto | Auto channel assign: ON or OFF |
| Bender | Record filter: Ignored, No Press or Recorded |
| Clock | Clock source |
| In-chan | Input channel: ALL or 1–16 |
| Kill-controllers | Sends CC1=0, CC2=0, CC7=127, CC64=0, CC65=0, pitch bend centred and aftertouch 0 on every channel |
| Lead-in | 0–4 bars |
| Omni-off | Sends Omni Off |
| Prgrms | On, Off or Dynamic. Dynamic sends only program changes embedded in tracks |
| Source | Time-signature source: CUR TRK, FIX TRK, DEFAULT or SMART. SMART uses the current track, or the longest track |
| Default | Default time signature: 1/2–10/2, 1/4–21/4, 1/8–32/8, 1/16–32/16 |
| Fixed | Track number used by FIX TRK |
| Tempo-trk | Tempo track number, or NONE |
| Velocity | Offset ±127 added to recorded velocities, or OFF |
| Xped | Sends damper-up and pitch bend 0 on stop |

- Recorded bars keep their own time signatures.
- At 192 PPQ, a bar of 3/4 is 576 clicks and a bar of 4/4 is 768.

### Play Range (F5)
- Fields: Status, Start Bar, End Bar, Loop.
- Menu: `Current-bar End Loop On/Off Start`.
- Ranges cover whole bars. Looping leaves a short gap between repeats.
- The status bar shows `RANGE ON` (flashing) and `LOOP ACTIVE`.
- The range start overrides lead-in.

### Punch-In (P)
- Fields: Punch-in Bar, Punch-out Bar, Current Take (OLD or NEW).
- Menu: `Current-bar In Keep Out Rec Swap-take`.
- Punch points fall on bar boundaries, and lead-in applies.
- You cannot punch into unrecorded bars.

### QWERTY Synth (Shift-F1)
- Keyboard layout:
  - `Z S X D C V G B H N J M` = C to B of the lower octave.
  - `Q 2 W 3 E R 5 T 6 Y 7 U` = C to B of the upper octave.
  - `I` = the top C.
- Settings: Octave 1–8 (default 3), Duration in ms (`+ -` step 100, `[ ]` step 1000; default 300), Velocity (default 64).
- It is monophonic.
- In record mode, notes go into the current track.

### Sync (F6)
- Fields:

  | Field | Values |
  |---|---|
  | Clock Source | INTERNAL, SMPTE, MTC, NO SPP, SONG PTR |
  | PPQ Rate | 192 or 96 (changing it converts the song) |
  | Real Time out | ON, OFF or NO SPP |
  | Sync Out port | |
  | Sync In port | 1 or 2 |
  | Offset / Tape Offset | SMPTE times |
  | Frame rate | 24, 25, 30 DF, 30 ND, 29.97 |
  | Bits | 80th or 100th |
  | SMPTE count | OFF, ABSOLUTE or RELATIVE |
  | MTC output | |
  | Vari-Trak, Max dropout, Stall detection, Auto rate detect, Click lockout | |

- Menu: `Generate`.
- **INTERNAL with Real Time Out on**:
  - Starting at bar 1 sends Start.
  - Starting anywhere else sends SPP and then Continue.
  - Clock is sent at 24 PPQN. Stopping sends Stop.
- **NO SPP**: Continue is treated as Start.
- **SONG PTR**: follows SPP.
- Status messages: `Waiting for external sync`, `Waiting for tape offset`, `searching for first bar to play`.

### Other windows
- **Check Bar Sync** (Shift-F7) reports the first bar where track meters disagree.
- **Chase** (F9) waits for external sync until a key is pressed.

## CONFIG.SEQ contents
- Config window settings
- Edit screen settings: accidentals, freeze, note-trig, duration presets, units
- Key signature
- Metronome
- Options
- Colours
- Solo
- Step settings
- Super-Quantize
- Sync
- Tempo

## Command-line options (PDF 262–270)
| Option | Meaning |
|---|---|
| `/tk:n` | Working tracks (default 64) |
| `/pl:n` | Playable tracks |
| `/MDN:hz` / `/MUP:hz` | Metronome pitches (1569 / 523) |
| `/MDUR:ms` | Metronome click duration |
| `/nm` | No mouse |
| `/sb` | Swap mouse buttons |
| `/hs` `/vs` `/hm` | Mouse sensitivity |
| `/f` | Song fixer |
| `/ROWS:n` | Screen rows |
| `/dr:n` | Directory size. Also enables Jukebox and play-from-Files |
| `/R` | No running status |
| `/nh` | No help |
| `/grp` | New tracks default to group A |
| `/KEEP` | Keep track settings when deleting a track |
| `/Casio` | Casio compatibility workaround |
| `/h` | Help |
| `FILENAME` | Song to load at startup |

## Features summary highlights
- Up to 64 tracks by default, and 2000+ with trackscan.
- Per-track port, channel, program, loop, transpose, quantize, mute, solo, offset, volume and pan.
- Loops of different lengths can run together.
- 26 groups.
- 96 or 192 PPQ.
- Any meter per bar, so tracks can run polyrhythms.
- Multiple tempo tracks, each holding up to one tempo event per click.
- 10 markers.
- Up to 50k notes.
