# Read system metrics through `sysinfo`, not by shelling out to `ps`/`free`

The original vtop parsed the output of `ps` and `free`. vtop2 reads metrics through the `sysinfo` crate instead. It is faster, does not depend on platform-specific command output, and fixes vtop's macOS memory bug: `total / 1024 ^ 2` is an XOR, so the chart sat near 0%.

## Consequences

The per-process CPU % will not match vtop's numbers exactly on macOS. There, `ps %cpu` is a lifetime average, while `sysinfo` measures the interval between refreshes. This difference is intended. It is not a fidelity bug.
