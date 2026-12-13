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
;;   a struct   a `$obj`; an `Atomics.Mutex` a `$mutex`; an
;;              `Atomics.Condition` a `$cond` (all three are `$base`s, with an id)
;; One reference per field, so a field written by one thread is read by
;; another whole.
;;
;; `ss_get` (and `ss_xchg`, `ss_cas` for the value they replaced) returns a
;; kind and puts the rest at `out` or in the handle `dst`:
;;   0 undefined, 1 null, 2 false, 3 true,
;;   4 number (f64 at out), 5 string (in dst; its length, i32, at out),
;;   6 struct, 7 mutex, 8 condition (in dst; its id, i32, at out)
(module
  (import "env" "memory" (memory 0 65536 shared))
  (rec
    (type $fields (shared (array (mut (ref null (shared eq))))))
    (type $base (sub (shared (struct (field $id i32)))))
    (type $obj (sub final $base (shared (struct (field $id i32) (field $layout i32) (field $f (ref $fields))))))
    (type $num (shared (struct (field f64))))
    (type $str (shared (array (mut i16))))
    ;; state: 0 free, 1 locked, 2 locked and maybe waited for. owner: the
    ;; guest's id for the thread holding it, or 0.
    (type $mutex (sub final $base (shared (struct (field $id i32) (field $state (mut i32))
      (field $owner (mut i32)) (field $q (ref (shared waitqueue)))))))
    ;; seq: notifications so far
    (type $cond (sub final $base (shared (struct (field $id i32) (field $seq (mut i32))
      (field $q (ref (shared waitqueue))))))))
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
    (struct.get $base $id (ref.cast (ref $base) (table.atomic.get seqcst $handles (local.get $h)))))
  ;; A struct's layout; -1 for a mutex, -2 for a condition.
  (func (export "ss_layout") (param $h i32) (result i32)
    (local $v (ref null (shared eq)))
    (local.set $v (table.atomic.get seqcst $handles (local.get $h)))
    (if (ref.test (ref $obj) (local.get $v))
      (then (return (struct.get $obj $layout (ref.cast (ref $obj) (local.get $v))))))
    (if (result i32) (ref.test (ref $mutex) (local.get $v))
      (then (i32.const -1)) (else (i32.const -2))))
  (func (export "ss_len") (param $h i32) (result i32)
    (array.len (struct.get $obj $f (call $obj (local.get $h)))))
  ;; Whether the handle holds a struct, mutex or condition (else a string).
  (func (export "ss_is_struct") (param $h i32) (result i32)
    (ref.test (ref $base) (table.atomic.get seqcst $handles (local.get $h))))

  (func $set (param $h i32) (param $i i32) (param $v (ref null (shared eq)))
    (array.atomic.set seqcst $fields
      (struct.get $obj $f (call $obj (local.get $h))) (local.get $i) (local.get $v)))

  ;; code: 0 undefined, 1 null, 2 false, 3 true
  (func $special (param $code i32) (result (ref null (shared eq)))
    (if (result (ref null (shared eq))) (local.get $code)
      (then (ref.i31_shared (i32.sub (i32.shl (local.get $code) (i32.const 1)) (i32.const 1))))
      (else (ref.null (shared eq)))))
  (func (export "ss_set_special") (param $h i32) (param $i i32) (param $code i32)
    (call $set (local.get $h) (local.get $i) (call $special (local.get $code))))
  ;; The value in handle h, for ss_xchg and ss_cas.
  (func (export "ss_put_special") (param $h i32) (param $code i32)
    (table.atomic.set seqcst $handles (local.get $h) (call $special (local.get $code))))

  (func (export "ss_set_num") (param $h i32) (param $i i32) (param $x f64)
    (call $set (local.get $h) (local.get $i) (call $number (local.get $x))))
  (func (export "ss_put_num") (param $h i32) (param $x f64)
    (table.atomic.set seqcst $handles (local.get $h) (call $number (local.get $x))))

  (func $number (param $x f64) (result (ref null (shared eq)))
    (local $n i32)
    (local.set $n (i32.trunc_sat_f64_s (local.get $x)))
      (if (result (ref null (shared eq)))
        ;; An integer of 30 bits (not -0): an i31.
        (i32.and
          (i32.and
            (f64.eq (f64.convert_i32_s (local.get $n)) (local.get $x))
            (i32.eqz (i32.and (i64.lt_s (i64.reinterpret_f64 (local.get $x)) (i64.const 0))
                              (i32.eqz (local.get $n)))))
          (i32.lt_u (i32.add (local.get $n) (i32.const 0x2000_0000)) (i32.const 0x4000_0000)))
        (then (ref.i31_shared (i32.shl (local.get $n) (i32.const 1))))
        (else (struct.new $num (local.get $x)))))

  ;; The value in handle src (a struct or a string).
  (func (export "ss_set_ref") (param $h i32) (param $i i32) (param $src i32)
    (call $set (local.get $h) (local.get $i)
      (table.atomic.get seqcst $handles (local.get $src))))

  (func $fields (param $h i32) (result (ref $fields))
    (struct.get $obj $f (call $obj (local.get $h))))

  (func (export "ss_get") (param $h i32) (param $i i32) (param $out i32) (param $dst i32) (result i32)
    (call $decode
      (array.atomic.get seqcst $fields (call $fields (local.get $h)) (local.get $i))
      (local.get $out) (local.get $dst)))

  ;; Writes the value in handle vh; returns the value replaced, as ss_get.
  (func (export "ss_xchg") (param $h i32) (param $i i32) (param $vh i32) (param $out i32) (param $dst i32) (result i32)
    (call $decode
      (array.atomic.rmw.xchg seqcst $fields (call $fields (local.get $h)) (local.get $i)
        (table.atomic.get seqcst $handles (local.get $vh)))
      (local.get $out) (local.get $dst)))

  ;; Writes the value in handle vh if the field's value is that in handle eh
  ;; (see $same); returns the value it found, as ss_get.
  (func (export "ss_cas") (param $h i32) (param $i i32) (param $eh i32) (param $vh i32)
      (param $out i32) (param $dst i32) (result i32)
    (local $a (ref $fields))
    (local $cur (ref null (shared eq)))
    (local $e (ref null (shared eq)))
    (local $v (ref null (shared eq)))
    (local.set $a (call $fields (local.get $h)))
    (local.set $e (table.atomic.get seqcst $handles (local.get $eh)))
    (local.set $v (table.atomic.get seqcst $handles (local.get $vh)))
    (loop $retry
      (local.set $cur (array.atomic.get seqcst $fields (local.get $a) (local.get $i)))
      (if (call $same (local.get $cur) (local.get $e))
        (then
          ;; Another thread wrote between the read and here: look again.
          (br_if $retry (i32.eqz (ref.eq
            (array.atomic.rmw.cmpxchg seqcst $fields (local.get $a) (local.get $i)
              (local.get $cur) (local.get $v))
            (local.get $cur)))))))
    (call $decode (local.get $cur) (local.get $out) (local.get $dst)))

  ;; Whether a field value is a number, and which.
  (func $is_number (param $v (ref null (shared eq))) (result i32)
    (if (ref.test (ref (shared i31)) (local.get $v))
      (then (return (i32.eqz (i32.and (i31.get_s (ref.cast (ref (shared i31)) (local.get $v))) (i32.const 1))))))
    (ref.test (ref $num) (local.get $v)))
  (func $to_f64 (param $v (ref null (shared eq))) (result f64)
    (if (ref.test (ref (shared i31)) (local.get $v))
      (then (return (f64.convert_i32_s (i32.shr_s (i31.get_s (ref.cast (ref (shared i31)) (local.get $v))) (i32.const 1))))))
    (struct.get $num 0 (ref.cast (ref $num) (local.get $v))))

  ;; JS `===` on field values: numbers and strings by value, the rest by
  ;; reference (undefined, null, false and true are each one reference).
  (func $same (param $a (ref null (shared eq))) (param $b (ref null (shared eq))) (result i32)
    (local $s (ref $str))
    (local $t (ref $str))
    (local $i i32)
    (local $len i32)
    (if (call $is_number (local.get $a))
      (then
        (return (i32.and (call $is_number (local.get $b))
          (f64.eq (call $to_f64 (local.get $a))
            (if (result f64) (call $is_number (local.get $b))
              (then (call $to_f64 (local.get $b))) (else (f64.const 0))))))))
    (if (ref.eq (local.get $a) (local.get $b)) (then (return (i32.const 1))))
    (if (i32.eqz (i32.and (ref.test (ref $str) (local.get $a)) (ref.test (ref $str) (local.get $b))))
      (then (return (i32.const 0))))
    (local.set $s (ref.cast (ref $str) (local.get $a)))
    (local.set $t (ref.cast (ref $str) (local.get $b)))
    (local.set $len (array.len (local.get $s)))
    (if (i32.ne (local.get $len) (array.len (local.get $t))) (then (return (i32.const 0))))
    (block $done
      (loop $next
        (br_if $done (i32.ge_u (local.get $i) (local.get $len)))
        (if (i32.ne (array.get_u $str (local.get $s) (local.get $i)) (array.get_u $str (local.get $t) (local.get $i)))
          (then (return (i32.const 0))))
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (br $next)))
    (i32.const 1))

  (func $decode (param $v (ref null (shared eq))) (param $out i32) (param $dst i32) (result i32)
    (local $n i32)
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
    (i32.store (local.get $out) (struct.get $base $id (ref.cast (ref $base) (local.get $v))))
    (if (ref.test (ref $obj) (local.get $v)) (then (return (i32.const 6))))
    (if (result i32) (ref.test (ref $mutex) (local.get $v))
      (then (i32.const 7)) (else (i32.const 8))))

  ;; Atomics.Mutex and Atomics.Condition. `tid` is the guest's id for the
  ;; calling thread (not 0); a timeout is in nanoseconds, negative to wait
  ;; for ever.
  (func (export "ss_mutex_new") (param $id i32) (param $h i32)
    (table.atomic.set seqcst $handles (local.get $h)
      (struct.new $mutex (local.get $id) (i32.const 0) (i32.const 0) (waitqueue.new))))
  (func (export "ss_cond_new") (param $id i32) (param $h i32)
    (table.atomic.set seqcst $handles (local.get $h)
      (struct.new $cond (local.get $id) (i32.const 0) (waitqueue.new))))
  (func $mutex (param $h i32) (result (ref $mutex))
    (ref.cast (ref $mutex) (table.atomic.get seqcst $handles (local.get $h))))

  ;; Returns 1 locked, 0 timed out, 2 already held by tid, 3 woken before
  ;; the timeout: call again with `again` set and the time left. A thread
  ;; that has waited takes the mutex only as 2, so that its unlock wakes the
  ;; next waiter.
  (func (export "ss_lock") (param $h i32) (param $tid i32) (param $timeout i64) (param $again i32) (result i32)
    (local $m (ref $mutex))
    (local.set $m (call $mutex (local.get $h)))
    (if (i32.eq (struct.atomic.get seqcst $mutex $owner (local.get $m)) (local.get $tid))
      (then (return (i32.const 2))))
    (if (i32.eqz (local.get $again))
      (then
        (if (i32.eqz (struct.atomic.rmw.cmpxchg seqcst $mutex $state (local.get $m) (i32.const 0) (i32.const 1)))
          (then
            (struct.atomic.set seqcst $mutex $owner (local.get $m) (local.get $tid))
            (return (i32.const 1))))
        (if (i64.eqz (local.get $timeout)) (then (return (i32.const 0))))))
    (loop $wait
      (if (i32.eqz (struct.atomic.rmw.xchg seqcst $mutex $state (local.get $m) (i32.const 2)))
        (then
          (struct.atomic.set seqcst $mutex $owner (local.get $m) (local.get $tid))
          (return (i32.const 1))))
      (if (i32.eq (i32.const 2)
            (struct.wait $mutex $state (local.get $m) (struct.get $mutex $q (local.get $m))
              (i32.const 2) (local.get $timeout)))
        (then (return (i32.const 0))))
      (br_if $wait (i64.lt_s (local.get $timeout) (i64.const 0))))
    (i32.const 3))

  (func $release (param $m (ref $mutex))
    (struct.atomic.set seqcst $mutex $owner (local.get $m) (i32.const 0))
    (if (i32.ne (struct.atomic.rmw.sub seqcst $mutex $state (local.get $m) (i32.const 1)) (i32.const 1))
      (then
        (struct.atomic.set seqcst $mutex $state (local.get $m) (i32.const 0))
        (drop (waitqueue.notify (struct.get $mutex $q (local.get $m)) (i32.const 1))))))

  ;; Returns 1, or 0 if tid does not hold it.
  (func (export "ss_unlock") (param $h i32) (param $tid i32) (result i32)
    (local $m (ref $mutex))
    (local.set $m (call $mutex (local.get $h)))
    (if (i32.ne (struct.atomic.get seqcst $mutex $owner (local.get $m)) (local.get $tid))
      (then (return (i32.const 0))))
    (call $release (local.get $m))
    (i32.const 1))

  ;; Unlocks the mutex in mh (held by tid), waits for a notification on the
  ;; condition in ch, and locks the mutex again. Returns 0 notified, 2 timed
  ;; out, 3 if tid did not hold the mutex.
  (func (export "ss_cond_wait") (param $ch i32) (param $mh i32) (param $tid i32) (param $timeout i64) (result i32)
    (local $c (ref $cond))
    (local $m (ref $mutex))
    (local $seq i32)
    (local $r i32)
    (local.set $c (ref.cast (ref $cond) (table.atomic.get seqcst $handles (local.get $ch))))
    (local.set $m (call $mutex (local.get $mh)))
    (if (i32.ne (struct.atomic.get seqcst $mutex $owner (local.get $m)) (local.get $tid))
      (then (return (i32.const 3))))
    (local.set $seq (struct.atomic.get seqcst $cond $seq (local.get $c)))
    (call $release (local.get $m))
    (local.set $r
      (struct.wait $cond $seq (local.get $c) (struct.get $cond $q (local.get $c))
        (local.get $seq) (local.get $timeout)))
    (loop $wait
      (if (struct.atomic.rmw.xchg seqcst $mutex $state (local.get $m) (i32.const 2))
        (then
          (drop (struct.wait $mutex $state (local.get $m) (struct.get $mutex $q (local.get $m))
            (i32.const 2) (i64.const -1)))
          (br $wait))))
    (struct.atomic.set seqcst $mutex $owner (local.get $m) (local.get $tid))
    ;; 1 (the count moved before the wait began) is a notification too.
    (select (i32.const 2) (i32.const 0) (i32.eq (local.get $r) (i32.const 2))))

  ;; Wakes up to count waiters; returns how many it woke.
  (func (export "ss_cond_notify") (param $ch i32) (param $count i32) (result i32)
    (local $c (ref $cond))
    (local.set $c (ref.cast (ref $cond) (table.atomic.get seqcst $handles (local.get $ch))))
    (drop (struct.atomic.rmw.add seqcst $cond $seq (local.get $c) (i32.const 1)))
    (waitqueue.notify (struct.get $cond $q (local.get $c)) (local.get $count)))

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
