;; A component with a `shared` spawn that instantiates one core module with a
;; `thread_local` global twice. Both instances would take the same slots of a
;; store context, so the pinned store context, which parallel threads need,
;; refuses it, and greent runs it with cooperative threads instead (thread
;; indices below 2^30). Exits 0 when the two instances' globals stay apart.
(component
  (core module $A
    (global $g (thread_local mut i32) (i32.const 0))
    (func (export "set") (param i32) (global.set $g (local.get 0)))
    (func (export "get") (result i32) (global.get $g)))
  (core instance $a1 (instantiate $A))
  (core instance $a2 (instantiate $A))
  (core module $B
    (type $start (shared (func (param i32))))
    (type $spawn-ref-ty (shared (func (param (ref null $start)) (param i32) (result i32))))
    (import "" "spawn-ref" (func $spawn-ref (type $spawn-ref-ty)))
    (import "a1" "set" (func $set1 (param i32)))
    (import "a1" "get" (func $get1 (result i32)))
    (import "a2" "set" (func $set2 (param i32)))
    (import "a2" "get" (func $get2 (result i32)))
    (func $worker (type $start))
    (elem declare func $worker)
    ;; 0 is ok, 1 is err.
    (func (export "run") (result i32)
      (if (i32.ge_u (call $spawn-ref (ref.func $worker) (i32.const 0)) (i32.const 0x40000000))
        (then (return (i32.const 1))))
      (call $set1 (i32.const 7))
      (call $set2 (i32.const 9))
      (if (i32.ne (call $get1) (i32.const 7)) (then (return (i32.const 1))))
      (if (i32.ne (call $get2) (i32.const 9)) (then (return (i32.const 1))))
      (i32.const 0)))
  (core type $start-ty (shared (func (param i32))))
  (core func $spawn-ref (canon thread.spawn-ref shared $start-ty))
  (core instance $b (instantiate $B
    (with "" (instance (export "spawn-ref" (func $spawn-ref))))
    (with "a1" (instance $a1))
    (with "a2" (instance $a2))))
  (func $run (result (result)) (canon lift (core func $b "run")))
  (instance $run-instance (export "run" (func $run)))
  (export "wasi:cli/run@0.2.0" (instance $run-instance))
)
