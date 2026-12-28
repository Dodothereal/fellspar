#!/bin/sh
set -eu
game=$1
out=$2
mkdir -p "$out"
for d in surface cinderdeep skyreach; do
  "$game" shot "$out/$d.png" --dimension "$d" --width 1920 --height 1080 > "$out/$d.log"
done
"$game" shot "$out/reef.png" --x -319.5 --y 4 --z -895.5 --pitch -8 --time 0.38 --width 1920 --height 1080 > "$out/reef.log"
"$game" shot "$out/submerged.png" --x -319.5 --y -2.5 --z -895.5 --pitch 72 --time 0.38 --width 1920 --height 1080 > "$out/submerged.log"
"$game" parade "$out/wildlife.png" --width 1920 --height 1080 > "$out/wildlife.log"

for scene in surface skyreach cinderdeep reef submerged wildlife; do test -s "$out/$scene.png"; done
