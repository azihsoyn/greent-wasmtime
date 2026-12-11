;; Threads of `shared` spawns (docs/17), each in a store of its own, grow one
;; shared table of non-nullable function references at the same time, by one
;; element each time, while reading the newest elements. Each growth returns
;; an old size no other growth returned, and every element a thread can see
;; (below `table.size`) is already the growth's initial value: calling it,
;; through `table.get` and `call_ref` or through `call_indirect`, returns 1.
;; run exits 0 when all of that holds and the table ends with one element per
;; growth more than it started with.
(component
  (core module $Core
    (type $start (shared (func (param i32))))
    (type $one-ty (shared (func (result i32))))
    (type $at-ty (shared (func (param i32) (result i32))))
    (type $spawn-ref-ty (shared (func (param (ref null $start)) (param i32) (result i32))))
    (import "" "spawn-ref" (func $spawn-ref (type $spawn-ref-ty)))
    (import "" "yield" (func $yield (result i32)))
    ;; One byte per old size a growth returned.
    (memory 1 1 shared)
    (table $t shared 1 10000 (ref (shared func)) (ref.func $one))
    (global $done (shared mut i32) (i32.const 0))
    (global $bad (shared mut i32) (i32.const 0))

    (func $one (type $one-ty) (i32.const 1))

    ;; Calls the table's element at the index.
    (func $call-at (type $at-ty)
      (call_ref $one-ty (ref.cast (ref $one-ty) (table.get $t (local.get 0)))))

    (func $check (type $start)
      (if (i32.eqz (local.get 0))
        (then (drop (global.atomic.rmw.or seqcst $bad (i32.const 1))))))

    (func $worker (type $start)
      (local $i i32)
      (local $old i32)
      (loop $grow
        (local.set $old (table.grow $t (ref.func $one) (i32.const 1)))
        (call $check (i32.ge_s (local.get $old) (i32.const 1)))
        ;; No other growth returned this size.
        (call $check (i32.eqz (i32.atomic.rmw8.xchg_u (local.get $old) (i32.const 1))))
        ;; The newest element any thread has published is filled in.
        (call $check (i32.eq (call $call-at (i32.sub (table.size $t) (i32.const 1))) (i32.const 1)))
        (call $check (i32.eq (call $call-at (local.get $old)) (i32.const 1)))
        (call $check (i32.eq
          (call_indirect $t (type $one-ty) (i32.sub (table.size $t) (i32.const 1)))
          (i32.const 1)))
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (br_if $grow (i32.lt_u (local.get $i) (i32.const 500))))
      (drop (global.atomic.rmw.add seqcst $done (i32.const 1))))
    (elem declare func $worker $one)

    ;; 0 is ok, 1 is err.
    (func (export "run") (result i32)
      (local $i i32)
      (loop $spawn
        ;; Parallel threads' indices start at 2^30.
        (call $check (i32.ge_u
          (call $spawn-ref (ref.func $worker) (local.get $i))
          (i32.const 0x40000000)))
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (br_if $spawn (i32.lt_u (local.get $i) (i32.const 8))))
      (loop $wait
        (if (i32.lt_u (global.atomic.get seqcst $done) (i32.const 8))
          (then (drop (call $yield)) (br $wait))))
      (call $check (i32.eq (table.size $t) (i32.const 4001)))
      (i32.ne (global.atomic.get seqcst $bad) (i32.const 0))))
  (core type $start-ty (shared (func (param i32))))
  (core func $spawn-ref (canon thread.spawn-ref shared $start-ty))
  (core func $yield (canon thread.yield))
  (core instance $core (instantiate $Core
    (with "" (instance (export "spawn-ref" (func $spawn-ref)) (export "yield" (func $yield))))))
  (func $run (result (result)) (canon lift (core func $core "run")))
  (instance $run-instance (export "run" (func $run)))
  (export "wasi:cli/run@0.2.0" (instance $run-instance))
)
