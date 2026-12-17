#!/usr/bin/env python3
"""The swarm spoke. One clear line, no miss, no kernel bytes on the wire."""
import sys

text = sys.stdin.read().replace("\r", "")
bad = False


def need(needle: str) -> None:
    global bad
    if needle not in text:
        print(f"FAIL swarm (missing {needle!r})", file=sys.stderr)
        bad = True


need("kindling: swarm ok")
need("swarm: clear")
need("kindling: gleam exit 0")
if "swarm: miss" in text:
    print("FAIL swarm (a try was not refused)", file=sys.stderr)
    bad = True
if "KNDL" in text:
    print("FAIL swarm (kernel bytes reached the serial line)", file=sys.stderr)
    bad = True
if bad:
    tail = "\n".join(text.splitlines()[-20:])
    print(tail, file=sys.stderr)
    sys.exit(1)
print("ok   swarm")
