# Instrument definition files

The Librarian knows the 144 instruments of the original's `INSTMENT.LIB` (if you have it) and the newer ones built into SPG Remake:
- Roland JV-1080 and JD-990;
- E-mu Proteus 2000;
- Yamaha TX816;
- Nord Lead A1, Elektron Digitakt and Digitone, Moog Slim Phatty;
- Moog Minitaur.

To add another instrument, put a `.toml` file in `~/Documents/SPG Remake/Librarian/Instruments` (the Librarian path in Config, folder `Instruments`). It appears at the end of the Instrument window. If a file can't be read, opening the Instrument window says which and why. The built-in files in [crates/spg-io/instruments](../crates/spg-io/instruments) are examples.

## A file
```toml
name = "YAMAHA TX816"     # up to 17 characters, shown in capitals
ext = ".TX8"              # bank file extension

[[block]]                 # one per kind of data (voices, performances, ...)
name = "VOICE DATA"       # up to 16 characters
protocol = "bulk"
programs = 32
size = 128                # bytes per program as sent
name_at = [118, 10]       # program name: offset and length in a program
request = "F0 43 ch|20 09 F7"
reply = "F0 43 ch 09 20 00"
send = "F0 43 ch 09 20 00 data"
trailer = "csum F7"
```

## Protocols
| protocol | Receive | Transmit |
|---|---|---|
| `bulk` | one `request`; one reply (starting like `reply`) holds the whole bank | `send` with all programs, then `trailer` |
| `per_program` | `request` per program (`prog` is its number), one at a time | `send` + `trailer` per program |
| `roland` | as INSTMENT.LIB's Roland instruments, 3-byte addresses | DT1 packets of 256 bytes |
| `roland_parts` | one RQ1 per program; DT1 replies placed by address | one DT1 per part |
| `capture` | `request` per program if given, else whatever the instrument sends from its front panel | the messages as received |
| `cc` | the controllers that come in on the line's channel | the program's controllers (highlighted program, or the Setup line's Prog#) |

Optional for every block:
- `encoding = 2`: data as nibble pairs, low nibble first (Oberheim);
- `pause = 30`: milliseconds after each message sent (default 20);
- `audition` / `audition_trailer`: a template that sends one program to the edit buffer.

Leave `name_at` out to keep program names beside the data, typed with Name.

## Templates
Words separated by spaces:
- hex bytes (`F0`, `43`);
- `ch`: the MIDI channel 0–15; `ch|20` ORs it with 20h;
- `prog`: the program number;
- `data`: the program data;
- `sum`: 7-bit sum of the decoded data (Oberheim);
- `csum`: 7-bit two's-complement checksum of the data (Yamaha, Roland);
- `addr:3`: a 3-byte Roland address;
- `wait:40`: wait 40 ms.

A trailing `F7` is optional.

## roland_parts
```toml
[block.roland]
model = 0x57              # Roland model ID
device = 0x10             # device ID for channel 1 (default 10h = unit 17)
base = "06 00 00 00"      # address of program 1
step = "00 01 00 00"      # address step to the next program
parts = [                 # each part: address within the program and size;
  { at = "00 00", size = 118 },                      # count repeats it, by stride
  { at = "00 76", size = 92, count = 4 },            # (default: the size)
]
```

## capture
```toml
[block.capture]
accept = "F0 18 0F ?? 55 10"   # only messages starting like this (?? = any byte)
start = ["F0 18 0F ?? 55 10 01", "F0 18 0F ?? 55 10 03"]   # these begin a program
number_at = [7, 0]             # program number at byte 7 (14 bits), first program 0
emu_checksum = true            # fix E-mu packet checksums after renaming
```
Without `start`, every message is one program. Without `number_at`, received programs go in from the highlighted slot on. Receive ends when the instrument has been quiet for 4 seconds, or with Enter.

## cc
```toml
ccs = [3, 12, 13, 74, 71]      # the controllers of a sound, in the order they are sent
```
