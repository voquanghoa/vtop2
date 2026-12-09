# vtop2

A graphical activity monitor for the command line, written in Rust.

> **vtop2 is inspired by [vtop](https://github.com/MrRio/vtop) by James Hall.**
> vtop was a much-loved Node.js tool, but it has not been maintained since 2018.
> vtop2 is a ground-up rewrite in Rust that keeps vtop's look and behaviour and
> fixes its known bugs. It is an independent project and is not affiliated with
> the original authors.

> **Status:** early development. See [PLAN.md](PLAN.md) for the roadmap.

## Features

- Braille-dot charts of **CPU usage** and **memory usage**, with zoom
- **Process list** grouped by command name, sortable by any column, with
  type-to-find and pause
- Kill every process in a group with two keystrokes (`⌫⌫`)
- Load average and a clock in the header
- Twelve colour themes, all ported from vtop
- Mouse support (click and scroll in the process list)

Supported platforms: **Linux** and **macOS**.

## Building and running

vtop2 has no prebuilt binaries yet, so you build it from source.

### 1. Install the prerequisites

- **Rust toolchain** (provides `cargo`). Install it with
  [rustup](https://rustup.rs), then restart your shell so `cargo` is on your `PATH`:

  ```sh
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
  cargo --version   # check that it works
  ```

  vtop2 needs Rust 1.95 or newer (`rust-version` in `Cargo.toml`). The
  dependency `sysinfo` sets this minimum. If you already have rustup, run
  `rustup update stable`.
- **A C linker and compiler.** macOS: run `xcode-select --install`.
  Debian/Ubuntu: `sudo apt install build-essential`. Fedora: `sudo dnf install gcc`.
- **git**, to clone the repository.

### 2. Build and run

```sh
git clone https://github.com/voquanghoa/vtop2.git
cd vtop2
cargo run --release
```

The first build downloads and compiles the dependencies, so it takes a while.
To install `vtop2` into `~/.cargo/bin` (which rustup puts on your `PATH`), run
this in the repository:

```sh
cargo install --path .
vtop2
```

Prebuilt binaries and package-manager installs are planned.

## Usage

```
vtop2 [OPTIONS]

  -t, --theme <name>                 Colour theme, overriding the saved one (default: parallax)
      --no-mouse                     Disable mouse interactivity
      --quit-after <seconds>         Quit after the given number of seconds (0 = never)
      --update-interval <milliseconds> Milliseconds between screen updates (default: 300)
  -V, --version                      Print version
  -h, --help                         Print help
```

If your fingers keep typing `top`, you can add an alias:

```sh
alias top="vtop2"
alias oldtop="/usr/bin/top"
```

## Keyboard shortcuts

| Key                 | Action                                          |
| ------------------- | ----------------------------------------------- |
| `↑` / `↓`           | Move up / down the process list                 |
| `←` / `→`, `Home` / `End` | Jump to the top / bottom of the list      |
| `PgUp` / `PgDn`     | Move a page up / down                           |
| `Ctrl+U` / `Ctrl+D` | Move half a page up / down                      |
| `Ctrl+B` / `Ctrl+F` | Move a page up / down                           |
| `a`–`z`, `0`–`9`    | Find the next process starting with that letter (again to cycle; not `q`) |
| `Enter`             | Show the selected group's processes (PID, user, CPU, memory, start time, command line), with a Kill button |
| `[` / `]`           | Sort by CPU / memory                            |
| `⌫⌫` (or `Delete` twice) | Kill all processes in the selected group   |
| `\|`                | Pause / resume the process list (shows `❚❚`)    |
| `-` / `+`           | Zoom the charts out / in                        |
| `\`                 | Choose a theme (`↑`/`↓` preview, `Enter` keep, `Esc` cancel) |
| `?`                 | Show every key                                  |
| `q`, `Esc`, `Ctrl+C` | Quit                                           |

With a mouse, scroll or click in the process list, and click a column header
to sort by it (click again to reverse; `▼`/`▲` marks the sorted column).

### Full screen process list

Click `[□]` at the top right of the process list to fill the screen with it.
It then shows more columns (resident memory, user, start time) and a search
line: type to filter the list fuzzily (`gch` finds "Google Chrome Helper";
names starting with or containing what you type come first). `⌫` edits the
search, `Esc` clears it, and `Esc` on an empty search, or clicking `[_]`, goes
back. Moving, `Enter` details, `⌫⌫` / `Delete` twice (with an empty search),
sorting and pause work as usual; `q` is typed into the search.

## Themes

`acid`, `becca`, `brew`, `certs`, `dark`, `gooey`, `gruvbox`, `monokai`,
`nord`, `parallax` (default), `seti`, `wizard`.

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
- Killing signals exactly the processes in the selected group. vtop ran
  `killall` through a shell instead.
- Once you pick a row, the selection stays on that process group when the list re-sorts.
- Resizing the terminal keeps the selection and lays the whole screen out again.
- There is no `u` self-upgrade key yet.
- `\` opens a Theme Picker (vtop had no way to change theme while running),
  `?` shows help, `|` pauses the process list, `Enter` shows process details,
  any column can be sorted, and the process list can fill the screen with a
  fuzzy search.
- The seti and certs themes draw grey borders; vtop's black ones vanished on
  dark terminals.

The reasons are recorded in [`docs/adr/`](docs/adr).

## Development

You need the Rust toolchain from [Building and running](#building-and-running).
CI runs these three checks on Linux and macOS, so run them before you push:

```sh
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
```

`cargo test` does not need Node.js. Only regenerating the golden fixtures does;
see [tools/reference](tools/reference/README.md). The roadmap is in
[PLAN.md](PLAN.md), the vocabulary in [GLOSSARY.md](GLOSSARY.md).

## Acknowledgements

vtop2 would not exist without [vtop](https://github.com/MrRio/vtop) by
James Hall and its contributors. vtop2's layout, chart algorithm and themes are
ported from vtop under the MIT License. See [NOTICE](NOTICE) for the original
copyright notice and the theme authors.

## License

[MIT](LICENSE) © 2026 Võ Quang Hoà
