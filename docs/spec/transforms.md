# Transforms, Key Signature, Super-Quantize, Tap Tempo

Source: printed pp. 95–127 (PDF 108–140).

## Procedure
1. Press `X` in View to open NORMAL TRANSFORMS. `PgDn` switches to MIDI/TEMPO TRANSFORMS and `PgUp` switches back.
2. Highlight a transform and press `Enter`. A one-line description of the highlighted transform is shown in the menu area.
3. Select a rectangle of tracks × bars with the cursor:
   - `R` resets the selection to the cursor.
   - `K` keeps the previous range.
   - `S` sets a start offset in quarters:clicks inside the first bar; `E` sets an end offset inside the last bar. Both offsets are kept for the next transform.
4. Press `Enter`, answer the prompts, then press `Enter` to execute.

Notes:
- Each prompt remembers its last value.
- Split, Merge and ReBar work on a single track only.
- Transforms change the data permanently.

The transform windows also have a menu: `KEYSIG` (`K`) and `SUPER_QUANTIZE` (`S`).

### NORMAL TRANSFORMS window
| TIME | PITCH | VELOCITY | SPLIT | RANDOM/MISC |
|---|---|---|---|---|
| Quantize | Transpose | Set | Pitch | Pitch |
| Super-Quant | Harmonic-Xsp | Adjust | Quantize | Start Time |
| Quant-Dur | Inversion | Crescendo | Velocity | Velocity |
| Set-Dur | Harmonic-Inv | Set-NoteOff | Duration | Duration |
| Adjust-Dur | Map | Adjust-NoteOff | Modulus | Merge |
| Retrograde | | CompEx | | Track ReBar |
| Offset | | | | Range ReBar |
| CompEx | | | | |

### MIDI/TEMPO TRANSFORMS window
| TIME | VALUE | INS/DEL | TEMPO |
|---|---|---|---|
| Retrograde | Scale | Fill | Accelerando |
| Offset | Shift | Crescendo | Scale |
| CompEx | Invert | Thin | Shift |
| | Map | Elim-Dupes | Thin |
| | Map-Programs | | Elim-Dupes |
| | | | Tap-Tempo |

## Normal transforms

### Time
- **Quantize**
  - Prompts: unit, then percentage (0–100).
  - Each note moves pct × its distance to the nearest grid point. Example at 50%: a note 24 clicks off moves 12; a note 8 clicks off moves 4.
  - Non-note events are not moved.
  - If two or more notes of the same pitch end up with the same start, only one is kept.
- **Quant-Dur**
  - Prompts: unit, then percentage.
  - Moves each note's duration toward the nearest unit multiple.
- **Set-Dur**
  - Prompt: duration in quarters:clicks.
- **Adjust-Dur**
  - Prompt: ± quarters:clicks.
  - A note never extends past the end of the track.
  - A note is cut short where the next note of the same pitch starts.
  - The minimum length is 1 click; notes are never deleted.
- **Retrograde**
  - Option: normal (reverses start and end times), or Start Times Only.
  - Normal: new_start = rs + re − old_end.
  - Start Times Only: new_start = rs + re − old_start, with the duration kept.
- **Offset**
  - Prompt: ± quarters:clicks.
  - Prompt: "Offset MIDI data too?"
- **CompEx** (time)
  - Prompt: ratio n/o, each part 1–4000. Spacing is scaled from the range start.
  - Prompt: "Do you want to compex the note durations?"
  - Prompt: "Do you want to compex the MIDI too?"

### Pitch
- **Transpose**
  - Prompts: octaves, semitones, then Up/Down.
- **Harmonic-Xsp**
  - Uses the KEYSIG key.
  - Notes in the scale move by scale degrees. Notes outside it move chromatically.
- **Inversion**
  - Prompt: axis as NOTE:OCTAVE.
  - new = 2·axis − old.
- **Harmonic-Inv**
  - Inversion that stays in the key.
- **Map**
  - Prompts: From and To, each as NOTE:OCTAVE.

### Velocity
- **Set**
  - Prompt: velocity, 1–127.
- **Adjust**
  - Prompt: change, −126..127.
  - The result is clamped to 1..127.
- **Crescendo**
  - Prompts: start and end, each −127..127, then "Do you want to keep velocities relative?"
  - N: each velocity is replaced by a linear interpolation, by note position.
  - Y: the interpolated value is added to each velocity.
  - Results ≤ 0 do not sound; clamp them to 1.
- **Set-NoteOff** and **Adjust-NoteOff**
  - Same as Set and Adjust, applied to off-velocity.
- **CompEx** (velocity)
  - Prompt: ratio n/o.
  - new = avg + (v − avg)·n/o, clamped.

### Split (single track; matching notes move to a destination track)
- **Pitch**
  - Prompts: destination, low, high. The bounds are inclusive.
- **Quantize**
  - Prompts: destination, unit, tolerance %.
  - Notes within the tolerance of the grid move.
  - Swing recipe:
    1. Quantize to 16ths.
    2. Split-quantize at 8ths with a tolerance of 1–2%.
    3. Offset the original track by 12 clicks.
- **Velocity**
  - Prompts: destination, low, high.
- **Duration**
  - Prompts: destination, cutoff in quarters:clicks.
  - Notes that long or longer move.
- **Modulus**
  - Prompts: destination, first note, N.
  - Every Nth note moves, starting with the first. Example: first = 2, N = 5 moves notes 2, 7, 12, …

### Random/Misc
- **Random Pitch, Start Time, Velocity, Duration**
  - Prompt: "degree of randomness (1 - 100)".
  - Random Pitch stays in the KEYSIG key.
- **Merge**
  - Prompt: source track.
  - The source is copied into the current track. Overlapping notes are truncated. Anything past the end of the destination is dropped.
- **Track ReBar**
  - Prompt: another track.
  - Copies that track's time signatures without changing the timing.
- **Range ReBar**
  - Gives a range a new time signature without changing the timing. Example: 4/4 becomes 3/4 + 1/4.

## MIDI/Tempo transforms
Most of these first ask for the event class, then the controller number if the class is controller.
- **Time**
  - Retrograde (event order).
  - Offset (± quarters:clicks).
  - CompEx (n/o).
- **Value**
  - **Scale**: n/o.
  - **Shift**: ±127; bender ±8191.
  - **Invert**: max − value.
  - **Map**: from one class/controller to another class/controller.
  - **Map-Programs**: from program number to program number.
- **Ins/Del**
  - **Fill**, prompts in order:
    1. class
    2. controller number
    3. start value
    4. end value
    5. events per beat (0–192)
    6. curvature (−100..100)

    Curvature 0 is linear. Positive curvature eases in (slow start, steep end); negative eases out.
  - **Crescendo**: a Fill on CC7 with curvature 0 and 8 events per beat. Prompts: start volume, end volume.
  - **Thin**: prompt for max events per beat (n). The minimum gap is PPQ/n; when two events are closer, the second is deleted. Events with value 0 are never deleted. n = 0 deletes all events.
  - **Elim-Dupes**: drops repeated events of the same class and type that have the same value.
- **Tempo** (acts on T events)
  - **Accelerando**: prompts start tempo (16–255), end tempo, events per beat, curvature.
  - **Scale**: n/o.
  - **Shift**: ±239.
  - **Thin**, **Elim-Dupes**.
  - **Tap-Tempo**: see below.

## Key Signature Window (K from the transform windows)
- Roots: C, C#, D, D#, E, F, F#, G, G#, A, A#, B. `Accidentals` toggles sharps and flats.
- Modes and their steps:

  | Mode | Steps |
  |---|---|
  | Major | 2212221 |
  | Dorian | 2122212 |
  | Phrygian | 1222122 |
  | Lydian | 2221221 |
  | Mixolydian | 2212212 |
  | Minor | 2122122 |
  | Lochrian | 1221222 |

- Highlight a root and press Enter, then a mode and press Enter.
- The key is saved in the song.

## Super-Quantize (S from the transform windows)
```
┌──────────────── SUPER QUANTIZE ─────────────────┐
│ Interval        [16th]   Preserve duration  YES │
│ Swing             50%    Sensitivity       100% │
│ Grid offset         0    Sens mode       NORMAL │
│ Quant Strength   100%                           │
│        Tuples   1 in the space of   1           │
└─────────────────────────────────────────────────┘
Super Quantize Menu: Interval Mode Offset PresDur Q-Strength Reset Sensitivity Tuples XSwing
```

| Field | Values and behaviour |
|---|---|
| Interval | 4th, 4T, 8th, 8T, 16th, 16T, 32th, 32T, 64th, 64T |
| Swing | 1–99%. 50 = no swing. Moves the 2nd, 4th, … grid points: pos = prev + 2·spacing·swing% |
| Grid offset | ±9999 clicks |
| Q-Strength | 0–100% |
| PresDur | YES moves the whole note. NO moves only the start and keeps the end |
| Sensitivity | 0–100%. The window around each grid point is ±(sens·spacing/2) |
| Sens mode | NORMAL quantizes notes inside the window; OUTSIDE quantizes notes outside it |
| Tuples | N in the space of M. Spacing = interval·M/N, which can be fractional. Example: 5 in 1 quarter at 192 PPQ = 38.4 clicks |
| Reset | Restores the defaults |

The settings are saved in CONFIG.

## Tap-Tempo
1. The source track is played freely, with no metronome.
2. The reference track has exactly one note per beat.
3. Highlight Tap-Tempo, select the source track's range, then enter the reference track number.

Result:
- Tap i at real tick t_i maps to beat i (i·PPQ).
- Source events in [t_i, t_{i+1}) are remapped linearly into that beat.
- A tempo event is written on every beat of the reference track so that playback timing is unchanged.
- Making the reference track the tempo track (Options) gives back the original feel.
