# Round theme colours to the 256-colour palette, as blessed did

Themes specify colours in hex. The original vtop forced `TERM=xterm-256color`, so blessed rounded every hex colour to the nearest xterm-256 entry, and those rounded colours are what vtop users saw. vtop2 rounds colours the same way, with a port of blessed's `colors.match`, instead of emitting truecolor. Emitting the exact hex values would look "more correct" but would no longer match the original.

## Consequences

The port includes a side effect of blessed's match cache. When blessed built its 8-colour fallback table, it cached each palette colour's nearest match among the first 8 entries. After that, a hex colour that exactly equals a palette entry resolves to one of the 8 basic colours (e.g. `#ffffff` → 7, light grey, not 15). Themes such as wizard and certs looked like that in vtop, so vtop2 keeps it.
