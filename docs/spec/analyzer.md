# MIDI Data Analyzer (manual pp. 215–230)

Reached from Main → XSETUP (the Librarian's Setup screen) → M. Esc returns to Setup.

Layout and texts are from SpG 4.11, captured in DOSBox: `an_*` goldens and `golden_analyzer`. The Formatted Trace message names, status formats and messages come from the original program's strings (`SPG.EXE`, `SPG_411.OV1`).

## Status area
- Line 1: `Clock enable: ON|OFF`, then `RECEIVE`. In Grid mode and on the MIDI Timecode screen it also shows the real-time monitor: START, STOP and ACTIVE, highlighted when active.
- Line 2: `History: OFF`, or `History Pointer: n`; then `Display mode: GRID|FORMATTED TRACE|BULK HEX TRACE`; then the Song Pointer as `beats:clocks`. The real-time monitor is hidden in History mode.

## Menu
| Key | Command |
|---|---|
| A | ALL-Reset: also clears the History buffer |
| C | Clock-en: show or hide clock and active-sense messages |
| D | Display: Grid → Formatted → Bulk |
| H | History: ON freezes the display on the buffer; PgUp/PgDn move the pointer |
| P | Panic: note-off on every note and channel, then All Notes Off ("PLEASE WAIT :- Sending Note Off data.   ESC to stop.") |
| R | Reset: clears the display, not the buffer ("Not a valid option in history mode." in History mode) |
| T | Transmit: sends the History buffer ("Midi Analyzer buffer is empty.  Can't transmit.") |
| F | FILES: the Files screen in MIDI DATA mode (`.MDI`) loads and saves the History buffer |
| M | MIDI-TIMECODE screen |
| 0–9 | Transmit output string #1–#10 |
| Shift+0–9 | Define Output Strings: up to 22 hex bytes ≤ FE, saved in the configuration |

## Views
- **Grid:** 16 channels × 8 rows, values in decimal, "..." when empty. Up/Down highlights a row; +/- toggles the alternate data byte (OFF VEL, ON VEL, PY PRES, CTRL VAL, BEND LO, MODE DAT). Bx with controller ≥ 122 goes to MODE. Below the grid: Sysex (first 16 bytes), EOX, Song Ptr, Song Sel, Tune, TC, Reset, Unknown.
- **Formatted Trace:** one message per line, `name` + ` %2x` bytes. The name is printed only when it changes. Clock and Active Sense messages share a line. A Note On with velocity 0 shows as Note Off.
- **Bulk Hex:** 26 bytes per line, status bytes in reverse video. MIDI-encoded ASCII (`F0 03 21 xx F7`) is shown as text, and CR starts a new line.
- **History buffer:** 10,000 bytes by default (`history_size` in the config, up to 32,000).
- **Output port:** the Analyzer sends on the current track's port. In the original this was the port of the XSetup line.
- **Input:** all input ports.

## MIDI Timecode screen
- Frame rate, a "Frames:" monitor (F toggles it) and hh:mm:ss in the big Bar Number digits.
- MTC quarter frames and full-frame SysEx are decoded.
- T toggles the test generator: 30 f/s non-drop quarter frames on the output port ("Please wait :- sending timecode data..").

## Not verified against the original
The captures had no MIDI input. The live layout of the Formatted and Bulk views (column of the names, value positions in the Grid's system rows, the frame monitor graph) follows the manual's pictures and the format strings.
