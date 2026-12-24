"""Draws eco.ico (gradient tile with echo waves), no dependencies."""
import math, os, struct, zlib

def rounded(x, y, x0, y0, x1, y1, r):
    cx, cy = min(max(x, x0 + r), x1 - r), min(max(y, y0 + r), y1 - r)
    return (x - cx) ** 2 + (y - cy) ** 2 <= r * r

def color(x, y):  # coordinates in a 64x64 design
    if not rounded(x, y, 2, 2, 62, 62, 17):
        return None
    t = (x + y) / 128
    a, b, k = ((29, 78, 216), (59, 130, 246), t / .52) if t < .52 else ((59, 130, 246), (56, 189, 248), (t - .52) / .48)
    base = tuple(a[i] + (b[i] - a[i]) * k for i in range(3))
    dx, dy = x - 32, y - 32
    d, angle = math.hypot(dx, dy), math.degrees(math.atan2(abs(dy), abs(dx)))
    white = d <= 6.5
    for radius, strength in ((14, 1), (23, .62)):
        cap = min(math.hypot(abs(dx) - radius * math.cos(math.radians(48)), abs(dy) - radius * math.sin(math.radians(48))), 99)
        if (abs(d - radius) <= 2.4 and angle <= 48) or cap <= 2.4:
            return tuple(base[i] + (255 - base[i]) * strength for i in range(3))
    return (255, 255, 255) if white else base

def png(size, samples=4):
    rows = bytearray()
    for py in range(size):
        rows.append(0)
        for px in range(size):
            hits = [color((px + (i + .5) / samples) * 64 / size, (py + (j + .5) / samples) * 64 / size)
                    for i in range(samples) for j in range(samples)]
            solid = [c for c in hits if c]
            rgb = [round(sum(c[i] for c in solid) / len(solid)) if solid else 0 for i in range(3)]
            rows += bytes(rgb + [round(255 * len(solid) / len(hits))])
    def chunk(kind, data):
        return struct.pack('>I', len(data)) + kind + data + struct.pack('>I', zlib.crc32(kind + data))
    return b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', size, size, 8, 6, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(bytes(rows), 9)) + chunk(b'IEND', b'')

sizes = [16, 20, 24, 32, 40, 48, 64, 256]
images = [png(s) for s in sizes]
offset = 6 + 16 * len(sizes)
head = struct.pack('<HHH', 0, 1, len(sizes))
for size, data in zip(sizes, images):
    head += struct.pack('<BBBBHHII', size % 256, size % 256, 0, 0, 1, 32, len(data), offset)
    offset += len(data)
here = os.path.dirname(os.path.abspath(__file__))
open(os.path.join(here, 'eco.ico'), 'wb').write(head + b''.join(images))
open(os.path.join(here, '..', '..', 'docs', 'icon.png'), 'wb').write(images[-1])
