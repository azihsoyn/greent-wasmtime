;; Multi-memory on green threads. Memory 0 is greent's shared memory; memories
;; 1 (declared unshared) and 2 (declared shared) are defined by the module, so
;; each thread's instance has its own, as in wasi-threads. THREADS threads each
;; check that theirs start from the data segments (not another thread's
;; writes, even when an instance would be reused), write their own values,
;; and check them after parking. Atomics on memories 1 and 2 stay Wasmtime's:
;; notify finds no waiter, and a wait on memory 2 times out. The main thread's
;; memories 1 and 2 must keep its own values. Any mix-up traps (nonzero exit).
;; Memory 0: [0] finished-thread counter, [4] mismatch counter, [8] always 0
;; (parked on with a timeout to interleave).
(module
  (import "env" "memory" (memory 1 1 shared))
  (import "wasi" "thread-spawn" (func $spawn (param i32) (result i32)))
  (memory $m1 1 2)
  (memory $m2 1 1 shared)
  (data (memory $m1) (i32.const 16) "\2a")
  (data (memory $m2) (i32.const 16) "\63")
  (global $THREADS i32 (i32.const 200))

  ;; Counts a mismatch unless `ok`.
  (func $expect (param $ok i32)
    (if (i32.eqz (local.get $ok))
      (then (drop (i32.atomic.rmw.add (i32.const 4) (i32.const 1))))))

  ;; Writes `v` to memories 1 and 2, parks, and checks they still hold it.
  (func $own (param $v i32)
    (i32.store $m1 (i32.const 16) (local.get $v))
    (i32.store $m2 (i32.const 16) (local.get $v))
    (drop (memory.atomic.wait32 (i32.const 8) (i32.const 0) (i64.const 1000)))
    (call $expect (i32.eq (i32.load $m1 (i32.const 16)) (local.get $v)))
    (call $expect (i32.eq (i32.load $m2 (i32.const 16)) (local.get $v))))

  (func (export "_start")
    (local $i i32)
    (call $own (i32.const 7777))
    (loop $l
      (drop (call $spawn (local.get $i)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $l (i32.lt_u (local.get $i) (global.get $THREADS))))
    (loop $w
      (local.set $i (i32.atomic.load (i32.const 0)))
      (if (i32.ne (local.get $i) (global.get $THREADS))
        (then
          (drop (memory.atomic.wait32 (i32.const 0) (local.get $i) (i64.const -1)))
          (br $w))))
    (if (i32.or
          (i32.atomic.load (i32.const 4))
          (i32.or
            (i32.ne (i32.load $m1 (i32.const 16)) (i32.const 7777))
            (i32.ne (i32.load $m2 (i32.const 16)) (i32.const 7777))))
      (then unreachable)))

  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    ;; A fresh instance's memories, from the data segments.
    (call $expect (i32.eq (i32.load $m1 (i32.const 16)) (i32.const 42)))
    (call $expect (i32.eq (i32.load $m2 (i32.const 16)) (i32.const 99)))
    (call $expect (i32.eq (memory.size $m1) (i32.const 1)))
    ;; Wasmtime's own atomics: no waiters, and a wait that times out (2).
    (call $expect (i32.eqz (memory.atomic.notify $m1 (i32.const 16) (i32.const 1))))
    (call $expect (i32.eqz (memory.atomic.notify $m2 (i32.const 16) (i32.const 1))))
    (call $expect (i32.eq (memory.atomic.wait32 $m2 (i32.const 16) (i32.const 99) (i64.const 1000)) (i32.const 2)))
    ;; Grown in this instance only.
    (call $expect (i32.eq (memory.grow $m1 (i32.const 1)) (i32.const 1)))
    (call $own (i32.add (local.get $arg) (i32.const 1000)))
    (drop (i32.atomic.rmw.add (i32.const 0) (i32.const 1)))
    (drop (memory.atomic.notify (i32.const 0) (i32.const 1)))))
