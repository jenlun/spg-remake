# INSTMENT.LIB (Universal Librarian instrument definitions)

`INSTMENT.LIB` (138,864 bytes, SpG 4.11) defines how the Librarian talks to 144 instruments. Each definition says how to request, receive and send that instrument's SysEx dumps. This page records what has been reverse engineered so far. All values are little-endian.

## File layout (verified)
| Offset | Meaning |
|---|---|
| 0x00 | u16 0x0645: magic / version (the same value starts every record) |
| 0x02 | u16 number of instruments (144) |
| 0x04 | Directory: 144 entries of 27 bytes |
| 0xF34 | Records, back to back in an order of their own (the directory is alphabetical) |

Directory entry (27 bytes):
`[name 17, NUL-padded, CP437][id u16][offset u32][length u16][flags u16]`

- **id:** the instrument number, 1–150. It is repeated in the record.
- **length:** 526 + n × 442, where n = 0–3 extra data blocks.
- **flags:** 0 for most. Seen: 1 (Korg M1/T-series/01W/Matrix-1000), 2 (Roland LA/U series), 4, 5, 6, 7, 99. Not decoded yet.

## Record (verified on YAMAHA DX7/TX, id 13, 526 bytes)
- **Header (0x54 bytes):**
  - u16 0x0645, u16 id, name[17].
  - 0x15: u16 number of data blocks (1).
  - 0x17: u16 header size (0x54).
  - 0x2F: a help reference such as `.B13` (probably a topic in HELP.INS).
- **Data block (0x1BA = 442 bytes each, from 0x54):**
  - parameters (not decoded yet);
  - the block name at +0x5C (`VOICE DATA`);
  - SysEx templates in fixed slots, 0x31 bytes apart, starting at +0x73.
- **Template escape codes** (`FF xx`), meanings guessed from the DX7, whose bulk dump is `F0 43 0n 09 20 00 <4096 data> <checksum> F7`:
  - `FF 00` + byte: the MIDI channel, ORed with the byte. The request `F0 43 FF 00 20 09 F7` becomes `F0 43 2n 09 F7`.
  - `FF 0C`: the data bytes.
  - `FF 0E`: the checksum.
  - `FF 02`: end of the template.
- The last bytes of the record (0x200 on the DX7) hold a small value (0xE9), possibly a checksum. Not decoded yet.

## Block parameters (first readings: DX7, Matrix-1000, D-70)
| Field | DX7 VOICE | Matrix VOICE | Matrix GLOBAL | D-70 PERFORMANCE |
|---|---|---|---|---|
| +0x00 programs per bank | 32 | 100 | 1 | 64 |
| +0x04 | 1 (whole bank in one message?) | 0 | 0 | 0 |
| +0x06 | 1 | 1 | 1 | 5 |
| +0x08 bytes per program (as sent) | 128 | 268 (134 as nibble pairs) | 344 | 241 |
| +0x0A | 1 | 2 (nibble pairs?) | 2 | 1 |
| +0x0C | FFFF | FFFE | FFFF | FFFF |

After the block name: the name position in a program and its length. DX7: 118 and 10 (as in the DX7 voice format). Matrix: 0 and 8.

Template slots per block (Matrix-1000, whose SysEx is documented):
- **slot 0:** dump request, `F0 10 06 04 01 <FF 01 = program number>`.
- **slot 1:** reply header.
- **slot 2:** send header, with `FF 0F` for the data (nibbled?). The DX7 uses `FF 0C`.
- **slot 3:** trailer: `FF 0D`/`FF 0E` for the checksum kind, then `F7`; `FF 0A 04` may be a pause.
- **slot 4/5:** send to the edit buffer for Audition. Matrix opcode 0D is "single patch to edit buffer".

## Verifying against the original
DOSBox-X 2026.12 opens CoreMIDI (`mididevice=coremidi`, `midiconfig` = 0-based destination index), but a test program writing to the MPU-401 (UART command 3F, then bytes to port 330) produced no output on the chosen destination, with either `mpu401=intelligent` or `uart`. `tools/midi-capture` (a virtual destination "SPG Capture"; it can also listen to a source) is ready for when the route works.

Caution: `midiconfig` falls back to destination 0 when an index or name doesn't match. On a machine with real instruments, always send only harmless test data until the route is verified.

## Next steps
1. Decode the block parameters (data size, programs per bank, name position and length in the data) by comparing instruments whose dump formats are known (DX7, Kawai K1/K4, Korg M1, Roland D-50/D-110, Proteus).
2. Decode all template escape codes across the 144 records.
3. Verify in DOSBox: route SpG's MIDI to the host so the requests it sends can be captured, and feed dumps back in for uploads.

## Verified with real instruments (Dec 2026)
- **YAMAHA DX7/TX** with Dexed: our bank was accepted with all 32 names, and Dexed's cartridge came back intact.
- **OBER MATRIX-1000**, over network MIDI:
  - all 100 patches received, names decoded, every checksum (sum of the decoded data, 7 bits) correct;
  - requests must go one at a time, waiting for each reply: a burst lost half of them.
- **ROLAND D-70:**
  - with Rx Exclusive on, the original's RQ1 works with device ID 00 (as the definition gives it; 10 gets no reply);
  - PATCH: all 128 patches with names, in 44 DT1 packets of 256 data bytes (the last 128), every checksum correct. Transmit now uses 256-byte packets too;
  - PERFORMANCE dumps break off part way: once after one message, which hung the D-70 until it was restarted; once after 16 of 64 performances. This is a known SysEx problem with older D-70 firmware. The Librarian keeps the programs that arrived.

## Newer instruments (not in the 1992 library)
Defined in TOML files (`crates/spg-io/instruments/`, format in [docs/instruments.md](../instruments.md)), listed after the original's 144. Users can add their own in `<Librarian path>/Instruments`.

| Instrument | Blocks | Source | Status |
|---|---|---|---|
| ROLAND JV-1080 (`.J80`) | USER PATCH (128), USER PERFORM (32) | owner's manual, MIDI Implementation (model 6Ah) | patches built from the manual's RQ1 example; not yet tried on the unit |
| ROLAND JD-990 (`.J99`) | INTERNAL PATCH (64), INTERNAL PERFORM (16), RHYTHM SETUP | owner's manual App. 49–56 (model 57h) | addresses checked against the manual's examples; not yet tried |
| E-MU PROTEUS 2000 (`.P2K`) | USER BANK 0–3 (128 each) | Proteus family SysEx, as used by the open-source editor prodatum | not yet tried |
| YAMAHA TX816 (`.TX8`) | VOICE DATA (32) | DX7 32-voice bulk format | same format as the verified DX7 |
| NORD LEAD A1, ELEKTRON DIGITAKT / DIGITONE, MOOG SLIM PHATTY | captured SysEx | formats not published | not yet tried |
| MOOG MINITAUR (`.MTR`) | SNAPSHOTS (64) | owner's manual, MIDI CC tables | not yet tried |

- **JV-1080:**
  - device ID 10h + (channel − 1), so channel 1 is unit number 17;
  - 4-byte addresses, user patch n at `11 nn 00 00`: Patch Common (48h bytes, name = first 12) at `00 00`, Patch Tone 1–4 (101h bytes) at `10 00`, `12 00`, `14 00`, `16 00`;
  - user performance n at `10 nn 00 00`: Performance Common (40h bytes) at `00 00`, Parts 1–16 (13h bytes) at `10 00`–`1F 00`;
  - one RQ1 per program covering all its parts.
- **JD-990:**
  - patch I-11…I-88 at `06 nn 00 00`, 486 bytes (Common & Effect 76h, Tones A–D 5Ch each, contiguous); name 16 characters at 0;
  - performance at `05 nn 00 00`, 144 bytes;
  - rhythm setup at `07 00 00 00`, 6524 bytes (Common 3Ah, then 61 notes of 6Ah);
  - the manual asks for at least 25 ms between DT1 messages, so Transmit waits 30 ms.
- **Proteus 2000:**
  - request `F0 18 0F id 55 11 04 nl nm 00 00 F7` (open loop, preset number nl + 128·nm; id = channel − 1, so set Ch to the SysEx ID + 1);
  - a preset comes back as a header (`55 10 01` closed loop / `55 10 03` open loop, preset number at bytes 7–8) and data packets (`55 10 02` / `55 10 04`; the last is shorter than 253 bytes);
  - name: 16 characters at byte 45 of the dump. A packet's checksum (byte before F7) is the 1's complement of the sum of its bytes from offset 9; renaming fixes it;
  - received presets are placed by their number; Transmit rewrites the number to the slot.
- **Roland receive:** a DT1 packet is placed byte by byte at its address, so it doesn't matter how the instrument cuts its reply into packets.
- **Captured SysEx (protocol `capture`):** whatever the instrument sends (or sends for a request), filtered by its manufacturer bytes. A program is one message, or a run starting with a "start" message. Receive puts them in from the highlighted slot (or by program number) and keeps the rest of the bank; it ends when the instrument has been quiet for 4 seconds, or with Enter.
- **Controller snapshots (protocol `cc`):** a program is the values of the listed controllers. Receive records them as they come in, on the line's channel. Audition, Transmit (the highlighted program) and the Setup line (its Prog#) send them; there is no program change.
- Bank files of `capture` and `cc` instruments are JSON (programs by slot, plus names), like GENERIC's.

## The Librarian in SPG (what is built)
- **Where INSTMENT.LIB is read from:** the Help path first (the original wanted it in the program's directory), then the Librarian path, then `~/.config/spg`. Without it, the Instrument window shows "Unable to find INSTMENT.LIB file." and lists only the built-in instruments. Setup and Bank files live in the Librarian path (Config L).
- **Setup (XSETUP):**
  - 32 lines with the fields Instrument, Pt, Ch, Mode, Bank, Prog# and Program. Left/Right selects a field; + - changes it or opens its window.
  - Keys: I (Instrument), B (Banks), P (Programs), D (Delete), L (Link-prog), S (Single), T (Transmit; PAUSE waits for a key), F (Files: `.STP` setups, JSON with instruments by name), A (Bank Arranger), M (MIDI Data Analyzer).
- **Bank Arranger:** Receive, Transmit, Name, Audition, Block-select, Swap / Copy / Erase, Delete, Options, Files.
  - Bank files are SysEx with the instrument's extension; GENERIC / NAMES ONLY banks are JSON, since their names are kept beside the data.
- **Shift-F5 (Program Name window):** from any screen but the Notepad; it uses the setup line on the current track's port and channel.
- **Report (Setup R) and All-print (Files A from the Bank Arranger)** make a PDF in `~/Documents/SPG Remake/Reports`. Config PRINTER is PDF (opened in Preview) or PRINTER (sent with `lpr`), instead of the original's LPT1–COM2. The page layout is our own: the original's could not be captured, since Report needs a bank and DOSBox has no MIDI input to receive one.
- **Bank file format differs from the original's.** SpG 4.11 rejects a raw SysEx file named `.B13` ("This is not a valid BANK : Cannot Load"), so its bank files have their own wrapper. Ours are plain SysEx (GENERIC / NAMES ONLY: JSON). Reading the original's files needs a sample bank file.
- **Not done:** Xchange; the FM voice editor (sound cards only in the original); Open-mem (not needed).
