# Round theme colours to the 256-colour palette, as blessed did

Themes specify colours in hex. The original vtop forced `TERM=xterm-256color`, so blessed rounded every hex colour to the nearest xterm-256 entry, and those rounded colours are what vtop users saw. vtop2 rounds colours the same way, with a port of blessed's `colors.match`, instead of emitting truecolor. Emitting the exact hex values would look "more correct" but would no longer match the original.
