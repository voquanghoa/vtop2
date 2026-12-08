# Releasing vtop2

Nothing has been released yet. This file records what must be true before
the first release (planned as **1.0.0**) and the licensing review behind it.
The release channels themselves are tracked in issue #1.

## Before the first release

- [ ] The manual side-by-side checklist in [PLAN.md](../PLAN.md) is done.
- [ ] The repository is public: a private repository's GitHub Releases
      cannot be downloaded by others, and Homebrew cannot fetch them.
- [ ] `version` in Cargo.toml is `1.0.0`.
- [ ] `cargo package` succeeds and its file list contains `LICENSE` and
      `NOTICE` (checked: it does; `tools/` and `.github/` are excluded).
- [ ] Every binary archive contains `LICENSE`, `NOTICE` and
      `THIRD-PARTY-LICENSES`, generated for the shipped targets, for example
      with [cargo-about](https://github.com/EmbarkStudios/cargo-about).
- [ ] The channels chosen in issue #1 are set up. A crates.io version can be
      yanked but never deleted or replaced.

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
