#!/bin/sh
# Run only after builds/tests are finished and GPUs idle. From repository root:
# sh perf-evidence/measure.sh /absolute/path/to/A /absolute/path/to/B run-output
set -eu
A=$1; B=$2; out=$3
mkdir -p "$out"
. perf-evidence/env.sh
for pair in A1 B1 B2 A2 A3 B3 B4 A4; do
  case "$pair" in A*) bin=$A;; B*) bin=$B;; esac
  ts=$(date -u '+%Y-%m-%dT%H:%M:%SZ')
  printf '%s %s %s ' "$ts" "$pair" "$bin" >> "$out/order.txt"; uptime >> "$out/order.txt"
  /usr/bin/time -l "$bin" bench --json "$out/$pair.json" >"$out/$pair.log" 2>&1 || exit 1
done
