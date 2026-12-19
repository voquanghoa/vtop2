# The Overview writes sizes as the operating system does

The Overview shows disk and memory sizes the way the operating system's own settings show them, so the numbers match what users already see there. Disk sizes are decimal (`1 GB` = 10⁹ bytes) on both platforms, as macOS System Settings and GNOME Disks show them. Memory is binary, labelled `GB` on macOS (as About This Mac does) and `GiB` on Linux (as GNOME Settings does). Process Details keeps its `ps`-style sizes (binary, labelled `GB`) as before.

## Consequences

- `GB` means 10⁹ bytes for a disk in the Overview, and 2³⁰ bytes for memory on macOS and in Process Details. Do not "fix" this by merging the formatters: each one matches what users compare it with.
- Linux has no single convention (`df -h` and other desktops differ). GNOME's is followed because it is the most common desktop.

## Considered options

- **One format for the whole app** (`details::bytes`): rejected. A 1 TB disk would show as `931.3 GB`, which users read as a wrong number.
