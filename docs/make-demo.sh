#!/bin/sh
# Renders docs/owl.gif and owl.mp4 (needs ffmpeg). Usage: docs/make-demo.sh [output folder]
set -e
cd "$(dirname "$0")/.."; out="${1:-docs}"; font="${FONT:-/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf}"
cap() { printf "drawtext=fontfile=%s:text='%s':enable='between(t,%s,%s)':x=24:y=h-44:fontsize=20:fontcolor=0x3a4356," "$font" "$1" "$2" "$3"; }
v="$(cap 'Walks' 1 3.1)$(cap 'Hops' 3.2 4.85)$(cap 'Flies' 4.9 7.1)$(cap 'Left click' 7.2 9.3)$(cap 'Right click' 9.4 10.5)$(cap 'Shrinks over menus' 10.6 12.5)$(cap 'Scroll' 13.2 15.2)$(cap 'Drag' 15.8 18.2)$(cap 'Loading' 19.2 21.2)$(cap 'Middle click' 21.4 22.9)$(cap 'Curious' 23.1 24.8)$(cap 'Hoot' 24.9 26.6)$(cap 'Types along with you' 26.9 30.3)$(cap 'Loves being petted' 31 35.2)$(cap 'Shaken' 35.4 36.6)$(cap 'Dizzy' 36.7 39.5)$(cap 'Pounces' 40 42.2)$(cap 'Yawns' 42.4 44.4)$(cap 'Coughs up a pellet' 44.5 47.2)$(cap 'Peeks round the edge' 47.8 52)$(cap 'Nap' 53 57)$(cap 'Tawny' 57.2 59.3)$(cap 'Snowy' 59.4 61)"
cargo run -q --release --example demo | ffmpeg -v error -y -f rawvideo -pix_fmt rgba -s 720x420 -r 30 -i - -vf "${v}format=yuv420p" -c:v libx264 -crf 18 -movflags +faststart "$out/owl.mp4"
ffmpeg -v error -y -i "$out/owl.mp4" -vf "fps=20,scale=600:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=96:stats_mode=diff[p];[b][p]paletteuse=dither=none:diff_mode=rectangle" "$out/owl.gif"
