;; A thread of a `shared` spawn traps while run waits for it forever. The trap
;; ends the component instance, so the run fails (exit status 1) right away.
(component
  (core module $Core
    (type $start (shared (func (param i32))))
    (type $spawn-ref-ty (shared (func (param (ref null $start)) (param i32) (result i32))))
    (import "" "spawn-ref" (func $spawn-ref (type $spawn-ref-ty)))
    (import "" "yield" (func $yield (result i32)))
    (memory 1 1 shared)

    (func $worker (type $start)
      unreachable)
    (elem declare func $worker)

    (func (export "run") (result i32)
      (drop (call $spawn-ref (ref.func $worker) (i32.const 0)))
      (loop $forever
        (drop (call $yield))
        (br $forever))
      (i32.const 0))
  )
  (core type $start-ty (shared (func (param i32))))
  (core func $spawn-ref (canon thread.spawn-ref shared $start-ty))
  (core func $yield (canon thread.yield))
  (core instance $core (instantiate $Core (with "" (instance
    (export "spawn-ref" (func $spawn-ref))
    (export "yield" (func $yield))
  ))))
  (func $run (result (result)) (canon lift (core func $core "run")))
  (instance $run-instance (export "run" (func $run)))
  (export "wasi:cli/run@0.2.0" (instance $run-instance))
)
