;; Shared structs through the `greent.ss_*` imports, as a C program (QuickJS)
;; uses them: only i32 handles and f64 numbers, no GC instructions. The
;; rewrite adds src/shared_struct.wat to the module and calls it instead.
;; The main thread makes a root struct with a field per thread. THREADS
;; threads each write and read numbers and special values in their field,
;; put a child struct of their own there and drop their handle to it, so only
;; the root keeps it, allocate garbage so that the shared heap is collected,
;; and find the child again through the root. Then the main thread checks a
;; string.
;; Layout: [0] finished-thread counter, [4] mismatch counter,
;; [64 + 16 * tid] a thread's `out`, [1024] string scratch.
;; Handles: 0 the root, 4 * tid .. 4 * tid + 3 a thread's own.
(module
  (import "env" "memory" (memory 1 1 shared))
  (import "wasi" "thread-spawn" (func $spawn (param i32) (result i32)))
  (import "greent" "ss_grow" (func $grow (param i32) (result i32)))
  (import "greent" "ss_clear" (func $clear (param i32)))
  (import "greent" "ss_new" (func $new (param i32 i32 i32 i32)))
  (import "greent" "ss_id" (func $id (param i32) (result i32)))
  (import "greent" "ss_layout" (func $layout (param i32) (result i32)))
  (import "greent" "ss_len" (func $len (param i32) (result i32)))
  (import "greent" "ss_is_struct" (func $is_struct (param i32) (result i32)))
  (import "greent" "ss_set_special" (func $set_special (param i32 i32 i32)))
  (import "greent" "ss_set_num" (func $set_num (param i32 i32 f64)))
  (import "greent" "ss_set_ref" (func $set_ref (param i32 i32 i32)))
  (import "greent" "ss_get" (func $get (param i32 i32 i32 i32) (result i32)))
  (import "greent" "ss_str_new" (func $str_new (param i32 i32 i32)))
  (import "greent" "ss_str_len" (func $str_len (param i32) (result i32)))
  (import "greent" "ss_str_read" (func $str_read (param i32 i32)))
  (global $THREADS i32 (i32.const 8))
  (global $ROUNDS i32 (i32.const 10000))
  (global $JUNK i32 (i32.const 1000000))

  (func $check (param $ok i32)
    (if (i32.eqz (local.get $ok))
      (then (drop (i32.atomic.rmw.add (i32.const 4) (i32.const 1))))))

  ;; Writes x to field i of the root and reads it back.
  (func $roundtrip (param $i i32) (param $x f64) (param $out i32) (param $dst i32)
    (call $set_num (i32.const 0) (local.get $i) (local.get $x))
    (call $check (i32.eq (call $get (i32.const 0) (local.get $i) (local.get $out) (local.get $dst)) (i32.const 4)))
    (call $check (i64.eq (i64.reinterpret_f64 (f64.load (local.get $out))) (i64.reinterpret_f64 (local.get $x)))))

  (func (export "wasi_thread_start") (param $tid i32) (param $t i32)
    (local $field i32)
    (local $h i32)
    (local $out i32)
    (local $r i32)
    (local $code i32)
    (local.set $field (i32.sub (local.get $t) (i32.const 1)))
    (local.set $h (i32.shl (local.get $t) (i32.const 2)))
    (local.set $out (i32.add (i32.const 64) (i32.shl (local.get $t) (i32.const 4))))
    (loop $rounds
      (call $roundtrip (local.get $field) (f64.convert_i32_s (local.get $r)) (local.get $out) (local.get $h))
      (call $roundtrip (local.get $field) (f64.convert_i32_s (i32.sub (i32.const 0) (local.get $r))) (local.get $out) (local.get $h))
      (call $roundtrip (local.get $field) (f64.add (f64.const 0.5) (f64.convert_i32_s (local.get $r))) (local.get $out) (local.get $h))
      (call $roundtrip (local.get $field) (f64.mul (f64.const 1e300) (f64.convert_i32_s (local.get $r))) (local.get $out) (local.get $h))
      (local.set $r (i32.add (local.get $r) (i32.const 1)))
      (br_if $rounds (i32.lt_u (local.get $r) (global.get $ROUNDS))))
    ;; Edges of the i31 form, and -0.
    (call $roundtrip (local.get $field) (f64.const 536870911) (local.get $out) (local.get $h))
    (call $roundtrip (local.get $field) (f64.const 536870912) (local.get $out) (local.get $h))
    (call $roundtrip (local.get $field) (f64.const -536870912) (local.get $out) (local.get $h))
    (call $roundtrip (local.get $field) (f64.const -536870913) (local.get $out) (local.get $h))
    (call $roundtrip (local.get $field) (f64.const -0) (local.get $out) (local.get $h))
    (call $roundtrip (local.get $field) (f64.const nan) (local.get $out) (local.get $h))
    ;; undefined, null, false, true
    (local.set $code (i32.const 0))
    (loop $specials
      (call $set_special (i32.const 0) (local.get $field) (local.get $code))
      (call $check (i32.eq (call $get (i32.const 0) (local.get $field) (local.get $out) (local.get $h)) (local.get $code)))
      (local.set $code (i32.add (local.get $code) (i32.const 1)))
      (br_if $specials (i32.lt_u (local.get $code) (i32.const 4))))
    ;; A child that only the root keeps.
    (call $new (i32.add (i32.const 100) (local.get $t)) (i32.const 2) (i32.const 1) (local.get $h))
    (call $set_num (local.get $h) (i32.const 0) (f64.convert_i32_s (local.get $t)))
    (call $set_ref (i32.const 0) (local.get $field) (local.get $h))
    (call $clear (local.get $h))
    (local.set $r (i32.const 0))
    (loop $junk
      (call $new (i32.const 0) (i32.const 0) (i32.const 4) (i32.add (local.get $h) (i32.const 1)))
      (local.set $r (i32.add (local.get $r) (i32.const 1)))
      (br_if $junk (i32.lt_u (local.get $r) (global.get $JUNK))))
    (call $check (i32.eq (call $get (i32.const 0) (local.get $field) (local.get $out) (i32.add (local.get $h) (i32.const 2))) (i32.const 6)))
    (call $check (i32.eq (i32.load (local.get $out)) (i32.add (i32.const 100) (local.get $t))))
    (call $check (i32.eq (call $id (i32.add (local.get $h) (i32.const 2))) (i32.add (i32.const 100) (local.get $t))))
    (call $check (i32.eq (call $layout (i32.add (local.get $h) (i32.const 2))) (i32.const 2)))
    (call $check (i32.eq (call $len (i32.add (local.get $h) (i32.const 2))) (i32.const 1)))
    (call $check (call $is_struct (i32.add (local.get $h) (i32.const 2))))
    (call $check (i32.eq (call $get (i32.add (local.get $h) (i32.const 2)) (i32.const 0) (local.get $out) (i32.add (local.get $h) (i32.const 3))) (i32.const 4)))
    (call $check (f64.eq (f64.load (local.get $out)) (f64.convert_i32_s (local.get $t))))
    (drop (i32.atomic.rmw.add (i32.const 0) (i32.const 1)))
    (drop (memory.atomic.notify (i32.const 0) (i32.const 1))))

  (func (export "_start")
    (local $i i32)
    (call $check (i32.eqz (call $grow (i32.shl (i32.add (global.get $THREADS) (i32.const 1)) (i32.const 2)))))
    (call $new (i32.const 1) (i32.const 7) (global.get $THREADS) (i32.const 0))
    (loop $l
      (drop (call $spawn (i32.add (local.get $i) (i32.const 1))))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $l (i32.lt_u (local.get $i) (global.get $THREADS))))
    (loop $w
      (local.set $i (i32.atomic.load (i32.const 0)))
      (if (i32.ne (local.get $i) (global.get $THREADS))
        (then
          (drop (memory.atomic.wait32 (i32.const 0) (local.get $i) (i64.const -1)))
          (br $w))))
    ;; A string "hé" in field 0, read back through handle 1.
    (i32.store16 (i32.const 1024) (i32.const 0x68))
    (i32.store16 (i32.const 1026) (i32.const 0xe9))
    (call $str_new (i32.const 1024) (i32.const 2) (i32.const 1))
    (call $set_ref (i32.const 0) (i32.const 0) (i32.const 1))
    (call $clear (i32.const 1))
    (call $check (i32.eq (call $get (i32.const 0) (i32.const 0) (i32.const 64) (i32.const 2)) (i32.const 5)))
    (call $check (i32.eq (i32.load (i32.const 64)) (i32.const 2)))
    (call $check (i32.eqz (call $is_struct (i32.const 2))))
    (call $check (i32.eq (call $str_len (i32.const 2)) (i32.const 2)))
    (call $str_read (i32.const 2) (i32.const 2048))
    (call $check (i32.eq (i32.load (i32.const 2048)) (i32.const 0x00e90068)))
    (if (i32.atomic.load (i32.const 4)) (then (unreachable)))))
