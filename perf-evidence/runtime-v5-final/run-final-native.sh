#!/bin/zsh
set -eu
cd "${0:A:h}/../.."
d="$PWD/perf-evidence/runtime-v5-final"
bin="${QA_BINARY:-$PWD/.cache/native-water-v5}"
for slot in "$@"; do
 case "$slot" in normal*|odd*) ;; *) exit 2;; esac
 home="$PWD/perf-evidence/runtime-v5/profiles/v5-$slot-$(date +%s)-$$"
 mkdir -p "$home"
 export FELLSPAR_HOME="$home" FELLSPAR_NATIVE_WATER_PROBE=1 FELLSPAR_QA_LATENCY=2
 if [[ "$slot" == odd* ]]; then export FELLSPAR_NATIVE_ODD_SIZE=1; else unset FELLSPAR_NATIVE_ODD_SIZE; fi
 "$bin" --for 14 > "$d/$slot.log" 2>&1
 grep -E '^native-window|^native-resize|^native-water-start|^native-water-end|frames in' "$d/$slot.log"
 grep -q '^native-water-end' "$d/$slot.log"
done
