# Read system metrics through `sysinfo`, not by shelling out to `ps`/`free`

The original vtop parsed the output of `ps` and `free`. vtop2 reads metrics through the `sysinfo` crate instead. It is faster, does not depend on platform-specific command output, and fixes vtop's macOS memory bug: `total / 1024 ^ 2` is an XOR, so the chart sat near 0%.

## Consequences

- The per-process CPU % will not match vtop's numbers exactly. `ps %cpu` is a lifetime average on Linux and a decaying average on macOS, while `sysinfo` measures the interval between two polls (2 s). This difference is intended. It is not a fidelity bug.
- The overall CPU Sample keeps vtop's one-second measuring window: vtop2 averages the last five 200 ms readings.
- Group names follow what `ps -o comm` printed. On Linux that is the kernel's command name. On macOS it is the executable's file name; when the executable is not readable, vtop2 falls back to the process name.
