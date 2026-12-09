# Releasing vtop2

Nothing has been released yet. This file describes how a release works, what
must be true before **1.0.0**, and the licensing review behind it. The
decisions are in [ADR 0010](adr/0010-release-with-dist-and-own-homebrew-tap.md).

## How a release works

A release starts when you push a tag `vX.Y.Z` that matches `version` in
`Cargo.toml`. The tag starts `.github/workflows/release.yml`. [dist](https://github.com/axodotdev/cargo-dist)
generates this file from `dist-workspace.toml`. Do not edit it by hand: change
the configuration, then run `dist generate`. There is one exception: the
author of the commits in the tap (`GITHUB_USER` and `GITHUB_EMAIL` in the
`publish-homebrew-formula` job) is the maintainer, not dist's bot. `dist
generate` writes the bot back, so set the two values again after it. The workflow runs on
GitHub-hosted runners and does these steps:

1. It builds `vtop2` for macOS (Apple Silicon and Intel) and Linux (ARM64 and
   x86_64, with musl, so one binary runs on any distribution).
2. It generates `THIRD-PARTY-LICENSES` with [cargo-about](https://github.com/EmbarkStudios/cargo-about).
   `about.toml` lists the accepted licences. A dependency with another licence
   fails the build until you review it.
3. It makes one archive per target, with `LICENSE`, `NOTICE` and
   `THIRD-PARTY-LICENSES`, and publishes them on GitHub Releases.
4. It pushes the Homebrew formula to `voquanghoa/homebrew-tap`, with the
   `HOMEBREW_TAP_TOKEN` secret.

Users then run `brew install voquanghoa/tap/vtop2` (macOS and Linux), or the
Linux script `install.sh` in the repository root. The script downloads
`vtop2-<x86_64|aarch64>-unknown-linux-musl.tar.xz` and its `.sha256` file from
the latest release, so if dist changes these names, change the script too.
Before the first release, the tap needs a `main` branch with one commit (for
example a README). On an empty tap, `publish-homebrew-formula` fails because
`actions/checkout` finds no branch.

To make a release: set `version` in `Cargo.toml`, merge that change to `main`,
then push the tag (`git tag v0.1.0 && git push origin v0.1.0`). A pull request
only runs the plan step of the workflow, so a broken configuration shows
before the merge.

## Not done yet

- [ ] macOS signing and notarization (next step).
- [ ] Publishing to crates.io, after 1.0.0 (the name `vtop2` was free on
      2026-12-09). A crates.io version can be yanked but never deleted or
      replaced.

## Before 1.0.0

- [ ] The manual side-by-side checklist in [PLAN.md](../PLAN.md) is done.
- [x] The repository is public: a private repository's GitHub Releases
      cannot be downloaded by others, and Homebrew cannot fetch them.
- [ ] A test release `0.1.0` has run the whole pipeline, and
      `brew install voquanghoa/tap/vtop2` works on macOS and Linux.
- [ ] `version` in Cargo.toml is `1.0.0`.
- [ ] `cargo package` succeeds and its file list contains `LICENSE` and
      `NOTICE` (checked: it does; `tools/`, `.github/` and the release
      configuration are excluded).
- [ ] Every binary archive contains `LICENSE`, `NOTICE` and
      `THIRD-PARTY-LICENSES` (`dist plan` lists them; check an archive from
      the test release).

## Licensing review (December 2026)

**vtop2 itself:** MIT, © 2026 Võ Quang Hoà ([LICENSE](../LICENSE)).

**What vtop2 copies or ports, and how it is credited** ([NOTICE](../NOTICE)):

| Source | Licence | What vtop2 uses | Notice |
| ------ | ------- | --------------- | ------ |
| vtop 0.6.1, © 2014 James Hall, Parallax Agency Ltd | MIT | Screen layout, `drawChart`, `drawTable`, process grouping; the 12 themes (seti and certs with grey instead of black borders) | Full text in NOTICE; theme authors listed as vtop credits them |
| blessed 0.1.81, © 2013-2015 Christopher Jeffrey and contributors | MIT | Colour palette and matching, text layout and painting rules, List scrolling | Full text in NOTICE |
| drawille (node) 1.1.0, © 2014 Bence Dányi | MIT | Braille canvas | Full text in NOTICE |

The three licence texts in NOTICE were compared with the LICENSE files in the
npm packages and match. The theme files are identical to vtop's except for the seti and certs
border colour.

node-drawille is an independent MIT implementation. The Python drawille it is
named after is AGPL-3.0, but vtop2 takes no code from it, and the braille dot
layout itself is defined by Unicode.

**Rust dependencies:** all permissive: MIT, Apache-2.0, Zlib, BSL-1.0,
Unlicense, Unicode, or dual-licensed with one of these. No copyleft licence is
mandatory for any crate built into vtop2 on Linux or macOS; the few LGPL/MPL
options in the lockfile are alternatives in dual licences, or are only built
for other platforms. MIT and Apache-2.0 require their notices to accompany
binaries, hence `THIRD-PARTY-LICENSES` above.

**Test fixtures and generators:** `tools/reference/` copies vtop functions
verbatim to generate `tests/fixtures/`, which are vtop's output. Both are
covered by vtop's MIT notice and are not part of the program. The generators
are excluded from the crates.io package.

**Name:** "vtop2" refers to vtop by name to credit it. MIT grants no trademark
rights, and none is known to be registered for vtop. README and NOTICE state
that vtop2 is independent and not affiliated with or endorsed by vtop's
authors. Optionally, tell vtop's author about the project before announcing it.

**Personal data:** the repository contains no hostnames, paths or e-mail
addresses besides the commit author's (`voquanghoa@gmail.com`), which becomes
public with the repository.

This review is a checklist, not legal advice.
