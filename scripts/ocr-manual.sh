#!/bin/sh
# OCR the scanned SpG manual into references/manual.txt (PDF page markers included).
set -e
PDF="references/sequencer-plus-gold-manual.pdf"
OUT="references/manual.txt"
: > "$OUT"
for p in $(seq 1 295); do
  echo "=== PDF PAGE $p ===" >> "$OUT"
  pdftoppm -r 200 -gray -f "$p" -l "$p" -png "$PDF" | tesseract stdin stdout 2>/dev/null >> "$OUT"
done
echo done
