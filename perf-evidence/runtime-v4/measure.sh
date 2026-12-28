#!/bin/zsh
set -e
cd "${0:A:h}/../.."
for t in walk_at_night waterworks_walk; do
    for v in v3 v4 v4 v3 v4 v3 v3 v4; do
        echo "TRACE $t VERSION $v"
        ".cache/$v-runtime-test" "$t" --ignored --nocapture --test-threads=1
    done
done
