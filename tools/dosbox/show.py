import sys
d = open(sys.argv[1], 'rb').read()
cp = {0xb3:'|',0xba:'|',0xc4:'-',0xcd:'=',0xda:'+',0xbf:'+',0xc0:'+',0xd9:'+',0xc9:'+',0xbb:'+',0xc8:'+',0xbc:'+',0xdb:'#',0xb0:'.',0xb1:':',0xb2:'#',0xfe:'#',0xfa:'.',0x10:'>',0x11:'<',0x1a:'>',0x1b:'<',0x18:'^',0x19:'v'}
s = ''.join(cp.get(b, chr(b) if 32 <= b < 127 or b in (10,13) else '?') for b in d).replace('\r','')
prev = None
for scr in s.split('=\n'):
    lines = [l.rstrip() for l in scr.split('\n')]
    lines = [l for l in lines if l.strip(' |+=-#?')]
    if lines and lines != prev:
        print('\n'.join(lines)); print('-' * 80)
    prev = lines
