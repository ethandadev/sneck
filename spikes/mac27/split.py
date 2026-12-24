"""Cuts the log into one file per experiment and counts what matters in each.

Usage: split.py LOG TIMES FOLDER. TIMES has one line per experiment, with the time
it began and its name.
"""

import re
import sys
from collections import Counter
from pathlib import Path

log, times, folder = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
steps = [line.split("\t") for line in times.read_text().splitlines()]
parts = {name: [] for _, name in steps}
stamp = re.compile(r"^\d{4}-\d\d-\d\d \d\d:\d\d:\d\d")
name = None
for line in log.read_text(errors="replace").splitlines():
    if stamp.match(line):
        began = [step for step in steps if step[0] <= line[:19]]
        name = began[-1][1] if began else None
    if name:
        parts[name].append(line)

wanted = {
    "surfaces refused": r"IOSurface creation failed",
    "surfaces forbidden by the sandbox": r"WebContent.*deny.*iokit-open-service IOSurfaceRoot",
    "denied by the sandbox": r"Sandbox.*WebKit.*deny",
    "graphics process": r"GPUProcessProxy|GPU [Pp]rocess",
    "unresponsive or ended": r"[Uu]nresponsive|didBecomeUnresponsive|terminat|Could not signal",
}
summary = []
for name, lines in parts.items():
    if name == "end":
        continue
    (folder / f"{name}.log").write_text("\n".join(lines) + "\n")
    counts = {what: sum(bool(re.search(rule, line)) for line in lines) for what, rule in wanted.items()}
    summary.append(f"== {name}: {len(lines)} lines, {counts}")
    kinds = Counter()
    for line in lines:
        if any(re.search(rule, line) for rule in wanted.values()):
            # Numbers differ in every line, so they do not count.
            kinds[re.sub(r"0x[0-9a-f]+|\d+", "#", line[23:])[:230]] += 1
    summary += [f"  {count:5} x {kind}" for kind, count in kinds.most_common(14)]
text = "\n".join(summary)
(folder / f"{times.stem.removesuffix('-times')}-log-summary.txt").write_text(text + "\n")
print(text)
