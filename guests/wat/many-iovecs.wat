;; fd_write with 2^26 - 2 empty iovecs: the host reads only the first 1024 (as
;; the OS would take), instead of copying them all into host memory.
(module
  (import "wasi_snapshot_preview1" "fd_write" (func $write (param i32 i32 i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "proc_exit" (func $exit (param i32)))
  (memory (export "memory") 8192)
  (func (export "_start")
    (call $exit (call $write (i32.const 1) (i32.const 0) (i32.const 67108862) (i32.const 0)))))
