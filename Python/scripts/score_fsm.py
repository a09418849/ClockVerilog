#!/usr/bin/env python3
"""Check all modeled pre/post port observations and explicit state encodings."""
import json, pathlib, sys
trace, expected = map(pathlib.Path, sys.argv[1:3])
spec = json.loads(expected.read_text())
ports, states = {}, {}
for line in trace.read_text().splitlines():
    f = line.split()
    if len(f) >= 4 and f[0] == "STATE":
        states[" ".join(f[1:3])] = f[3]
    elif len(f) >= 3 and f[0] in ("PRE", "POST"):
        ports[" ".join(f[:2])] = f[2:]
errors = []
for k, expect in spec["expected"].items():
    try:
        v = [int(x, 16) for x in ports[k]]
        s = int(states[k], 16)
        if v != expect["out"] or s != expect["state"]:
            errors.append((k, v, s, expect))
    except (KeyError, ValueError) as e:
        errors.append((k, str(e)))
print(json.dumps({"passed": not errors, "observations": len(spec["expected"]),
                  "coverage": spec["coverage"], "errors": errors[:30]}, indent=2))
sys.exit(bool(errors))
