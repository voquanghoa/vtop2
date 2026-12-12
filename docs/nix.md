# vtop2 with Nix

vtop2 has a [flake](../flake.nix), so Nix users can run it without installing
it. The flake builds vtop2 from source, with the `rustc` of nixpkgs, and runs
the tests.

## Use it

Run the latest commit of `main`:

```sh
nix run github:voquanghoa/vtop2
```

Run a release: add its tag.

```sh
nix run github:voquanghoa/vtop2/v0.1.7
```

Install it into your profile:

```sh
nix profile install github:voquanghoa/vtop2
```

Supported systems: `x86_64-linux`, `aarch64-linux` and `aarch64-darwin`.
`x86_64-darwin` (Intel Macs) is not supported: `nixos-unstable` dropped it. On
an Intel Mac, install with Homebrew or `cargo install vtop2`.

A copy from Nix does not update itself. When a newer release exists, vtop2
shows the Update Notice, and after you quit it prints the Nix commands:

```sh
nix profile upgrade --refresh vtop2          # installed with nix profile
nix run --refresh github:voquanghoa/vtop2   # run without installing
```

`--refresh` is there because Nix remembers where `main` points for an hour.

## Troubleshooting

### `experimental Nix feature 'nix-command' is disabled`

Nix keeps the `nix` command and flakes behind two experimental features. Turn
both on once:

```sh
mkdir -p ~/.config/nix
echo 'experimental-features = nix-command flakes' >> ~/.config/nix/nix.conf
```

On NixOS, set this in your configuration instead:

```nix
nix.settings.experimental-features = [ "nix-command" "flakes" ];
```

For one command only, add the option to it:

```sh
nix --extra-experimental-features 'nix-command flakes' run github:voquanghoa/vtop2
```

Do not run `sudo nix run`. Root reads a different Nix configuration, so the
error comes back, and vtop2 does not need root.

### `getting status of "/nix/var/nix/daemon-socket/socket": Permission denied`

Your user cannot open the socket of the Nix daemon. Every `nix` command fails
the same way, not only this one. The cause on Ubuntu is Nix from the `nix-bin`
package: only the `nix-users` group can use the daemon. Add yourself to the
group:

```sh
sudo usermod -aG nix-users "$USER"
```

Then log out and log in again. A new group applies only to a new login. Check
it with `id -nG | grep nix-users`.

### The first run takes minutes and downloads a lot

This is normal. No binary cache has a built vtop2, so Nix downloads the Rust
toolchain (several hundred MiB, a few GiB on disk), builds vtop2 and runs its
tests. Later runs start at once, because Nix keeps the result in `/nix/store`.
`nix-collect-garbage` deletes it, and the next run builds it again.

### The build fails with a Rust version error

`rust-version` in `Cargo.toml` is newer than the `rustc` in the nixpkgs that
`flake.lock` pins. This is for the maintainers: run `nix flake update` and
commit `flake.lock`. The `Nix` workflow catches it.
