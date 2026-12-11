;; A component with a `shared` spawn that instantiates one core module with
;; two `thread_local` globals three times. Each instance takes its own run of
;; slots in a store context, so the threads run in parallel (thread index 2^30
;; and up): each thread starts with every global at 0, sets each instance's
;; to its own values, and sees them; run's stay as it set them. run exits 0
;; when all of that holds.
(component
  (core module $A
    (type $get-ty (shared (func (result i32))))
    (type $set-ty (shared (func (param i32))))
    (global $g (thread_local mut i32) (i32.const 0))
    (global $k (thread_local mut i64) (i64.const 0))
    (func (export "set") (type $set-ty)
      (global.set $g (local.get 0))
      (global.set $k (i64.mul (i64.extend_i32_u (local.get 0)) (i64.const 3))))
    (func (export "get") (type $get-ty) (global.get $g))
    ;; 1 when $k is 3 times $g.
    (func (export "consistent") (type $get-ty)
      (i64.eq (global.get $k) (i64.mul (i64.extend_i32_u (global.get $g)) (i64.const 3)))))
  (core instance $a1 (instantiate $A))
  (core instance $a2 (instantiate $A))
  (core instance $a3 (instantiate $A))
  (core module $B
    (type $start (shared (func (param i32))))
    (type $get-ty (shared (func (result i32))))
    (type $spawn-ref-ty (shared (func (param (ref null $start)) (param i32) (result i32))))
    (import "" "spawn-ref" (func $spawn-ref (type $spawn-ref-ty)))
    (import "" "yield" (func $yield (result i32)))
    (import "a1" "set" (func $set1 (type $start)))
    (import "a1" "get" (func $get1 (type $get-ty)))
    (import "a1" "consistent" (func $ok1 (type $get-ty)))
    (import "a2" "set" (func $set2 (type $start)))
    (import "a2" "get" (func $get2 (type $get-ty)))
    (import "a2" "consistent" (func $ok2 (type $get-ty)))
    (import "a3" "set" (func $set3 (type $start)))
    (import "a3" "get" (func $get3 (type $get-ty)))
    (import "a3" "consistent" (func $ok3 (type $get-ty)))
    (global $h (thread_local mut i32) (i32.const 0))
    (global $done (shared mut i32) (i32.const 0))
    (global $bad (shared mut i32) (i32.const 0))

    (func $check (type $start)
      (if (i32.eqz (local.get 0))
        (then (drop (global.atomic.rmw.or seqcst $bad (i32.const 1))))))

    ;; Each instance and B's own global hold their own value of `base`.
    (func $set-all (type $start)
      (call $set1 (local.get 0))
      (call $set2 (i32.add (local.get 0) (i32.const 1)))
      (call $set3 (i32.add (local.get 0) (i32.const 2)))
      (global.set $h (i32.add (local.get 0) (i32.const 3))))
    (func $check-all (type $start)
      (call $check (i32.eq (call $get1) (local.get 0)))
      (call $check (i32.eq (call $get2) (i32.add (local.get 0) (i32.const 1))))
      (call $check (i32.eq (call $get3) (i32.add (local.get 0) (i32.const 2))))
      (call $check (i32.eq (global.get $h) (i32.add (local.get 0) (i32.const 3))))
      (call $check (call $ok1))
      (call $check (call $ok2))
      (call $check (call $ok3)))

    (func $check-zero (type $start)
      (call $check (i32.eqz (call $get1)))
      (call $check (i32.eqz (call $get2)))
      (call $check (i32.eqz (call $get3)))
      (call $check (i32.eqz (global.get $h)))
      (call $check (call $ok1))
      (call $check (call $ok2))
      (call $check (call $ok3)))

    (func $worker (type $start)
      (local $i i32)
      (call $check-zero (i32.const 0))
      (call $set-all (local.get 0))
      ;; Long enough for the threads to overlap.
      (loop $spin
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (br_if $spin (i32.lt_u (local.get $i) (i32.const 100000))))
      (call $check-all (local.get 0))
      (drop (global.atomic.rmw.add seqcst $done (i32.const 1))))
    (elem declare func $worker)

    ;; 0 is ok, 1 is err.
    (func (export "run") (result i32)
      (local $i i32)
      (call $set-all (i32.const 100))
      (loop $spawn
        ;; Parallel threads' indices start at 2^30.
        (call $check (i32.ge_u
          (call $spawn-ref (ref.func $worker) (i32.mul (i32.add (i32.const 1) (local.get $i)) (i32.const 1000)))
          (i32.const 0x40000000)))
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (br_if $spawn (i32.lt_u (local.get $i) (i32.const 8))))
      (loop $wait
        (if (i32.lt_u (global.atomic.get seqcst $done) (i32.const 8))
          (then (drop (call $yield)) (br $wait))))
      (call $check-all (i32.const 100))
      (i32.ne (global.atomic.get seqcst $bad) (i32.const 0))))
  (core type $start-ty (shared (func (param i32))))
  (core func $spawn-ref (canon thread.spawn-ref shared $start-ty))
  (core func $yield (canon thread.yield))
  (core instance $b (instantiate $B
    (with "" (instance (export "spawn-ref" (func $spawn-ref)) (export "yield" (func $yield))))
    (with "a1" (instance $a1))
    (with "a2" (instance $a2))
    (with "a3" (instance $a3))))
  (func $run (result (result)) (canon lift (core func $b "run")))
  (instance $run-instance (export "run" (func $run)))
  (export "wasi:cli/run@0.2.0" (instance $run-instance))
)
