;; A module with a mutable funcref global runs its threads, each on an
;; instance of its own: a shared instance starts a spawned thread's globals
;; from constants, and a function reference points into an instance. Each of THREADS
;; threads checks that $r starts null, then sets it. Any leftover value
;; traps (nonzero exit).
;; Layout: [0] finished-thread counter.
(module
  (import "env" "memory" (memory 1 1 shared))
  (import "wasi" "thread-spawn" (func $spawn (param i32) (result i32)))
  (global $THREADS i32 (i32.const 200))
  (global $r (mut funcref) (ref.null func))
  (elem declare func $start)

  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    (if (i32.eqz (ref.is_null (global.get $r))) (then unreachable))
    (global.set $r (ref.func $start))
    (drop (i32.atomic.rmw.add (i32.const 0) (i32.const 1)))
    (drop (memory.atomic.notify (i32.const 0) (i32.const 1))))

  (func $start (export "_start")
    (local $i i32)
    (local $n i32)
    (loop $each
      (if (i32.lt_s (call $spawn (local.get $i)) (i32.const 0)) (then unreachable))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (loop $wait
        (local.set $n (i32.atomic.load (i32.const 0)))
        (if (i32.lt_u (local.get $n) (local.get $i))
          (then
            (drop (memory.atomic.wait32 (i32.const 0) (local.get $n) (i64.const -1)))
            (br $wait))))
      (br_if $each (i32.lt_u (local.get $i) (global.get $THREADS))))))
