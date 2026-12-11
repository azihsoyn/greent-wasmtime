;; Threads of `shared` spawns (docs/17) allocate GC structs in one shared
;; heap, enough for several collections while the others run. Each thread
;; keeps a list of 1,000 nodes in a local and one node in a `thread_local`
;; global; thread 1 also puts a node in a shared global, and run allocates
;; while it waits. run exits 0 when every kept node survived: each thread adds
;; its list's sum (1,000 times its context) and its global's node (its
;; context), and the shared global's node holds 42. Another core instance's
;; `thread_local` global comes first in the store context.
(component
  ;; Takes the first thread global slot, so the `thread_local` node global
  ;; of $Core is in another slot than 0.
  (core module $Pad (global (export "g") (thread_local mut i32) (i32.const 0)))
  (core instance $pad (instantiate $Pad))
  (core module $Core
    (rec (type $node (shared (struct (field i32) (field (ref null $node))))))
    (type $start (shared (func (param i32))))
    (type $spawn-ref-ty (shared (func (param (ref null $start)) (param i32) (result i32))))
    (import "" "spawn-ref" (func $spawn-ref (type $spawn-ref-ty)))
    (import "" "yield" (func $yield (result i32)))

    (global $sum (shared mut i32) (i32.const 0))
    (global $done (shared mut i32) (i32.const 0))
    (global $kept (shared mut (ref null $node)) (ref.null $node))
    (global $mine (thread_local mut (ref null $node)) (ref.null $node))

    ;; Allocates `n` nodes nobody keeps.
    (func $garbage (type $start)
      (local $i i32)
      (loop $alloc
        (drop (struct.new $node (local.get $i) (ref.null $node)))
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (br_if $alloc (i32.lt_u (local.get $i) (local.get 0)))))

    (func $worker (type $start)
      (local $list (ref null $node))
      (local $i i32)
      (local $total i32)
      (loop $build
        (local.set $list (struct.new $node (local.get 0) (local.get $list)))
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (br_if $build (i32.lt_u (local.get $i) (i32.const 1000))))
      (global.set $mine (struct.new $node (local.get 0) (ref.null $node)))
      (if (i32.eq (local.get 0) (i32.const 1))
        (then (global.atomic.set seqcst $kept (struct.new $node (i32.const 42) (ref.null $node)))))
      (call $garbage (i32.const 20000000))
      (block $end
        (loop $sum
          (br_if $end (ref.is_null (local.get $list)))
          (local.set $total (i32.add (local.get $total) (struct.get $node 0 (local.get $list))))
          (local.set $list (struct.get $node 1 (local.get $list)))
          (br $sum)))
      (local.set $total (i32.add (local.get $total) (struct.get $node 0 (global.get $mine))))
      (drop (global.atomic.rmw.add seqcst $sum (local.get $total)))
      (drop (global.atomic.rmw.add seqcst $done (i32.const 1))))
    (elem declare func $worker)

    ;; 0 is ok, 1 is err.
    (func (export "run") (result i32)
      (local $i i32)
      (loop $spawn
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (drop (call $spawn-ref (ref.func $worker) (local.get $i)))
        (br_if $spawn (i32.lt_u (local.get $i) (i32.const 4))))
      (loop $wait
        (if (i32.lt_u (global.atomic.get seqcst $done) (i32.const 4))
          (then
            (call $garbage (i32.const 10000))
            (drop (call $yield))
            (br $wait))))
      ;; 1001 * (1+2+3+4)
      (if (i32.ne (global.atomic.get seqcst $sum) (i32.const 10010)) (then (return (i32.const 1))))
      (i32.ne (struct.get $node 0 (global.atomic.get seqcst $kept)) (i32.const 42)))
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
