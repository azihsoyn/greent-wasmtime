  ;; Runtime for compiled TypeScript: output through WASI and a clock.
  ;; Memory: 0..16 iovec and scratch, 1024.. output buffer, 8192.. string data.
  ;; `(;@;)` marks places that each thread has its own of (`threads.rs`).
  (import "wasi_snapshot_preview1" "fd_write" (func $rt_fd_write (param i32 i32 i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "clock_time_get" (func $rt_clock (param i32 i64 i32) (result i32)))
  (memory (export "memory") 1)
  (global $rt_pos (mut i32) (i32.const 1024))
  (global $rt_fd (mut i32) (i32.const 1))

  ;; performance.now(): milliseconds as f64.
  (func $rt_now (result f64)
    (drop (call $rt_clock (i32.const 1) (i64.const 1) (i32.const (;@;) 8)))
    (f64.div (f64.convert_i64_u (i64.load (i32.const (;@;) 8))) (f64.const 1000000)))

  ;; Date.now(): the time in whole milliseconds.
  (func $rt_date (result f64)
    (drop (call $rt_clock (i32.const 0) (i64.const 1) (i32.const (;@;) 16)))
    (f64.convert_i64_u (i64.div_u (i64.load (i32.const (;@;) 16)) (i64.const 1000000))))
  (func $rt_from_bits (param $hi i32) (param $lo i32) (result f64)
    (f64.reinterpret_i64 (i64.or
      (i64.shl (i64.extend_i32_u (local.get $hi)) (i64.const 32))
      (i64.extend_i32_u (local.get $lo)))))
  ;; Math.random(): xorshift64*, started from the clock.
  (global $rt_seed (mut i64) (i64.const 0))
  (func $rt_random (result f64) (local $x i64)
    (local.set $x (global.get $rt_seed))
    (if (i64.eqz (local.get $x)) (then
      (drop (call $rt_clock (i32.const 0) (i64.const 1) (i32.const (;@;) 16)))
      (local.set $x (i64.or (i64.mul (i64.load (i32.const (;@;) 16)) (i64.const 0x9E3779B97F4A7C15)) (i64.const 1)))))
    (local.set $x (i64.xor (local.get $x) (i64.shr_u (local.get $x) (i64.const 12))))
    (local.set $x (i64.xor (local.get $x) (i64.shl (local.get $x) (i64.const 25))))
    (local.set $x (i64.xor (local.get $x) (i64.shr_u (local.get $x) (i64.const 27))))
    (global.set $rt_seed (local.get $x))
    (f64.mul
      (f64.convert_i64_u (i64.shr_u (i64.mul (local.get $x) (i64.const 0x2545F4914F6CDD1D)) (i64.const 11)))
      (f64.const 0x1p-53)))
  (func $rt_flush
    (i32.store (i32.const (;@;) 0) (i32.const (;@;) 1024))
    (i32.store (i32.const (;@;) 4) (i32.sub (global.get $rt_pos) (i32.const (;@;) 1024)))
    (drop (call $rt_fd_write (global.get $rt_fd) (i32.const (;@;) 0) (i32.const 1) (i32.const (;@;) 8)))
    (global.set $rt_pos (i32.const (;@;) 1024)))

  (func $rt_ch (param $c i32)
    (if (i32.ge_u (global.get $rt_pos) (i32.const (;@;) 8000)) (then (call $rt_flush)))
    (i32.store8 (global.get $rt_pos) (local.get $c))
    (global.set $rt_pos (i32.add (global.get $rt_pos) (i32.const 1))))

  (func $rt_str (param $p i32) (param $n i32)
    (block $done (loop $l
      (br_if $done (i32.eqz (local.get $n)))
      (call $rt_ch (i32.load8_u (local.get $p)))
      (local.set $p (i32.add (local.get $p) (i32.const 1)))
      (local.set $n (i32.sub (local.get $n) (i32.const 1)))
      (br $l))))

  ;; Unsigned decimal digits of $v.
  (func $rt_u64 (param $v i64) (local $start i32) (local $end i32) (local $t i32)
    (if (i32.ge_u (global.get $rt_pos) (i32.const (;@;) 7900)) (then (call $rt_flush)))
    (local.set $start (global.get $rt_pos))
    (loop $l
      (call $rt_ch (i32.add (i32.const 48) (i32.wrap_i64 (i64.rem_u (local.get $v) (i64.const 10)))))
      (local.set $v (i64.div_u (local.get $v) (i64.const 10)))
      (br_if $l (i64.ne (local.get $v) (i64.const 0))))
    (local.set $end (i32.sub (global.get $rt_pos) (i32.const 1)))
    (block $d (loop $r
      (br_if $d (i32.ge_u (local.get $start) (local.get $end)))
      (local.set $t (i32.load8_u (local.get $start)))
      (i32.store8 (local.get $start) (i32.load8_u (local.get $end)))
      (i32.store8 (local.get $end) (local.get $t))
      (local.set $start (i32.add (local.get $start) (i32.const 1)))
      (local.set $end (i32.sub (local.get $end) (i32.const 1)))
      (br $r))))

  ;; A number as console.log prints it, for integers below 2^63; other
  ;; values get up to 6 decimals, not the shortest round-trip digits.
  (func $rt_int (param $x i32)
    (if (i32.lt_s (local.get $x) (i32.const 0)) (then (call $rt_ch (i32.const 45))))
    (call $rt_u64 (i64.extend_i32_u (select (i32.sub (i32.const 0) (local.get $x)) (local.get $x)
                                            (i32.lt_s (local.get $x) (i32.const 0))))))

  (func $rt_bool (param $b i32)
    (if (local.get $b)
      (then (call $rt_str (i32.const 8192) (i32.const 4)))
      (else (call $rt_str (i32.const 8196) (i32.const 5)))))

  ;; JS `%`: the exact remainder, with the sign of $x.
  (func $rt_rem (param $x f64) (param $y f64) (result f64)
    (local $r f64) (local $d f64) (local $t f64) (local $k i32)
    ;; Integers below 2^53: one i64 remainder.
    (if (i32.and
          (i32.and (f64.eq (local.get $x) (f64.trunc (local.get $x))) (f64.eq (local.get $y) (f64.trunc (local.get $y))))
          (i32.and (f64.lt (f64.abs (local.get $x)) (f64.const 0x1p53))
                   (i32.and (f64.lt (f64.abs (local.get $y)) (f64.const 0x1p53)) (f64.ne (local.get $y) (f64.const 0)))))
      (then (return (f64.copysign
        (f64.convert_i64_s (i64.rem_s (i64.trunc_f64_s (local.get $x)) (i64.trunc_f64_s (local.get $y))))
        (local.get $x)))))
    (if (i32.or (i32.or (f64.ne (local.get $x) (local.get $x)) (f64.ne (local.get $y) (local.get $y)))
                (i32.or (f64.eq (f64.abs (local.get $x)) (f64.const inf)) (f64.eq (local.get $y) (f64.const 0))))
      (then (return (f64.const nan))))
    (local.set $r (f64.abs (local.get $x)))
    (local.set $d (f64.abs (local.get $y)))
    ;; Subtract $d times a power of two, in ($r/2, $r]; each step is exact.
    (block $done (loop $step
      (br_if $done (f64.lt (local.get $r) (local.get $d)))
      (local.set $k (i32.sub
        (i32.wrap_i64 (i64.shr_u (i64.reinterpret_f64 (local.get $r)) (i64.const 52)))
        (i32.wrap_i64 (i64.shr_u (i64.reinterpret_f64 (local.get $d)) (i64.const 52)))))
      (local.set $t (local.get $d))
      (block $scaled (loop $scale
        (br_if $scaled (i32.le_s (local.get $k) (i32.const 0)))
        (if (i32.gt_s (local.get $k) (i32.const 1000))
          (then (local.set $t (f64.mul (local.get $t) (f64.const 0x1p1000)))
                (local.set $k (i32.sub (local.get $k) (i32.const 1000))))
          (else (local.set $t (f64.mul (local.get $t)
                  (f64.reinterpret_i64 (i64.shl (i64.extend_i32_s (i32.add (local.get $k) (i32.const 1023))) (i64.const 52)))))
                (local.set $k (i32.const 0))))
        (br $scale)))
      (block $low (loop $down
        (br_if $low (f64.le (local.get $t) (local.get $r)))
        (local.set $t (f64.mul (local.get $t) (f64.const 0.5)))
        (br $down)))
      (block $high (loop $up
        (br_if $high (f64.gt (f64.mul (local.get $t) (f64.const 2)) (local.get $r)))
        (local.set $t (f64.mul (local.get $t) (f64.const 2)))
        (br $up)))
      (local.set $r (f64.sub (local.get $r) (local.get $t)))
      (br $step)))
    (f64.copysign (local.get $r) (local.get $x)))

  (data (i32.const 8192) "truefalsenullundefined")
  ;; JS ToInt32: the integer part modulo 2^32, as a signed i32; NaN and infinities are 0.
  (func $rt_toint32 (param $x f64) (result i32) (local $m f64)
    (if (i32.and (f64.ge (local.get $x) (f64.const -2147483648)) (f64.lt (local.get $x) (f64.const 2147483648)))
      (then (return (i32.trunc_f64_s (local.get $x)))))
    (if (f64.ne (f64.sub (local.get $x) (local.get $x)) (f64.const 0)) (then (return (i32.const 0))))
    (local.set $m (f64.trunc (local.get $x)))
    (local.set $m (f64.sub (local.get $m) (f64.mul (f64.floor (f64.div (local.get $m) (f64.const 4294967296))) (f64.const 4294967296))))
    (i32.wrap_i64 (i64.trunc_f64_u (local.get $m))))
  ;; Math.round: the nearest integer, halves up; keeps the sign for -0 and (-0.5, 0).
  (func $rt_round (param $x f64) (result f64) (local $r f64)
    (local.set $r (f64.floor (local.get $x)))
    (if (f64.ge (f64.sub (local.get $x) (local.get $r)) (f64.const 0.5)) (then (local.set $r (f64.add (local.get $r) (f64.const 1)))))
    (f64.copysign (local.get $r) (local.get $x)))
