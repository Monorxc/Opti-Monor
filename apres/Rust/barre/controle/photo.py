"""photo.py <sortie> <nom>"""
from commun import *
import struct,zlib
g=C.WinDLL('gdi32'); V=C.c_void_p
for n in 'CreateCompatibleDC CreateCompatibleBitmap SelectObject'.split(): getattr(g,n).restype=V
u.GetDC.restype=V; l,h=u.GetSystemMetrics(78),u.GetSystemMetrics(79); d=V(u.GetDC(None)); m=V(g.CreateCompatibleDC(d)); b=V(g.CreateCompatibleBitmap(d,l,h)); g.SelectObject(m,b); g.BitBlt(m,0,0,l,h,d,u.GetSystemMetrics(76),u.GetSystemMetrics(77),0x40CC0020)
i=struct.pack('<IiiHHIIiiII',40,l,-h,1,32,0,0,0,0,0,0); o_=C.create_string_buffer(l*h*4); g.GetDIBits(m,b,0,h,o_,i,0); a=bytearray(o_.raw); r=bytearray(l*h*3); r[0::3]=a[2::4]; r[1::3]=a[1::4]; r[2::3]=a[0::4]
q=lambda t,x: struct.pack('>I',len(x))+t+x+struct.pack('>I',zlib.crc32(t+x))
open(os.path.join(SORTIE,sys.argv[2]+'.png'),'wb').write(b'\x89PNG\r\n\x1a\n'+q(b'IHDR',struct.pack('>IIBBBBB',l,h,8,2,0,0,0))+q(b'IDAT',zlib.compress(b''.join(b'\0'+bytes(r[y*l*3:(y+1)*l*3]) for y in range(h)),6))+q(b'IEND',b''))
