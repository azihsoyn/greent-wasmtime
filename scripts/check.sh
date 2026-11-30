#!/bin/sh
# Correctness battery: every guest workload, several worker counts, repeated.
# usage: scripts/check.sh [repeats]   (env vars such as GREENT_HANDOFF pass through;
#        GREENT_BIN overrides the binary, default target/release/greent)
cd "$(dirname "$0")/.." || exit 1
REPEATS=${1:-3}
S=guests/stress/target/wasm32-wasip1-threads/release/stress.wasm
BASIC=guests/threads-basic/target/wasm32-wasip1-threads/release/threads_basic.wasm
FS=guests/wasi-fs/target/wasm32-wasip1-threads/release/wasi_fs.wasm
# The same checks built for wasm32-wasip1 (no threads, the module defines its own memory).
FS_P1=guests/wasi-fs/target/wasm32-wasip1/release/wasi_fs.wasm
# Preopened as /work for the WASI file system checks; the guest leaves it empty.
WORK=$(mktemp -d)
BIN=${GREENT_BIN:-./target/release/greent}
run() { perl -e 'alarm 60; exec @ARGV' "$BIN" "$@" 2>&1; }
fails=0; runs=0
for w in 1 2 4 16; do
  for i in $(seq "$REPEATS"); do
    for wl in basic wat wasifs wasifs-p1 "spawn 10000" "spawnloop 1000 20" "pingpong 100 1000" "cpu 64 20000000" "timeouts 50 200"; do
      runs=$((runs + 1))
      case $wl in
        basic) out=$(run --workers $w $BASIC); want="threads=100 received=100 counter=100" ;;
        wat) out=$(run --workers $w --stats guests/wat/pingpong.wat); want="notify_calls=200200" ;;
        wasifs) out=$(run --workers $w --env GREENT_TEST=yes --dir "$WORK::/work" $FS 32); want="wasi-fs ok" ;;
        wasifs-p1) out=$(run --workers $w --env GREENT_TEST=yes --dir "$WORK::/work" $FS_P1 0); want="wasi-fs ok" ;;
        *) set -- $wl; out=$(run --workers $w $S "$@"); want="$1 " ;;
      esac
      if ! printf '%s\n' "$out" | grep -q "$want"; then
        fails=$((fails + 1))
        echo "FAIL workers=$w $wl:"; printf '%s\n' "$out" | tail -5
      fi
    done
  done
done
# stdin is read off the workers, so one worker still serves it.
runs=$((runs + 1))
out=$(printf 'hello\n' | perl -e 'alarm 60; exec @ARGV' "$BIN" --workers 1 $FS cat 2>&1)
if [ "$out" != "$(printf 'hello\ncopied=6')" ]; then
  fails=$((fails + 1))
  echo "FAIL stdin:"; printf '%s\n' "$out" | tail -5
fi
rmdir "$WORK"
echo "runs=$runs failures=$fails"
[ "$fails" -eq 0 ]
