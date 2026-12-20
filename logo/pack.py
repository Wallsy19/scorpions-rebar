"""Packs logo/scorpion.webp into src/logo.bin, the picture the program shows beside its text.

The program has no image decoder of its own beyond this: 1440 x 1440 pixels (a 2K screen's
height), 64 colours, each row of colour numbers run-length coded. Run it again only when the logo
changes; it needs Pillow (pip install pillow), the program does not.

src/logo.bin:
    width, height   2 bytes each, little-endian
    colours         1 byte: n
    palette         n x 3 bytes: red, green, blue
    pixels          left to right, top to bottom, as colour numbers, in runs:
                    a byte b below 128: the next byte, b + 1 times;
                    a byte b of 128 or more: the next b - 127 bytes as they are.
"""

import pathlib
import sys

from PIL import Image

SIZE = 1440
COLOURS = 64
here = pathlib.Path(__file__).resolve().parent
source = here / "scorpion.webp"
target = here.parent / "src" / "logo.bin"

picture = Image.open(source).convert("RGB").resize((SIZE, SIZE), Image.Resampling.LANCZOS)
# The background must be black exactly, or the logo shows as a square on the black screen.
pixels = picture.load()
for y in range(SIZE):
    for x in range(SIZE):
        r, g, b = pixels[x, y]
        if max(r, g, b) < 14:
            pixels[x, y] = (0, 0, 0)
quantized = picture.quantize(colors=COLOURS, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)
palette = quantized.getpalette()[: COLOURS * 3]
n = len(palette) // 3
darkest = min(range(n), key=lambda i: sum(palette[3 * i : 3 * i + 3]))
palette[3 * darkest : 3 * darkest + 3] = [0, 0, 0]
numbers = quantized.tobytes()


def runs(data: bytes) -> bytes:
    out = bytearray()
    i = 0
    while i < len(data):
        j = i
        while j + 1 < len(data) and data[j + 1] == data[i] and j - i < 127:
            j += 1
        if j > i:
            out += bytes([j - i, data[i]])
            i = j + 1
            continue
        k = i
        while k < len(data) and k - i < 128 and not (k + 1 < len(data) and data[k + 1] == data[k]):
            k += 1
        out += bytes([127 + k - i]) + data[i:k]
        i = k
    return bytes(out)


def unruns(data: bytes, count: int) -> bytes:
    out = bytearray()
    i = 0
    while i < len(data):
        b = data[i]
        if b < 128:
            out += bytes([data[i + 1]]) * (b + 1)
            i += 2
        else:
            out += data[i + 1 : i + b - 126]
            i += b - 126
    assert len(out) == count
    return bytes(out)


packed = runs(numbers)
assert unruns(packed, SIZE * SIZE) == numbers
head = SIZE.to_bytes(2, "little") * 2 + bytes([n]) + bytes(palette)
target.write_bytes(head + packed)
print(f"{target}: {SIZE} x {SIZE}, {n} colours, {len(head) + len(packed)} bytes", file=sys.stderr)
