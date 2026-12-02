;; Five mutable globals, one more than a store context holds per thread, so
;; GREENT_SHARED_INSTANCE must fall back to an instance per thread (checked by
;; scripts/check.sh).
(module
  (import "env" "memory" (memory 1 1 shared))
  (global (mut i32) (i32.const 0)) (global (mut i32) (i32.const 0)) (global (mut i32) (i32.const 0))
  (global (mut i32) (i32.const 0)) (global (mut i32) (i32.const 0))
  (func (export "_start") (global.set 4 (i32.const 7))))
