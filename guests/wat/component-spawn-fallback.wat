;; A component with a `shared` spawn whose two core instances both have a
;; shared memory and a mutable global. The pinned store context, which
;; parallel threads need, holds one such instance per store and refuses it,
;; so greent runs it with cooperative threads instead. Exits 0 when the two
;; globals stay apart.
(component
  (core module $A
    (memory 1 1 shared)
    (global $g (mut i32) (i32.const 1))
    (func (export "set") (global.set $g (i32.const 7)))
    (func (export "get") (result i32) (global.get $g)))
  (core instance $a (instantiate $A))
  (core module $B
    (type $start (shared (func (param i32))))
    (type $spawn-ref-ty (shared (func (param (ref null $start)) (param i32) (result i32))))
    (import "" "spawn-ref" (func $spawn-ref (type $spawn-ref-ty)))
    (import "a" "set" (func $aset))
    (import "a" "get" (func $aget (result i32)))
    (memory 1 1 shared)
    (global $h (mut i32) (i32.const 100))
    (func $worker (type $start))
    (elem declare func $worker)
    ;; 0 ok: A's global and B's global stay apart.
    (func (export "run") (result i32)
      (call $aset)
      (if (i32.ne (global.get $h) (i32.const 100)) (then (return (i32.const 1))))
      (if (i32.ne (call $aget) (i32.const 7)) (then (return (i32.const 1))))
      (global.set $h (i32.const 5))
      (if (i32.ne (call $aget) (i32.const 7)) (then (return (i32.const 1))))
      (i32.const 0)))
  (core type $start-ty (shared (func (param i32))))
  (core func $spawn-ref (canon thread.spawn-ref shared $start-ty))
  (core instance $b (instantiate $B
    (with "" (instance (export "spawn-ref" (func $spawn-ref))))
    (with "a" (instance $a))))
  (func $run (result (result)) (canon lift (core func $b "run")))
  (instance $ri (export "run" (func $run)))
  (export "wasi:cli/run@0.2.0" (instance $ri))
)
