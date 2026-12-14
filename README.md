# SPG Remake

[![CI](https://github.com/jenlun/spg-remake/actions/workflows/ci.yml/badge.svg)](https://github.com/jenlun/spg-remake/actions/workflows/ci.yml)
[![Release](https://github.com/jenlun/spg-remake/actions/workflows/release.yml/badge.svg)](https://github.com/jenlun/spg-remake/actions/workflows/release.yml)
[![Latest release](https://img.shields.io/github/v/release/jenlun/spg-remake)](https://github.com/jenlun/spg-remake/releases/latest)

A keyboard-driven MIDI sequencer for macOS. It recreates the screens, menus and key commands of Voyetra's DOS classic **Sequencer Plus Gold 4.x**, character for character, and runs on CoreMIDI with every MIDI interface the Mac can see.

> **Unofficial.** SPG Remake is an independent remake, written from scratch in Rust. It is not affiliated with, or endorsed by, Voyetra or its successors. "Sequencer Plus Gold" and "Voyetra" are trademarks of their respective owners. No code, text or data from the original program is included.

![The View screen, with a seven-track song](docs/screenshot.png)

## What's in it
- **Sequencer:** Main, View, Edit (piano roll), Note Edit, Step Record, MIDI Edit, Group/Arrange, Punch-In, Play Range, Markers, Tempo track, Transforms (Quantize, Super Quantize, Keysig and the rest), Jukebox, Notepad.
- **Files:** native `.SPG` songs, Standard MIDI Files (load and save), and import of original `.SNG` songs.
- **Globals:** MIDI clock and Song Position Pointer sync (send and follow), MIDI Thru map, Metronome (MIDI or Mac speaker), DDL calculator, QWERTY keyboard input, Chase.
- **MIDI Data Analyzer** and the **Universal Librarian:** receive, edit and send SysEx banks, set up instruments, and print program lists as PDF.

## Install
1. Download `SPG-Remake-<version>.dmg` from [Releases](../../releases).
2. Open it and drag **SPG Remake** to Applications.

On first start it creates `~/Documents/SPG Remake/` with folders for Songs, MIDI Files, Librarian, Analyzer, Notes and Original Files. Printed reports go to `Reports` there.

### Files from the original (optional)
If you own Sequencer Plus Gold 4.x, copy two files from its folder into `~/Documents/SPG Remake/Original Files`:
- `BASHELP.SEQ`: the menu help texts (`/` and `?` in any menu);
- `INSTMENT.LIB`: the Librarian's 144 instrument definitions.

SPG Remake works without them. The Librarian then lists only its built-in instruments.

### Newer instruments
Besides the original's list, the Librarian knows the Roland JV-1080 and JD-990, E-mu Proteus 2000, Yamaha TX816, Nord Lead A1, Elektron Digitakt and Digitone, and Moog Slim Phatty and Minitaur. You can add your own instruments as small text files: see [docs/instruments.md](docs/instruments.md).

## Using it
The [manual](docs/manual.md) covers every screen, window and key. In short:
- **F1** shows the function keys. Menu commands are the capitalised first letters, as in the original.
- **F3, then H** (Hardware Configuration): map ports 1–16 to any CoreMIDI destination, or to the virtual "SPG Out" port.
- **F4** (Configuration): folders, file display, and the PDF/printer setting.
- **Mac keys:** Option works as Alt. The Help key, or Ctrl-N, works as Ins. Fn+arrows give Home/End/PgUp/PgDn. Cmd-Q asks before quitting, and Ctrl-Cmd-F toggles full screen.
- Make the window taller to see more tracks and pitches (like SpG's 43/50-line modes).
- For SpG's Ctrl+arrow keys, turn off Mission Control's Ctrl+←/→ shortcuts in System Settings → Keyboard → Keyboard Shortcuts.

### In a terminal
The same program runs in a terminal (80×25 or larger) when started from one:
```
"/Applications/SPG Remake.app/Contents/MacOS/spg-remake" --tty [SONG]
```
See [docs/iterm2-setup.md](docs/iterm2-setup.md) for the key settings a terminal needs.

## Building from source
```
cargo run -p spg --release            # starts in the terminal; --window opens its own window
cargo test
scripts/make-app.sh                   # dist/SPG Remake.app and a .dmg (universal)
```
To build the universal app you need Rust with both macOS targets: `rustup target add x86_64-apple-darwin`. `scripts/make-app.sh` explains how to sign and notarize.

The specification, taken from the original manual, is in [docs/spec](docs/spec). [CLAUDE.md](CLAUDE.md) describes the code layout and conventions.

### Checking against the original
Some tests compare screens with captures from the original program (`references/golden`), and some read files from an original installation (`references/installed`). Neither is in this repository. These tests are skipped when the files are missing. [tools/dosbox](tools/dosbox) drives your own copy of SpG 4.11 in DOSBox-X to make them.

## Licence
MIT, see [LICENSE](LICENSE). The window uses the PxPlus IBM VGA 8×16 font from [The Ultimate Oldschool PC Font Pack](https://int10h.org/oldschool-pc-fonts/) by VileR, under CC BY-SA 4.0; see [THIRD-PARTY.md](THIRD-PARTY.md).
