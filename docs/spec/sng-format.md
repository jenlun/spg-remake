# .SNG format (Sequencer Plus Gold 4.x)

This format was reverse engineered in December 2026. The ground truth came from the original SpG 4.11 running in DOSBox-X (see `tools/dosbox/`):
- The demo songs were exported to Standard MIDI Files by the original program.
- Controlled songs were made by importing known MIDI files into SpG and saving them as `.SNG`. These are the test fixtures in `crates/spg-io/tests/fixtures`.

The importer (`crates/spg-io/src/sng.rs`) reproduces the original's MIDI exports **note for note, with track names**: for MINUETG, MAPLERAG and TAPTUTOR, and for 47 real-world songs (41 in this format, 6 in the older one; `references/my-vspg-songs`, with exports in its `mid/` folder).

## Overall layout
All values are little-endian.
1. A **fixed header** of about 0xD8 bytes.
2. **64 track records** at 0xD8, 14 bytes each.
3. A **variable area**: the Notepad text at 0x12B2, then the markers. Its length depends on the text, so it shifts everything after it.
4. The **block table**, right after the markers: 14-byte entries, ending with an all-zero entry (not always: see below).
5. The **heap image**. It starts at `table_start + 0x201`, and a block at segment `seg` lies at `heap_base + (seg − first_table_seg) × 16`.

## Header
| Offset | Meaning |
|---|---|
| 0x00 | Magic `EF 03` (0x03EF) |
| 0x08 | Number of tracks (or highest track) |
| 0x0A | Segment of the first block's header |
| 0x10 | Song tempo (BPM) |
| 0x16 | Current track (0-based) *(verified)* |
| 0x1C / 0x1E | Default time signature: numerator / denominator |
| 0x28 | PPQ flag: 1 = 96 PPQ, 0 = 192 |
| 0x2E | Tempo track (0-based); 0xFFFF = none |
| 0x68–0x77 | Metronome block: Hz 1569/523, notes 67/60, velocity 90/64, ms 60/40 |
| 0xD6 | Number of track slots (64) |

## Track record (14 bytes, 64 of them at 0xD8)
`[id u16][quant][group][transpose i16][flags][00][offset i16][port−1][program][vol][pan]`

All fields were verified by changing one field at a time in the original and saving (`references/sng_probe/M0–M4.SNG`, made with `tools/dosbox/runk.sh`).

| Byte | Field |
|---|---|
| 0–1 | **id**: the track's object in the block table (0 = empty track) |
| 2 | **quant**: 0 = `---`, else the 1-based position in the original's + order: 64t 64 32t 32 16t 16 8t 8 4t 4 |
| 3 | **group**: 0xFF = none, 0..25 = A..Z |
| 4–5 | **transpose**: signed semitones (13 = `1: 1↑`, −1 = `0: 1↓`) |
| 6 | **flags**: bits 0–3 channel − 1; bit 4 Vol is velocity scaling (set for new tracks), clear = CC7 volume; bit 5 Mute; bit 7 Loop |
| 7 | always 0 so far |
| 8–9 | **offset**: signed clicks |
| 10 | **port − 1** |
| 11 | **program**: 0xFF = none |
| 12 | **vol**: 0x80 = none; signed (velocity scaling) or 0..127 (CC7) |
| 13 | **pan**: 0x80 = none, else value + 64 |

## Notepad (23 lines at 0x12B2)
Each line is `[len u16][text][00]`, so an empty line is `00 00 00`. All 23 lines are always stored, and the last one ends exactly where the markers begin. Verified by typing "I AM TESTING" and "LINE TWO" into the original's Notepad (`references/sng_probe/M5.SNG`): the file grew by 20 bytes, the text of the two lines. TAPTUTOR stores 10 "Copyright (C) 1991 by Voyetra Technologies" lines. The text is CP437.

## Markers (10 × 34 bytes, ending just before the block table)
`[name 21][bar u16][quarter u16][click u16][SMPTE hh mm ss ff sub][follow][used]`

- Bar, quarter and click are 1-based. The original shows them as `5:02:010`; `1:01:001` is the song start.
- follow: 1 = SMPTE, 0 = BARS.
- The SMPTE time is stored as last calculated. It is not updated when the position changes; R (Recalculate) does that.
- The last byte of marker 10 is shared with the block table (it is the name-length byte of the entry "before" the first one; see below).

## Measure buffers
Buffers are type-4 objects in the block table. The index is the buffer number (0–9), and 10 is Temp. Their layout is the same as a track object: a 32-byte header holding the name ("Buffer 1", "Buffer 10"), then bars. This was verified in the original: MINUETG's buffer 1 inserts 1 bar and Temp inserts 24 bars. With them included, the Main screen's Mem matches (298976).

Type-3 objects are tracks, just as type 11 is. MINUETG stores its tracks 5–7 and 9–11 as type 3.

## Block table entry (14 bytes)
`[id u16][seg u16][len u16][seg−2 u16][type u16][index u16][level][name_len << 2]`

The importer counts entries from the byte *before* the id (so `table_start` is the last marker byte); either way, an entry's last byte is the object's **name length × 4** (bits 0–1 unused so far). Verified by renaming tracks in the original to "AB", "ABCD" and "X" (8, 16, 4; a full 20-character name gives 80). This is needed: names are not cleared when they get shorter, so the stored bytes of "bas" typed over "track just recorded" are `basck just recorded`.

- The table area is **not cleared** between songs. Some saved tables have no all-zero entry and run into stale bytes, often old entries from a song loaded earlier in the session (FUNKY and TECHNO share the same stale entries). Read until the zero entry or the first entry that doesn't look valid, and never past the table area (0x201 bytes). Stale entries can point outside the file.
- Types seen: 3 and 11 tracks, 4 buffers, 5, 6 (terminators / free), 10 (unknown, 52 bytes).

- An object (track, buffer, …) can have several entries with the same id.
- The first entry with `seg ≠ seg−2field` gives the object's location.
- Entries where `seg == seg−2field` (type 6) are chain terminators or free blocks.
- `len` is not the exact stored length. Objects end at the `C8` terminator.

## Track object
1. **32-byte header**:
   - name: 20 bytes, space-padded or NUL-terminated;
   - 12 bytes of stale memory, which can be ignored.
2. **Bars**, one after another, until a byte with top bits `11` (the terminator `C8`).

Note on names: the file can hold stale characters after a shortened name ("Piano Bass Clefef", "Tempo Track6"). The original program displays the correct name, so it gets the length from somewhere we haven't found. The importer cuts at NUL or the first non-printable byte.

### Bar header (5 bytes)
`[0x90][payload length u16][(numerator−1)<<3 | barlen bits 8..10][barlen low]`

- `barlen` is the bar length in clicks, so the denominator = 4 · PPQ · numerator / barlen.
- Every track stores the bar meters itself; for example, a meter change imported from MIDI is written into all tracks.

### Records in the payload
**Note (6 bytes)** — first byte has top bits 00:
`[start bits 8..10 <<3 | dur bits 8..10][dur low][pitch | 0x80 = continued][vel | 0x80 = ties into next bar][start low][off-velocity]`

- Start times are relative to the bar.
- A part that ties into the next bar lasts up to the bar line. The stored length can be a click short; the original's exports use the bar line.
- A note that starts while the same pitch is still sounding is dropped (the earlier note wins). Seen in a real song with a doubled recording; the original's export drops it.
- A note that crosses a bar line is split:
  - the part in the earlier bar sets bit 7 of the velocity byte;
  - the next bar starts with a continuation record (bit 7 of the pitch byte set) carrying the remaining duration.
- Join the parts to get the full note.

**MIDI event (5 bytes)** — first byte has top bits 01:
`[0x40 | data-byte count <<3 | start bits 8..10][start low][status][data1][data2]`

- Seen: B0 controller, C0 program, D0 channel aftertouch, A0 key aftertouch, E0 bend (LSB, MSB).
- The channel nibble of the status is ignored; the track's channel applies.
- Unused data bytes contain stale memory.

**Tempo (5 bytes)** — first byte has top bits 11, seen as `C9`:
`[C9][bpm][00][start low][0x08 | start bits 8..10]`

- These appear in the tempo / "Tempo & Meter" track.
- The initial tempo is stored in header 0x10.

## Older format (`EB 03`, 96 PPQ)
Six of the real-world songs use magic 0x03EB. SpG 4.11 loads them and asks "Do you want to update song to 192 PPQ? (Old songs were always recorded at 96 PPQ)". Differences:
- PPQ is always 96. Tempo at 0x10 and the default meter at 0x1C / 0x1E, as in the newer format.
- The 64 track records are at **0x54** (same 14-byte layout). Program, Vol and Pan bytes are unused.
- **Programs are per MIDI channel**: 16 × 8 bytes at **0x41A**, the program in the first byte. Every track shows the program of its channel.
- The block table is at **0x49A** (its id); the heap starts 0x201 bytes after it, as in the newer format. Track objects and bar data are the same.
- No notepad and no markers.

## Not imported yet
- Librarian setup.
