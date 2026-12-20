# vtop2 implementation plan

Goal for **1.0**: reproduce [vtop 0.6.1](https://github.com/MrRio/vtop) in Rust,
**cell for cell and key for key**, on Linux and macOS, and fix vtop's known bugs.
New features are out of scope for 1.0 and are tracked as GitHub issues labelled
`enhancement`.

Vocabulary: see [GLOSSARY.md](GLOSSARY.md). Decisions: see [docs/adr/](docs/adr).

## Technology

| Concern         | Choice                                                         |
| --------------- | -------------------------------------------------------------- |
| Terminal I/O    | `crossterm` (alternate screen, raw mode, mouse)                 |
| Layout / render | Port of blessed ([ADR 0007](docs/adr/0007-render-through-a-blessed-port.md)) painting into a `ratatui` buffer |
| Charts          | Own drawille-style braille buffer ([ADR 0002](docs/adr/0002-own-braille-canvas.md)) |
| Metrics         | `sysinfo` ([ADR 0001](docs/adr/0001-sysinfo-instead-of-ps.md))  |
| Signals, clock  | `libc` (`kill(pid, SIGTERM)`, `localtime_r`) ([ADR 0006](docs/adr/0006-kill-group-by-pid.md)) |
| CLI             | `clap` (derive)                                                 |
| Themes          | Original JSON files embedded with `include_str!`, parsed by `serde_json` |
| Fidelity tests  | Golden fixtures from the original code ([tools/reference](tools/reference)) |

## Module layout (single binary crate)

```
src/
  main.rs            CLI parsing, terminal setup/teardown, panic-safe restore
  app.rs             Event loop: terminal, sensors, timers; performs Effects
  dashboard.rs       Everything on screen and how input changes it (no I/O)
  sensors/
    mod.rs           Poll intervals, Platform
    cpu.rs           CPU Chart Samples (0–100, floor)
    memory.rs        Memory Chart Samples (0–100, round)
    process.rs       Process Groups, Group CPU %, Sort Order
  braille.rs         Braille pixel buffer (2×4 dots per cell) → lines of text
  chart.rs           Port of vtop drawChart (history, Zoom Level, fill, % label)
  table.rs           Port of vtop drawTable (column dropping, padding)
  theme.rs           Theme model + 12 embedded themes
  colour.rs          Port of blessed's hex → xterm-256 matching (ADR 0004)
  blessed.rs         Port of blessed's text layout and painting (ADR 0007)
  ui.rs              Header, charts, Process List, Footer: geometry and draw order
  input.rs           Keys and mouse → Actions (vtop2's own key map, ADR 0009)
  list.rs            Port of blessed's List selection and scrolling
  picker.rs          Theme Picker state and popup geometry (not in vtop)
  config.rs          Config file: the saved theme (not in vtop)
  help.rs            The `?` help popup's text and geometry (not in vtop)
  details.rs         Process Details' rows and geometry (not in vtop)
  fuzzy.rs           The Full Screen Process List's fuzzy search (not in vtop)
themes/*.json        Copied from vtop (credited in NOTICE); seti/certs borders changed
tests/               Snapshot and unit tests
```

## Fidelity reference (from vtop 0.6.1 source)

The details below must be reproduced exactly.

**Geometry** (screen of `cols × rows`, blessed percentages are floored):
- Header: row 0. The left part is ` vtop2 for <hostname> ` ("vtop2" in bold) in `theme.title.fg`. `Load Average: a.aa b.bb c.cc` starts at column `floor(cols/2 − 14)`. The clock `HH:MM:SS ` is right-aligned in a 9-column field.
- CPU Chart: top 1, full width, height `floor(rows × 0.5)`, bordered, label ` CPU Usage `.
- Memory Chart: top `graphHeight + 1`, left 0, width `floor(cols × 0.5)`, height `graphHeight − 2`, label ` Memory Usage `.
- Process List: same top and height as the Memory Chart, left `floor(cols × 0.5)`, width `cols − memoryWidth`, label ` Process List `.
- Footer: row `rows − 1`. Each key entry renders as `␠␠<key>` (key in black on white) followed by ` <action>`, for `dd j k g G c m` in that order. The text `https://github.com/voquanghoa/vtop2` is right-aligned.
- On resize, rebuild the layout but **keep the chart history**.

**Charts:**
- Canvas size in dots: CPU `(w − 3) × 2` by `(h − 2) × 4`, Memory likewise from its own box.
- The history keeps the last 5000 Samples. A new Sample is appended on every draw tick.
- `computeValue(v) = H − floor(((H + 1) / 100) × v) − 1`. Fill from the line down to the bottom.
- Zoom Level starts at 1. `←`/`h` doubles it, up to 8. `→`/`l` halves it, down to 0.125. When zoomed in, the gaps between Samples are interpolated; when zoomed out, columns are skipped.
- The current value is shown as a right-aligned 3-character `NN%` in white, spliced into the last 4 cells of the first chart row.

**Process List:**
- Columns: `Command`, `CPU %`, `Count`, `Memory %`.
- Padding is 1, rising to 2 when the width is above 50 and to 3 when it is above 80. Command takes whatever width is left. While Command would be narrower than 12, the right-most column is dropped. The header row is bold.
- Grouping: macOS uses the basename of the command, Linux uses the part before the first `/` of the kernel's command name.
- Group CPU % = the sum of per-process CPU ÷ the number of logical cores, formatted to one decimal place. Memory % = the sum of per-process memory, formatted to one decimal place. Both columns sort descending.
- The selected row uses `theme.table.items.selected`; other rows use `theme.table.items.item`.
- The Process List is replaced on every draw tick through blessed's `setItems`, which re-scrolls so the selected row is in view (src/list.rs). vtop also meant to pause table refreshes for 1 s after `j`/`k`, but its check compared the key object with a string, so the pause never happened. vtop2 leaves it out too.

**Timing:** draw every `--update-interval` ms (default 300). The CPU and memory sensors poll every 200 ms and processes every 2000 ms. The header clock and load average update every 1 s.

**Keys (vtop's; vtop2 replaced them, see [ADR 0009](docs/adr/0009-own-key-bindings.md)):** vtop's own handler runs first, then the Process List's blessed bindings (`keys: true, vi: true`), so one key can do both:
- `q`, `Esc` and `Ctrl+C` quit.
- `c` and `m` switch the Sort Order, re-poll, and select the first row 200 ms later.
- `dd` performs a Kill Group.
- `h`/`←` and `l`/`→` zoom.
- `k`/`↑` and `j`/`↓` move the selection. `g`/`G` jump to the first/last row.
- `Ctrl+U`/`Ctrl+D` move half a page and `Ctrl+B`/`Ctrl+F` a whole page.
- `H`/`M`/`L` go to the top, middle or bottom of the view. Because vtop matched on the key name, `H` also zooms in, `L` zooms out and `M` sorts by memory.

**Mouse** (unless `--no-mouse`): over the Process List, the wheel moves the selection by 2 rows and a click selects a row.

**CLI:** `-t/--theme` (overrides the theme saved by the Theme Picker, else `parallax`; an unknown theme prints `The theme '<x>' does not exist.` and exits with code 1), `--no-mouse`, `--quit-after <s>`, `--update-interval <ms>`, `-V/--version`.

## Intentional differences from vtop

| vtop behaviour                                   | vtop2                                  | Why                |
| ------------------------------------------------ | -------------------------------------- | ------------------ |
| macOS memory computed with `^` (XOR) and the wrong units | Used/total memory from `sysinfo`       | Bug ([ADR 0001](docs/adr/0001-sysinfo-instead-of-ps.md)) |
| `dd` runs `killall "<name>"` through a shell     | SIGTERM to the group's PIDs            | Security ([ADR 0006](docs/adr/0006-kill-group-by-pid.md)) |
| Selection sticks to the row index                | Once chosen, selection follows the Process Group | Prevents killing the wrong group ([ADR 0005](docs/adr/0005-selection-follows-process-group.md)) |
| `dd` kills (and `Ctrl+D` counted as its `d`)     | `⌫⌫` kills                             | [ADR 0009](docs/adr/0009-own-key-bindings.md); vtop's `Ctrl+D` twice killed a group |
| `dd` on macOS's `kernel_task` (PID 0)            | PID 0 is never signalled               | `kill(0, …)` would signal vtop2's own process group |
| Resize: Footer and load average stay where they were, selection resets | Everything is laid out again, selection kept | Bug |
| npm update check, `u` key, upgrade banner        | Removed for now                        | No release channel yet (issue) |
| `Ctrl+U` started the self-upgrade (blessed names it `u`) | `Ctrl+U` moves half a page up, as the list binding meant | Bug |
| Zoom shows at the next draw tick (≤ 300 ms)      | Zoom shows at once                     | Redrawn after every key |
| Footer links to `parall.ax/vtop`                 | Links to the vtop2 repository          | Different project  |
| Header says `vtop`                               | Header says `vtop2`                    | Different project  |
| Windows partially works                          | Not supported                          | [ADR 0003](docs/adr/0003-linux-and-macos-only.md) |

## Improvements beyond vtop

Added after 1.0 parity, as the project's own features. The vtop fixtures do
not cover them, so they have their own tests.

- **Own key bindings** ([ADR 0009](docs/adr/0009-own-key-bindings.md)):
  `↑`/`↓` move; `←`/`→`, `Home`/`End` jump to the top/bottom; `PgUp`/`PgDn`
  page (`Ctrl+U/D/B/F` stay); letters and digits find the next process
  starting with that character, case-insensitive, cycling (`q` still quits);
  `⌫⌫` or `Delete` twice kills; `[`/`]` sort by CPU/memory; `-`/`+` zoom;
  `\` Theme Picker; `|` pause; `?` help. The Footer reads
  `⌫⌫ Kill  ↑↓ Move  ←→ Top/Bottom  [ CPU  ] Mem  | Pause  \ Theme  ? Help`.
  Changed by the Focused Panel, below.
- **Focused Panel** ([ADR 0013](docs/adr/0013-keys-act-on-the-focused-panel.md)):
  keys act on one Panel, drawn with a heavy border in the chart colour.
  `Tab`/`Shift+Tab`, clicks, and arrows that are unused or at an edge move
  the focus; `Space` (and
  `Enter` where the Panel does not use it) opens Full Screen. `←`/`→` no
  longer jump in the Process List. Each chart has its own Zoom Level, saved
  in the config, and `0` resets it. The Footer lists the Focused Panel's keys
  and leaves out the URL when it does not fit. The reference draws every
  border as vtop did and zooms each chart in turn.
- **Sort by any column:** clicking a header sorts by it (Command A–Z first,
  numbers largest first) and clicking again reverses it; `▼`/`▲` follows the
  sorted column's name.
- **Pause** (`|`): the Process List stops updating while the charts go on;
  `❚❚` follows its label (`⏸` can render two cells wide). Sorting while
  paused re-sorts the frozen rows.
- **Process Details** (`Enter`): a centred popup about the selected Process
  Group: its totals, then one row per process (PID, user, CPU %, resident
  memory, start time, full command line), busiest first, scrolled with the
  arrows, `PgUp`/`PgDn`, `Home`/`End` or the wheel. It stays live and says
  so when the group exits. `⌫` / `Delete` once, or the Kill button, kills
  the group (the popup is the confirmation); `Esc`, `Enter`, `q`, Close or a
  click outside close it.
- **Full Screen Process List** (the `[□]` icon on the Process List's top
  border; vtop's screen carries it too, so the reference still matches): the
  Process List between the Header and the Footer, with Memory, User and
  Started columns (dropped from the right when narrow) and a search line.
  Typing filters the Process Groups fuzzily (characters in order, ignoring
  case and spaces), prefix matches first, then substring matches, then the
  rest, each in Sort Order. `⌫` edits the search while it has text; `Esc`
  clears it, then goes back, as does the `[_]` icon. `q` is typed, not quit.
  Other keys work as usual; the Footer lists the full screen keys.
- **Help** (`?`): a centred popup listing the keys (not mouse actions), closed by `Esc`, `?`,
  `q`, `Enter` or a click.
- **Theme Picker** (`\`): a centred popup listing the bundled themes, in the
  Process List's border and item colours, with `Enter Apply` and `Esc Cancel`
  buttons styled like the Footer's keys. `↑`/`↓`/`←`/`→`/`Home`/`End` (or the
  mouse wheel, or a click on a theme) move and preview the theme on the whole
  screen. `Enter` or clicking Apply keeps it, and `Esc` or clicking Cancel
  restores the previous one. While it is open it takes every key except
  `Ctrl+C`, so `⌫⌫` and `q` cannot fire. Applying saves the theme to the
  config file, so vtop2 starts with it next time; `--theme` still wins
  ([ADR 0008](docs/adr/0008-config-file.md)).
- **Visible borders in seti and certs**: their theme files drew borders in
  black (`#000000`), invisible on dark terminals. vtop2 uses grey
  (`#6d6d6d`, which blessed rounds to 242). `#4e4e4e` would not work: blessed's
  match cache turns exact palette colours into one of the first 8, here black.

## Phases

Each phase ends with green `cargo fmt --check`, `cargo clippy -D warnings` and
`cargo test`, run in CI on `ubuntu-latest` and `macos-latest`.

1. **Scaffold.** Create the cargo project and dependencies. Add a CI workflow. Terminal setup and teardown must restore the terminal on panic.
2. **Braille canvas and chart algorithm.** Port `drawChart` as a pure function from (history, size, Zoom Level) to lines. The port is checked character for character against golden fixtures produced by the original JavaScript ([tools/reference](tools/reference)), at every Zoom Level.
3. **Sensors.** Implement the CPU, memory and process sensors as thin `sysinfo` wrappers around pure functions. Process grouping, Group CPU %, rounding and sorting are checked against fixtures produced by vtop's own `sensors/process.js`.
4. **Themes and colour.** Embed the 12 themes. Port blessed's `colors.convert` (names, hex → xterm-256, and its match-cache quirk). Check it against fixtures produced by blessed itself, covering every theme colour plus an RGB grid.
5. **Screen.** Build the Header, both charts, the Process List with `drawTable` column dropping, and the Footer, with exact geometry, painted through a port of blessed ([ADR 0007](docs/adr/0007-render-through-a-blessed-port.md)). Every cell is compared with vtop's own `app.js` rendered by blessed at several sizes and with every theme ([tools/reference/screen.js](tools/reference/screen.js)).
6. **Interaction.** Implement the keys, `dd` with PID-based Kill Group, selection tracking, the mouse, resize and all CLI flags. The List port is checked against blessed's own List ([tools/reference/list.js](tools/reference/list.js)).
7. **Fidelity pass.** The screen harness also presses keys (navigation, paging, `H`/`M`/`L`, zoom, sort), uses the mouse and resizes the terminal. It snapshots vtop's screen after the draw tick that follows each step, and vtop2 must match every cell of every snapshot. Then run the manual side-by-side checklist below for every theme.

## Manual side-by-side checklist (per theme, Linux and macOS)

- [ ] The Header text, bold and colours match. The load average and clock are positioned correctly.
- [ ] The chart borders, labels, fill shape and `%` label match.
- [ ] All 4 zoom-in and 3 zoom-out steps look identical.
- [ ] The Process List columns, padding, bold header and selected-row colours match.
- [ ] Narrowing the terminal drops columns at the same widths as vtop.
- [ ] The Footer key styling and the right-aligned URL match.
- [ ] Resizing keeps the chart history and the selection.
- [ ] Sorting, moving and the mouse behave the same (vtop's `c`/`m`, `g`/`G`, `j`/`k`, `h`/`l` are vtop2's `[`/`]`, `←`/`→`, `↑`/`↓`, `+`/`-`).
- [ ] `⌫⌫` terminates the group, and no other processes.

## Deferred (GitHub issues)

Release channels, self-upgrade, custom theme files,
Windows support, and extra sensors (network, disk).
