"""Dessine Dossiers.ico : un dossier clair sur un carré de verre bleu. À relancer seulement pour changer l'icône."""
import math, os, struct, zlib

def boite(x, y, g, h, d, b, r):
    cx, cy, l, t = (g + d) / 2, (h + b) / 2, d - g, b - h
    qx, qy = abs(x - cx) - l / 2 + r, abs(y - cy) - t / 2 + r
    return math.hypot(max(qx, 0), max(qy, 0)) + min(max(qx, qy), 0) - r

def dossier(x, y):
    # L'onglet, le dos, puis le devant.
    return min(boite(x, y, 0.23, 0.29, 0.48, 0.45, 0.035), boite(x, y, 0.23, 0.345, 0.77, 0.71, 0.045))

def point(px, py, n):
    x, y = (px + 0.5) / n, (py + 0.5) / n
    part = lambda d: min(max(0.5 - d * n, 0), 1)
    fond = boite(x, y, 0.03, 0.03, 0.97, 0.97, 0.23)
    a = part(fond)
    if a <= 0:
        return (0, 0, 0, 0)
    haut, bas = (104, 170, 255), (46, 74, 190)
    m = min(max(x * 0.35 + y * 0.75, 0), 1)
    c = [h + (b - h) * m for h, b in zip(haut, bas)]
    reflet = max(0.0, 0.24 * (1 - y / 0.52)) + 0.40 * max(0.0, 1 - abs(fond + 0.018) / 0.018) * (1 - y * 0.7)
    c = [v + (255 - v) * min(reflet, 1) for v in c]
    q = part(dossier(x, y)) * (0.78 if y < 0.43 else 1.0)
    c = [v + (255 - v) * q for v in c]
    return tuple(int(v + 0.5) for v in c) + (int(a * 255 + 0.5),)

def image(n):
    g = 3 if n < 100 else 1
    lignes = b''
    for y in range(n):
        ligne = b'\0'
        for x in range(n):
            p = [point(x * g + i, y * g + j, n * g) for i in range(g) for j in range(g)]
            a = sum(q[3] for q in p)
            ligne += bytes([(sum(q[c] * q[3] for q in p) + a // 2) // a if a else 0 for c in range(3)] + [(a + len(p) // 2) // len(p)])
        lignes += ligne
    bloc = lambda t, d: struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d))
    return b'\x89PNG\r\n\x1a\n' + bloc(b'IHDR', struct.pack('>IIBBBBB', n, n, 8, 6, 0, 0, 0)) + bloc(b'IDAT', zlib.compress(lignes, 9)) + bloc(b'IEND', b'')

tailles = [16, 20, 24, 32, 40, 48, 64, 256]
images = [image(n) for n in tailles]
o, place = struct.pack('<HHH', 0, 1, len(tailles)), 6 + 16 * len(tailles)
for n, i in zip(tailles, images):
    o += struct.pack('<BBBBHHII', n % 256, n % 256, 0, 0, 1, 32, len(i), place)
    place += len(i)
open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'Dossiers.ico'), 'wb').write(o + b''.join(images))
