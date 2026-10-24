#!/usr/bin/env python3
"""Render the app's geometric paddle mark. No third-party dependencies."""
import math
from pathlib import Path
import struct
import zlib

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "dist" / "PingPong.iconset"
OUT.mkdir(parents=True, exist_ok=True)


def distance_segment(x, y, ax, ay, bx, by):
    dx, dy = bx - ax, by - ay
    t = max(0, min(1, ((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)))
    return math.hypot(x - ax - t * dx, y - ay - t * dy)


def pixel(x, y):
    # Coordinates in a 128-point artboard, with macOS-style rounded bounds.
    qx, qy = abs(x - 64) - 40, abs(y - 64) - 40
    boundary = math.hypot(max(qx, 0), max(qy, 0)) + min(max(qx, qy), 0) - 18
    if boundary > 0:
        return (0, 0, 0, 0)
    if math.hypot(x - 58, y - 56) < 28 or distance_segment(x, y, 74, 75, 88, 94) < 6:
        return (211, 233, 155, 255)
    if math.hypot(x - 95, y - 28) < 7:
        return (238, 240, 232, 255)
    edge = max(0, min(1, 1 + boundary))
    return (int(24 + edge * 14), int(28 + edge * 14), int(24 + edge * 14), 255)


def png(size):
    # Four samples per output pixel soften curved edges at small icon sizes.
    samples = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] if size <= 128 else [(0.5, 0.5)]
    raw = bytearray()
    scale = 128 / size
    for y in range(size):
        raw.append(0)
        for x in range(size):
            colors = [pixel((x + dx) * scale, (y + dy) * scale) for dx, dy in samples]
            raw.extend(round(sum(c[channel] for c in colors) / len(samples)) for channel in range(4))

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)

    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(bytes(raw), 9)) + chunk(b"IEND", b"")


cache = {}
for base in (16, 32, 128, 256, 512):
    for factor in (1, 2):
        size = base * factor
        if size not in cache:
            cache[size] = png(size)
        suffix = "@2x" if factor == 2 else ""
        (OUT / f"icon_{base}x{base}{suffix}.png").write_bytes(cache[size])

# Modern macOS accepts PNG-compressed icon chunks directly in an ICNS container.
chunks = bytearray()
for size, kind in ((16, b"icp4"), (32, b"icp5"), (64, b"icp6"), (128, b"ic07"), (256, b"ic08"), (512, b"ic09"), (1024, b"ic10")):
    data = cache[size]
    chunks.extend(kind + struct.pack(">I", len(data) + 8) + data)
(ROOT / "dist" / "PingPong.icns").write_bytes(b"icns" + struct.pack(">I", len(chunks) + 8) + chunks)
