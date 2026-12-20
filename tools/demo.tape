# The recording inside docs/demo.gif. Run tools/demo.sh, not this file: the
# script also adds the frame. The vtop2 found first in PATH is recorded: to
# record a build that is not released yet, run
# `PATH="$PWD/target/release:$PATH" tools/demo.sh`.
#
# The recording shows the real machine: its hostname, the Overview and its
# busiest processes. Look at the GIF before you commit it.

Output target/demo-raw.gif

Require vtop2

Set Shell "bash"
Set FontFamily "Menlo"
Set FontSize 14
Set Width 1080
Set Height 640
Set Padding 8
Set Framerate 10
Set Theme { "background": "#1e1e1e", "foreground": "#d4d4d4" }

# An empty HOME, so the recording starts from the defaults and saves nothing.
# Wait for the charts to fill before recording.
Hide
Type "HOME=$(mktemp -d) vtop2 --theme parallax --update-interval 100"
Enter
Sleep 12s
Show

Sleep 2500ms

# Move through the Process List, the Focused Panel at start.
Down@350ms 4
Sleep 800ms
Up@300ms 4
Sleep 500ms

# ↑ on the first row focuses the Overview above it. The rows re-sort while
# recording, so press it a few more times: at the Overview's first line, with
# no Panel above, ↑ does nothing.
Up@500ms 3
Sleep 1500ms

# Fill the screen with the Overview, scroll it, and go back.
Space
Sleep 1500ms
Down@250ms 8
Sleep 1s
Space
Sleep 1s

# Focus the CPU Chart and zoom it in; the Memory Chart keeps its zoom.
Left
Sleep 900ms
Type "+"
Sleep 900ms
Type "+"
Sleep 1500ms

# Preview themes from the website's list, then cancel.
Type "\\"
Sleep 900ms
Up@150ms 4
Sleep 1200ms
Up@150ms 3
Sleep 1200ms
Up
Sleep 1200ms
Up@150ms 2
Sleep 1200ms
Up
Sleep 1200ms
Escape
Sleep 2s

Hide
Type "q"
