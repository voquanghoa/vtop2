# Keys act on the Focused Panel

Up to 0.1.9, every key worked on one fixed target: arrows always moved the Process List, `-`/`+` zoomed both charts, `Tab` opened the Full Screen Overview and `Enter` opened Process Details. That left no keys for a Panel that needs its own (the Overview could only be scrolled with the mouse), and `⌫⌫` killed a Process Group whatever the user was looking at.

Now exactly one Panel is the Focused Panel, the Process List when vtop2 starts. Keys that belong to a Panel act only when it is focused: moving, sorting, Find, Pause and Kill Group in the Process List; scrolling in the Overview; `-`, `+` and `0` (reset) in a chart, each chart with its own saved Zoom Level. The Theme Picker, Help, About, Update and quitting work from any Panel. The Focused Panel has a heavy border in the theme's chart colour and a bold label; every other Panel has a light border in the chart border colour. The Footer lists the Focused Panel's keys, with the arrows as one `←↕→ Move`, as they move both within a Panel and between Panels.

`Tab` and `Shift+Tab` move the focus in reading order, skipping a hidden Overview, and a click focuses the Panel under it. A key a Panel does not use falls through to a shared meaning: `Enter` opens Full Screen, and an arrow moves the focus to the neighbouring Panel. An arrow also does so once it has reached an edge: `↑` at the first row of the Process List focuses the Overview above it, and `↓` at the last line of the Overview focuses the Process List below it. `Space` opens and closes Full Screen in every Panel that has one, so it is the one key that always does. The charts have none yet. In Full Screen, `Tab` and arrows do not change Panel.

## Consequences

- `Tab` changed meaning after one Release: it no longer opens the Full Screen Overview.
- `←`/`→` no longer jump to the top and bottom of the Process List (`Home`/`End` still do), so that they can move the focus out of it. This changes ADR 0009.
- `Enter` means two things: Process Details in the Process List, Full Screen elsewhere. A Panel that later needs `Enter` takes it from Full Screen, which `Space` still opens.
- The Search no longer takes spaces. It already ignored them when matching.
- The reference harness draws every border as vtop did before it compares screens, and turns each zoom key of vtop into a zoom of each chart in turn.
- The theme's table border colour now only colours popups. A theme with two border colours (candy, gooey, prism) shows one of them on the Panels.
- Holding `↓` to scroll the Overview runs on into the Process List and then moves its selection.
- vtop's `↑` at the first row did nothing, so the reference harness skips it there.
- The Process List's Footer must fit in 80 columns, so it leaves out `Space` (the `[□]` icon shows that Full Screen exists) and `Tab` (the arrows move the focus too). The project URL is left out when it does not fit after the keys.
- A terminal too small for the Overview has no way to open the Full Screen Overview.

## Considered options

- **`Enter` opens Full Screen everywhere, Process Details moves to a second `Enter` in the Full Screen Process List**: rejected. Process Details is used far more often than Full Screen.
- **One Zoom Level for both charts**: rejected. With the zoom keys tied to a focused chart, zooming one chart and seeing the other change is surprising.
- **A double border, or only a colour, for the Focused Panel**: rejected. A double border looks like a light one at common font sizes, and a colour alone is lost on themes whose colours are close and on colour-blind users.
- **Show the focus only after the first `Tab`**: rejected. The user would not know that `⌫⌫` acts on the Process List.
