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
- **Process list** grouped by command name, sortable by CPU or memory
- Kill every process in a group with two keystrokes (`dd`)
- Load average and a clock in the header
- Twelve colour themes, all ported from vtop
- Mouse support (click and scroll in the process list)

Supported platforms: **Linux** and **macOS**.

## Building and running

vtop2 needs a recent stable Rust toolchain ([rustup.rs](https://rustup.rs)).

```sh
git clone https://github.com/voquanghoa/vtop2.git
cd vtop2
cargo run --release
```

Prebuilt binaries and package-manager installs are planned.

## Usage

```
vtop2 [OPTIONS]

  -t, --theme <name>                 Colour theme, overriding the saved one (default: parallax)
      --no-mouse                     Disable mouse interactivity
      --quit-after <seconds>         Quit after the given number of seconds (0 = never)
      --update-interval <ms>         Milliseconds between screen updates (default: 300)
  -V, --version                      Print version
  -h, --help                         Print help
```

If your fingers keep typing `top`, you can add an alias:

```sh
alias top="vtop2"
alias oldtop="/usr/bin/top"
```

## Keyboard shortcuts

| Key               | Action                                 |
| ----------------- | -------------------------------------- |
| `↑` / `k`         | Move up the process list               |
| `↓` / `j`         | Move down the process list             |
| `g`               | Jump to the top of the list            |
| `G`               | Jump to the bottom of the list         |
| `c`               | Sort by CPU                            |
| `m`               | Sort by memory                         |
| `←` / `h`         | Zoom the charts in                     |
| `→` / `l`         | Zoom the charts out                    |
| `dd`              | Kill all processes in the selected group |
| `Ctrl+U` / `Ctrl+D` | Move half a page up / down           |
| `Ctrl+B` / `Ctrl+F` | Move a page up / down                |
| `H` / `M` / `L`   | Top / middle / bottom of the view (as in vtop, `H`/`L` also zoom and `M` also sorts by memory) |
| `t`               | Choose a theme (`↑`/`↓` preview, `Enter` keep, `Esc` cancel) |
| `q`, `Esc`, `Ctrl+C` | Quit                                |

With a mouse, scroll or click in the process list.

## Themes

`acid`, `becca`, `brew`, `certs`, `dark`, `gooey`, `gruvbox`, `monokai`,
`nord`, `parallax` (default), `seti`, `wizard`.

```sh
vtop2 --theme nord
```

Or press `t` while vtop2 runs: a Theme Picker lists the themes, `↑`/`↓`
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

vtop2 matches vtop's screen and key bindings, with these deliberate changes:

- The memory chart is correct on macOS. In vtop it was miscalculated and sat near 0%.
- `dd` signals exactly the processes in the selected group. vtop ran `killall`
  through a shell instead.
- Once you pick a row, the selection stays on that process group when the list re-sorts.
- Resizing the terminal keeps the selection and lays the whole screen out again.
- There is no `u` self-upgrade key yet.
- `t` opens a Theme Picker (vtop had no way to change theme while running).
- The seti and certs themes draw grey borders; vtop's black ones vanished on
  dark terminals.

The reasons are recorded in [`docs/adr/`](docs/adr).

## Acknowledgements

vtop2 would not exist without [vtop](https://github.com/MrRio/vtop) by
James Hall and its contributors. vtop2's layout, chart algorithm and themes are
ported from vtop under the MIT License. See [NOTICE](NOTICE) for the original
copyright notice and the theme authors.

## License

[MIT](LICENSE) © 2026 Võ Quang Hoà
