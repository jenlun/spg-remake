import struct, sys
def vlq(n):
    b = [n & 0x7f]; n >>= 7
    while n: b.append(0x80 | (n & 0x7f)); n >>= 7
    return bytes(reversed(b))
def track(evs):
    evs = sorted(evs, key=lambda e: e[0]); out = b''; t = 0
    for tt, data in evs:
        out += vlq(tt - t) + data; t = tt
    out += vlq(0) + b'\xff\x2f\x00'
    return b'MTrk' + struct.pack('>I', len(out)) + out
def note(t, ch, p, v, d, off=64): return [(t, bytes([0x90|ch, p, v])), (t+d, bytes([0x80|ch, p, off]))]
cond = [(0, b'\xff\x51\x03' + (600000).to_bytes(3,'big')),      # 100 bpm
        (0, b'\xff\x58\x04\x04\x02\x18\x08'),                    # 4/4
        (1536, b'\xff\x51\x03' + (400000).to_bytes(3,'big')),    # 150 bpm at bar 3
        (3072, b'\xff\x58\x04\x03\x02\x18\x08')]                 # 3/4 at bar 5
t1 = [(0, b'\xff\x03\x01A'), (0, bytes([0xC0, 5])), (10, bytes([0xB0, 7, 100])), (200, bytes([0xE0, 0x68, 0x47])),
      (300, bytes([0xD0, 50])), (400, bytes([0xA0, 60, 40]))]
t1 += note(0, 0, 60, 100, 96, 30) + note(700, 0, 62, 90, 900) + note(1600, 0, 64, 80, 2000)
t2 = [(0, b'\xff\x03\x10ABCDEFGHIJKLMNOP')] + note(0, 2, 48, 70, 50) + note(3200, 2, 50, 71, 60)
data = b'MThd' + struct.pack('>IHHH', 6, 1, 3, 192) + track(cond) + track(t1) + track(t2)
open(sys.argv[1], 'wb').write(data)
