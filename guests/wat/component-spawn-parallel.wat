;; A component whose threads of `shared` spawns (shared-everything-threads,
;; docs/17) must run in parallel: each of 8 threads waits, without yielding,
;; until all 8 have started, which cooperative threads never get past. Thread
;; 1 then spawns a ninth from its own thread. run exits 0 when all 9 added
;; their context: 1+..+4 + 10*(1+..+4) + 100 = 210. Each thread also keeps its
;; context in a `thread_local` global across the wait, which only per-thread
;; copies pass. The core instance has no memory, and another instance and run
;; have mutable globals of their own, which stay with the component's store.
(component
  (core module $State
    (global $calls (mut i32) (i32.const 0))
    (func (export "count") (result i32)
      (global.set $calls (i32.add (global.get $calls) (i32.const 1)))
      (global.get $calls)))
  (core instance $state (instantiate $State))
  (core module $Table
    (table (export "t") shared 1 (ref null (shared func))))
  (core instance $table (instantiate $Table))
  (core module $Core
    (type $start (shared (func (param i32))))
    (type $spawn-indirect-ty (shared (func (param i32 i32) (result i32))))
    (type $spawn-ref-ty (shared (func (param (ref null $start)) (param i32) (result i32))))
    (type $parallelism-ty (shared (func (result i32))))
    (import "" "spawn-indirect" (func $spawn-indirect (type $spawn-indirect-ty)))
    (import "" "spawn-ref" (func $spawn-ref (type $spawn-ref-ty)))
    (import "" "available-parallelism" (func $available-parallelism (type $parallelism-ty)))
    (import "" "yield" (func $yield (result i32)))
    (import "" "t" (table $t shared 1 (ref null (shared func))))
    (import "state" "count" (func $count (result i32)))

    (global $mine (thread_local mut i32) (i32.const 0))
    (global $spawned (mut i32) (i32.const 0))

    (global $started (shared mut i32) (i32.const 0))
    (global $sum (shared mut i32) (i32.const 0))
    (global $done (shared mut i32) (i32.const 0))

    (func $worker (type $start)
      (global.set $mine (local.get 0))
      (drop (global.atomic.rmw.add seqcst $started (i32.const 1)))
      (loop $barrier
        (br_if $barrier (i32.lt_u (global.atomic.get seqcst $started) (i32.const 8))))
      (if (i32.eq (local.get 0) (i32.const 1))
        (then (drop (call $spawn-ref (ref.func $worker) (i32.const 100)))))
      ;; Another thread's context here would break the sum.
      (drop (global.atomic.rmw.add seqcst $sum (global.get $mine)))
      (drop (global.atomic.rmw.add seqcst $done (i32.const 1))))
    (elem (table $t) (i32.const 0) (ref null (shared func)) (ref.func $worker))

    ;; 0 is ok, 1 is err.
    (func (export "run") (result i32)
      (local $i i32)
      (if (i32.lt_s (call $available-parallelism) (i32.const 1)) (then (return (i32.const 1))))
      (loop $spawn
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (drop (call $spawn-indirect (i32.const 0) (local.get $i)))
        (drop (call $spawn-ref (ref.func $worker) (i32.mul (local.get $i) (i32.const 10))))
        (global.set $spawned (i32.add (global.get $spawned) (i32.const 2)))
        (drop (call $count))
        (br_if $spawn (i32.lt_u (local.get $i) (i32.const 4))))
      (if (i32.ne (global.get $spawned) (i32.const 8)) (then (return (i32.const 1))))
      (if (i32.ne (call $count) (i32.const 5)) (then (return (i32.const 1))))
      (loop $wait
        (if (i32.lt_u (global.atomic.get seqcst $done) (i32.const 9))
          (then (drop (call $yield)) (br $wait))))
      (i32.ne (global.atomic.get seqcst $sum) (i32.const 210)))
  )
  (core type $start-ty (shared (func (param i32))))
  (alias core export $table "t" (core table $t))
  (core func $spawn-indirect (canon thread.spawn-indirect shared $start-ty (core table $t)))
  (core func $spawn-ref (canon thread.spawn-ref shared $start-ty))
  (core func $available-parallelism (canon thread.available-parallelism shared))
  (core func $yield (canon thread.yield))
  (core instance $core (instantiate $Core (with "" (instance
    (export "spawn-indirect" (func $spawn-indirect))
    (export "spawn-ref" (func $spawn-ref))
    (export "available-parallelism" (func $available-parallelism))
    (export "yield" (func $yield))
    (export "t" (table $t))
  )) (with "state" (instance $state))))
  (func $run (result (result)) (canon lift (core func $core "run")))
  (instance $run-instance (export "run" (func $run)))
  (export "wasi:cli/run@0.2.0" (instance $run-instance))
)
