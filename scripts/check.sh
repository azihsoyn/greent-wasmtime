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
RAYON=guests/rayon/target/wasm32-wasip1-threads/release/rayon_guest.wasm
# Built by guests/zstd/build.sh (needs wasi-sdk); skipped with a notice when absent.
ZSTD=guests/zstd/out/zstd.wasm
# Built by guests/quickjs/build.sh, the same way.
QJS=guests/quickjs/out/qjs.wasm
# Preopened as /work for the WASI file system checks; the guest leaves it empty.
WORK=$(mktemp -d "${TMPDIR:-/tmp}/greent-check.XXXXXX") || exit 1
BIN=${GREENT_BIN:-./target/release/greent}
# Absolute, for the checks that run in a guest's directory.
BIN=$(cd "$(dirname "$BIN")" && pwd)/$(basename "$BIN")
run() { perl -e 'alarm 60; exec @ARGV' "$BIN" "$@" 2>&1; }
# The guest's panic message (often far above the backtrace), then the last lines.
show() { printf '%s\n' "$1" | grep -m 3 -E 'panicked|check failed'; printf '%s\n' "$1" | tail -5; }
fails=0; runs=0
for w in 1 2 4 16; do
  for i in $(seq "$REPEATS"); do
    for wl in basic wat wasifs wasifs-p1 "spawn 10000" "spawnloop 1000 20" "pingpong 100 1000" "cpu 64 20000000" "timeouts 50 200" sleepers deepstack "rayon 3" "rayon 64"; do
      runs=$((runs + 1))
      case $wl in
        basic) out=$(run --workers $w $BASIC); want="threads=100 received=100 counter=100" ;;
        wat) out=$(run --workers $w --stats guests/wat/pingpong.wat); want="notify_calls=200200" ;;
        wasifs) out=$(run --workers $w --env GREENT_TEST=yes --dir "$WORK::/work" $FS 32); want="wasi-fs ok" ;;
        wasifs-p1) out=$(run --workers $w --env GREENT_TEST=yes --dir "$WORK::/work" $FS_P1 0); want="wasi-fs ok" ;;
        # Parks of 3 ms with the compactor looking every 1 ms: stacks move out and back.
        sleepers)
          out=$(GREENT_COMPACT_MS=1 run --workers $w --stats $S sleepers 200 5)
          printf '%s\n' "$out" | grep -q "compactions: [1-9]" || out="no stack was compacted: $out"
          want="^sleepers " ;;
        # The same with data in the guest stacks: pages below a waiting thread's
        # stack pointer go back to the OS, everything above it must survive.
        deepstack)
          out=$(GREENT_COMPACT_MS=1 run --workers $w --stats $S deepstack 100 5)
          printf '%s\n' "$out" | grep -q "guest_bytes_released: [1-9]" || out="no guest stack page was released: $out"
          want="^deepstack " ;;
        # WASI has no CPU count, so rayon's pool size comes from RAYON_NUM_THREADS.
        rayon*) set -- $wl; out=$(run --workers $w --env RAYON_NUM_THREADS=$2 $RAYON 2); want="^rayon threads=$2 " ;;
        *) set -- $wl; out=$(run --workers $w $S "$@"); want="$1 " ;;
      esac
      if ! printf '%s\n' "$out" | grep -q "$want"; then
        fails=$((fails + 1))
        echo "FAIL workers=$w $wl:"; show "$out"
      fi
    done
  done
done
# TCP: every connection is open before any data flows, so the server holds all
# of them in a blocking read at once (one worker included).
NET=guests/net-echo/target/wasm32-wasip1-threads/release/net_echo.wasm
NET_P1=guests/net-echo/target/wasm32-wasip1/release/net_echo.wasm
free_port() { python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])'; }
net() {  # workers guest connections client-connections-per-run client-runs
  runs=$((runs + 1))
  port=$(free_port)
  perl -e 'alarm 60; exec @ARGV' "$BIN" --workers "$1" --tcplisten "127.0.0.1:$port" "$2" "$3" > "$WORK/net.out" 2>&1 &
  server=$!
  client=""
  for _ in $(seq "$5"); do client="$client$(perl -e 'alarm 60; exec @ARGV' python3 scripts/echo-client.py "$port" "$4" 2>&1)"; done
  wait $server
  if ! grep -q "served connections=$3 " "$WORK/net.out" || printf '%s' "$client" | grep -qv "echo ok"; then
    fails=$((fails + 1))
    echo "FAIL net workers=$1 $2:"; tail -5 "$WORK/net.out"; printf '%s\n' "$client" | tail -5
  fi
  rm "$WORK/net.out"
}
net 1 $NET 200 200 1
net 16 $NET 200 200 1
net 1 $NET_P1 3 1 3

# File calls on the blocking pool.
runs=$((runs + 1))
out=$(run --workers 2 --file-io-pool --env GREENT_TEST=yes --dir "$WORK::/work" $FS 32)
if ! printf '%s\n' "$out" | grep -q "wasi-fs ok"; then
  fails=$((fails + 1))
  echo "FAIL wasifs --file-io-pool:"; show "$out"
fi

# stdin is read off the workers, so one worker still serves it.
runs=$((runs + 1))
out=$(printf 'hello\n' | perl -e 'alarm 60; exec @ARGV' "$BIN" --workers 1 $FS cat 2>&1)
if [ "$out" != "$(printf 'hello\ncopied=6')" ]; then
  fails=$((fails + 1))
  echo "FAIL stdin:"; show "$out"
fi
# Unmodified zstd, compressing with 8 threads in 1 MiB jobs; the round trip must
# give back the input, and the host's zstd (if any) must decode the output.
if [ -f "$ZSTD" ]; then
  cat "$BIN" "$BIN" > "$WORK/in"
  for w in 1 16; do
    runs=$((runs + 1))
    out=$(run --workers $w --dir "$WORK::/w" $ZSTD -q -f -T8 --block-size=1MiB /w/in -o /w/in.zst &&
      run --workers $w --dir "$WORK::/w" $ZSTD -q -f -d /w/in.zst -o /w/back)
    if [ $? -ne 0 ] || ! cmp -s "$WORK/in" "$WORK/back" ||
      { command -v zstd > /dev/null && ! zstd -q -d -c "$WORK/in.zst" | cmp -s - "$WORK/in"; }; then
      fails=$((fails + 1))
      echo "FAIL zstd workers=$w:"; printf '%s\n' "$out" | tail -5
    fi
    rm -f "$WORK/in.zst" "$WORK/back"
  done
  rm "$WORK/in"
else
  echo "skip zstd: $ZSTD not built (guests/zstd/build.sh)"
fi
# QuickJS's os.Worker: QuickJS's own worker test, a shared counter that 16
# workers add to while another blocks in Atomics.wait, and deep recursion in a
# worker, which must end in a RangeError rather than overflow its stack.
# TypeScript: workers written in TypeScript, an error's position in the .ts
# source, and an enum (which needs code generated) rejected with its position.
# Lazily created intrinsics: used before their global bindings are read, and
# created by reading a message in a worker that has not used them.
# The Web Worker API: workers with a nested worker that end by themselves,
# terminate() of a busy and an idle worker, and errors reaching onerror.
# go() (qjs:tasks): results, tasks starting tasks, errors, functions that
# cannot be sent, and 10,000 small tasks.
# node:worker_threads: workerData, an error while loading, terminate() and a
# nested worker.
# qjs:channel: unbuffered and buffered channels between tasks, ping-pong, a
# channel in a message on a channel, close(), trySend/tryRecv, select/trySelect,
# and a channel sent to a Web Worker.
# Web APIs: structuredClone, a worker's name, importScripts (JS and TS),
# MessageChannel/MessagePort within a thread and through a worker.
# node:worker_threads extras: ports with Node's listeners, receiveMessageOnPort,
# close events, eval, stdout capture, process.exit in a worker, resourceLimits
# (an 8 MB worker running out of memory) and node:process.
# More APIs: channels holding each other are freed (and a reachable pair is
# not), BroadcastChannel across workers, a transferred port detached in the
# sender, require for built-in modules (in eval workers and createRequire).
# Deadlock detection: the main thread, and two tasks, waiting for channels
# nobody can send on, and a worker in Atomics.wait nobody notifies, are
# reported (exit 2); tasks a timer will wake, and a notified worker, are not.
if [ -f "$QJS" ]; then
  for w in 1 4; do
    for wl in test_worker app-fallback atomics deep ts-workers ts-throws ts-enum lazy lazy-bindings lazy-message web web-terminate web-error-top web-error-handler tasks node chan deadlock web-apis node-extras api-more shared-struct shared-struct-atomics shared-struct-handoff; do
      runs=$((runs + 1))
      case $wl in
        test_worker) out=$(cd guests/quickjs/src/tests && run --workers $w --dir . ../../out/qjs.wasm test_worker.js && echo ok); want=ok ;;
        # What greent-tsc cannot compile runs on QuickJS.
        app-fallback) out=$(cd guests/quickjs/js && GREENT_QUICKJS=../out/qjs.wasm run --workers $w --dir . fallback.js 4); want="fallback 5" ;;
        atomics) out=$(cd guests/quickjs/js && run --workers $w --dir . ../out/qjs.wasm atomics.js 16 1000); want="counter 16000 (expected 16000)" ;;
        deep) out=$(cd guests/quickjs/js && run --workers $w --dir . ../out/qjs.wasm deep.js); want="RangeError: Maximum call stack size exceeded" ;;
        ts-workers) out=$(cd guests/quickjs/js && run --workers $w --dir . ../out/qjs.wasm workers.ts 16); want="sum 1496 (expected 1496)" ;;
        # SharedStructType: 8 workers write one root struct while the shared
        # GC heap is collected (with stack compaction pausing for it).
        shared-struct) out=$(cd guests/quickjs/js && GREENT_SHARED_INSTANCE=true GREENT_SHARED_STRUCTS=true run --workers $w --dir . ../out/qjs.wasm shared-struct.js 8 1000000); want="ok 8 workers" ;;
        shared-struct-handoff) out=$(cd guests/quickjs/js/chan && GREENT_SHARED_INSTANCE=true GREENT_SHARED_STRUCTS=true run --workers $w --dir . ../../out/qjs.wasm shared-struct-handoff.ts 200000 8 3000000); want="ok 200000 round trips" ;;
        shared-struct-atomics) out=$(cd guests/quickjs/js && GREENT_SHARED_INSTANCE=true GREENT_SHARED_STRUCTS=true run --workers $w --dir . ../out/qjs.wasm shared-struct-atomics.js 8 50000 30); want="ok 8 workers" ;;
        ts-throws) out=$(cd guests/quickjs/js && run --workers $w --dir . ../out/qjs.wasm throws.ts); want="    at f (throws.ts:3:71)" ;;
        ts-enum) out=$(cd guests/quickjs/js && run --workers $w --dir . ../out/qjs.wasm enum.ts); want=" --> enum.ts:1:1" ;;
        lazy) out=$(cd guests/quickjs/js && run --workers $w --dir . ../out/qjs.wasm lazy.js); want="true b 2 {\"0\":[2],\"1\":[1,3]} true true 2 true 1,2 6 4 function 1970-01-01T00:00:00.000Z function [object Float64Array] true" ;;
        lazy-bindings) out=$(cd guests/quickjs/js && run --workers $w --dir . ../out/qjs.wasm lazy.js); want="undefined 42 function [object Map]" ;;
        lazy-message) out=$(cd guests/quickjs/js && run --workers $w --dir . ../out/qjs.wasm lazy-message.js); want="1970-01-01T00:00:00.000Z true 2.5 true 1" ;;
        web) out=$(cd guests/quickjs/js/web && run --workers $w --dir . ../../out/qjs.wasm main.ts); want="squares 4 9 16" ;;
        web-terminate) out=$(cd guests/quickjs/js/web && run --workers $w --dir . ../../out/qjs.wasm terminate.ts); want="terminated both" ;;
        web-error-top) out=$(cd guests/quickjs/js/web && run --workers $w --dir . ../../out/qjs.wasm errors.ts); want="top: TypeError: bad 1 at throw-top.ts:2" ;;
        web-error-handler) out=$(cd guests/quickjs/js/web && run --workers $w --dir . ../../out/qjs.wasm errors.ts); want="handler: RangeError: no 1 at throw-in-handler.ts:2" ;;
        tasks) out=$(cd guests/quickjs/js/tasks && run --workers $w --dir . ../../out/qjs.wasm main.ts | grep -v '^time'); want=$(printf '%s\n' "results true" "nested 81845 81845" "error true no 3" "closure 2" \
            "refused TypeError: go(): pass a function exported from a module" "refused TypeError: go(): pass a function exported from a module" \
            "refused TypeError: go(): inMain is in the main script, which a worker would run again; export it from another module" "many 10000 true") ;;
        node) out=$(cd guests/quickjs/js/node && run --workers $w --dir . ../../out/qjs.wasm main.ts); want=$(printf '%s\n' "main true 0" \
            'message {"square":49,"isMainThread":false,"threadId":1} | exit 0' "error TypeError: broken 1 | exit 1" \
            'message "spinning" | exit 1' "terminated 1" "message 1 | message 2 | message 3 | exit 0") ;;
        chan) out=$(cd guests/quickjs/js/chan && run --workers $w --dir . ../../out/qjs.wasm main.ts); want=$(printf '%s\n' "unbuffered 499500" \
            "buffered 4000 7998000" "ping-pong 1000 pong done" "through a channel in a message" "send after close: TypeError send on a closed channel" \
            'recv {"value":1,"done":false} {"done":true}' "[object Channel] true" "capacity -1: RangeError" \
            "unbuffered try false undefined" "with a receiver true false 2" 'buffered try true false {"value":1,"done":false} undefined' \
            'closed try {"done":true}' "trySend after close: TypeError" "select merge 124750 624750" "trySelect none undefined" \
            "both chosen true" 'send case {"index":0,"done":false} hi' 'select waits {"index":0,"value":"late","done":false}' \
            "select send after close: TypeError" 'select closed {"index":0,"done":true}' "no cases: RangeError" "not a channel: TypeError" \
            "select-select same thread 0 a" "select send, then recv in a task z 0" "trySend to a waiting select true t" \
            'tryRecv from a waiting select {"value":"u","done":false} 0' "select-select between tasks 600 389700" \
            "len/cap 2 3 0" "strings abc 日本語 😀 0" "handoff true 1" "web worker 5050 true") ;;
        deadlock) DL="qjs: deadlock: every thread is waiting (for a channel, a message or Atomics.wait), and none of them can wake another"
          out=$(cd guests/quickjs/js/chan && for f in deadlock-main.ts deadlock-tasks.ts deadlock-not.ts deadlock-atomics.ts deadlock-atomics-not.ts; do run --workers $w --dir . ../../out/qjs.wasm $f; echo "exit $?"; done)
          want=$(printf '%s\n' "waiting" "$DL" "exit 2" \
            "waiting" "$DL" "exit 2" \
            "relayed 42 relay done" "exit 0" "waiting" "$DL" "exit 2" "woken" "exit 0") ;;
        web-apis) out=$(cd guests/quickjs/js/web && run --workers $w --dir . ../../out/qjs.wasm apis.ts && run --workers $w --dir . ../../out/qjs.wasm ports.ts)
          want=$(printf '%s\n' "structuredClone true true [1,2] x 0" "worker helper 42 ts too" "[object MessagePort] true" "MessagePort(): TypeError" \
            "port2 got 21" "port1 got 42 true" "from worker port hello back, from a worker") ;;
        node-extras) out=$(cd guests/quickjs/js/node && run --workers $w --dir . ../../out/qjs.wasm extras.ts)
          want=$(printf '%s\n' 'receiveMessageOnPort {"message":{"n":1}} undefined' "once 7" "port1 closed" "eval worker via port 42" \
            'stdout "hello from worker 64\n" exit 3 64' "limit: InternalError out of memory" "main true symbol {} wasi true object bigint") ;;
        api-more) out=$(cd guests/quickjs/js && (cd chan && run --workers $w --dir . ../../out/qjs.wasm cycle.ts) && (cd web && run --workers $w --dir . ../../out/qjs.wasm broadcast.ts) && (cd node && run --workers $w --dir . ../../out/qjs.wasm req.ts))
          want=$(printf '%s\n' "reachable ok" "broadcast local saw ping | w1 saw ping | w2 saw ping news" "after close: TypeError" \
            "transferred port works: hi back, from a worker" "same instance true true function" "fs: TypeError" "eval with require: 42") ;;
      esac
      # these: the whole output; the others: one line of it
      case $wl in tasks|node|chan|deadlock|web-apis|node-extras|api-more) whole=1 ;; *) whole=0 ;; esac
      if { [ $whole = 1 ] && [ "$out" != "$want" ]; } ||
        { [ $whole = 0 ] && ! printf '%s\n' "$out" | grep -qxF "$want"; }; then
        fails=$((fails + 1))
        echo "FAIL qjs $wl workers=$w:"; show "$out"
      fi
    done
  done
else
  echo "skip qjs: $QJS not built (guests/quickjs/build.sh)"
fi
# A shared instance keeps tables per thread for modules that write them.
runs=$((runs + 1))
out=$(GREENT_SHARED_INSTANCE=true run guests/wat/writes-table.wat)
if [ $? -ne 0 ] || printf '%s\n' "$out" | grep -q "not sharing the instance"; then
  fails=$((fails + 1))
  echo "FAIL shared-instance writes-table:"; show "$out"
fi
# Mutable globals stay per thread, also past the four held inline and for v128.
runs=$((runs + 1))
out=$(GREENT_SHARED_INSTANCE=true run guests/wat/five-mutable-globals.wat)
if [ $? -ne 0 ] || printf '%s\n' "$out" | grep -q "not sharing the instance"; then
  fails=$((fails + 1))
  echo "FAIL shared-instance five-mutable-globals:"; show "$out"
fi
# A mutable funcref global keeps the instance per thread, instead of trapping
# when a thread starts (GC references are traced per thread, docs/17).
runs=$((runs + 1))
out=$(GREENT_SHARED_INSTANCE=true run --workers 8 guests/wat/ref-globals.wat)
if [ $? -ne 0 ] || ! printf '%s\n' "$out" | grep -q "a mutable global holds function references"; then
  fails=$((fails + 1))
  echo "FAIL ref-globals:"; show "$out"
fi
for shared in false true; do
  for w in 1 8; do
    for m in thread-globals thread-tables reset-globals multi-memory memory64; do
      runs=$((runs + 1))
      out=$(GREENT_SHARED_INSTANCE=$shared run --workers $w guests/wat/$m.wat)
      if [ $? -ne 0 ]; then
        fails=$((fails + 1))
        echo "FAIL $m shared=$shared workers=$w:"; show "$out"
      fi
    done
  done
done
# Shared structs through handles in a shared table, which the module writes
# (table.grow), while the shared GC heap is collected (needs the shared
# instance, so it is on even in the battery without it).
for w in 1 8; do
  for alone in 0 4096; do
    runs=$((runs + 1))
    out=$(GREENT_SHARED_INSTANCE=true GREENT_GC_ALONE=$alone run --workers $w guests/wat/shared-struct-handles.wat)
    if [ $? -ne 0 ]; then
      fails=$((fails + 1))
      echo "FAIL shared-struct-handles workers=$w GREENT_GC_ALONE=$alone:"; show "$out"
    fi
    # The same through the greent.ss_* imports (src/shared_struct.wat).
    runs=$((runs + 1))
    out=$(GREENT_SHARED_INSTANCE=true GREENT_SHARED_STRUCTS=true GREENT_GC_ALONE=$alone run --workers $w guests/wat/shared-struct-imports.wat)
    if [ $? -ne 0 ]; then
      fails=$((fails + 1))
      echo "FAIL shared-struct-imports workers=$w GREENT_GC_ALONE=$alone:"; show "$out"
    fi
  done
done
# A wait on a memory the module did not declare shared traps (not blocks),
# with Wasmtime's trap for it.
runs=$((runs + 1))
out=$(run guests/wat/unshared-wait.wat)
code=$?
if [ $code -eq 0 ] || ! printf '%s\n' "$out" | grep -q "atomic wait on non-shared memory"; then
  fails=$((fails + 1))
  echo "FAIL unshared-wait:"; show "$out"
fi
# A component spawns threads with shared-everything-threads' thread.spawn-ref
# and thread.spawn-indirect; it exits 0 when all of them ran.
runs=$((runs + 1))
out=$(run guests/wat/component-spawn.wat)
if [ $? -ne 0 ]; then
  fails=$((fails + 1))
  echo "FAIL component-spawn:"; show "$out"
fi
# The threads of its `shared` spawns wait for each other without yielding, so
# it ends only if they run in parallel.
runs=$((runs + 1))
out=$(run guests/wat/component-spawn-parallel.wat)
if [ $? -ne 0 ]; then
  fails=$((fails + 1))
  echo "FAIL component-spawn-parallel:"; show "$out"
fi
# Threads of `shared` spawns allocate in one shared GC heap, enough for
# several collections, and check that what they keep survived.
runs=$((runs + 1))
out=$(run guests/wat/component-spawn-gc.wat)
if [ $? -ne 0 ]; then
  fails=$((fails + 1))
  echo "FAIL component-spawn-gc:"; show "$out"
fi
# The same with 40 threads, with async preemption (GC safepoint sites) and
# with epoch checks.
for ap in true false; do
  runs=$((runs + 1))
  out=$(GREENT_ASYNC_PREEMPTION=$ap run guests/wat/component-spawn-gc-many.wat)
  if [ $? -ne 0 ]; then
    fails=$((fails + 1))
    echo "FAIL component-spawn-gc-many async_preemption=$ap:"; show "$out"
  fi
done
# Collections of the shared heap copy with helper threads from the first
# object (GREENT_GC_ALONE=0), and with 1 and 4 threads a large live set.
for ap in true false; do
  runs=$((runs + 1))
  out=$(GREENT_GC_ALONE=0 GREENT_ASYNC_PREEMPTION=$ap run guests/wat/component-spawn-gc-many.wat)
  if [ $? -ne 0 ]; then
    fails=$((fails + 1))
    echo "FAIL component-spawn-gc-many GREENT_GC_ALONE=0 async_preemption=$ap:"; show "$out"
  fi
done
for t in 1 4; do
  runs=$((runs + 1))
  out=$(GREENT_GC_ALONE=0 GREENT_GC_THREADS=$t run guests/wat/component-spawn-gc-live.wat)
  if [ $? -ne 0 ]; then
    fails=$((fails + 1))
    echo "FAIL component-spawn-gc-live GREENT_GC_THREADS=$t:"; show "$out"
  fi
done
# The young part of a shared heap: little of it, so that there are many
# collections, and none (GREENT_GENERATIONAL_GC=false).
for g in component-spawn-gc-many component-spawn-gc-live shared-struct-handles; do
  for ap in true false; do
    runs=$((runs + 1))
    out=$(GREENT_SHARED_INSTANCE=true GREENT_GC_YOUNG=1048576 GREENT_ASYNC_PREEMPTION=$ap run guests/wat/$g.wat)
    if [ $? -ne 0 ]; then
      fails=$((fails + 1))
      echo "FAIL $g GREENT_GC_YOUNG=1048576 async_preemption=$ap:"; show "$out"
    fi
  done
  runs=$((runs + 1))
  out=$(GREENT_SHARED_INSTANCE=true GREENT_GENERATIONAL_GC=false run guests/wat/$g.wat)
  if [ $? -ne 0 ]; then
    fails=$((fails + 1))
    echo "FAIL $g GREENT_GENERATIONAL_GC=false:"; show "$out"
  fi
done
# Every small collection is shared with the stopped threads from the first
# object (GREENT_GC_ALONE=0), also with more threads than workers.
for g in component-spawn-gc-many component-spawn-gc-live; do
  for w in 2 4; do
    runs=$((runs + 1))
    out=$(GREENT_GC_ALONE=0 GREENT_GC_YOUNG=262144 run --workers $w guests/wat/$g.wat)
    if [ $? -ne 0 ]; then
      fails=$((fails + 1))
      echo "FAIL $g GREENT_GC_ALONE=0 GREENT_GC_YOUNG=262144 workers=$w:"; show "$out"
    fi
  done
done
# A parallel thread uses the libcalls of the instance the component's store
# owns: memory waits and notifies, bulk memory, and a shared table.
runs=$((runs + 1))
out=$(run guests/wat/component-spawn-libcalls.wat)
if [ $? -ne 0 ]; then
  fails=$((fails + 1))
  echo "FAIL component-spawn-libcalls:"; show "$out"
fi
# More parallel threads than workers: spinning threads give up their worker
# at epoch checks, and waiting threads park.
for g in component-spawn-preempt component-spawn-park; do
  runs=$((runs + 1))
  out=$(run guests/wat/$g.wat)
  if [ $? -ne 0 ]; then
    fails=$((fails + 1))
    echo "FAIL $g:"; show "$out"
  fi
done
# Core instances of two modules with thread_local globals share a store
# context, each in its own slots, and the threads run in parallel.
runs=$((runs + 1))
out=$(run guests/wat/component-spawn-instances.wat)
if [ $? -ne 0 ]; then
  fails=$((fails + 1))
  echo "FAIL component-spawn-instances:"; show "$out"
fi
# Three core instances of one module with thread_local globals share a
# store context, each in its own run of slots, and the threads run in parallel.
runs=$((runs + 1))
out=$(run guests/wat/component-spawn-copies.wat)
if [ $? -ne 0 ]; then
  fails=$((fails + 1))
  echo "FAIL component-spawn-copies:"; show "$out"
fi
# Threads grow one shared table at once while reading its newest elements:
# each element is filled in before other threads can see it.
runs=$((runs + 1))
out=$(run guests/wat/component-spawn-table-grow.wat)
if [ $? -ne 0 ]; then
  fails=$((fails + 1))
  echo "FAIL component-spawn-table-grow:"; show "$out"
fi
# A thread of a `shared` spawn traps while run waits forever: the run must
# fail at once, with the trap.
runs=$((runs + 1))
out=$(run guests/wat/component-spawn-trap.wat)
code=$?
if [ $code -ne 1 ] || ! printf '%s\n' "$out" | grep -q "unreachable"; then
  fails=$((fails + 1))
  echo "FAIL component-spawn-trap (exit $code):"; show "$out"
fi
# Guests that try to break the host: each must end on its own (exit status 0,
# or 1 for a refused module), never panic or abort the host.
for g in empty-buffer-at-end deep-typescript; do
  runs=$((runs + 1))
  out=$(run guests/wat/$g.wat)
  if [ $? -ne 0 ]; then
    fails=$((fails + 1))
    echo "FAIL $g:"; show "$out"
  fi
done
runs=$((runs + 1))
out=$(run guests/wat/invalid-tag.wat)
if [ $? -ne 1 ] || ! printf '%s\n' "$out" | grep -q "unknown tag"; then
  fails=$((fails + 1))
  echo "FAIL invalid-tag:"; show "$out"
fi
runs=$((runs + 1))
out=$(run --max-threads 100 guests/wat/max-threads.wat)
if [ $? -ne 0 ]; then
  fails=$((fails + 1))
  echo "FAIL max-threads:"; show "$out"
fi
# 2^26 iovecs in one call: the host reads only the first 1024. Copying them
# all took 1.5 GB.
runs=$((runs + 1))
rss_mb=$(python3 -c '
import resource, subprocess, sys
code = subprocess.run(sys.argv[1:], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=60).returncode
rss = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
print(-1 if code else rss // (1 << 20 if sys.platform == "darwin" else 1 << 10))' "$BIN" guests/wat/many-iovecs.wat)
if [ "$rss_mb" -lt 0 ] || [ "$rss_mb" -gt 200 ]; then
  fails=$((fails + 1))
  echo "FAIL many-iovecs: exit status or peak memory (MB): $rss_mb"
fi
# greent.prefetch neither traps nor disturbs the values around it, at any address.
runs=$((runs + 1))
out=$(run guests/wat/prefetch.wat)
if [ $? -ne 0 ]; then
  fails=$((fails + 1))
  echo "FAIL prefetch:"; show "$out"
fi
# Comparing `a & b` with 0 (lowered to `test`/`tst`) agrees with the plain
# comparison for every condition.
runs=$((runs + 1))
out=$(run guests/wat/band-compare.wat)
if [ $? -ne 0 ]; then
  fails=$((fails + 1))
  echo "FAIL band-compare:"; show "$out"
fi
# Every register survives being stopped by preemption (by a signal anywhere
# in the code, or at an epoch check): more threads than workers keep yielding.
runs=$((runs + 1))
out=$(run --workers 3 --stats guests/wat/preempt-registers.wat)
if [ $? -ne 0 ] || ! printf '%s\n' "$out" | grep -q "preemptions=[1-9]"; then
  fails=$((fails + 1))
  echo "FAIL preempt-registers:"; show "$out"
fi
# Wasm exceptions thrown and caught on green threads keep their payloads while
# preemption stops the threads (with or without signals).
for ap in true false; do
  runs=$((runs + 1))
  out=$(GREENT_ASYNC_PREEMPTION=$ap run --workers 3 --stats guests/wat/exceptions-threads.wat)
  if [ $? -ne 0 ] || ! printf '%s\n' "$out" | grep -q "preemptions=[1-9]"; then
    fails=$((fails + 1))
    echo "FAIL exceptions-threads (async preemption $ap):"; show "$out"
  fi
done
# A trap on a spawned thread is reported the same way, with the guest's
# function names, whether or not the thread runs a shared instance.
runs=$((runs + 1))
trap_default=$(GREENT_SHARED_INSTANCE=false run $S trap); code_default=$?
trap_shared=$(GREENT_SHARED_INSTANCE=true run $S trap); code_shared=$?
if [ $code_default -eq 0 ] || [ $code_default -ne $code_shared ] || [ "$trap_default" != "$trap_shared" ] ||
  ! printf '%s\n' "$trap_shared" | grep -q "trap_in_thread"; then
  fails=$((fails + 1))
  echo "FAIL trap report (exit $code_default / $code_shared):"; printf '%s\n' "$trap_default" "$trap_shared" | tail -12
fi
rmdir "$WORK"
echo "runs=$runs failures=$fails"
[ "$fails" -eq 0 ]
