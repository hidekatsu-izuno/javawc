#!/usr/bin/env python3
"""Test-only rustc wrapper for check-native.sh --compare-groups.

Link the same native launcher twice using the same serialized application,
metadata, host library and rustc flags. The control retains all formerly
inseparable registrations. It is never installed or executed.
"""
import os
from pathlib import Path
import subprocess
import sys

cmd = sys.argv[1:]
if "javawc_image" not in cmd or "javawc_native" not in cmd:
    os.execvp(cmd[0], cmd)

# Layout in native.rs and archive/services.rs. Keep the control strict if
# the registries grow, since selecting the wrong slots invalidates the result.
flags, system, shared, base = 5, 28, 73, 18
subgroups = (13, 11, 9, 14)  # management, image I/O, regex, structured data
source = Path(os.environ["JAVAWC_NATIVE_SELECTION"])
plan = bytearray(source.read_bytes())
if len(plan) != flags + system + shared + sum(subgroups) + base:
    sys.exit("native group layout changed: update the control in native-group-size.py")
plan[4] = 0x7f  # all seven class linkage handlers
if plan[1] and not plan[0]:
    plan[flags:flags + system] = bytes([1]) * system
offset = flags + system + shared
for count in subgroups:
    if any(plan[offset:offset + count]):
        plan[offset:offset + count] = bytes([1]) * count
    offset += count
plan[offset:] = bytes([1]) * base
control = source.with_name("control.groups")
control.write_bytes(plan)
output = Path(next(a.removeprefix("--emit=link=") for a in cmd if a.startswith("--emit=link=")))
subprocess.run(cmd, env=dict(os.environ, JAVAWC_NATIVE_SELECTION=str(control)), check=True)
before = output.stat().st_size
subprocess.run(cmd, check=True)
after = output.stat().st_size
print(f"GROUPS control={before} selected={after} saved={before-after} bytes", file=sys.stderr)
