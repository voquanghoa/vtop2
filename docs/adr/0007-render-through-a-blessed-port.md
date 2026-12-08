# Paint the screen through a port of blessed, not with ratatui widgets

vtop2 draws its whole screen with `src/blessed.rs`, a port of the parts of blessed 0.1.81 that vtop used: tag parsing, word wrapping, `{|}` alignment, SGR attribute tracking, borders, labels and list items. ratatui is used only as the terminal backend and buffer. Its `Block`, `List` and `Paragraph` widgets wrap, align, fill and style cells differently. Some of the differences are visible: vtop's footer word-wraps so that its tail falls off-screen, a colour reset inside a box returns to the box's colour and not the terminal's, and a newline after a full line is skipped. A pixel-exact copy of vtop needs blessed's own rules.

## Consequences

- Fidelity is tested end to end. `tools/reference/screen.js` runs vtop's real `app.js` inside blessed with a fake terminal and pinned inputs, and `dashboard::reference_tests` compares every cell (character, colours and bold) at several sizes, with every theme, and after scripted key presses, mouse events and resizes.
- New screen features should be expressed as blessed-style elements, not ratatui widgets, or they will look different from the rest of the screen.
