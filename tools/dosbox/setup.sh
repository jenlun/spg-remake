#!/bin/sh
# One-time setup of the DOSBox-X ground-truth harness (needs: brew install dosbox-x nasm).
# Creates c/ (C: drive) and a/ (install disk copy) next to this script, installs
# Sequencer Plus Gold 4.11 from references/spg_411 with the null MIDI driver, and
# builds SCRDUMP.COM (dumps the text screen to LPT1 every ~2 s -> lpt1.txt).
W=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$W/c" "$W/a"
cp "$W/../../references/spg_411/"* "$W/a/"
nasm -f bin -o "$W/c/SCRDUMP.COM" "$W/scrdump.asm"
K=""; for i in $(seq 1 12); do K="$K , , , , enter"; done; for i in $(seq 1 30); do K="$K , , , , , enter"; done
"$W/run.sh" 150 "a:\\vinstall" $K > /dev/null
ls "$W/c/VOYETRA"
