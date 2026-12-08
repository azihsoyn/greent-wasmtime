;; A finished thread's instance runs the next thread with its mutable globals
;; back at their initial values (Ayu keeps per-task state in globals). Each of
;; THREADS threads, spawned one after another so instances are reused, checks
;; that every global of each value type starts at its initial value, then
;; changes them. Any leftover value traps (nonzero exit).
;; Layout: [0] finished-thread counter.
(module
  (import "env" "memory" (memory 1 1 shared))
  (import "wasi" "thread-spawn" (func $spawn (param i32) (result i32)))
  (global $THREADS i32 (i32.const 2000))
  (global $a (mut i32) (i32.const 7))
  (global $b (mut i64) (i64.const -3))
  (global $v (mut v128) (v128.const i32x4 1 2 3 4))
  (global $f (mut f32) (f32.const 1.5))
  (global $d (mut f64) (f64.const -2.25))

  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    (if (i32.ne (global.get $a) (i32.const 7)) (then unreachable))
    (if (i64.ne (global.get $b) (i64.const -3)) (then unreachable))
    (if (i32.eqz (i32x4.all_true (i32x4.eq (global.get $v) (v128.const i32x4 1 2 3 4))))
      (then unreachable))
    (if (f32.ne (global.get $f) (f32.const 1.5)) (then unreachable))
    (if (f64.ne (global.get $d) (f64.const -2.25)) (then unreachable))
    (global.set $a (local.get $tid))
    (global.set $b (i64.extend_i32_u (local.get $arg)))
    (global.set $v (i32x4.splat (local.get $tid)))
    (global.set $f (f32.convert_i32_u (local.get $tid)))
    (global.set $d (f64.convert_i32_u (local.get $arg)))
    (drop (i32.atomic.rmw.add (i32.const 0) (i32.const 1)))
    (drop (memory.atomic.notify (i32.const 0) (i32.const 1))))

  (func (export "_start")
    (local $i i32)
    (local $n i32)
    (loop $each
      (if (i32.lt_s (call $spawn (local.get $i)) (i32.const 0)) (then unreachable))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      ;; Wait for this thread to finish, so the next one can reuse its instance.
      (loop $wait
        (local.set $n (i32.atomic.load (i32.const 0)))
        (if (i32.lt_u (local.get $n) (local.get $i))
          (then
            (drop (memory.atomic.wait32 (i32.const 0) (local.get $n) (i64.const -1)))
            (br $wait))))
      (br_if $each (i32.lt_u (local.get $i) (global.get $THREADS))))))
