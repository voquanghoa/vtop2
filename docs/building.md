# Building vtop2 from source

Most users do not need this page: [the README](../README.md#install) shows how
to install a prebuilt vtop2. Build from source to try a change, to contribute,
or on a platform without a prebuilt binary.

## 1. Install the prerequisites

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

## 2. Build and run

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

## Development

CI runs these three checks on Linux and macOS, so run them before you push:

```sh
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
```

`cargo test` does not need Node.js. Only regenerating the golden fixtures does;
see [tools/reference](../tools/reference/README.md). The roadmap is in
[PLAN.md](../PLAN.md), the vocabulary in [GLOSSARY.md](../GLOSSARY.md), and
how a release is made in [releasing.md](releasing.md).
