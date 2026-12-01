# A .wgc: two computers (human, orc) and an observer: wgc.py <out> <speed> <map>
import struct, sys
out,speed,mp=sys.argv[1],int(sys.argv[2]),sys.argv[3]
players=[(0,0,1,0,100,0,1,""),(1,1,2,1,100,0,1,""),(2,0,1,0,100,3,1,"")]
b=struct.pack('<3I',1,0,speed)+mp.encode()+b'\0'+struct.pack('<I',len(players))
for p in players: b+=struct.pack('<7I',*p[:7])+p[7].encode()+b'\0'
open(out,'wb').write(b)
