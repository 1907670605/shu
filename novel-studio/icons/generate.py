import struct,zlib,math
def chunk(k,b):
 return struct.pack('>I',len(b))+k+b+struct.pack('>I',zlib.crc32(k+b))
for w in [32,64,128,256,512,1024]:
 data=bytearray()
 for j in range(w):
  data.append(0)
  for i in range(w):
   x=i/w;y=j/w
   u=abs(x-.5);v=abs(y-.5)
   inside=math.hypot(max(u-.25,0),max(v-.25,0))<.195
   col=(int(25+27*y),int(65+39*y),int(60+30*y),255 if inside else 0)
   if .04<u<.28 and .39-.065*math.sin(u*6)<y<.69-.065*math.sin(u*6):col=(247,240,212,255)
   if (x-.5)**2+(y-.284)**2<.055**2:col=(236,161,100,255)
   if .02<u<.30 and .741-.065*math.sin(u*6)<y<.768-.065*math.sin(u*6):col=(237,210,162,255)
   data.extend(col)
 name={32:'16x16@2x',64:'32x32@2x',128:'128x128',256:'256x256',512:'512x512',1024:'512x512@2x'}[w]
 open('icons/app.iconset/icon_'+name+'.png','wb').write(b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>2I5B',w,w,8,6,0,0,0))+chunk(b'IDAT',zlib.compress(data))+chunk(b'IEND',b''))
import glob
entries=b''
for f in sorted(glob.glob('icons/app.iconset/*.png')):
 b=open(f,'rb').read()
 size=int.from_bytes(b[16:20],'big')
 entries+={32:b'icp5',64:b'icp6',128:b'ic07',256:b'ic08',512:b'ic09',1024:b'ic10'}[size]+struct.pack('>I',len(b)+8)+b
open('icons/icon.icns','wb').write(b'icns'+struct.pack('>I',len(entries)+8)+entries)
