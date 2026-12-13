# DOSBox-X ground-truth harness

This harness drives the **original** Sequencer Plus Gold 4.11 under DOSBox-X, using scripted keystrokes and text-screen dumps. It's used to:
- reverse engineer `.SNG` files;
- compare screens and prompts with the remake.

| File | Purpose |
|---|---|
| `setup.sh` | One-time install from `references/spg_411` into `c/` (null MIDI driver) |
| `run.sh T "dos cmd" keys...` | Runs a DOS command with AUTOTYPE keys (`,` = pause). Has a hard watchdog kill after T+5 s. The screen is dumped to `lpt1.txt` every ~2 s |
| `runk.sh T "dos cmd" "key spec"` | Like `run.sh`, but the keys are typed by `HARN.COM` (`harn.asm`, build with `nasm -f bin -o c/HARN.COM harn.asm`). It feeds a script from `C:\KEYS.BIN` into the BIOS keyboard buffer, so Shift+F-keys work, which AUTOTYPE cannot do. `keys.py` builds the script; tokens are `a`–`z`, `0`–`9`, `enter esc space tab up down left right pgup pgdn home end ins del f1`–`f10 sf1`–`sf10`, and `wN` waits N ticks (18/s). Start with `w260 esc`: SpG ignores keys while it is starting |
| | HARN dumps the *active* video page (the Notepad draws on its own page). Build with `nasm -DATTR` to dump attribute bytes instead of characters (25 rows × 82 bytes per screen), for checking colours |
| `show.py lpt1.txt` | Prints the distinct captured screens (CP437 mapped to ASCII) |
| `export.sh SONG OUT` | Original SpG: load `SONG.SNG`, save `OUT.MID` (Type 1, All, Ignore, Verbose) |
| `mid2sng.sh NAME OUT` | Original SpG: load `C:\VOYETRA\NAME.MID` (Both), save `SONGS\OUT.SNG` |
| `mkmid.py`, `mkmid2.py` | Build the controlled test MIDI files (`tests/fixtures/TEST*.MID`) |
| `smf.py` | Minimal SMF parser used to compare exports |
| `scrdump.asm` | The screen-dump TSR (hooks INT 08 and prints B800 via INT 17h) |
| `cp437.py lpt1.txt` | Decodes captures with full CP437 box-drawing characters, one screen per block |
| `split_golden.py decoded.txt references/golden` | Splits decoded screens into named golden files for `crates/spg-tui/tests/golden.rs` |

A DOSBox-X window appears while a script runs. SpG is started with `/ega` so the menu area stays inside the 25 dumped rows.
