# Releasing vtop2

Nothing has been released yet. This file describes how a release works, what
must be true before **1.0.0**, and the licensing review behind it. The
decisions are in [ADR 0010](adr/0010-release-with-dist-and-own-homebrew-tap.md).

## How a release works

A release starts when you push a tag `vX.Y.Z` that matches `version` in
`Cargo.toml`. The tag starts `.github/workflows/release.yml`. [dist](https://github.com/axodotdev/cargo-dist)
generates this file from `dist-workspace.toml`. Do not edit it by hand: change
the configuration, then run `dist generate`. There are three exceptions. Two are in
the `publish-homebrew-formula` job. The author of the commits in the tap
(`GITHUB_USER` and `GITHUB_EMAIL`) is the maintainer, not dist's bot. And
before `brew style`, `.github/scripts/tidy-formula.py` fixes what it would
report in dist's formula (a `vtop2-source` checkout step fetches the script).
The third is the `custom-publish-crates` job: dist writes a wrong `uses:` path
for it and grants it permissions it does not need. `dist generate` removes all
three, so set them again after it. The workflow runs on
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
5. It publishes the crate to crates.io with `cargo publish`, in
   `.github/workflows/publish-crates.yml`. dist calls this file as a custom
   publish job (`publish-jobs` in `dist-workspace.toml`). It reads the
   `CARGO_REGISTRY_TOKEN` secret: a crates.io token with only the
   `publish-update` scope, limited to the `vtop2` crate. A crates.io version
   can be yanked but never deleted or replaced, so check the version in
   `Cargo.toml` before you push the tag.
   Version 0.1.7 was published by hand on 2026-12-12; 0.1.8 was the first
   published by the workflow.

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
before the merge. Label the version bump's pull request `internal`.

## Changelog

When the Release workflow succeeds for a tag, `.github/workflows/release-notes.yml`
runs `.github/scripts/changelog.py`. It puts the Changelog at the top of the
Release's notes, above dist's install and download section. Like
`notarize.yml`, it is a separate workflow because `release.yml` is generated.

The Changelog lists the pull requests merged since the previous version tag
(for the first Release, every one up to the tag), in merge order, one line
each: `#<number>: <title> by @<author>`, with the number and author linked.
The label picks the section:

| Label | Section | |
| ----- | ------- | - |
| `feature` | Features | Something new users can do |
| `enhancement` | Enhancements | Improves something that exists |
| `bug` | Bug fixes | |
| `dependencies` | Dependencies | Dependabot adds it |
| `documentation` | not listed | |
| `internal` | not listed | CI, tooling, refactoring, version bumps |
| `website` | not listed | Changes to `website/` only |

A pull request with several of these labels is listed once, under the first
section. Empty sections are left out. When nothing is listed, the Changelog
says "Just some minor enhancements".

Every pull request needs one of these labels: the `PR label` check
(`.github/workflows/pr-label.yml`) fails without one, and a repository
ruleset requires that check before anything is merged into `main`. Adding a
label reruns the check, with no new push.

To rewrite a Release's Changelog by hand, for example after relabelling a
pull request: `python3 .github/scripts/changelog.py v0.2.0` (add `--dry-run`
to only print it). It replaces the Changelog it wrote before.

## macOS signing and notarization

The release signs and notarizes the macOS binaries, so macOS does not warn
about a copy downloaded with a browser. Homebrew installs never needed it.

- **Signing:** `macos-sign = true` in `dist-workspace.toml` makes dist sign
  each macOS binary during the build, with a Developer ID Application
  certificate. It reads three repository secrets: `CODESIGN_CERTIFICATE` (the
  `.p12` file, base64), `CODESIGN_CERTIFICATE_PASSWORD` and `CODESIGN_IDENTITY`
  (the certificate name, `Developer ID Application: <name> (<TEAMID>)`).
  dist signs without the hardened runtime unless `CODESIGN_OPTIONS=runtime` is
  set, and notarization needs it. `.github/build-setup.yml` sets it. The
  `.p12` file must hold the Developer ID Application certificate and its
  private key. Export only that one identity from Keychain Access. Version
  0.1.1 was signed with an `Apple Development` certificate by mistake. After
  any change to these secrets, run `codesign -dvv` on a binary from the next
  release and check the `Authority=Developer ID Application` line.
- **Notarization:** dist does not do this. `.github/workflows/notarize.yml`
  runs after the Release workflow succeeds for a tag, on the project's own
  Mac (runner labels `self-hosted`, `macOS`, `ARM64`, as in `ci.yml`). The
  Mac must be online, or the job waits. It needs `gh`, `jq` and Xcode's
  `notarytool`. The job runs only for tag pushes in this repository, never
  for a pull request or a fork, because it reads the Apple secrets there. It downloads the macOS
  archives from the GitHub Release, checks that each binary has a Developer ID
  signature, the hardened runtime and a secure timestamp, and sends it to
  Apple with `notarytool`. It needs the secrets `APPLE_ID`, `APPLE_TEAM_ID`
  and `APPLE_APP_PASSWORD` (an app-specific password of that Apple ID). The
  Apple ID must be a member of the team that owns the certificate.
- The archives do not change. A bare command-line binary cannot carry a
  notarization ticket, so macOS asks Apple online when it first runs a
  downloaded copy.
- The notarize workflow runs after the release is published. If it fails, the
  release stays public with signed but not notarized binaries. Fix the cause
  and run the failed workflow again; it needs no new release.
- The certificate expires after five years. Make a new one and replace the
  three `CODESIGN_` secrets before that date.
- To check a release by hand, download the macOS archive, unpack it, run
  `codesign -dvv vtop2` (look for `Authority=Developer ID Application`,
  `flags=0x10000(runtime)` and `Timestamp=`), then mark the file as
  downloaded with a browser and run it:
  `xattr -w com.apple.quarantine "0081;$(printf %x $(date +%s));Safari;" vtop2`
  and `./vtop2 --version`. A notarized binary prints its version. A binary that
  is not notarized is killed (exit code 137). Version 0.1.3 passed this check;
  0.1.1 did not. An `HTTP status code: 401` in the notarize workflow means the
  `APPLE_*` secrets do not match: check them with
  `xcrun notarytool history --apple-id <id> --team-id <TEAMID>`, set them
  again, and run the failed workflow again.

## The Nix flake

`flake.nix` builds vtop2 from source, so a release needs no change to it: it
reads the version from `Cargo.toml` and the dependencies from `Cargo.lock`.
`nix run github:voquanghoa/vtop2/vX.Y.Z` runs a release. The `Nix` workflow
(`.github/workflows/nix.yml`) builds the flake when a push changes it or the
Rust sources. If that build fails because `rust-version` in `Cargo.toml` is
newer than the `rustc` in the pinned nixpkgs, run `nix flake update` and
commit `flake.lock`. [nix.md](nix.md) is the page for users. To run Nix
without installing it, use the `nixos/nix` container image. That image enables neither `nix-command` nor `flakes`:
pass `--extra-experimental-features 'nix-command flakes'` to every `nix`
command, or the test hides the error a new user sees.

## Statistics

Homebrew publishes no install numbers for a third-party Tap. The nearest figure
is the download counter of each release archive: `brew install` downloads the
archive of its platform from GitHub Releases.

To read the counters now:

```sh
gh api repos/voquanghoa/vtop2/releases --paginate \
  --jq '.[].assets[] | select(.name | test("^vtop2-.*\\.tar\\.xz$")) | [.name, .download_count] | @tsv'
```

A counter also counts `install.sh`, direct downloads and every `brew upgrade`.
It is a count of downloads, not of users. GitHub keeps only the current total,
and only 14 days of clone traffic for the Tap. So `.github/workflows/stats.yml`
saves both once a day to the `stats` branch (never `main`):

- `downloads.csv`: `date,tag,asset,downloads`, one row per archive and day.
- `tap-clones.csv`: `date,clones,unique_clones` for `voquanghoa/homebrew-tap`.
- `badge.json`: the total of the archive counters on the latest day, for the
  Downloads badge in the README. shields.io draws the badge from this file
  (its [endpoint badge](https://shields.io/badges/endpoint-badge)).

The clone traffic needs push access to the Tap, so the workflow reads it with
the `HOMEBREW_TAP_TOKEN` secret. If that token is missing or refused, the
workflow logs a warning and still saves the downloads.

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
