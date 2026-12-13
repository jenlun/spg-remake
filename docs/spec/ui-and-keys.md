# SpG UI model & global keys

Source: SpG v4 Reference Manual, printed pp. 15–17, 28–34. In the front matter, PDF page ≈ printed page + 13. From the Files chapter onward, PDF page ≈ printed page + 15.
Search the full OCR text in `references/manual.txt` (`=== PDF PAGE n ===` markers).

## Screen structure
- Every screen has the same parts, in this order:
  1. **Status Area** at the top: two lines of general info. Edit screens add a third line.
  2. **Work Area**.
  3. **Menu Area** at the bottom: a titled rule ("Main Menu", "View Menu", …) followed by **two text lines**.
     - Line 1 holds the **Capitalized commands** (alphabetical).
     - Line 2 holds the **ALL-CAPS screens/windows** (alphabetical).
     - The manual: "commands are capitalized, screens and windows are in all upper case".
- The whole screen sits in a double-line box. The screen name ("Main", "View", "Edit"…) is centred in the top border.
- Status area: the status area can be removed to enlarge the work area (Configuration window: Edit Size and Window-size).
- Windows pop up over the middle of the work area and can be moved. The Tempo Track window can only move up and down.
- `F1` shows function-key help.

## Menu activation
- Press a command's **first letter** to run it. Case does not matter (Shift and CapsLock are ignored). There is no Alt menu bar.
- Some screen letters are not simply the first letter of the word as read:
  - Main: `H` = H_MULTI, `X` = XSETUP, `G` = GROUP.
  - View: `B` = BLOCK, `T` = TEMPO, `X` = XFORMS, and `G` = Goto-bar.
- `/` turns on menu help.
- `?` shows command-specific help text in the menu area (from BASHELP.SPO).
- `Enter` executes or confirms.
- `Esc` goes back to the previous screen, closes a pop-up, or aborts a command. Pressing it repeatedly always reaches Main.
- Prompts appear in the Menu Area. Two kinds:
  - **Fixed Responses**: a choice of words. Pick one by its first letter, or highlight it and press Enter.
  - **Values**: a number, usually range-limited. Type digits and press Enter, or step with `+ - [ ]`.
- Confirmations: `Enter` or `Y` executes, `N` aborts. The change about to be made is described in the Status Area.
- Quit: `Q` then `Q`, or `F10` then `Q`. `Esc` cancels.
- Each prompt's last value becomes its default next time.

## Value-editing keys
Each key also works shifted, as both of the characters printed on it.

| Key | Effect |
|---|---|
| `+` (`=`) / `-` (`_`) | ±1. In pop-up windows, steps through lists |
| `]` (`}`) / `[` (`{`) | ±10. In Edit: pitch by an octave, Start/Length by 4 units. In Transpose: octaves |
| `>` (`.`) / `<` (`,`) | Edit: start or length by single clicks |
| `.` | "No setting" for Prg, Vol, Pan and Gp |
| `*` | Wildcard meaning all groups. Also clears Vol (p.59) |
| `0:` or `:` | Offset field: enter clicks only |
| digits + Enter | Type a value directly |

## Navigation
- Arrow keys move between fields (Main) or measures (View).
- `Tab` / `Shift-Tab`:
  - Main and View: next or previous track that contains data.
  - Edit screens: next or previous note.
- `Ins` / `Del`: insert or delete measures (View) and notes or MIDI data (Edit).
- `Space`: Run/Stop for play or record.

## Global function keys (p.29)

| Key | Function | Key | Function |
|---|---|---|---|
| F1 | Function key help | Shift-F1 | QWERTY Synth |
| F2 | Metronome on/off | Shift-F2 | Metronome window |
| F3 | Options window (`H` inside opens Hardware Config) | Shift-F3 | Librarian Options |
| F4 | Configuration window | Shift-F4 | Markers window |
| F5 | Play Range | Shift-F5 | Program Name |
| F6 | Sync window | Shift-F6 | Display Setup |
| F7 | Notepad | Shift-F7 | Check Bar Sync |
| F8 | Current Bar (big bar number window) | Shift-F8 | Solo current track |
| F9 | Chase mode | Shift-F9 | MIDI Thru window |
| F10 | Quit (from any screen) | Shift-F10 | DDL calculator |

`Shift-<digit>` jumps to a marker from View or any Edit screen.

## Ctrl keys (p.30)

| Key | Function |
|---|---|
| Ctrl-B | Backup track (copy to an empty track) |
| Ctrl-C | Set MIDI channel |
| Ctrl-G | Go to track |
| Ctrl-J | Jump track (move it to an empty track) |
| Ctrl-O | Set port |
| Ctrl-P | Set initial program |
| Ctrl-R | Record. In View it arms record at the cursor measure |

## Alt keys (p.30)

| Key | Function |
|---|---|
| Alt-I | Clock INTERNAL |
| Alt-M | Clock MTC |
| Alt-S | Clock SONG PTR |
| Alt-T | Clock SMPTE |
| Alt-D | FM card drum/instrument toggle (no equivalent in the clone) |
| Alt-X | Sound Blaster MIDI IN/OUT toggle (no equivalent in the clone) |

NO SPP has no Alt key; it can only be chosen in the Sync window.

## Mouse (pp.32–34, optional)
- Both buttons, or the middle button, opens the Mouse Menu with all commands.
- Double-click left selects an item or goes deeper (Main → View → Edit).
- Double-click right acts as Esc.
- Dragging with the left button changes a value by ±1; with the right button, by ±10.
- In View, dragging with the left button selects a range.

## Display attributes (see also files-popups.md: Display Setup)
- **Inverse video** marks:
  - the cursor field;
  - the current track number;
  - the STOP/PLAY/REC box;
  - menu titles;
  - selected ranges.
- **Flashing** is used for:
  - REC while armed but not yet recording (solid once recording starts);
  - `SOLO n` next to the song name;
  - `RANGE ON`.
- **Glyphs:** `■` data, `·` unrecorded, `-` recorded but empty, `→` continues past the edge, `↑ ↓ ← →` in the Trans and Offset columns, `█` notes in the Edit screen.
