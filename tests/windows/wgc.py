# A .wgc of computers, each its own team, and an observer after them:
#   wgc.py <out> <speed> <map> <race>,<race>... [easy|normal|hard]
# races: human, orc, nightelf, undead, random (a computer a slot from 0).
import struct, sys

out, speed, map_ = sys.argv[1], int(sys.argv[2]), sys.argv[3]
races = {'human': 1, 'orc': 2, 'nightelf': 4, 'undead': 8, 'random': 0x20}
level = {'easy': 0, 'normal': 1, 'hard': 2}[sys.argv[5] if len(sys.argv) > 5 else 'normal']
names = sys.argv[4].split(',') if len(sys.argv) > 4 else ['human', 'orc']
# slot, team, race, color, handicap, flags (0 a computer, 3 an observer), difficulty
players = [(i, i, races[r], i, 100, 0, level) for i, r in enumerate(names)]
players.append((len(names), 0, 1, 0, 100, 3, 1))
b = struct.pack('<3I', 1, 0, speed) + map_.encode() + b'\0' + struct.pack('<I', len(players))
for p in players:
    b += struct.pack('<7I', *p) + b'\0'
open(out, 'wb').write(b)
