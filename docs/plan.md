# SPG Remake — a modern, keyboard-driven clone of Voyetra Sequencer Plus Gold 4.x

## Context
The user used Voyetra Sequencer Plus Gold (SpG), a DOS MIDI sequencer, and wants it back on a modern Mac. It should be text-mode and keyboard-driven, use the real CoreMIDI interfaces, and copy SpG's screens, menus and key commands as closely as possible.

The references are in `references/`:
- a 295-page scanned manual (`sequencer-plus-gold-manual.pdf`, no text layer);
- installer disks for v4.10/4.11;
- three original demo songs (`spg_411/*.SNG`).

The manual has already been OCR'd and analysed in three parts (UI/Main/View; Edit screens/transforms; Files/pop-ups/appendix/.SNG). Those findings are the spec.

**Decisions made with the user:**
- Rust.
- Sequencer only for v1; Librarian and Analyzer come later.
- `.SNG` import is **important** and gets its own reverse-engineering phase.
- Faithful 80×25 look; it grows taller in taller terminals, like SpG's 43/50-line modes.
- The user's terminal is **iTerm2**.

## Phase 0: Bootstrap and preserve the spec (first, before any code)
1. Rust is not installed (`cargo` is missing). Run `brew install rustup && rustup-init -y`. Then `git init` and a cargo workspace in `/Users/jelu/projects/vspg_remake`.
2. **Persist the spec so it survives this session:**
   - OCR the whole manual into `references/manual.txt` with `pdftoppm | tesseract`, page by page, with `=== PDF PAGE n ===` markers. poppler and tesseract are installed.
   - Write `docs/spec/` from the three analysis reports:
     - `ui-and-keys.md`: the global UI model, menu conventions, F/Shift-F/Ctrl/Alt key tables.
     - `main-view.md`
     - `edit-screens.md`
     - `transforms.md`
     - `files-popups.md`
     - `sng-format.md`

   These docs are the source of truth. Each feature cites its manual page.
3. `CLAUDE.md`: project purpose, the "faithful to the manual" rule, where the spec lives, build and test commands.

## Architecture (cargo workspace)
```
crates/
  spg-core/    song model + all editing ops + transforms (pure, no I/O, heavily unit-tested)
  spg-midi/    CoreMIDI layer: endpoint enumeration, port table, timestamped send, input with timestamps, virtual ports
  spg-engine/  real-time transport: scheduler, playback, record, metronome, MIDI thru, sync (clock/SPP/MTC)
  spg-io/      native song format, Standard MIDI File load/save (midly), .SNG importer, CONFIG (toml)
  spg-tui/     ratatui + crossterm UI: screen stack, pop-up windows, menu engine, prompt line, themes
  spg/         binary; CLI options modelled on SpG's (/tk, /pl, /MDN, /dr …) plus a song argument
tools/sng-dump/  hex/structure dumper used for .SNG reverse engineering
```

### spg-core: data model (from the manual)
- **Song:**
  - PPQ 96 or 192 (default 192).
  - Global tempo 16–255 (default 120).
  - Tempo-track and fixed-time-sig-track designations.
  - Key signature: root plus 7 modes.
  - Measure buffers `0–9` + `Temp` (saved with the song).
  - Up to 10 markers (name, position, SMPTE, follow mode).
  - Notepad text.
  - 64 track slots by default, configurable with `/tk`.
- **Track:**
  - Name (20 chars), Port, Ch 1–16, Group A–Z or `.`.
  - Prg 0–127 or none.
  - Trans (octaves:semitones, signed).
  - Quant (`---`, 4 … 64t).
  - Loop, Mute/Solo.
  - Offset (quarters:clicks, signed).
  - Vol: CC7 mode 0–127, or velocity-scale mode ±127.
  - Pan ±64 or none.
  - A list of **measures**. Each measure has its own time signature and a sorted event list in clicks relative to the bar.

  A track is "recorded" for as many measures as it holds. This drives View's `·` / `-` / `■` glyphs.
- **Events:**
  - Note: pitch, start, duration ≥ 1 click, velocity 1–127, off-velocity 0–127.
  - ProgramChange, ChannelPressure, PitchBend (−8192..8191), PolyPressure, Controller(n, v).
  - **Tempo** (SpG's own in-track event).
  - Sysex/other, so SMF data passes through unchanged.
  - Invariants: no same-pitch overlap; no duplicate class+type at the same click.
- **Ops** (all are pure functions on Song, so they can be tested):
  - Measure ops: Add/Insert/Delete/Zap/Copy/Replace with buffers, Ins/Del/Backspace measure.
  - Block moves over track×measure rectangles.
  - Group ops: Backup, Jump, Open, Close, Hide, GSort, group mute/solo/rename.
  - Note ops: pitch/start/length by unit, 4 units, or click.
  - Every transform in `docs/spec/transforms.md`: Normal, MIDI/Tempo, Split, Random, Merge, ReBar, Super-Quantize, Tap-Tempo.

  Each op takes a `Range` (tracks × bars, plus an optional beat:click start/end offset).
- **Time utilities:**
  - Conversions between bar:beat:click, quarters:clicks and units:±clicks.
  - Tempo map ↔ seconds, for SMPTE display and the DDL calculator.
  - Smart/fixed/current time-signature source resolution.
- **Undo:** SpG had none. Add a single global snapshot undo stack as a modern safety net, bound to a key the original doesn't use (proposed `Ctrl-U`). Everything else stays faithful.
- **Title screen and updates:** the start-up title follows the original's layout (`references/golden/_.txt`) with our own logo and text and the current version. The .app checks the latest GitHub release at start (`check_updates` in config.toml) and asks on the title screen; Yes downloads the .dmg, verifies it (notarized, signed by our team, the offered version), swaps the bundle and restarts (`spg-tui/src/update.rs`, `splash.rs`). `SPG_UPDATE_AS=x.y.z` pretends to be an older version for testing.

### spg-midi and spg-engine: timing and MIDI interfaces
- Use the `coremidi` crate directly rather than midir, because it gives:
  - **Timestamped output.** Packets are scheduled with host-time stamps from a ~20–50 ms lookahead scheduler thread, so CoreMIDI delivers them with sub-ms accuracy. UI work cannot cause jitter.
  - Input packets carrying host timestamps. Recorded events are converted to clicks through the tempo map, which avoids the timing smear that thread-wakeup latency would cause.
  - Hot-plug notifications.
  - Virtual endpoints ("SPG Out", "SPG In") for routing to and from DAWs and soft synths.
- **Port table**, the modern equivalent of SpG's VAPI ports:
  - `Pt` 1..N maps to user-chosen CoreMIDI destinations.
  - Input ports 1..N map to sources.
  - The table is edited in the **Hardware Configuration** window (`F3`, `H`), which lists the real endpoints, and saved in the config.
- **Engine thread** owns a playback snapshot of the song (Arc swap on edit) and handles:
  - Per-track loops of differing lengths, mute/solo.
  - Play-time transpose, quantize, offset, velocity scaling.
  - Initial Prg/Vol/Pan sends (respecting Options `Prgrms`: On/Off/Dynamic).
  - Tempo-track tempo events, lead-in 0–4 bars.
  - Play range (with loop), punch-in/out with OLD/NEW takes.
  - Record: replace from Main; from cursor in View; H_Multi Fixed/Float, routing by channel.
  - Metronome (MIDI notes per the Metronome window; PC-speaker mode becomes a short audio click via `cpal` or the system beep).
  - MIDI Thru modes Off/Current/Map with rechannel.
  - Kill-controllers, Xped (damper-up on stop).
  - Sync: send MIDI clock (24 ppqn), Start/Continue/Stop and SPP (Real Time Out On/Off/No SPP); slave to MIDI clock (NO SPP / SONG PTR) and MTC.
  - SMPTE hardware sync and Beat-Learn tape modes become **MTC equivalents or are shown as unavailable**. Their windows and fields are still drawn.
- The engine talks to the UI through channels: commands in; position, meters and status out. The UI never blocks the engine.

### spg-tui: faithful UI
- **Rendering:**
  - ratatui on a fixed 80×25 logical canvas. When the terminal is taller, the extra rows go to the work area (more tracks or pitches, like `/ROWS`).
  - Double-line outer frame with the screen name centred in the top border.
  - Status area, work area, and a titled menu box with the two-line menu: Capitalized commands on line 1, UPPERCASE screens on line 2.
  - CP437 glyphs mapped to Unicode: `■ · - → ↑ ↓ ← █ ▓`.
- **Themes:** the 13 Display Setup fields (Text, Sel Text, Acnt Text, Headings, Labels, Flash, Border, Indicators, Notes, Sel Notes, Bars, Sel Bars, Ind Bars), each with fg/bg (8 colours), bright and blink. Presets: Color, Blue-color, Reverse, Monochrome, Hybrid, LCD.
- **Menu engine** (data-driven, one table per screen):
  - The first letter triggers the command, ignoring case. Special letters are handled: H_MULTI, XSETUP, XFORMS, BLOCK.
  - `/` gives menu help, `?` gives command help, `Esc` backs out one level.
  - A prompt line in the menu area supports Fixed Responses (pick by first letter) and Values (type digits + Enter, or `+ - [ ] < >`, `.` = none, `*` = all groups). The last answer becomes the next default.
  - Y/N/Enter confirmations, with the pending change described in the status area as SpG did.
- **Screens and windows (all of SpG's sequencer):**
  - Screens: Main, Group/Arrange, H_Multi, View (with Width and the markers ruler), Block Moves, Tempo Track window, Edit (piano roll, one bar wide, 64th-note cells), Note Edit, Step Record, MIDI Edit (MIDI Line), Transforms (Normal / MIDI-Tempo, PgUp/PgDn), Keysig, Super Quantize, Files, Notepad.
  - Pop-ups: F1 help, Options, Configuration, Sync, Metronome, Play Range, Punch-In, Markers, MIDI Thru, Bar Number (big digits), DDL calculator, Display Setup, QWERTY Synth, Hardware Configuration, Check Bar Sync.
- **Keys and iTerm2:**
  - Turn on crossterm's keyboard-enhancement flags (CSI-u), so Shift-F-keys, Ctrl-arrows, Ctrl-Home/End and Ctrl-PgUp/PgDn arrive.
  - Ship `docs/iterm2-setup.md`:
    - Option key = Esc+ (Alt-I/M/S/T/D clock keys).
    - "Report keys using CSI u".
    - macOS "Use F1, F2… as standard function keys".
    - Disable the Mission Control Ctrl-←/→ shortcuts.
  - On a Mac keyboard, fn+arrows act as Home/End/PgUp/PgDn.
  - `~/.config/spg/keymap.toml` lets any binding get an alternative without changing the defaults.
- **Mouse** (optional, later): double-click to descend or ascend, drag to change values, as in the manual.

### spg-io: files
- **Native song format:** `.SPG`, a versioned binary (serde + bincode) or RON. It stores everything SpG saved in `.SNG`: song, buffers, markers, notepad, key signature and options.
- **Standard MIDI File** load and save, using the manual's rules:
  - Load types 0, 1 and 2. Loading **merges** into the current song. Multi-channel chunks split into one track per channel. Tempo/time-sig data goes to the highest empty track. Prompt "accept both tempo and time sigs?".
  - Save type 0 or 1, with All/Group/Single/Tempo, Use/Ignore playback variables, and Verbose/Terse/MIDI-only.
- `.TRK`-style single-track save and merge (our own format), and `.TXT` notepad export.
- **Files screen:**
  - Multi-column listing with drives/dirs first; root shows `/Volumes`.
  - Commands: Extension filter, Mode (SPG/MID/TRK/SNG), Quick-find, Rename, Delete, Create-dir, New, Path, Free, Buffers-clear, Load, Save, Jukebox (with the `_` pause rule).
  - Sort and display level come from Config.
- **Config:** `~/.config/spg/config.toml` is the CONFIG.SEQ equivalent and holds everything the manual lists as saved there. `!DEFAULT` template-song convention.

## Phase 6 (dedicated): .SNG import by reverse engineering
Already known (in `docs/spec/sng-format.md`):
- `EF 03` magic; highest-used-track at 0x08; tempo at 0x10; default time signature at 0x1C/0x1E.
- Metronome block at 0x68.
- 64 slots × 14-byte track records from 0xD8; per-track ID handles.
- A block-descriptor table holding track ID, length and track index.
- Packed event data; buffer names stored inline.

Plan:
1. `tools/sng-dump` parses everything already known and hexdumps the rest, annotated per block.
2. **Ground truth through differential analysis.** `brew install dosbox-x`, install SpG from `references/VSPG` (the procedure is in `How to Install.txt`; the null driver `vapinul.com` works without MIDI hardware). Then:
   - export the 3 demo songs as `.MID` from inside SpG;
   - create small controlled songs: 1 note, 2 notes, different velocities and lengths, a controller, a tempo event, a name, a loop flag, Prg/Vol/Pan settings.

   Each pair of SNG and its known contents decodes one field. Automate keystrokes where possible (DOSBox-X has autotype support).
3. Implement `spg-io::sng::import` and test it against the SMF exports. The bar is identical event lists in clicks.
4. If the user has personal `.SNG` files, add them to the test corpus.

## Delivery phases (each ends in something usable)
1. **Phase 0:** bootstrap and spec docs (above).
2. **Playable core:**
   - core model, CoreMIDI port table and engine (play/stop/record from Main, metronome, thru Current);
   - Main screen with every column editable, the Ctrl/Alt/F-key globals that apply, F1 help, Options and Hardware Config windows;
   - SMF load/save, native save/load, Files screen.
3. **Arranging:** View screen (glyph grid, cursor keys, Ins/Del/Bksp, Ctrl-R record from bar), buffers, Block Moves, Group/Arrange, H_Multi, Tempo Track window, Play Range, Punch-In, Markers, Bar Number.
4. **Editing:** Edit, Note Edit, Step Record (3 modes, MIDI-keyboard step entry), MIDI Edit, Insert Note buffer, Ctrl-W/D/H/Q/E/S/T presets, Accidentals display modes, Freeze and Note-trig.
5. **Transforms:** both transform windows, range selection with S/E beat:click offsets and R/K, all transforms, Keysig, Super-Quantize, Tap-Tempo.
6. **.SNG import** (above).
7. **Remaining globals:** Sync window (MIDI clock/SPP out and in, MTC), MIDI Thru Map matrix, Configuration, Display Setup themes, DDL calc, QWERTY Synth, Notepad, Jukebox, Check Bar Sync, command-line options.
8. **Later roadmap (out of v1 scope):** MIDI Data Analyzer, Universal Librarian and Bank Arranger, mouse support.

## Verification
- **Unit tests in spg-core** use the manual's own worked examples, for instance:
  - quantize 50%: 24→12 and 8→4 clicks;
  - swing recipe; Super-Quantize window and sensitivity examples; tuples 5-in-1 = 38.4 clicks;
  - DDL table at 160 BPM (93.7 truncated);
  - Modulus split notes 2, 7, 12;
  - Adjust-Dur minimum 1 click; same-pitch duplicate removal; ReBar 4/4 → 3/4 + 1/4.
- **Screen snapshot tests:** ratatui `TestBackend` renders each screen and is compared with the ASCII mockups in `docs/spec/`, for example the Main screen with the BEBOP-like test song.
- **SMF round-trip tests:** load, save and reload give identical events. Test against MIDI files exported from the demo songs.
- **MIDI end-to-end on the Mac:**
  - Play to the IAC Driver bus, or the "SPG Out" virtual port, while a test harness or MIDI Monitor captures timestamps. Check event order and timing jitter: target <1 ms against the schedule.
  - Record from a virtual source and assert the recorded clicks.
  - Then try the user's real interfaces.
- **Manual check in iTerm2:** walk through the manual's tutorial flow. Load a song, play from Main, solo/mute, go to View, Copy bars into buffer 1, Insert ×2, Edit a note with P/L/S, run Quantize, save as .MID, reload.
- **.SNG:** imported demo songs match their DOSBox SMF exports event for event.
