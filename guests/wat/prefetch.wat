;; greent.prefetch at addresses inside and far outside the memory, called
;; directly (a prefetch with LLVM, nothing with Cranelift) and through a table
;; (the host function). None may trap or disturb the values around it.
(module
  (import "greent" "prefetch" (func $prefetch (param i32)))
  (import "env" "memory" (memory 1 1 shared))
  (table 1 funcref)
  (elem (i32.const 0) $prefetch)
  (type $hint (func (param i32)))
  (func $check (param $addr i32) (result i32)
    (i32.store (i32.const 64) (i32.const 42))
    (i32.const 7)
    (call $prefetch (local.get $addr))
    (call_indirect (type $hint) (local.get $addr) (i32.const 0))
    (if (i32.ne (i32.const 7)) (then unreachable))
    (i32.load (i32.const 64)))
  (func (export "_start")
    (if (i32.ne (call $check (i32.const 0)) (i32.const 42)) (then unreachable))
    (if (i32.ne (call $check (i32.const 65535)) (i32.const 42)) (then unreachable))
    (if (i32.ne (call $check (i32.const 0x7fffffff)) (i32.const 42)) (then unreachable))
    (if (i32.ne (call $check (i32.const -1)) (i32.const 42)) (then unreachable))))
