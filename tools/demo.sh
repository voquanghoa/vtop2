#!/bin/sh
# Records docs/demo.gif, the animation at the top of the README: vhs records
# vtop2 (tools/demo.tape), then ffmpeg puts the recording into the frame
# (tools/demo-frame.png).
#
#   brew install vhs ttyd ffmpeg
#   tools/demo.sh
#
# `tools/demo.sh --frame-only` reuses the last recording.
#
# After a change to tools/demo-frame.html, render the PNG again:
#
#   "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" --headless=new \
#       --force-device-scale-factor=1 --window-size=1220,832 \
#       --screenshot="$PWD/tools/demo-frame.png" "file://$PWD/tools/demo-frame.html"
set -eu
cd "$(dirname "$0")/.."
mkdir -p target

[ "${1:-}" = "--frame-only" ] || vhs tools/demo.tape

ffmpeg -v error -y \
    -loop 1 -framerate 10 -i tools/demo-frame.png \
    -i target/demo-raw.gif \
    -filter_complex "[0][1]overlay=70:110:shortest=1,split[a][b];[a]palettegen=stats_mode=full[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle" \
    docs/demo.gif
