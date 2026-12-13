import sys
# Full CP437 -> Unicode (control range shows the classic glyphs)
low = "\u0000☺☻♥♦♣♠•◘○◙♂♀♪♫☼►◄↕‼¶§▬↨↑↓→←∟↔▲▼"
high = ("ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀"
        "αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u00a0")
def ch(b):
    if b < 32: return low[b] if b else ' '
    if b < 127: return chr(b)
    if b == 127: return '⌂'
    return high[b - 128]
d = open(sys.argv[1], 'rb').read()
lines = d.split(b'\r\n')
out = []
for l in lines:
    if l.startswith(b'='): out.append('=' * 80); continue
    out.append(''.join(ch(b) for b in l).rstrip())
screens = '\n'.join(out).split('=' * 80)
prev = None
for s in screens:
    s = s.strip('\n')
    if s and s != prev and '║' in s:
        print(s); print('@' * 80)
    prev = s
