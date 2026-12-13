import struct, sys
sys.path.insert(0, __import__('os').path.dirname(__file__))
from mkmid import track, note
cond = [(0, b'\xff\x51\x03' + (500000).to_bytes(3,'big')),           # 120
        (0, b'\xff\x58\x04\x04\x02\x18\x08'),
        (1536 + 100, b'\xff\x51\x03' + (400000).to_bytes(3,'big')),  # 150 @ bar3+100
        (1536 + 300, b'\xff\x51\x03' + (300000).to_bytes(3,'big')),  # 200 @ bar3+300
        (2304 + 400, b'\xff\x51\x03' + (1000000).to_bytes(3,'big'))] # 60 @ bar4+400
t1 = [(0, b'\xff\x03\x01X'), (500, bytes([0xC0, 9])), (900, bytes([0xC0, 77]))] + note(0, 0, 60, 100, 50) + note(3000, 0, 61, 100, 50)
data = b'MThd' + struct.pack('>IHHH', 6, 1, 2, 192) + track(cond) + track(t1)
open(sys.argv[1], 'wb').write(data)
