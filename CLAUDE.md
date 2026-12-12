# vtop2

## Pull requests

Every pull request needs exactly one label. The `PR label` check fails without
one, and a ruleset blocks the merge. Add the label when you open the PR
(`gh pr create --label <name>`).

Pick the label that does not touch the release Changelog, unless the change is
really something users see in the app:

| Change | Label |
| ------ | ----- |
| `website/` only | `website` |
| CI, tooling, refactoring, version bumps | `internal` |
| Docs only | `documentation` |

`feature`, `enhancement`, `bug` and `dependencies` put the PR in the release
Changelog. Use them only for a change to the app that users should read about.
See `docs/releasing.md` for the full list.
