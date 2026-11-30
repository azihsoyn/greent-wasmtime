#!/bin/sh
# Standard performance suite: pingpong (WAT, std) and spawn at 1 and 16 workers.
# usage: scripts/suite.sh [--bin PATH ...] [--env 'K=V ...' ...]
cd "$(dirname "$0")/.." || exit 1
STRESS=guests/stress/target/wasm32-wasip1-threads/release/stress.wasm
for wl in "wat:guests/wat/pingpong.wasm" "std:$STRESS pingpong 100 1000" "spawn:$STRESS spawn 10000"; do
  name=${wl%%:*}; args=${wl#*:}
  # shellcheck disable=SC2086
  scripts/bench.py --repeat 7 --workers 1,16 "$@" -- $args | awk -v n="$name" 'NR>1{printf "%-6s %-32s w=%-3s ms=%s\n", n, $1, $(NF-8), $(NF-7)}'
done
