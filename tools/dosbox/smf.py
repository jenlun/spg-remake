import sys, struct
def vlq(d, i):
    v = 0
    while True:
        b = d[i]; i += 1; v = (v << 7) | (b & 0x7f)
        if b < 0x80: return v, i
def parse(path):
    d = open(path, 'rb').read()
    assert d[:4] == b'MThd'
    fmt, ntr, div = struct.unpack('>HHH', d[8:14])
    i = 14; tracks = []
    while i < len(d):
        cid, ln = d[i:i+4], struct.unpack('>I', d[i+4:i+8])[0]; i += 8
        body = d[i:i+ln]; i += ln
        if cid != b'MTrk': continue
        t = 0; j = 0; run = 0; evs = []; name = ''
        while j < len(body):
            dt, j = vlq(body, j); t += dt
            st = body[j]
            if st == 0xff:
                ty = body[j+1]; ln2, k = vlq(body, j+2); data = body[k:k+ln2]; j = k + ln2
                if ty == 3: name = data.decode('latin1')
                evs.append((t, 'meta', ty, data))
            elif st in (0xf0, 0xf7):
                ln2, k = vlq(body, j+1); evs.append((t, 'sysex', body[k:k+ln2])); j = k + ln2
            else:
                if st & 0x80: run = st; j += 1
                n = 1 if run & 0xf0 in (0xc0, 0xd0) else 2
                evs.append((t, 'midi', run, tuple(body[j:j+n]))); j += n
        tracks.append((name, evs))
    return fmt, div, tracks
def notes(evs):
    on = {}; out = []
    for t, kind, *rest in evs:
        if kind != 'midi': continue
        st, data = rest; c = st & 0xf0; ch = st & 15
        if c == 0x90 and data[1] > 0: on[(ch, data[0])] = (t, data[1])
        elif c in (0x80, 0x90):
            if (ch, data[0]) in on:
                s, v = on.pop((ch, data[0])); out.append((s, data[0], v, t - s, data[1] if c == 0x80 else 64, ch))
    return sorted(out)
if __name__ == '__main__':
    fmt, div, tracks = parse(sys.argv[1])
    print('format', fmt, 'division', div)
    for name, evs in tracks:
        ns = notes(evs)
        other = [e for e in evs if e[1] == 'midi' and e[2] & 0xf0 not in (0x80, 0x90)]
        metas = [(e[0], e[2], e[3][:8]) for e in evs if e[1] == 'meta'][:6]
        print(repr(name), 'notes', len(ns), 'other', len(other), 'metas', metas)
        for n in ns[:int(sys.argv[2]) if len(sys.argv) > 2 else 0]: print('   ', n)
        for o in other[:5]: print('   other', o)
