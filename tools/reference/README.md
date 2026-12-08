# Reference fixtures from the original vtop

vtop2 must render exactly like vtop. The scripts here run code **copied
verbatim from vtop 0.6.1** (MIT, © 2014 James Hall, Parallax Agency Ltd), or
the libraries it used (drawille 1.1.0, blessed 0.1.81), with fixed inputs, and save its output as golden fixtures for vtop2's tests.

| Script     | Produces                     | Checked by                     |
| ---------- | ---------------------------- | ------------------------------ |
| `chart.js` | `tests/fixtures/chart.json`  | `chart::reference_tests` (Rust) |
| `process.js` | `tests/fixtures/process.json` | `sensors::process::reference_tests` (Rust) |
| `colour.js` | `tests/fixtures/colour.json` | `colour::reference_tests` (Rust) |
| `screen.js` | `tests/fixtures/screen.json` | `dashboard::reference_tests` (Rust) |
| `list.js` | `tests/fixtures/list.json` | `list::reference_tests` (Rust) |

`screen.js` runs vtop's real `app.js` (from the `vtop` npm package) inside
blessed with a fake terminal. Hostname, clock, load average, sensor values and
the process list are pinned. Some scenarios then press keys, use the mouse
or resize the terminal, and the screen is snapshotted after the draw tick that
follows each step. The only edits to `app.js` are vtop2's intended
differences: the header says "vtop2", the footer shows the vtop2 URL and
vtop2's keys, the sort column carries `▼`, the Process List border carries
the `[□]` maximize icon, a resize lays out the Footer and load average again
and keeps the selection, and vtop loads vtop2's theme files (seti and certs
borders). vtop is driven with vtop's keys and vtop2 with the equivalent
vtop2 keys (docs/adr/0009-own-key-bindings.md). `child_process` is stubbed,
so `dd` cannot kill anything.

Regenerate the fixtures (requires Node.js):

```sh
cd tools/reference
npm install
node chart.js > ../../tests/fixtures/chart.json
node process.js > ../../tests/fixtures/process.json
node colour.js > ../../tests/fixtures/colour.json
node screen.js > ../../tests/fixtures/screen.json
node list.js > ../../tests/fixtures/list.json
```

The fixtures are committed, so `cargo test` does not need Node.js.
