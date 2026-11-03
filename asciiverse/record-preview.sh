#!/bin/sh
# Records asciiverse/rattys-runner.cast, the catalog preview (100x30), with
# hub's castrec (../../hub). Run from the repo after cargo build --release.
# The computer runs from the meadow on (--demo), seed 5, 40 s at 15 frames
# a second (every cell changes every frame, so a full rate makes it 20 MB).
set -eu
hub=${HUB:-../../hub}
home=$(mktemp -d)
CAST_COLS=100 CAST_ROWS=30 HOME="$home" XDG_DATA_HOME="$home/data" \
  python3 "$hub/tools/castrec.py" asciiverse/rattys-runner.cast . "w40;kq" -- target/release/rattys-runner --demo --seed 5 --fps 15
rm -rf "$home"
