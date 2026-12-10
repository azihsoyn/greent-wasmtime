;; Wasm exceptions on green threads (Ayu fails tasks with them). THREADS
;; threads each throw ROUNDS exceptions from a recursion DEPTH frames deep and
;; catch them with try_table, checking the payload, while preemption stops them
;; at any instruction. Run with more threads than workers. A wrong payload or a
;; lost catch traps (nonzero exit). Each frame also spins in plain wasm before
;; it recurses: the throw and the unwinding run in Wasmtime, where a preemption
;; signal is ignored, so without the spin a slow machine may never preempt.
;; Layout: [0] finished-thread counter.
(module
  (import "env" "memory" (memory 1 1 shared))
  (import "wasi" "thread-spawn" (func $spawn (param i32) (result i32)))
  (tag $fail (param i64 i32))
  (global $THREADS i32 (i32.const 8))
  (global $ROUNDS i32 (i32.const 150000))
  (global $DEPTH i32 (i32.const 12))
  (global $SPIN i32 (i32.const 64))

  ;; SPIN rounds of xorshift on `x`, in wasm only.
  (func $spin (param $x i64) (result i64) (local $k i32)
    (loop $l
      (local.set $x (i64.xor (local.get $x) (i64.shl (local.get $x) (i64.const 13))))
      (local.set $x (i64.xor (local.get $x) (i64.shr_u (local.get $x) (i64.const 7))))
      (local.set $k (i32.add (local.get $k) (i32.const 1)))
      (br_if $l (i32.lt_u (local.get $k) (global.get $SPIN))))
    (local.get $x))

  ;; Recurses `depth` frames, then throws (seed * 3 + depth_total, seed).
  (func $dive (param $depth i32) (param $seed i64) (result i64)
    (if (i32.eqz (local.get $depth))
      (then
        (throw $fail
          (i64.add (i64.mul (local.get $seed) (i64.const 3)) (i64.extend_i32_u (global.get $DEPTH)))
          (i32.wrap_i64 (local.get $seed)))))
    ;; Keep values live across the call, so the unwinder passes real frames.
    (i64.add
      (call $spin (local.get $seed))
      (i64.add
        (call $dive (i32.sub (local.get $depth) (i32.const 1)) (local.get $seed))
        (local.get $seed))))

  (func $work (param $id i32)
    (local $i i32)
    (local $seed i64)
    (local $v i64)
    (local $s i32)
    (loop $rounds
      (local.set $seed
        (i64.add (i64.mul (i64.extend_i32_u (local.get $id)) (i64.const 1000003))
                 (i64.extend_i32_u (local.get $i))))
      (block $caught (result i64 i32)
        (try_table (catch $fail $caught)
          (drop (call $dive (global.get $DEPTH) (local.get $seed))))
        ;; $dive always throws.
        unreachable)
      (local.set $s)
      (local.set $v)
      (if (i64.ne (local.get $v)
                  (i64.add (i64.mul (local.get $seed) (i64.const 3)) (i64.extend_i32_u (global.get $DEPTH))))
        (then unreachable))
      (if (i32.ne (local.get $s) (i32.wrap_i64 (local.get $seed)))
        (then unreachable))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $rounds (i32.lt_u (local.get $i) (global.get $ROUNDS)))))

  (func (export "wasi_thread_start") (param $tid i32) (param $id i32)
    (call $work (local.get $id))
    (drop (i32.atomic.rmw.add (i32.const 0) (i32.const 1)))
    (drop (memory.atomic.notify (i32.const 0) (i32.const 1))))

  (func (export "_start")
    (local $i i32)
    (local $n i32)
    (loop $spawn_all
      (if (i32.lt_s (call $spawn (local.get $i)) (i32.const 0)) (then unreachable))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $spawn_all (i32.lt_u (local.get $i) (global.get $THREADS))))
    ;; The main thread throws too, between waits.
    (call $work (i32.const 1000))
    (loop $wait
      (local.set $n (i32.atomic.load (i32.const 0)))
      (if (i32.lt_u (local.get $n) (global.get $THREADS))
        (then
          (drop (memory.atomic.wait32 (i32.const 0) (local.get $n) (i64.const -1)))
          (br $wait))))))
