# vtop2 updates through the tool that installed it, never by replacing itself

vtop2 checks for a newer Release and can run an Update, but it never downloads or writes its own binary. It runs the installer that put it there: `brew update; brew upgrade voquanghoa/tap/vtop2` for a Homebrew copy (the upgrade runs even when `brew update` fails on an unrelated, broken tap), or `install.sh` for a copy in `~/.local/bin` on Linux. It recognises a copy in the Nix store, but it cannot tell which Nix command the user used, so for that copy it only prints the Nix commands. It cannot tell how any other copy was installed, so for those it only shows the Release's address.

A binary that rewrites itself would leave Homebrew believing the old version is installed, and a later `brew upgrade` could overwrite or fail on it. It would also make vtop2 responsible for downloading, verifying and installing code, which Homebrew and `install.sh` already do.

Nothing is installed without the user asking. The Update Check runs on a background thread, at most once a day, and asks GitHub which tag `releases/latest` redirects to. It uses the system's `curl`, so vtop2 needs no HTTP or TLS crate, and unlike GitHub's API that address has no rate limit. `--no-update-check`, or `check_updates = false` in the config file, turns it off.

## Considered options

- **Running a Nix command for the user**: rejected. A copy in the Nix store looks the same whether the user ran `nix run`, installed it with `nix profile`, or got it from a NixOS configuration, and each needs a different command (or none). vtop2 prints `nix profile upgrade --refresh vtop2` and `nix run --refresh github:voquanghoa/vtop2` instead. `--refresh` is there because Nix remembers where a branch points for an hour.
- **Self-replacing binary** (for example the `self_update` crate): rejected, for the reasons above, and for the dependencies it adds.
- **Asking before the screen opens**: rejected. People open a monitor when the machine is struggling and want to see it at once. vtop2 asks after `q` or Esc instead, and never after Ctrl+C.

## Consequences

- vtop2 now uses the network. Without `curl`, or offline, the check does nothing and says nothing.
- A copy installed by `install.sh` into another directory (`VTOP2_INSTALL_DIR`) is treated as a manual install.
- What vtop2 learned (the newest version, a skipped one, when to ask again) is kept in `$XDG_STATE_HOME/vtop2/update.toml`, apart from the user's settings in the config file.
