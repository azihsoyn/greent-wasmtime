;; Four times as many `shared` spawns (docs/17) as there are CPUs each wait on
;; shared memory word 0 until run notifies them all. Every thread starts only
;; if waiting threads give up their worker (park) instead of blocking it.
;; run exits 0 when all have finished.
(component
  (core module $Core
    (type $start (shared (func (param i32))))
    (type $spawn-ref-ty (shared (func (param (ref null $start)) (param i32) (result i32))))
    (type $parallelism-ty (shared (func (result i32))))
    (import "" "spawn-ref" (func $spawn-ref (type $spawn-ref-ty)))
    (import "" "available-parallelism" (func $available-parallelism (type $parallelism-ty)))
    (import "" "yield" (func $yield (result i32)))
    (memory 1 1 shared)
    (global $arrived (shared mut i32) (i32.const 0))
    (global $finished (shared mut i32) (i32.const 0))

    (func $worker (type $start)
      (drop (global.atomic.rmw.add seqcst $arrived (i32.const 1)))
      (drop (memory.atomic.wait32 (i32.const 0) (i32.const 0) (i64.const -1)))
      (drop (global.atomic.rmw.add seqcst $finished (i32.const 1))))
    (elem declare func $worker)

    ;; 0 is ok, 1 is err.
    (func (export "run") (result i32)
      (local $i i32) (local $threads i32)
      (local.set $threads (i32.mul (call $available-parallelism) (i32.const 4)))
      (loop $spawn
        (if (i32.lt_s (call $spawn-ref (ref.func $worker) (i32.const 0)) (i32.const 0))
          (then (return (i32.const 1))))
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (br_if $spawn (i32.lt_u (local.get $i) (local.get $threads))))
      (loop $arrive
        (if (i32.lt_u (global.atomic.get seqcst $arrived) (local.get $threads))
          (then (drop (call $yield)) (br $arrive))))
      (i32.atomic.store (i32.const 0) (i32.const 1))
      (drop (memory.atomic.notify (i32.const 0) (i32.const -1)))
      (loop $wait
        (if (i32.lt_u (global.atomic.get seqcst $finished) (local.get $threads))
          (then (drop (call $yield)) (br $wait))))
      (i32.const 0)))
  (core type $start-ty (shared (func (param i32))))
  (core func $spawn-ref (canon thread.spawn-ref shared $start-ty))
  (core func $available-parallelism (canon thread.available-parallelism shared))
  (core func $yield (canon thread.yield))
  (core instance $core (instantiate $Core (with "" (instance
    (export "spawn-ref" (func $spawn-ref))
    (export "available-parallelism" (func $available-parallelism))
    (export "yield" (func $yield))))))
  (func $run (result (result)) (canon lift (core func $core "run")))
  (instance $run-instance (export "run" (func $run)))
  (export "wasi:cli/run@0.2.0" (instance $run-instance))
)
