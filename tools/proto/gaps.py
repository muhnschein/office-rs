#!/usr/bin/env python3
# SPDX-License-Identifier: LGPL-2.1-or-later
import re
import sys
from collections import defaultdict

STAMP = re.compile(r"^\[\s*([\d.]+)\]\s*(.*)")
SLOW = 0.025


def median(values):
    return sorted(values)[len(values) // 2]


def main():
    frames, moves, begun, started = [], [], {}, {}
    for line in sys.stdin:
        match = STAMP.match(line)
        if not match:
            continue
        at, text = float(match.group(1)), match.group(2)
        if "Frame prepared" in text and "QQuickView(" in text:
            frames.append(at)
        found = re.search(r"PROTO (begin|start|end) (open|close) (.*)", text)
        if found:
            word, kind, label = found.groups()
            if word == "begin":
                begun[kind] = at
            elif word == "start":
                started[kind] = at
            elif kind in started:
                moves.append((kind, label.strip(), begun.get(kind, started[kind]), started[kind], at))
    groups = defaultdict(list)
    print("move   label                          prepare_ms first_frame_ms frames worst_gap_ms slow")
    for kind, label, begin, start, end in moves:
        inside = [f for f in frames if begin <= f <= end + 0.02]
        steps = [b - a for a, b in zip(inside, inside[1:])]
        first = inside[0] - begin if inside else 9
        row = ((start - begin) * 1000, first * 1000, len(inside), max(steps, default=0) * 1000,
               sum(s > SLOW for s in steps))
        print("%-6s %-30s %10.0f %14.0f %6d %12.0f %4d" % ((kind, label) + row))
        group = re.sub(r"round \d+ ?", "", label)
        groups[kind, re.sub(r" ?0\.\d+$", "", group)].append(row)
    print()
    for (kind, label), rows in sorted(groups.items()):
        print("%-6s %-12s n=%d first_frame median %.0f max %.0f ms; frames median %d; worst gap median %.0f max %.0f ms; "
              "slow frames %d of %d" % (
                  kind, label, len(rows), median([r[1] for r in rows]), max(r[1] for r in rows),
                  median([r[2] for r in rows]), median([r[3] for r in rows]), max(r[3] for r in rows),
                  sum(r[4] for r in rows), sum(r[2] for r in rows)))


main()
