;; A module with its own, unshared memory: greent makes it shared to run it,
;; but a wait on it must still trap, as the threads proposal says, not block.
(module
  (import "wasi_snapshot_preview1" "proc_exit" (func $exit (param i32)))
  (memory 1)
  (func (export "_start")
    ;; The spec traps here (wait on a non-shared memory).
    (drop (memory.atomic.wait32 (i32.const 0) (i32.const 0) (i64.const -1)))
    (call $exit (i32.const 0))))
