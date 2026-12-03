;; Tables and passive element segments are per thread for a module that writes
;; them, also when every thread runs one shared instance (docs/09). THREADS
;; threads each put their own function in slot 0, grow the table by their own
;; amount and check both after parking a few times; even threads drop the
;; passive segment that odd threads then copy from, which traps if the dropped
;; state leaked between threads. The main thread checks its own table too.
;; Threads start in two waves, the second after the first finished, so the
;; second runs on reused thread stores and must still start from scratch.
;; Layout: [0] finished-thread counter, [4] mismatch counter, [8] always 0.
(module
  (import "env" "memory" (memory 1 1 shared))
  (import "wasi" "thread-spawn" (func $spawn (param i32) (result i32)))
  (type $ret (func (result i32)))
  (table $t 4 1000 funcref)
  (elem (table $t) (i32.const 0) func $f0)
  (elem $seg func $f1 $f2)
  (elem declare func $f3)
  (global $THREADS i32 (i32.const 64))
  (func $f0 (result i32) (i32.const 100))
  (func $f1 (result i32) (i32.const 101))
  (func $f2 (result i32) (i32.const 102))
  (func $f3 (result i32) (i32.const 103))

  (func $park
    (drop (memory.atomic.wait32 (i32.const 8) (i32.const 0) (i64.const 1000))))

  (func $mismatch
    (drop (i32.atomic.rmw.add (i32.const 4) (i32.const 1))))

  (func (export "_start")
    (local $i i32)
    ;; The main thread's own changes: slot 1 and 10 more elements.
    (table.set $t (i32.const 1) (ref.func $f3))
    (drop (table.grow $t (ref.null func) (i32.const 10)))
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
    (loop $l2
      (drop (call $spawn (local.get $i)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $l2 (i32.lt_u (local.get $i) (i32.mul (global.get $THREADS) (i32.const 2)))))
    (loop $w2
      (local.set $i (i32.atomic.load (i32.const 0)))
      (if (i32.ne (local.get $i) (i32.mul (global.get $THREADS) (i32.const 2)))
        (then
          (drop (memory.atomic.wait32 (i32.const 0) (local.get $i) (i64.const -1)))
          (br $w2))))
    (if (i32.or
          (i32.atomic.load (i32.const 4))
          (i32.or
            (i32.ne (table.size $t) (i32.const 14))
            (i32.or
              (i32.ne (call_indirect $t (type $ret) (i32.const 0)) (i32.const 100))
              (i32.ne (call_indirect $t (type $ret) (i32.const 1)) (i32.const 103)))))
      (then unreachable)))

  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    (local $grow i32) (local $want i32) (local $r i32)
    ;; A fresh thread sees the table as instantiation left it.
    (if (i32.ne (table.size $t) (i32.const 4)) (then (call $mismatch)))
    (if (i32.ne (call_indirect $t (type $ret) (i32.const 0)) (i32.const 100)) (then (call $mismatch)))
    ;; Slot 0 ends up f0 for even threads and f2 (from the segment) for odd ones.
    (local.set $grow (i32.add (i32.rem_u (local.get $arg) (i32.const 7)) (i32.const 1)))
    (drop (table.grow $t (ref.null func) (local.get $grow)))
    (if (i32.and (local.get $arg) (i32.const 1))
      (then
        (call $park)
        (call $park)
        ;; Copy the segment's second function (f2) into slot 0.
        (table.init $t $seg (i32.const 0) (i32.const 1) (i32.const 1))
        (local.set $want (i32.const 102)))
      (else
        (elem.drop $seg)
        (table.set $t (i32.const 0) (ref.func $f0))
        (local.set $want (i32.const 100))))
    (local.set $r (i32.const 20))
    (loop $l
      (call $park)
      (local.set $r (i32.sub (local.get $r) (i32.const 1)))
      (br_if $l (local.get $r)))
    (if (i32.ne (table.size $t) (i32.add (i32.const 4) (local.get $grow))) (then (call $mismatch)))
    (if (i32.ne (call_indirect $t (type $ret) (i32.const 0)) (local.get $want)) (then (call $mismatch)))
    (drop (i32.atomic.rmw.add (i32.const 0) (i32.const 1)))
    (drop (memory.atomic.notify (i32.const 0) (i32.const 1)))))
