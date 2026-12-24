"""Exits with 0 if a screenshot of the example shows the mannequin.

It needs only the standard library, because CI images do not agree on packages.
"""

import struct
import sys
import zlib


def read_png(path):
    """Returns the width, height, bytes per pixel and unfiltered rows of an 8-bit PNG."""
    with open(path, "rb") as file:
        data = file.read()
    assert data[:8] == b"\x89PNG\r\n\x1a\n", "not a PNG"
    at, compressed = 8, b""
    while at < len(data):
        (length,), kind = struct.unpack(">I", data[at : at + 4]), data[at + 4 : at + 8]
        chunk = data[at + 8 : at + 8 + length]
        if kind == b"IHDR":
            width, height, depth, color, _, _, interlace = struct.unpack(">IIBBBBB", chunk)
        elif kind == b"IDAT":
            compressed += chunk
        at += length + 12
    assert color in (2, 6) and depth in (8, 16) and interlace == 0, "unsupported PNG"
    size = (3 if color == 2 else 4) * depth // 8
    raw, stride, rows, previous = zlib.decompress(compressed), width * size, [], None
    for y in range(height):
        start = y * (stride + 1)
        kind, row = raw[start], bytearray(raw[start + 1 : start + 1 + stride])
        above = previous or bytes(stride)
        for x in range(stride):
            left = row[x - size] if x >= size else 0
            up = above[x]
            corner = above[x - size] if x >= size else 0
            if kind == 1:
                row[x] = (row[x] + left) & 255
            elif kind == 2:
                row[x] = (row[x] + up) & 255
            elif kind == 3:
                row[x] = (row[x] + (left + up) // 2) & 255
            elif kind == 4:
                estimate = left + up - corner
                near = min((left, up, corner), key=lambda v: abs(estimate - v))
                row[x] = (row[x] + near) & 255
        rows.append(row)
        previous = row
    return width, height, size, rows


def is_skin(r, g, b):
    return r > 70 and r > g * 1.2 and g > b


def main(path):
    width, height, size, rows = read_png(path)
    step = size // (3 if size in (3, 6) else 4)
    samples = [
        is_skin(rows[y][x * size], rows[y][x * size + step], rows[y][x * size + 2 * step])
        for y in range(height // 4, height * 3 // 4, 8)
        for x in range(width // 4, width * 3 // 4, 8)
    ]
    share = sum(samples) / len(samples)
    print(f"{path}: {share:.0%} of the center is skin")
    return 0 if share > 0.2 else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
