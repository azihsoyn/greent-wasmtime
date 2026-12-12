#!/bin/sh
# Runs a few guests on a ThreadSanitizer build of greent, with and without a
# shared instance (docs/09), and fails on any report. TSan sees the host's Rust
# code, not Wasm compiled by Cranelift.
# Build first (Linux x86_64; TSan does not run on this repo's macOS or Docker
# setups, see docs/09):
#   RUSTFLAGS="-Zsanitizer=thread --cfg greent_tsan" cargo +nightly build -Zbuild-std \
#     --target x86_64-unknown-linux-gnu --release --target-dir target-tsan
set -u
cd "$(dirname "$0")/.."
T=${GREENT_TSAN_BIN:-target-tsan/x86_64-unknown-linux-gnu/release/greent}
S=guests/stress/target/wasm32-wasip1-threads/release/stress.wasm
export TSAN_OPTIONS="halt_on_error=1 exitcode=66 second_deadlock_stack=1"
# TSan runs a signal handler later, at its own sync points, when the stack
# below the stopped wasm is in use again: asynchronous preemption (docs/10)
# would write over it.
export GREENT_ASYNC_PREEMPTION=false
OUT=$(mktemp)
fails=0
runs=0
# The simplest case first: one thread, no shared memory.
if ! GREENT_CACHE=false timeout 600 "$T" --workers 1 guests/wat/writes-table.wat > "$OUT" 2>&1; then
  echo "FAIL without threads:"; tail -20 "$OUT"
fi
# Threads without greent's own stack tricks (handoff, compaction, stack cache).
if ! GREENT_HANDOFF=false GREENT_COMPACT_MS=0 GREENT_STACK_CACHE=false GREENT_CACHE=false \
  timeout 600 "$T" --workers 4 "$S" spawn 200 > "$OUT" 2>&1; then
  echo "FAIL threads without handoff, compaction or stack cache:"; tail -20 "$OUT"
fi
for shared in false true; do
  for args in "$S spawn 200" "$S pingpong 10 200" "guests/wat/thread-globals.wat" \
    "$S deepstack 20 3" "$S timeouts 10 20" "$S sleepers 8 4"; do
    runs=$((runs + 1))
    # shellcheck disable=SC2086
    if ! GREENT_SHARED_INSTANCE=$shared GREENT_CACHE=false timeout 600 "$T" --workers 4 $args > "$OUT" 2>&1; then
      fails=$((fails + 1))
      echo "FAIL shared=$shared: $args"
      grep -m 1 -A 40 "WARNING: ThreadSanitizer" "$OUT" || tail -20 "$OUT"
    fi
  done
done
# A shared GC heap's collections, copied by helper threads from the first
# object (docs/17).
for args in guests/wat/component-spawn-gc-many.wat guests/wat/component-spawn-gc-live.wat; do
  runs=$((runs + 1))
  if ! GREENT_GC_ALONE=0 GREENT_GC_THREADS=4 GREENT_CACHE=false timeout 600 "$T" --workers 4 $args > "$OUT" 2>&1; then
    fails=$((fails + 1))
    echo "FAIL parallel gc: $args"
    grep -m 1 -A 40 "WARNING: ThreadSanitizer" "$OUT" || tail -20 "$OUT"
  fi
done
rm -f "$OUT"
echo "tsan runs=$runs failures=$fails"
[ "$fails" -eq 0 ]
