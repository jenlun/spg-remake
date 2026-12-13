"""keys.py OUT 'spec' : build KEYS.BIN. spec = space-separated tokens; ',' = 0.5 s pause.
Tokens: letters/digits, enter esc space tab up down left right pgup pgdn home end ins del,
f1..f10, sf1..sf10 (Shift+F), c-x (Ctrl+letter), wN (wait N ticks)."""
import sys, struct
SC = {c: s for s, c in enumerate("1234567890", 2)}
SC.update({c: s for s, c in zip(range(0x10, 0x1A), "qwertyuiop")})
SC.update({c: s for s, c in zip(range(0x1E, 0x27), "asdfghjkl")})
SC.update({c: s for s, c in zip(range(0x2C, 0x33), "zxcvbnm")})
NAMED = {"enter": 0x1C0D, "esc": 0x011B, "space": 0x3920, "tab": 0x0F09, "up": 0x4800, "down": 0x5000,
         "left": 0x4B00, "right": 0x4D00, "pgup": 0x4900, "pgdn": 0x5100, "home": 0x4700, "end": 0x4F00,
         "ins": 0x5200, "del": 0x5300, "colon": 0x273A, "dot": 0x342E, "slash": 0x352F, "plus": 0x0D2B, "minus": 0x0C2D, "lbr": 0x1A5B, "rbr": 0x1B5D, "lt": 0x333C, "gt": 0x343E}
for i, ch in enumerate("!@#$%^&*()"):
    NAMED[f"S{(i+1)%10}"] = ((2 + i) << 8) | ord(ch)  # Shift+digit
for i in range(10):
    NAMED[f"f{i+1}"] = (0x3B + i) << 8
    NAMED[f"sf{i+1}"] = (0x54 + i) << 8
out, spec = sys.argv[1], sys.argv[2]
recs = []
delay = 9  # default ticks before each key (~0.5 s)
pending = 0
for tok in spec.split():
    if tok == ",":
        pending += 9; continue
    if tok.startswith("w") and tok[1:].isdigit():
        pending += int(tok[1:]); continue
    if tok.startswith("c-") and len(tok) == 3 and tok[2] in SC:  # Ctrl+letter
        code = (SC[tok[2]] << 8) | (ord(tok[2]) - 96)
    elif tok in NAMED: code = NAMED[tok]
    elif len(tok) == 1 and tok.lower() in SC: code = (SC[tok.lower()] << 8) | ord(tok)
    else: raise SystemExit(f"unknown token {tok}")
    recs.append((delay + pending, code)); pending = 0
open(out, "wb").write(b"".join(struct.pack("<HH", d, c) for d, c in recs))
print(len(recs), "keys")
