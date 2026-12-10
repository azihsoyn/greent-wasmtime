;; strip_types on 2,000,000 nested parentheses: an error for the guest (a
;; negative length), not a stack overflow on the host. Exits 0 if so.
(module
  (import "greent" "strip_types" (func $strip (param i32 i32 i32 i32 i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "proc_exit" (func $exit (param i32)))
  (memory (export "memory") 64)
  (data (i32.const 0) "a.ts")
  (func (export "_start") (local $i i32)
    (loop $l
      (i32.store8 (i32.add (i32.const 1024) (local.get $i)) (i32.const 40))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $l (i32.lt_u (local.get $i) (i32.const 2000000))))
    (call $exit
      (i32.ge_s
        (call $strip (i32.const 0) (i32.const 4) (i32.const 1024) (i32.const 2000000) (i32.const 3000000) (i32.const 1000000))
        (i32.const 0)))))
