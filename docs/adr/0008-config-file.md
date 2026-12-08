# The Theme Picker saves to a TOML config file; --theme still wins

vtop had no settings file: the theme came from `--theme` each run. vtop2's Theme Picker (`t`) saves the theme it applies to `config.toml` under `$XDG_CONFIG_HOME/vtop2/`, or `~/.config/vtop2/` when that variable is unset. macOS uses the same path rather than `~/Library/Application Support`, as most command-line tools do, so users can find it.

At startup the theme is `--theme` if given, then the saved theme, then parallax. `--theme` overrides for one run without changing the saved theme. It is kept because vtop had it, and scripts and aliases use it. An unknown `--theme` still exits with vtop's message. A saved theme that is unknown or unreadable is ignored, because a bad file should never stop vtop2 from starting.

Saving rewrites only the `theme` key and keeps any other keys, so later settings can share the file. If saving fails (for example on a read-only home directory), the theme still applies for the session and the failure is silent.

## Considered options

- **JSON** (already a dependency): rejected. TOML is easier to edit by hand and is the norm for Rust command-line tools, and the `toml` crate is MIT/Apache-licensed.
- **Removing `--theme`**: rejected. It would break vtop users' habits, and there would be no way to try a theme for one run without saving it.
