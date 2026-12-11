;; A component with a `shared` spawn whose two core instances both have
;; `thread_local` globals. Each core module's globals take their own slots in
;; a store context, so the threads run in parallel (thread index 2^30 and
;; up): each thread, in B, starts with both its globals at 0 (A's through A's
;; functions), sets them, and sees its own values; run's stay as it set them.
;; run exits 0 when all of that holds.
(component
  (core module $A
    (type $get-ty (shared (func (result i32))))
    (type $set-ty (shared (func (param i32))))
    (global $g (thread_local mut i32) (i32.const 0))
    (func (export "set") (type $set-ty) (global.set $g (local.get 0)))
    (func (export "get") (type $get-ty) (global.get $g)))
  (core instance $a (instantiate $A))
  (core module $B
    (type $start (shared (func (param i32))))
    (type $get-ty (shared (func (result i32))))
    (type $spawn-ref-ty (shared (func (param (ref null $start)) (param i32) (result i32))))
    (import "" "spawn-ref" (func $spawn-ref (type $spawn-ref-ty)))
    (import "" "yield" (func $yield (result i32)))
    (import "a" "set" (func $aset (type $start)))
    (import "a" "get" (func $aget (type $get-ty)))
    (global $h (thread_local mut i32) (i32.const 0))
    (global $done (shared mut i32) (i32.const 0))
    (global $bad (shared mut i32) (i32.const 0))

    (func $check (type $start)
      (if (i32.eqz (local.get 0))
        (then (drop (global.atomic.rmw.or seqcst $bad (i32.const 1))))))

    (func $worker (type $start)
      (local $i i32)
      (call $check (i32.eqz (call $aget)))
      (call $check (i32.eqz (global.get $h)))
      (call $aset (local.get 0))
      (global.set $h (i32.add (local.get 0) (i32.const 1)))
      ;; Long enough for the threads to overlap.
      (loop $spin
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (br_if $spin (i32.lt_u (local.get $i) (i32.const 100000))))
      (call $check (i32.eq (call $aget) (local.get 0)))
      (call $check (i32.eq (global.get $h) (i32.add (local.get 0) (i32.const 1))))
      (drop (global.atomic.rmw.add seqcst $done (i32.const 1))))
    (elem declare func $worker)

    ;; 0 is ok, 1 is err.
    (func (export "run") (result i32)
      (local $i i32)
      (call $aset (i32.const 100))
      (global.set $h (i32.const 200))
      (loop $spawn
        ;; Parallel threads' indices start at 2^30.
        (call $check (i32.ge_u
          (call $spawn-ref (ref.func $worker) (i32.add (i32.const 1000) (local.get $i)))
          (i32.const 0x40000000)))
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (br_if $spawn (i32.lt_u (local.get $i) (i32.const 8))))
      (loop $wait
        (if (i32.lt_u (global.atomic.get seqcst $done) (i32.const 8))
          (then (drop (call $yield)) (br $wait))))
      (call $check (i32.eq (call $aget) (i32.const 100)))
      (call $check (i32.eq (global.get $h) (i32.const 200)))
      (i32.ne (global.atomic.get seqcst $bad) (i32.const 0))))
  (core type $start-ty (shared (func (param i32))))
  (core func $spawn-ref (canon thread.spawn-ref shared $start-ty))
  (core func $yield (canon thread.yield))
  (core instance $b (instantiate $B
    (with "" (instance (export "spawn-ref" (func $spawn-ref)) (export "yield" (func $yield))))
    (with "a" (instance $a))))
  (func $run (result (result)) (canon lift (core func $b "run")))
  (instance $run-instance (export "run" (func $run)))
  (export "wasi:cli/run@0.2.0" (instance $run-instance))
)
