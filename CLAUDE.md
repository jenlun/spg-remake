# SPG Remake

A keyboard-driven terminal clone of **Voyetra Sequencer Plus Gold 4.x** (a DOS MIDI sequencer). It is written in Rust for macOS and uses CoreMIDI.

## Golden rule
**References from the original program** live in `references/golden/` (screens captured from SpG 4.11 in DOSBox-X). When changing a screen, run the golden test; fix differences rather than adjusting the test.

**Stay faithful to the original.** That covers screens, menu words, key commands, field formats, ranges and behaviour.
- The spec lives in `docs/spec/*.md`. It was derived from the scanned manual.
- The full OCR text of the manual is `references/manual.txt`. Search it with `grep -n`; `=== PDF PAGE n ===` markers separate pages.
- To see a page image: `Read references/sequencer-plus-gold-manual.pdf` with `pages`.
- Page numbers: in the front matter, PDF page = printed page + 13. From the Files chapter onward it is printed page + 15.
- Modern additions are allowed only where SpG had nothing at all, and must use keys SpG never used. Examples: Ctrl-U undo, the CoreMIDI port table in the Hardware window, 16 ports.

## Layout
| Path | Contents |
|---|---|
| `crates/spg-core` | Pure song model. Measures carry their own time signature; events live in clicks inside a measure. Also ops, transforms, playback render, and the tempo map. All tests go here |
| `crates/spg-midi` | CoreMIDI: endpoint discovery, the SpG port table (ports 1..16 → destinations or the virtual "SPG Out"), host-time helpers |
| `crates/spg-engine` | Real-time thread. ~15 ms lookahead scheduling with CoreMIDI timestamps; virtual ports are sent just in time. Handles record, metronome, thru, and MIDI clock out |
| `crates/spg-io` | Native `.SPG` (versioned JSON), SMF load (merge) and save (SpG's 4 save prompts), TOML config in `~/.config/spg/` |
| `crates/spg-tui` | ratatui UI. `App` holds all state. Each screen or window is a module with `draw(app, painter)` and `key(app, key)`. `ui::Painter` draws on a fixed 80-column canvas |
| `crates/spg` | The binary. Options: `/tk:n /keep /grp --list-ports --test-out N` |
| `tools/sng-dump` | Print what the .SNG importer sees (`--notes` for events) |
| `tools/dosbox` | Drives the original SpG 4.11 in DOSBox-X for ground truth (see its README) |

## Conventions
- After mutating `app.song`, call `app.checkpoint()` first (for undo), then `app.sync()` afterwards (pushes the snapshot to the engine).
- Prompts go in the menu area: `app.ask_number` / `ask_text` / `ask_choice` / `confirm` / `confirm_text`. Use the original's wording (capture it with `tools/dosbox/runk.sh`); set its second line with `app.hint`, choice descriptions with `app.descs`, the default option with `app.select`, the line shown after an invalid key with `app.on_bad`, and non-first-letter option keys (e.g. Ctrl-W…T) with `app.hotkeys`. Number prompts remember their last value through the memo key; an empty memo key starts from the given default (e.g. the current value).
- New screens: add a `ScreenId` / `WindowId`, a module with `draw` and `key`, and wire it in `lib.rs::draw` and `App::handle_key`.

## Commands
```
export PATH=/opt/homebrew/opt/rustup/bin:$PATH   # rustup from Homebrew
cargo test                                        # all tests (loopback tests use unique virtual ports via SPG_PORT_SUFFIX)
cargo test -p spg-tui --test snapshot -- --nocapture   # print rendered screens
cargo test -p spg-tui --test golden -- --nocapture     # diff screens against the ORIGINAL program (references/golden)
cargo run -p spg --release                        # run (needs 80x25+ terminal)
cargo run -p spg -- --list-ports
```

## Releases and the public repo
- Public at github.com/jenlun/spg-remake. Only `main` and tags are pushed; nothing from `references/` (manual, goldens, INSTMENT.LIB, BASHELP.SEQ, SpG files) may be committed.
- Version: bump `Cargo.toml` and every internal `version = "x.y.z", path = …` dependency (crates/*, tools/*).
- `scripts/release.sh VERSION` tags `vVERSION` and pushes the tag; the Release workflow (`.github/workflows/release.yml`) then builds the universal app and dmg, signs, notarizes and staples it, and creates the GitHub release. Its secrets are listed at the top of the workflow.
- The in-app updater (`spg-tui/src/update.rs`) reads the latest release from the GitHub API and needs its `.dmg` asset, notarized, holding an app signed by team `PPRXWT4D8E` whose CFBundleShortVersionString equals the tag without `v`. A release built ad hoc fails that check and is not installed.
- `scripts/release.sh VERSION --local` builds on this Mac instead. Set `SPG_SIGN_ID` (Developer ID Application identity) and `SPG_NOTARY` (a notarytool keychain profile) to sign and notarize; without them the build is ad hoc.
- `docs/screenshot.png`: `cargo run -p spg-gui --example screenshot -- OUT.ppm KEYS 2 25 SONG`, then `sips -s format png`. Use a song of our own, never a Voyetra demo.

## Testing with instruments
- Never send notes, clock or SysEx to real instruments without asking: Transmit and Single overwrite the synth's memory. Receiving is safe.
- The DOSBox-X `coremidi` MIDI route falls back to destination 0 (a real port) when its named port is missing, so don't use it for tests.
- IAC Driver buses echo what is sent to them back as input; with Thru on, that can loop.

## Phase status
The roadmap is in `docs/plan.md`.

| Phase | Status | Contents |
|---|---|---|
| 0 + 1 | done | Spec, core model, engine, Main, Group/Arrange, Files, Options, Hardware, F1 help |
| 2 | done | View, buffers, Block Moves, H_Multi, Tempo Track window, Play Range (F5), Punch-In, Markers (Shift-F4), Bar Number (F8), Check Bar Sync (Shift-F7) |
| 3 | done | Edit (piano roll, P/L/S edits with Esc-cancel, Ins/Ctrl-WDHQEST note insert, Insert Note Buffer, bar buffers), Note Edit, Step Record (3 modes, MIDI keyboard + damper), MIDI Edit (classes, MIDI line) |
| 4 | done | Transforms: all Normal + MIDI/Tempo transforms (spg-core/transforms.rs), range with S/E offsets, prompt chains with remembered defaults, KEYSIG, SUPER QUANTIZE, Tap-Tempo |
| 5 | done | .SNG import (`spg-io/src/sng.rs`, spec in docs/spec/sng-format.md); exact match with original SpG MIDI exports. DOSBox-X harness in `tools/dosbox/` |
| 8 | started | MIDI Data Analyzer (XSETUP → M; docs/spec/analyzer.md). Universal Librarian: INSTMENT.LIB (read from the Help path; spg-io/instlib.rs, docs/spec/instment-lib.md), Setup + Instrument window, Bank Arranger (Receive, Transmit, Name, Audition, Block-select, bank files as SysEx). Newer instruments as TOML definition files (spg-io/instdef.rs, crates/spg-io/instruments, docs/instruments.md): roland_parts, capture, cc protocols. Not yet tested on the hardware. Open: opening files from Finder (winit `Opened`), the original's bank file format (needs a sample), DX7/TX816 single-voice audition (packed → VCED), JV-1080 rhythm setups |
| 6 | done | Globals: Sync F6 (MIDI clock slave NO SPP / SONG PTR, PPQ convert), Thru map Shift-F9, Config F4, Display Setup Shift-F6, DDL Shift-F10, Metronome Shift-F2 (speaker click via cpal), QWERTY Shift-F1 (records), Notepad F7, Jukebox, Chase F9 |
| 7 | done | Screens match the original 4.11 character for character (golden tests: Main, View, Block, Edit/Note/Step/MIDI, Key Help, Options, Config, Sync, Play Range, Punch-In, Bar Number, Transforms, Super Quantize, Tempo, Display Setup, DDL, Metronome, MIDI Thru, QWERTY, Markers, Files, Notepad, Main, View, Block Moves, Group/Arrange, Edit, Note Edit, Step Record, MIDI Edit, Transforms, Files and window prompts). Menu help '/' '?' (texts read at run time from the user's BASHELP.SEQ, only string numbers in code), mouse (/nm disables) |
