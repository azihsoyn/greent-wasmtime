;; A 64-bit memory 0 on green threads: greent makes it its shared memory, and
;; wait and notify on it take i64 addresses (the `greent.*_m64` calls), with
;; offsets. THREADS threads each park on a 64-bit address with an offset until
;; the main thread wakes them, then count themselves. Any mismatch traps
;; (nonzero exit); a lost wake-up hangs. Last, the memory grows past 4 GiB
;; (a shared memory cannot move, so it must be reserved that large).
;; Memory: [0] finished-thread counter, [8] go flag (0 until the main thread
;; sets it), [16] always 0 (parked on with a timeout to interleave).
(module
  (import "wasi" "thread-spawn" (func $spawn (param i32) (result i32)))
  (memory i64 1 70000 shared)
  (global $THREADS i32 (i32.const 200))

  (func (export "_start")
    (local $i i32)
    (loop $l
      (drop (call $spawn (local.get $i)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $l (i32.lt_u (local.get $i) (global.get $THREADS))))
    ;; Let the threads park, then wake them all through an offset address.
    (drop (memory.atomic.wait32 offset=16 (i64.const 0) (i32.const 0) (i64.const 1000000)))
    (i32.atomic.store (i64.const 8) (i32.const 1))
    (drop (memory.atomic.notify offset=4 (i64.const 4) (i32.const -1)))
    (loop $w
      (local.set $i (i32.atomic.load (i64.const 0)))
      (if (i32.ne (local.get $i) (global.get $THREADS))
        (then
          (drop (memory.atomic.wait32 (i64.const 0) (local.get $i) (i64.const -1)))
          (br $w))))
    ;; A 64-bit wait on the counter's doubleword: not equal (1).
    (if (i64.ne (i64.extend_i32_u (memory.atomic.wait64 (i64.const 0) (i64.const -1) (i64.const -1))) (i64.const 1))
      (then unreachable))
    ;; Grows like any 64-bit memory: memory.size and memory.grow are i64.
    (if (i64.ne (memory.grow (i64.const 1)) (i64.const 1))
      (then unreachable))
    (if (i64.ne (memory.grow (i64.const 65536)) (i64.const 2))
      (then unreachable))
    (i32.store offset=4294967296 (i64.const 8) (i32.const 5))
    (if (i32.ne (i32.atomic.load offset=4294967296 (i64.const 8)) (i32.const 5))
      (then unreachable)))

  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    ;; [8] through offset 4 on address 4.
    (loop $p
      (if (i32.eqz (i32.atomic.load offset=4 (i64.const 4)))
        (then
          (drop (memory.atomic.wait32 offset=4 (i64.const 4) (i32.const 0) (i64.const -1)))
          (br $p))))
    (drop (i32.atomic.rmw.add (i64.const 0) (i32.const 1)))
    (drop (memory.atomic.notify (i64.const 0) (i32.const 1)))))
