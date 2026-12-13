  ;; Runtime for compiled TypeScript: output through WASI and a clock.
  ;; Memory: 0..16 iovec and scratch, 1024.. output buffer, 8192.. string data.
  (import "wasi_snapshot_preview1" "fd_write" (func $rt_fd_write (param i32 i32 i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "clock_time_get" (func $rt_clock (param i32 i64 i32) (result i32)))
  (memory (export "memory") 1)
  (global $rt_pos (mut i32) (i32.const 1024))

  ;; performance.now(): milliseconds as f64.
  (func $rt_now (result f64)
    (drop (call $rt_clock (i32.const 1) (i64.const 1) (i32.const 8)))
    (f64.div (f64.convert_i64_u (i64.load (i32.const 8))) (f64.const 1000000)))

  (func $rt_flush
    (i32.store (i32.const 0) (i32.const 1024))
    (i32.store (i32.const 4) (i32.sub (global.get $rt_pos) (i32.const 1024)))
    (drop (call $rt_fd_write (i32.const 1) (i32.const 0) (i32.const 1) (i32.const 8)))
    (global.set $rt_pos (i32.const 1024)))

  (func $rt_ch (param $c i32)
    (if (i32.ge_u (global.get $rt_pos) (i32.const 8000)) (then (call $rt_flush)))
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
    (if (i32.ge_u (global.get $rt_pos) (i32.const 7900)) (then (call $rt_flush)))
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
  (func $rt_num (param $x f64) (local $i f64) (local $f f64) (local $d i32) (local $k i32)
    (if (f64.ne (local.get $x) (local.get $x)) (then (call $rt_str3 (i32.const 78) (i32.const 97) (i32.const 78)) (return)))
    (if (f64.lt (local.get $x) (f64.const 0)) (then (call $rt_ch (i32.const 45)) (local.set $x (f64.neg (local.get $x)))))
    (if (f64.eq (local.get $x) (f64.const inf))
      (then (call $rt_str (i32.const 8192) (i32.const 8)) (return)))
    (if (f64.ge (local.get $x) (f64.const 9.2e18))
      (then (call $rt_u64 (i64.trunc_f64_u (f64.div (local.get $x) (f64.const 1e15))))
            (call $rt_str (i32.const 8200) (i32.const 4)) (return)))
    (local.set $i (f64.trunc (local.get $x)))
    (call $rt_u64 (i64.trunc_f64_u (local.get $i)))
    (local.set $f (f64.nearest (f64.mul (f64.sub (local.get $x) (local.get $i)) (f64.const 1e6))))
    (if (f64.eq (local.get $f) (f64.const 0)) (then (return)))
    (call $rt_ch (i32.const 46))
    (local.set $k (i32.const 100000))
    (local.set $d (i32.trunc_f64_u (local.get $f)))
    (block $done (loop $l
      (br_if $done (i32.eqz (local.get $d)))
      (call $rt_ch (i32.add (i32.const 48) (i32.div_u (local.get $d) (local.get $k))))
      (local.set $d (i32.rem_u (local.get $d) (local.get $k)))
      (local.set $k (i32.div_u (local.get $k) (i32.const 10)))
      (br $l))))

  (func $rt_str3 (param i32 i32 i32) (call $rt_ch (local.get 0)) (call $rt_ch (local.get 1)) (call $rt_ch (local.get 2)))

  (func $rt_bool (param $b i32)
    (if (local.get $b)
      (then (call $rt_str (i32.const 8204) (i32.const 4)))
      (else (call $rt_str (i32.const 8208) (i32.const 5)))))

  ;; JS `%` on numbers: the remainder with the dividend's sign.
  (func $rt_rem (param $x f64) (param $y f64) (result f64)
    (f64.sub (local.get $x) (f64.mul (f64.trunc (f64.div (local.get $x) (local.get $y))) (local.get $y))))

  (data (i32.const 8192) "Infinitye+15truefalse")
