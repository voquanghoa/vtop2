<p align="center">
  <img src="https://vtop2.teknova.com.vn/assets/logo.svg" alt="vtop2 logo" width="96" height="96">
</p>

# vtop2

[![Security](https://github.com/voquanghoa/vtop2/actions/workflows/security.yml/badge.svg?branch=main)](https://github.com/voquanghoa/vtop2/actions/workflows/security.yml)
[![Dependabot](https://img.shields.io/badge/Dependabot-enabled-brightgreen?logo=dependabot)](https://docs.github.com/en/code-security/dependabot)
[![Secret scanning](https://img.shields.io/badge/secret%20scanning-enabled-brightgreen?logo=github)](https://docs.github.com/en/code-security/secret-scanning)

A graphical activity monitor for the command line, written in Rust.

**Website: <https://vtop2.teknova.com.vn>**

![vtop2 showing CPU and memory charts and the process list, then switching colour themes](https://vtop2.teknova.com.vn/assets/demo.gif)

> **vtop2 is inspired by [vtop](https://github.com/MrRio/vtop) by James Hall.**
> vtop was a much-loved Node.js tool, but it has not been maintained since 2018.
> vtop2 is a ground-up rewrite in Rust that keeps vtop's look and behaviour and
> fixes its known bugs. It is an independent project and is not affiliated with
> the original authors.

> **Status:** early development. See [PLAN.md](PLAN.md) for the roadmap.

## Features

- Braille-dot charts of **CPU usage** and **memory usage**, each with its own
  zoom, kept for the next run
- **Overview** beside the CPU chart: uptime, CPU, temperature, memory, swap
  and how full each disk is; full screen adds the OS, every sensor, disk
  speeds and network addresses
- **Process list** grouped by command name, sortable by any column, with
  type-to-find, fuzzy search in full screen, and pause
- Kill every process in a group with two keystrokes (`⌫⌫`)
- Keys act on the **focused panel**: move between panels with `Tab` or the
  arrows, and fill the screen with one with `Space`
- Load average and a clock in the header
- 29 colour themes: twelve ported from vtop and 17 of vtop2's own
- Mouse support (click a panel to focus it, click and scroll in the process
  list)

Supported platforms: **Linux** and **macOS**.

## Install

### macOS

Install with [Homebrew](https://brew.sh):

```sh
brew install voquanghoa/tap/vtop2
```

To upgrade later, run `brew upgrade vtop2`.

### Linux (x86_64 and aarch64)

Run one command. It downloads the latest release, checks its checksum and
installs `vtop2` into `~/.local/bin`. It does not use `sudo`.

```sh
curl -LsSf https://raw.githubusercontent.com/voquanghoa/vtop2/main/install.sh | sh
```

It needs `curl`, `tar` and `xz`. On Ubuntu or Debian: `sudo apt install curl xz-utils`.
If `~/.local/bin` is not in your `PATH`, the script prints the line to add.
To read the script first, open [install.sh](install.sh). To install another
version or into another directory, set `VTOP2_VERSION` or `VTOP2_INSTALL_DIR`:

```sh
curl -LsSf https://raw.githubusercontent.com/voquanghoa/vtop2/main/install.sh \
  | VTOP2_VERSION=0.1.0 VTOP2_INSTALL_DIR="$HOME/bin" sh
```

To upgrade, run the same command again. Homebrew on Linux also works:
`brew install voquanghoa/tap/vtop2`.

### Check the install

```sh
vtop2 --version
vtop2
```

Press `q` to quit.

### Other ways

With a Rust toolchain (1.95 or later), install from [crates.io](https://crates.io/crates/vtop2):

```sh
cargo install vtop2
```

A copy installed this way does not update itself: vtop2 only shows the address
of the newest release. To upgrade, run `cargo install vtop2` again.

With [Nix](https://nixos.org) and flakes, run vtop2 without installing it:

```sh
nix run github:voquanghoa/vtop2
```

The first run builds vtop2 from source, so it takes a few minutes. If Nix
reports an error, see [docs/nix.md](docs/nix.md).

Every release has archives for macOS and Linux, with checksums, on the
[Releases page](https://github.com/voquanghoa/vtop2/releases). The macOS
binaries of version 0.1.3 and later are signed with a Developer ID certificate
and notarized by Apple, so a copy you download with a browser opens without a
warning. Older versions are not notarized: macOS blocks them when you download
them with a browser. Homebrew installs never trigger that block.

To build from source, see [docs/building.md](docs/building.md).

## Usage

```
vtop2 [OPTIONS]

  -t, --theme <name>                 Colour theme, overriding the saved one (default: parallax)
      --no-mouse                     Disable mouse interactivity
      --quit-after <seconds>         Quit after the given number of seconds (0 = never)
      --update-interval <milliseconds> Milliseconds between screen updates (default: 300)
      --no-update-check              Do not check for a new version
      --no-overview                  Hide the Overview and show vtop's layout
  -V, --version                      Print version
  -h, --help                         Print help
```

If your fingers keep typing `top`, you can add an alias:

```sh
alias top="vtop2"
alias oldtop="/usr/bin/top"
```

## Updates

vtop2 checks for a new version in the background, at most once a day, using
`curl`. When there is one, the Footer says so in place of the project address.

- Installed with Homebrew or the Linux install script: press `!` (or click the
  message) to update and restart. When you quit with `q` or `Esc`, vtop2 asks
  whether to update: `y` updates, `n` asks again tomorrow, `k` skips that
  version.
- Installed another way: click the message to open the release page. Quitting
  prints its address.

Nothing is installed unless you ask. To turn the check off for one run, use
`vtop2 --no-update-check`. To turn it off for good, add this line to
`~/.config/vtop2/config.toml`:

```toml
check_updates = false
```

## Keyboard shortcuts

Keys act on one panel at a time: the focused panel, drawn with a heavy border
in the chart colour. The process list has the focus when vtop2 starts. The
Footer lists the keys of the focused panel.

**Every panel**

| Key                 | Action                                          |
| ------------------- | ----------------------------------------------- |
| `Tab` / `Shift+Tab` | Focus the next / previous panel                 |
| `←` `↑` `↓` `→`     | Focus the panel beside, when the arrow has nothing left to do in the focused panel (for example `↑` on the first row of the process list) |
| `Space`             | Fill the screen with the focused panel, or go back (not the charts yet) |
| `\`                 | Choose a theme (`↑`/`↓` preview, `Enter` keep, `Esc` cancel) |
| `?`                 | Show every key                                  |
| `.`, `F1`           | About vtop2: version, author, license, website (full screen list: `F1` only) |
| `!`                 | Update, when the Footer offers a new version    |
| `q`, `Esc`, `Ctrl+C` | Quit                                           |

**Process list**

| Key                 | Action                                          |
| ------------------- | ----------------------------------------------- |
| `↑` / `↓`           | Move up / down the process list                 |
| `Home` / `End`      | Jump to the top / bottom of the list            |
| `PgUp` / `PgDn`     | Move a page up / down                           |
| `Ctrl+U` / `Ctrl+D` | Move half a page up / down                      |
| `Ctrl+B` / `Ctrl+F` | Move a page up / down                           |
| `a`–`z`, `0`–`9`    | Find the next process starting with that letter (again to cycle; not `q`) |
| `Enter`             | Show the selected group's processes (PID, user, CPU, memory, start time, command line), with a Kill button |
| `[` / `]`           | Sort by CPU / memory                            |
| `⌫⌫` (or `Delete` twice) | Kill all processes in the selected group   |
| `\|`                | Pause / resume the process list (shows `❚❚`)    |

**Overview**

| Key                 | Action                                          |
| ------------------- | ----------------------------------------------- |
| `↑` / `↓`, `PgUp` / `PgDn`, `Home` / `End` | Scroll                   |
| `Enter`             | Fill the screen with the Overview               |

**CPU and memory charts**

| Key                 | Action                                          |
| ------------------- | ----------------------------------------------- |
| `-` / `+`           | Zoom the focused chart out / in                 |
| `0`                 | Reset the focused chart's zoom                  |

Each chart keeps its own zoom, saved for the next run in
`~/.config/vtop2/config.toml` (`cpu_zoom` and `memory_zoom`, in columns per
sample: `0.125` to `8`).

With a mouse, click a panel to focus it. Scroll or click in the process list,
and click a column header to sort by it (click again to reverse; `▼`/`▲`
marks the sorted column). The wheel scrolls the panel under the pointer
without moving the focus.

### Full screen process list

Press `Space` while the process list has the focus, or click `[□]` at its top
right, to fill the screen with it.
It then shows more columns (resident memory, user, start time) and a search
line: type to filter the list fuzzily (`gch` finds "Google Chrome Helper";
names starting with or containing what you type come first; spaces do not
matter, so `googlechrome` finds it too). `⌫` edits the search, `Esc` clears
it, and `Space`, `Esc` on an empty search, or clicking `[_]` goes back. `Tab`
and the arrows do not change panel here. Moving, `Enter` details, `⌫⌫` / `Delete` twice (with an empty search),
sorting and pause work as usual; `q` is typed into the search.

### Overview

Beside the CPU chart, the Overview describes the machine: uptime, CPU model
and cores, CPU temperature, memory and swap, the number of processes, and how
full each physical disk is (disk images such as mounted `.dmg` files are left
out). When it has more lines than fit, scroll it with the mouse wheel, or
focus it and use the arrows. A terminal narrower than 64 columns or lower than
12 rows has no room for it, and the CPU chart then fills the top row as in
vtop.

Focus it and press `Enter` or `Space`, or click `[□]` at its top right, to
fill the screen with it. It
then also shows the operating system, kernel, boot time, logged-in users (where
the system records them), CPU frequency, every temperature sensor, each disk's
file system and read/write speed, and each network interface's addresses. Arrows and paging keys scroll
it, and `Enter`, `Space`, `Esc` or `[_]` go back.

Disk sizes are decimal (1 GB = 10⁹ bytes) and memory sizes binary, labelled
as macOS and GNOME label them. To hide the Overview for one run, use
`vtop2 --no-overview`. To hide it for good, add this line to
`~/.config/vtop2/config.toml`:

```toml
overview = false
```

## Themes

From vtop: `acid`, `becca`, `brew`, `certs`, `dark`, `gooey`, `gruvbox`,
`monokai`, `nord`, `parallax` (default), `seti`, `wizard`.

vtop2's own: `amber`, `blueprint`, `candy`, `champagne`, `citrus`,
`deep-sea`, `emerald`, `matrix`, `mono`, `prism`, `rose-gold`, `sage`,
`sandstone`, `slate`, `synthwave`, `tropical`, `velvet`.

See [docs/themes.md](docs/themes.md) for a screenshot of each theme.

```sh
vtop2 --theme nord
```

Or press `\` while vtop2 runs: a Theme Picker lists the themes, `↑`/`↓`
(or the mouse) previews each one on the whole screen, `Enter` keeps it and
`Esc` goes back.
Applying a theme saves it, and vtop2 starts with it next time. `--theme`
still wins for that run, without changing the saved theme. The theme is saved
in `$XDG_CONFIG_HOME/vtop2/config.toml`, or `~/.config/vtop2/config.toml`
(also on macOS):

```toml
theme = "nord"
```

Delete the file to go back to the default, parallax.

## FAQ

### Why is the CPU % different from Activity Monitor?

CPU % is a share of the whole machine: 100% means every core and hyperthread is
fully busy. Tools such as Activity Monitor show up to 100% *per core*
(for example, 800% on 8 cores).

### How does vtop2 differ from vtop?

vtop2 matches vtop's screen, with these deliberate changes:

- The memory chart is correct on macOS. In vtop it was miscalculated and sat near 0%.
- Its own keys (above): arrows move, letters find, `⌫⌫` kills, `[`/`]` sort.
  vtop used vi-style letters (`j`/`k`, `g`/`G`, `dd`, `c`/`m`, `h`/`l`).
- Keys act on the focused panel, and `Tab` moves the focus. Each chart zooms
  on its own.
- Killing signals exactly the processes in the selected group. vtop ran
  `killall` through a shell instead.
- Once you pick a row, the selection stays on that process group when the list re-sorts.
- Resizing the terminal keeps the selection and lays the whole screen out again.
- There is no `u` self-upgrade key yet.
- `\` opens a Theme Picker (vtop had no way to change theme while running),
  `?` shows help, `|` pauses the process list, `Enter` shows process details,
  any column can be sorted, and the process list can fill the screen with a
  fuzzy search.
- The Overview, beside the CPU chart, describes the machine and its disks
  (`--no-overview` restores vtop's layout).
- The seti and certs themes draw grey borders; vtop's black ones vanished on
  dark terminals.

The reasons are recorded in [`docs/adr/`](docs/adr).

## Development

To build vtop2 from source and run its checks, see
[docs/building.md](docs/building.md). The roadmap is in [PLAN.md](PLAN.md),
the vocabulary in [GLOSSARY.md](GLOSSARY.md).

## Listed on

- [Build in Public](https://buildinpublic.com/x/voquanghoa/vtop2)
- [BuildersWave](https://builderswave.com/product/vtop2)
- [crates.io](https://crates.io/crates/vtop2)

## Acknowledgements

vtop2 would not exist without [vtop](https://github.com/MrRio/vtop) by
James Hall and its contributors. vtop2's layout, chart algorithm and twelve
of its themes are ported from vtop under the MIT License. See [NOTICE](NOTICE) for the original
copyright notice and the theme authors.

## License

[MIT](LICENSE) © 2026 Võ Quang Hoà
