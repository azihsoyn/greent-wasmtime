;; Shared structs for a guest that cannot hold GC references itself (C, such
;; as QuickJS): the rewrite (src/rewrite.rs) adds these functions, their
;; types and the table to a module that imports `greent.ss_*`, and its calls
;; to those imports call them instead.
;;
;; The guest holds an object by a handle, an element of the shared table
;; `$handles`, which it allocates itself (`ss_grow`, then its own free list)
;; and clears when it no longer needs the object. Objects live in the shared
;; GC heap, so another thread can never see one freed.
;;
;; A field holds:
;;   undefined  null
;;   a number   (i31 (n << 1)) for an integer of 30 bits, else a `$num`
;;   null       (i31 1), false (i31 3), true (i31 5)
;;   a string   a `$str` (UTF-16, never changed)
;;   a struct   a `$obj`
;; One reference per field, so a field written by one thread is read by
;; another whole.
;;
;; `ss_get` returns a kind and puts the rest at `out` or in the handle `dst`:
;;   0 undefined, 1 null, 2 false, 3 true,
;;   4 number (f64 at out), 5 string (in dst; its length, i32, at out),
;;   6 struct (in dst; its id, i32, at out)
(module
  (import "env" "memory" (memory 0 65536 shared))
  (rec
    (type $fields (shared (array (mut (ref null (shared eq))))))
    (type $obj (shared (struct (field $id i32) (field $layout i32) (field $f (ref $fields)))))
    (type $num (shared (struct (field f64))))
    (type $str (shared (array (mut i16)))))
  (table $handles shared 0 (ref null (shared eq)))

;; 1: these functions are here (greent defines the import as 0 without them).
  (func (export "ss_available") (result i32) (i32.const 1))

  ;; Adds n null handles; returns the first, or -1.
  (func (export "ss_grow") (param $n i32) (result i32)
    (table.grow $handles (ref.null (shared eq)) (local.get $n)))

  (func (export "ss_clear") (param $h i32)
    (table.atomic.set seqcst $handles (local.get $h) (ref.null (shared eq))))

  ;; Another handle for the same value (to give to another thread).
  (func (export "ss_copy") (param $dst i32) (param $src i32)
    (table.atomic.set seqcst $handles (local.get $dst)
      (table.atomic.get seqcst $handles (local.get $src))))

  (func (export "ss_new") (param $id i32) (param $layout i32) (param $n i32) (param $h i32)
    (table.atomic.set seqcst $handles (local.get $h)
      (struct.new $obj (local.get $id) (local.get $layout)
        (array.new_default $fields (local.get $n)))))

  (func $obj (param $h i32) (result (ref $obj))
    (ref.cast (ref $obj) (table.atomic.get seqcst $handles (local.get $h))))

  (func (export "ss_id") (param $h i32) (result i32)
    (struct.get $obj $id (call $obj (local.get $h))))
  (func (export "ss_layout") (param $h i32) (result i32)
    (struct.get $obj $layout (call $obj (local.get $h))))
  (func (export "ss_len") (param $h i32) (result i32)
    (array.len (struct.get $obj $f (call $obj (local.get $h)))))
  ;; Whether the handle holds a struct (else a string).
  (func (export "ss_is_struct") (param $h i32) (result i32)
    (ref.test (ref $obj) (table.atomic.get seqcst $handles (local.get $h))))

  (func $set (param $h i32) (param $i i32) (param $v (ref null (shared eq)))
    (array.atomic.set seqcst $fields
      (struct.get $obj $f (call $obj (local.get $h))) (local.get $i) (local.get $v)))

  ;; code: 0 undefined, 1 null, 2 false, 3 true
  (func (export "ss_set_special") (param $h i32) (param $i i32) (param $code i32)
    (call $set (local.get $h) (local.get $i)
      (if (result (ref null (shared eq))) (local.get $code)
        (then (ref.i31_shared (i32.sub (i32.shl (local.get $code) (i32.const 1)) (i32.const 1))))
        (else (ref.null (shared eq))))))

  (func (export "ss_set_num") (param $h i32) (param $i i32) (param $x f64)
    (local $n i32)
    (local.set $n (i32.trunc_sat_f64_s (local.get $x)))
    (call $set (local.get $h) (local.get $i)
      (if (result (ref null (shared eq)))
        ;; An integer of 30 bits (not -0): an i31.
        (i32.and
          (i32.and
            (f64.eq (f64.convert_i32_s (local.get $n)) (local.get $x))
            (i32.eqz (i32.and (i64.lt_s (i64.reinterpret_f64 (local.get $x)) (i64.const 0))
                              (i32.eqz (local.get $n)))))
          (i32.lt_u (i32.add (local.get $n) (i32.const 0x2000_0000)) (i32.const 0x4000_0000)))
        (then (ref.i31_shared (i32.shl (local.get $n) (i32.const 1))))
        (else (struct.new $num (local.get $x))))))

  ;; The value in handle src (a struct or a string).
  (func (export "ss_set_ref") (param $h i32) (param $i i32) (param $src i32)
    (call $set (local.get $h) (local.get $i)
      (table.atomic.get seqcst $handles (local.get $src))))

  (func (export "ss_get") (param $h i32) (param $i i32) (param $out i32) (param $dst i32) (result i32)
    (local $v (ref null (shared eq)))
    (local $n i32)
    (local.set $v
      (array.atomic.get seqcst $fields
        (struct.get $obj $f (call $obj (local.get $h))) (local.get $i)))
    (if (ref.is_null (local.get $v)) (then (return (i32.const 0))))
    (if (ref.test (ref (shared i31)) (local.get $v))
      (then
        (local.set $n (i31.get_s (ref.cast (ref (shared i31)) (local.get $v))))
        (if (i32.and (local.get $n) (i32.const 1))
          ;; 1, 3, 5: null, false, true
          (then (return (i32.add (i32.shr_u (local.get $n) (i32.const 1)) (i32.const 1)))))
        (f64.store (local.get $out) (f64.convert_i32_s (i32.shr_s (local.get $n) (i32.const 1))))
        (return (i32.const 4))))
    (if (ref.test (ref $num) (local.get $v))
      (then
        (f64.store (local.get $out) (struct.get $num 0 (ref.cast (ref $num) (local.get $v))))
        (return (i32.const 4))))
    (table.atomic.set seqcst $handles (local.get $dst) (local.get $v))
    (if (ref.test (ref $str) (local.get $v))
      (then
        (i32.store (local.get $out) (array.len (ref.cast (ref $str) (local.get $v))))
        (return (i32.const 5))))
    (i32.store (local.get $out) (struct.get $obj $id (ref.cast (ref $obj) (local.get $v))))
    (i32.const 6))

  ;; A string of len UTF-16 units at ptr, in handle h.
  (func (export "ss_str_new") (param $ptr i32) (param $len i32) (param $h i32)
    (local $s (ref $str))
    (local $i i32)
    (local.set $s (array.new_default $str (local.get $len)))
    (block $done
      (loop $next
        (br_if $done (i32.ge_u (local.get $i) (local.get $len)))
        (array.set $str (local.get $s) (local.get $i)
          (i32.load16_u (i32.add (local.get $ptr) (i32.shl (local.get $i) (i32.const 1)))))
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (br $next)))
    (table.atomic.set seqcst $handles (local.get $h) (local.get $s)))

  (func (export "ss_str_len") (param $h i32) (result i32)
    (array.len (ref.cast (ref $str) (table.atomic.get seqcst $handles (local.get $h)))))

  ;; Copies the string in handle h to ptr (2 bytes a unit).
  (func (export "ss_str_read") (param $h i32) (param $ptr i32)
    (local $s (ref $str))
    (local $i i32)
    (local $len i32)
    (local.set $s (ref.cast (ref $str) (table.atomic.get seqcst $handles (local.get $h))))
    (local.set $len (array.len (local.get $s)))
    (block $done
      (loop $next
        (br_if $done (i32.ge_u (local.get $i) (local.get $len)))
        (i32.store16 (i32.add (local.get $ptr) (i32.shl (local.get $i) (i32.const 1)))
          (array.get_u $str (local.get $s) (local.get $i)))
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (br $next)))))
