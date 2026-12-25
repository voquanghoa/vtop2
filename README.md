<p align="center">
  <img src="https://vtop2.teknova.com.vn/assets/logo.svg" alt="vtop2 logo" width="96" height="96">
</p>

# vtop2

[![Security](https://github.com/voquanghoa/vtop2/actions/workflows/security.yml/badge.svg?branch=main)](https://github.com/voquanghoa/vtop2/actions/workflows/security.yml)
[![Dependabot](https://img.shields.io/badge/Dependabot-enabled-brightgreen?logo=dependabot)](https://docs.github.com/en/code-security/dependabot)
[![Secret scanning](https://img.shields.io/badge/secret%20scanning-enabled-brightgreen?logo=github)](https://docs.github.com/en/code-security/secret-scanning)
[![Downloads](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fvoquanghoa%2Fvtop2%2Fstats%2Fbadge.json&logo=github)](https://github.com/voquanghoa/vtop2/releases)

A graphical activity monitor for the command line, written in Rust.

**Website: <https://vtop2.teknova.com.vn>**

![vtop2 moving through its panels: the process list, the Overview in full screen, the zoomed CPU chart, then previewing colour themes](https://vtop2.teknova.com.vn/assets/demo.gif)

vtop2 is a ground-up rewrite of [vtop](https://github.com/MrRio/vtop) by
James Hall, which has not been maintained since 2018. It is an independent
project, not affiliated with the original authors.

## Features

- Live **CPU** and **memory** charts, drawn with Braille dots, each with its
  own zoom
- An **Overview** of the machine: uptime, CPU, temperature, memory and disks
- A **process list** grouped by app, sortable by any column, with search
- Kill a runaway app and all its processes with two keystrokes
- Keys act on one panel at a time; fill the screen with any panel
- 29 colour themes, previewed live
- Keyboard and mouse support

vtop2 runs on **macOS** and **Linux**.

## Install

- **macOS**, with [Homebrew](https://brew.sh):

  ```sh
  brew install voquanghoa/tap/vtop2
  ```

- **Linux** (x86_64 and aarch64): the script installs into `~/.local/bin`,
  without `sudo`.

  ```sh
  curl -LsSf https://raw.githubusercontent.com/voquanghoa/vtop2/main/install.sh | sh
  ```

- **Cargo**, with Rust 1.95 or later:

  ```sh
  cargo install vtop2
  ```

- **Nix**, with flakes, without installing:

  ```sh
  nix run github:voquanghoa/vtop2
  ```

- **Download** an archive for macOS or Linux from the
  [Releases page](https://github.com/voquanghoa/vtop2/releases).

More options, such as another version or directory, are in
[docs/usage.md](docs/usage.md#more-install-options).

## Usage

```sh
vtop2
```

Press `?` to see every key, `\` to choose a theme and `q` to quit. vtop2
tells you when a new version is out. Every key, option and setting is in
[docs/usage.md](docs/usage.md).

## Themes

vtop2 has 29 themes: twelve from vtop and 17 of its own. Press `\` to preview
them and keep one. See [docs/themes.md](docs/themes.md) for a screenshot of
each.

## FAQ

### Why is the CPU % different from Activity Monitor?

vtop2 shows a share of the whole machine: 100% means every core is fully
busy. Activity Monitor shows up to 100% per core, for example 800% on 8 cores.

### How does vtop2 differ from vtop?

vtop2 is vtop rebuilt in Rust. It runs faster, gets regular updates, adds new
features and fixes vtop's known bugs. See
[docs/usage.md](docs/usage.md#differences-from-vtop) for the full list.

## Listed on

- [Build in Public](https://buildinpublic.com/x/voquanghoa/vtop2)
- [BuildersWave](https://builderswave.com/product/vtop2)
- [crates.io](https://crates.io/crates/vtop2)
- [Unikorn](https://unikorn.vn/p/vtop2)
- [Built with Rust](https://builtwithrust.com/projects/vtop2)

Also in [awesome-rust-apps](https://github.com/jaywcjlove/awesome-rust-apps)
and [awesome-rust](https://github.com/awesome-rust-com/awesome-rust).

## Development

To build vtop2 from source and run its checks, see
[docs/building.md](docs/building.md). The roadmap is in [PLAN.md](PLAN.md).

## Acknowledgements

vtop2 would not exist without [vtop](https://github.com/MrRio/vtop) by
James Hall and its contributors. vtop2's layout, chart algorithm and twelve
of its themes are ported from vtop under the MIT License. See [NOTICE](NOTICE) for the original
copyright notice and the theme authors.

## License

[MIT](LICENSE) © 2026 Võ Quang Hoà
