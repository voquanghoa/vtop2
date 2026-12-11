# vtop2 has its own key bindings instead of vtop's

Up to 1.0, vtop2 copied vtop's keys exactly. vtop's keys were vi-style letters inherited from blessed: `j`/`k` to move, `g`/`G` and `H`/`M`/`L` to jump, `dd` to kill, `c`/`m` to sort, `h`/`l` to zoom. They are hard to discover and easy to trigger by accident: `Ctrl+D` counted towards `dd`, `Ctrl+U` started vtop's self-upgrade, and `H`/`M`/`L` also zoomed or sorted.

vtop2 now uses its own key map. Arrows and the paging keys move: `↑`/`↓`, `←`/`→` or `Home`/`End` for the top and bottom, `PgUp`/`PgDn`. `Ctrl+U/D/B/F` stay for vim users. Punctuation acts: `[`/`]` sort by CPU/memory, `-`/`+` zoom, `\` opens the Theme Picker, `|` pauses the Process List, `?` shows help, and `.` (or `F1`) shows About. Two presses of `⌫` (or `Delete`) kill the selected Process Group. Every other letter and digit finds the next process whose name starts with it, ignoring case and cycling on repeated presses. The exception is `q`, which still quits, as do `Esc` and `Ctrl+C`. The Footer lists the new keys.

The screen otherwise still matches vtop cell for cell. The reference harness drives vtop with vtop's keys and vtop2 with the equivalent vtop2 keys, renders vtop with vtop2's Footer and sort arrows, and compares every snapshot. `H`/`M`/`L` have no equivalent and are no longer exercised.

## Consequences

- Users coming from vtop must learn new keys. The Footer and `?` show them.
- `q` cannot be used to find a process starting with "q".
- Finding by more than one letter (`ch` → chrome) is not supported yet. Each key press finds by a single character.
