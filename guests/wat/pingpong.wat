;; Pingpong without any guest library: PAIRS pairs of threads hand a turn word
;; back and forth ROUNDS times with memory.atomic.wait32 / notify directly.
;; Layout: [0] finished-thread counter, [128 + 128*pair] turn word (0 = A's turn, 1 = B's).
;; Turn words are 128 bytes apart (one Apple M cache line) so pairs on different
;; workers do not falsely share lines; 4-byte spacing made 30 pairs share a line.
(module
  (import "env" "memory" (memory 1 1 shared))
  (import "wasi" "thread-spawn" (func $spawn (param i32) (result i32)))
  (global $PAIRS i32 (i32.const 100))
  (global $ROUNDS i32 (i32.const 1000))

  (func (export "_start")
    (local $i i32) (local $threads i32)
    (local.set $threads (i32.mul (global.get $PAIRS) (i32.const 2)))
    (loop $l
      (drop (call $spawn (local.get $i)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $l (i32.lt_u (local.get $i) (local.get $threads))))
    (loop $w
      (local.set $i (i32.atomic.load (i32.const 0)))
      (if (i32.ne (local.get $i) (local.get $threads))
        (then
          (drop (memory.atomic.wait32 (i32.const 0) (local.get $i) (i64.const -1)))
          (br $w)))))

  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    (local $addr i32) (local $me i32) (local $r i32) (local $v i32)
    (local.set $addr (i32.add (i32.const 128) (i32.shl (i32.shr_u (local.get $arg) (i32.const 1)) (i32.const 7))))
    (local.set $me (i32.and (local.get $arg) (i32.const 1)))
    (local.set $r (global.get $ROUNDS))
    (loop $round
      (block $my_turn
        (loop $wait
          (local.set $v (i32.atomic.load (local.get $addr)))
          (br_if $my_turn (i32.eq (local.get $v) (local.get $me)))
          (drop (memory.atomic.wait32 (local.get $addr) (local.get $v) (i64.const -1)))
          (br $wait)))
      (i32.atomic.store (local.get $addr) (i32.xor (local.get $me) (i32.const 1)))
      (drop (memory.atomic.notify (local.get $addr) (i32.const 1)))
      (local.set $r (i32.sub (local.get $r) (i32.const 1)))
      (br_if $round (local.get $r)))
    (drop (i32.atomic.rmw.add (i32.const 0) (i32.const 1)))
    (drop (memory.atomic.notify (i32.const 0) (i32.const 1)))))
