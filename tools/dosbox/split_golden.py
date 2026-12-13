"""Split decoded screen captures (cp437.py output) into references/golden/<screen>_<menu>.txt."""
import re, sys
txt = open(sys.argv[1]).read()
out = sys.argv[2]
seen = {}
for s in [s.strip('\n') for s in txt.split('@' * 80) if s.strip()]:
    L = s.split('\n')
    top = re.sub(r'[^A-Za-z /-]', '', L[0]).strip()
    menu = ''
    for l in L:
        m = re.search(r'[╠╟]═* ([A-Za-z /-]+?) ═*[╣╢]', l)
        if m:
            menu = m.group(1)
    win = ''
    for l in L[1:]:
        m = re.search(r'[╔┌][═─]+ ([A-Z][A-Z /-]+[A-Z]) [═─]+[╗┐]', l)
        if m:
            win = m.group(1)
            break
    name = re.sub('_+', '_', (top + '_' + (win or menu)).replace(' ', '_').replace('/', '').lower())
    if name not in seen:
        seen[name] = 1
        open(f'{out}/{name}.txt', 'w').write(s + '\n')
print('\n'.join(sorted(seen)))
