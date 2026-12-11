;; A thread of a `shared` spawn (docs/17), in a store of its own, uses the
;; libcalls of its core instance, which the component's store owns: it waits on
;; (until notified, with a value not expected, until a timeout) and notifies
;; shared memory, fills, copies, initializes and grows it, and
;; uses and grows a shared table. run exits 0 when every result is as
;; expected.
(component
  (core module $Core
    (type $start (shared (func (param i32))))
    (type $spawn-ref-ty (shared (func (param (ref null $start)) (param i32) (result i32))))
    (import "" "spawn-ref" (func $spawn-ref (type $spawn-ref-ty)))
    (memory 1 2 shared)
    (table $t shared 4 8 (ref null (shared func)))
    (data $d shared "abcd")
    ;; Bit set per failed check.
    (global $bad (shared mut i32) (i32.const 0))

    (func $check (type $start)
      (if (i32.eqz (local.get 0))
        (then (drop (global.atomic.rmw.or seqcst $bad (i32.const 1))))))

    (func $worker (type $start)
      ;; Word 0: run stores 1 and notifies.
      (drop (memory.atomic.wait32 (i32.const 0) (i32.const 0) (i64.const -1)))
      ;; Not equal (1), and timed out after 1 ms (2).
      (call $check (i32.eq (memory.atomic.wait32 (i32.const 0) (i32.const 0) (i64.const -1)) (i32.const 1)))
      (call $check (i32.eq (memory.atomic.wait64 (i32.const 8) (i64.const 0) (i64.const 1000000)) (i32.const 2)))
      (memory.fill (i32.const 100) (i32.const 7) (i32.const 8))
      (memory.copy (i32.const 200) (i32.const 100) (i32.const 8))
      (memory.init $d (i32.const 300) (i32.const 0) (i32.const 4))
      (call $check (i32.eq (i32.load8_u (i32.const 207)) (i32.const 7)))
      (call $check (i32.eq (i32.load8_u (i32.const 303)) (i32.const 100)))
      (call $check (i32.eq (memory.grow (i32.const 1)) (i32.const 1)))
      (table.set $t (i32.const 1) (ref.func $worker))
      (table.fill $t (i32.const 2) (ref.func $check) (i32.const 2))
      (table.copy $t $t (i32.const 0) (i32.const 1) (i32.const 1))
      (call $check (i32.eqz (ref.is_null (table.get $t (i32.const 0)))))
      (call $check (i32.eq (table.size $t) (i32.const 4)))
      (call $check (i32.eq (table.grow $t (ref.func $check) (i32.const 1)) (i32.const 4)))
      (call $check (i32.eq (table.size $t) (i32.const 5)))
      (call $check (i32.eqz (ref.is_null (table.get $t (i32.const 4)))))
      ;; Word 4: run waits for it.
      (i32.atomic.store (i32.const 4) (i32.const 1))
      (drop (memory.atomic.notify (i32.const 4) (i32.const 1))))
    (elem declare func $worker $check)

    ;; 0 is ok, 1 is err.
    (func (export "run") (result i32)
      (drop (call $spawn-ref (ref.func $worker) (i32.const 0)))
      (i32.atomic.store (i32.const 0) (i32.const 1))
      (drop (memory.atomic.notify (i32.const 0) (i32.const 1)))
      (drop (memory.atomic.wait32 (i32.const 4) (i32.const 0) (i64.const -1)))
      (i32.or
        (i32.ne (global.atomic.get seqcst $bad) (i32.const 0))
        (i32.ne (memory.size) (i32.const 2)))))
  (core type $start-ty (shared (func (param i32))))
  (core func $spawn-ref (canon thread.spawn-ref shared $start-ty))
  (core instance $core (instantiate $Core (with "" (instance
    (export "spawn-ref" (func $spawn-ref))))))
  (func $run (result (result)) (canon lift (core func $core "run")))
  (instance $run-instance (export "run" (func $run)))
  (export "wasi:cli/run@0.2.0" (instance $run-instance))
)
