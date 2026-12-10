# Records docs/demo.gif, the animation at the top of the README.
#
#   brew install vhs ttyd
#   vhs tools/demo.tape        (from the repository root, with vtop2 installed)
#
# The recording shows the real machine: its hostname and its busiest processes.
# Look at the GIF before you commit it.

Output docs/demo.gif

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

Sleep 3s

# Move through the process list.
Down@350ms 5
Sleep 1s
Up@250ms 5
Sleep 500ms

# Sort by memory, then by CPU again.
Type "]"
Sleep 2s
Type "["
Sleep 1s

# Preview themes, then cancel.
Type "\\"
Sleep 800ms
Up@900ms 7
Sleep 900ms
Escape
Sleep 2s

Hide
Type "q"
