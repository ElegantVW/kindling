#!/usr/bin/env python3
"""pair and mate take turns. mate, pair, mate, pair. Then pair exits 0."""
import sys

text = sys.stdin.read().replace("\r", "")
need = "mate\npair\nmate\npair\n"
bad = False
if "kindling: sched ok" not in text:
    print("FAIL sched (pair did not start)", file=sys.stderr)
    bad = True
if need not in text:
    print("FAIL sched (they did not take turns)", file=sys.stderr)
    bad = True
if "kindling: gleam exit 0" not in text:
    print("FAIL sched (pair did not finish)", file=sys.stderr)
    bad = True
if bad:
    print("\n".join(text.splitlines()[-30:]), file=sys.stderr)
    sys.exit(1)
print("ok   sched")
