# Reference fixtures from the original vtop

vtop2 must render exactly like vtop. The scripts here run code **copied
verbatim from vtop 0.6.1** (MIT, © 2014 James Hall, Parallax Agency Ltd), or
the libraries it used (drawille 1.1.0, blessed 0.1.81), with fixed inputs, and save its output as golden fixtures for vtop2's tests.

| Script     | Produces                     | Checked by                     |
| ---------- | ---------------------------- | ------------------------------ |
| `chart.js` | `tests/fixtures/chart.json`  | `chart::reference_tests` (Rust) |
| `process.js` | `tests/fixtures/process.json` | `sensors::process::reference_tests` (Rust) |
| `colour.js` | `tests/fixtures/colour.json` | `colour::reference_tests` (Rust) |

Regenerate the fixtures (requires Node.js):

```sh
cd tools/reference
npm install
node chart.js > ../../tests/fixtures/chart.json
node process.js > ../../tests/fixtures/process.json
node colour.js > ../../tests/fixtures/colour.json
```

The fixtures are committed, so `cargo test` does not need Node.js.
