#!/usr/bin/env python3
"""The leaf round-tripped, and the cairn copy is not the plaintext.

The kernel image also holds the test string, so the whole disk is the wrong
place to look. The leaf record is the proof.
"""
import struct
import sys
from pathlib import Path

secret = b"sealed-leaf-ok!!"


def leaf_named(img: bytes, name: bytes) -> bytes:
    cairn_lba = struct.unpack_from("<I", img, 20)[0]
    base = cairn_lba * 512
    n = struct.unpack_from("<I", img, base + 8)[0]
    off = base + 12
    for _ in range(n):
        kind = struct.unpack_from("<I", img, off)[0]
        nl = img[off + 4]
        got = img[off + 5:off + 5 + nl]
        de = (off + 5 + nl + 3) & ~3
        dl = struct.unpack_from("<I", img, de)[0]
        da = de + 4
        xe = (da + dl + 3) & ~3
        end = xe + 4 + (32 if kind == 1 else 0)
        if got == name and kind == 0:
            return img[da:da + dl]
        off = end
    raise SystemExit(f"FAIL seal (no leaf {name!r})")


img = Path(sys.argv[1]).read_bytes()
text = sys.stdin.read().replace("\r", "")
note = leaf_named(img, b"note")
bad = False
if note == secret:
    print("FAIL seal (the leaf is readable on the disk)", file=sys.stderr)
    bad = True
if note == bytes(len(secret)):
    print("FAIL seal (the leaf was never written)", file=sys.stderr)
    bad = True
if "seal: clear" not in text:
    print("FAIL seal (the word did not bring the leaf back)", file=sys.stderr)
    bad = True
if "seal FAIL" in text:
    print("FAIL seal", file=sys.stderr)
    bad = True
if bad:
    print("\n".join(text.splitlines()[-20:]), file=sys.stderr)
    sys.exit(1)
print("ok   seal")
