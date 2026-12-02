;; Five mutable globals, one more than a store context holds inline, so the
;; fifth lives in the store's overflow; GREENT_SHARED_INSTANCE still shares the
;; instance (checked by scripts/check.sh; thread-globals.wat checks the values).
(module
  (import "env" "memory" (memory 1 1 shared))
  (global (mut i32) (i32.const 0)) (global (mut i32) (i32.const 0)) (global (mut i32) (i32.const 0))
  (global (mut i32) (i32.const 0)) (global (mut i32) (i32.const 0))
  (func (export "_start") (global.set 4 (i32.const 7))))
