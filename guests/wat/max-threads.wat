;; Run with --max-threads 100: spawns parked threads until thread-spawn fails,
;; and exits 0 if that was after exactly 100.
(module
  (import "wasi" "thread-spawn" (func $spawn (param i32) (result i32)))
  (import "wasi_snapshot_preview1" "proc_exit" (func $exit (param i32)))
  (import "env" "memory" (memory 1 1 shared))
  (func (export "wasi_thread_start") (param i32 i32)
    (drop (memory.atomic.wait32 (i32.const 8) (i32.const 0) (i64.const -1))))
  (func (export "_start") (local $n i32)
    (block $failed
      (loop $l
        (br_if $failed (i32.lt_s (call $spawn (i32.const 0)) (i32.const 0)))
        (local.set $n (i32.add (local.get $n) (i32.const 1)))
        (br_if $l (i32.le_u (local.get $n) (i32.const 1000)))))
    (call $exit (i32.ne (local.get $n) (i32.const 100)))))
