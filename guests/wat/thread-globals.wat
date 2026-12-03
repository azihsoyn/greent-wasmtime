;; Mutable globals are per thread, also past the four a store context holds
;; inline and for v128 (docs/09). THREADS threads each count six mutable
;; globals up ROUNDS times from their own starting value, parking now and then
;; so that threads interleave, and check the result; so does the main thread,
;; which set its own values first. Any mix-up traps (nonzero exit).
;; Layout: [0] finished-thread counter, [4] mismatch counter, [8] always 0
;; (parked on with a timeout to interleave).
(module
  (import "env" "memory" (memory 1 1 shared))
  (import "wasi" "thread-spawn" (func $spawn (param i32) (result i32)))
  (global $THREADS i32 (i32.const 64))
  (global $ROUNDS i32 (i32.const 200000))
  (global $g0 (mut i32) (i32.const 0))
  (global $g1 (mut i32) (i32.const 0))
  (global $g2 (mut i32) (i32.const 0))
  (global $g3 (mut i32) (i32.const 0))
  (global $g4 (mut i32) (i32.const 0))
  (global $v (mut v128) (v128.const i32x4 0 0 0 0))

  ;; Sets every global to `start` and counts them all up ROUNDS times.
  (func $count (param $start i32)
    (local $r i32)
    (global.set $g0 (local.get $start))
    (global.set $g1 (local.get $start))
    (global.set $g2 (local.get $start))
    (global.set $g3 (local.get $start))
    (global.set $g4 (local.get $start))
    (global.set $v (i32x4.splat (local.get $start)))
    (local.set $r (global.get $ROUNDS))
    (loop $l
      (global.set $g0 (i32.add (global.get $g0) (i32.const 1)))
      (global.set $g1 (i32.add (global.get $g1) (i32.const 1)))
      (global.set $g2 (i32.add (global.get $g2) (i32.const 1)))
      (global.set $g3 (i32.add (global.get $g3) (i32.const 1)))
      (global.set $g4 (i32.add (global.get $g4) (i32.const 1)))
      (global.set $v (i32x4.add (global.get $v) (i32x4.splat (i32.const 1))))
      ;; Park for a microsecond every 4096 rounds.
      (if (i32.eqz (i32.and (local.get $r) (i32.const 4095)))
        (then (drop (memory.atomic.wait32 (i32.const 8) (i32.const 0) (i64.const 1000)))))
      (local.set $r (i32.sub (local.get $r) (i32.const 1)))
      (br_if $l (local.get $r))))

  ;; Counts a mismatch unless every global is `want`.
  (func $check (param $want i32)
    (if (i32.eqz (i32.and
          (i32.and
            (i32.and (i32.eq (global.get $g0) (local.get $want)) (i32.eq (global.get $g1) (local.get $want)))
            (i32.and (i32.eq (global.get $g2) (local.get $want)) (i32.eq (global.get $g3) (local.get $want))))
          (i32.and
            (i32.eq (global.get $g4) (local.get $want))
            (i32x4.all_true (i32x4.eq (global.get $v) (i32x4.splat (local.get $want)))))))
      (then (drop (i32.atomic.rmw.add (i32.const 4) (i32.const 1))))))

  (func (export "_start")
    (local $i i32)
    (global.set $g0 (i32.const 7777))
    (global.set $g4 (i32.const 7777))
    (global.set $v (i32x4.splat (i32.const 7777)))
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
            (i32.ne (global.get $g0) (i32.const 7777))
            (i32.or
              (i32.ne (global.get $g4) (i32.const 7777))
              (i32.eqz (i32x4.all_true (i32x4.eq (global.get $v) (i32x4.splat (i32.const 7777))))))))
      (then unreachable)))

  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    (local $start i32)
    (local.set $start (i32.mul (i32.add (local.get $arg) (i32.const 1)) (i32.const 1000000)))
    (call $count (local.get $start))
    (call $check (i32.add (local.get $start) (global.get $ROUNDS)))
    (drop (i32.atomic.rmw.add (i32.const 0) (i32.const 1)))
    (drop (memory.atomic.notify (i32.const 0) (i32.const 1)))))
