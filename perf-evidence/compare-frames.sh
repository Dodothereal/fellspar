#!/bin/sh
set -eu
a=$1; b=$2
printf '%s\n' 'scene,pixels,different,identical,over2,over8,over32,mae,rmse,max'
for scene in surface cinderdeep skyreach reef submerged wildlife; do
  test -s "$a/$scene.png" && test -s "$b/$scene.png"
  printf '%s,' "$scene"; perf-evidence/bin/pixdiff "$a/$scene.png" "$b/$scene.png"
done
