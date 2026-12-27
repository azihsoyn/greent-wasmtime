//! Number to string, as JavaScript's Number::toString: the shortest digits
//! that read back as the same number (Schubfach, by Raffaello Giulietti),
//! laid out as JavaScript does.

use super::pow10::{K_MIN, POW10};

/// The table of powers of ten as a passive data segment.
pub(super) fn pow10_data() -> String {
    let mut bytes = Vec::with_capacity(POW10.len() * 8);
    for g in POW10 {
        bytes.extend_from_slice(&g.to_le_bytes());
    }
    format!("(data $pow10 \"{}\")\n", super::escape(&bytes))
}

pub(super) fn code() -> String {
    sized(CODE)
}

/// `code` with the numbers of the table.
pub(super) fn sized(code: &str) -> String {
    code.replace("{POW10_LEN}", &POW10.len().to_string()).replace("{K_MIN}", &K_MIN.to_string())
}

const CODE: &str = r#"
(type $G (array i64))
(global $pow10 (mut (ref null $G)) (ref.null none))

;; The high 64 bits of the unsigned product of $a and $b.
(func $mulhi (param $a i64) (param $b i64) (result i64)
  (local $a0 i64) (local $a1 i64) (local $b0 i64) (local $b1 i64) (local $t i64) (local $w i64)
  (local.set $a0 (i64.and (local.get $a) (i64.const 0xffffffff)))
  (local.set $a1 (i64.shr_u (local.get $a) (i64.const 32)))
  (local.set $b0 (i64.and (local.get $b) (i64.const 0xffffffff)))
  (local.set $b1 (i64.shr_u (local.get $b) (i64.const 32)))
  (local.set $t (i64.add (i64.mul (local.get $a1) (local.get $b0))
                         (i64.shr_u (i64.mul (local.get $a0) (local.get $b0)) (i64.const 32))))
  (local.set $w (i64.add (i64.and (local.get $t) (i64.const 0xffffffff))
                         (i64.mul (local.get $a0) (local.get $b1))))
  (i64.add (i64.add (i64.mul (local.get $a1) (local.get $b1)) (i64.shr_u (local.get $t) (i64.const 32)))
           (i64.shr_u (local.get $w) (i64.const 32))))

;; What is left of g * cp / 2^127, rounded to odd: $hi * 2^64 + $lo is
;; g1 * cp, and $x the high half of g0 * cp, for g = g1 * 2^63 + g0.
(func $to_odd (param $hi i64) (param $lo i64) (param $x i64) (result i64)
  (local $z i64)
  (local.set $z (i64.add (i64.shr_u (local.get $lo) (i64.const 1)) (local.get $x)))
  (i64.or (i64.add (local.get $hi) (i64.shr_u (local.get $z) (i64.const 63)))
          (i64.shr_u (i64.add (i64.and (local.get $z) (i64.const 0x7fffffffffffffff))
                              (i64.const 0x7fffffffffffffff))
                     (i64.const 63))))

;; Writes the $n digits of $x before $end in $u, last first, but past the place
;; $dot one place later.
(func $dec_digits (param $u (ref $U)) (param $x i32) (param $end i32) (param $n i32) (param $dot i32)
  (local $q i32) (local $r i32) (local $t i32)
  (block $one (loop $two
    (br_if $one (i32.lt_u (local.get $n) (i32.const 2)))
    (local.set $q (i32.div_u (local.get $x) (i32.const 100)))
    (local.set $r (i32.sub (local.get $x) (i32.mul (local.get $q) (i32.const 100))))
    (local.set $x (local.get $q))
    (local.set $t (i32.shr_u (i32.mul (local.get $r) (i32.const 103)) (i32.const 10)))
    (local.set $end (i32.sub (local.get $end) (i32.const 1)))
    (array.set $U (local.get $u) (i32.add (local.get $end) (i32.ge_s (local.get $end) (local.get $dot)))
      (i32.add (i32.const 48) (i32.sub (local.get $r) (i32.mul (local.get $t) (i32.const 10)))))
    (local.set $end (i32.sub (local.get $end) (i32.const 1)))
    (array.set $U (local.get $u) (i32.add (local.get $end) (i32.ge_s (local.get $end) (local.get $dot)))
      (i32.add (i32.const 48) (local.get $t)))
    (local.set $n (i32.sub (local.get $n) (i32.const 2)))
    (br $two)))
  (if (local.get $n)
    (then
      (local.set $end (i32.sub (local.get $end) (i32.const 1)))
      (array.set $U (local.get $u) (i32.add (local.get $end) (i32.ge_s (local.get $end) (local.get $dot)))
        (i32.add (i32.const 48) (i32.rem_u (local.get $x) (i32.const 10)))))))

;; "-" if $neg, then $f * 10^$e (0 < $f < 10^17) as JavaScript writes it, into
;; $to from $at on, where there must be room for 26. Without $to, into a new
;; array that it fits, in $dec_u. Gives the length.
(global $dec_u (mut (ref null $U)) (ref.null none))
(func $dec_put (param $to (ref null $U)) (param $at i32) (param $f i64) (param $e i32) (param $neg i32) (result i32)
  (local $k i32) (local $n i32) (local $len i32) (local $dot i32) (local $x i64) (local $kind i32) (local $low i32)
  (local $u (ref $U)) (local $p i32) (local $ex i32)
  ;; Drop trailing zeros, then count the digits.
  (block $done (loop $strip
    (local.set $x (i64.div_u (local.get $f) (i64.const 10)))
    (br_if $done (i64.ne (i64.mul (local.get $x) (i64.const 10)) (local.get $f)))
    (local.set $f (local.get $x))
    (local.set $e (i32.add (local.get $e) (i32.const 1)))
    (br $strip)))
  (if (i64.ge_u (local.get $f) (i64.const 1000000000000000))
    (then (local.set $k (i32.add (i32.const 16) (i64.ge_u (local.get $f) (i64.const 10000000000000000)))))
    (else
      (local.set $x (local.get $f))
      (loop $count
        (local.set $k (i32.add (local.get $k) (i32.const 1)))
        (local.set $x (i64.div_u (local.get $x) (i64.const 10)))
        (br_if $count (i64.ne (local.get $x) (i64.const 0))))))
  ;; The decimal point is $n digits in.
  (local.set $n (i32.add (local.get $e) (local.get $k)))
  (local.set $dot (local.get $k))
  ;; $kind: 0 with zeros behind, 1 with the point inside, 2 below 1, 3 with an exponent.
  (if (i32.and (i32.le_s (local.get $k) (local.get $n)) (i32.le_s (local.get $n) (i32.const 21)))
    (then (local.set $len (local.get $n)))
    (else (if (i32.and (i32.gt_s (local.get $n) (i32.const 0)) (i32.le_s (local.get $n) (i32.const 21)))
      (then
        (local.set $kind (i32.const 1))
        (local.set $len (i32.add (local.get $k) (i32.const 1)))
        (local.set $dot (local.get $n)))
      (else (if (i32.and (i32.gt_s (local.get $n) (i32.const -6)) (i32.le_s (local.get $n) (i32.const 0)))
        (then
          (local.set $kind (i32.const 2))
          (local.set $len (i32.add (i32.const 2) (i32.sub (local.get $k) (local.get $n)))))
        (else
          ;; d.ddde+x
          (local.set $kind (i32.const 3))
          (local.set $ex (i32.sub (local.get $n) (i32.const 1)))
          (if (i32.lt_s (local.get $ex) (i32.const 0)) (then (local.set $ex (i32.sub (i32.const 0) (local.get $ex)))))
          (local.set $len (i32.add (local.get $k) (i32.add (i32.gt_u (local.get $k) (i32.const 1)) (i32.const 3))))
          (if (i32.ge_u (local.get $ex) (i32.const 10)) (then (local.set $len (i32.add (local.get $len) (i32.const 1)))))
          (if (i32.ge_u (local.get $ex) (i32.const 100)) (then (local.set $len (i32.add (local.get $len) (i32.const 1)))))
          (local.set $dot (i32.const 1))))))))
  (local.set $len (i32.add (local.get $len) (local.get $neg)))
  (if (ref.is_null (local.get $to))
    (then
      (local.set $at (i32.const 0))
      (global.set $dec_u (local.tee $to (array.new_default $U (local.get $len))))))
  (local.set $u (ref.as_non_null (local.get $to)))
  (if (local.get $neg)
    (then
      (array.set $U (local.get $u) (local.get $at) (i32.const 45))
      (local.set $at (i32.add (local.get $at) (i32.const 1)))))
  (if (i32.eq (local.get $kind) (i32.const 2))
    (then
      (array.set $U (local.get $u) (local.get $at) (i32.const 48))
      (array.set $U (local.get $u) (i32.add (local.get $at) (i32.const 1)) (i32.const 46))
      (local.set $at (i32.add (local.get $at) (i32.const 2)))
      (block $end (loop $zero
        (br_if $end (i32.eqz (local.get $n)))
        (array.set $U (local.get $u) (local.get $at) (i32.const 48))
        (local.set $at (i32.add (local.get $at) (i32.const 1)))
        (local.set $n (i32.add (local.get $n) (i32.const 1)))
        (br $zero)))))
  (local.set $dot (i32.add (local.get $at) (local.get $dot)))
  (local.set $p (i32.add (local.get $at) (local.get $k)))
  (if (i32.lt_s (local.get $dot) (local.get $p)) (then (array.set $U (local.get $u) (local.get $dot) (i32.const 46))))
  ;; Two parts of up to 8 and 9 digits, which do not wait for each other.
  (if (i32.gt_u (local.get $k) (i32.const 8))
    (then
      (local.set $x (i64.div_u (local.get $f) (i64.const 100000000)))
      (local.set $low (i32.wrap_i64 (i64.sub (local.get $f) (i64.mul (local.get $x) (i64.const 100000000)))))
      (call $dec_digits (local.get $u) (local.get $low) (local.get $p) (i32.const 8) (local.get $dot))
      (call $dec_digits (local.get $u) (i32.wrap_i64 (local.get $x)) (i32.sub (local.get $p) (i32.const 8))
        (i32.sub (local.get $k) (i32.const 8)) (local.get $dot)))
    (else (call $dec_digits (local.get $u) (i32.wrap_i64 (local.get $f)) (local.get $p) (local.get $k) (local.get $dot))))
  (if (i32.eqz (local.get $kind))
    (then (block $end (loop $zero
      (br_if $end (i32.ge_s (local.get $k) (local.get $n)))
      (array.set $U (local.get $u) (i32.add (local.get $at) (local.get $k)) (i32.const 48))
      (local.set $k (i32.add (local.get $k) (i32.const 1)))
      (br $zero)))))
  (if (i32.eq (local.get $kind) (i32.const 3))
    (then
      ;; The exponent, from the end.
      (local.set $p (i32.sub (i32.add (i32.sub (local.get $at) (local.get $neg)) (local.get $len)) (i32.const 1)))
      (loop $exp
        (array.set $U (local.get $u) (local.get $p) (i32.add (i32.const 48) (i32.rem_u (local.get $ex) (i32.const 10))))
        (local.set $ex (i32.div_u (local.get $ex) (i32.const 10)))
        (local.set $p (i32.sub (local.get $p) (i32.const 1)))
        (br_if $exp (local.get $ex)))
      (array.set $U (local.get $u) (local.get $p)
        (select (i32.const 43) (i32.const 45) (i32.gt_s (local.get $n) (i32.const 0))))
      (array.set $U (local.get $u) (i32.sub (local.get $p) (i32.const 1)) (i32.const 101))))
  (local.get $len))

;; String(v) for a number v.
(func $num_str (param $v f64) (result (ref null $S))
  (local $a f64) (local $neg i32) (local $x i32) (local $n i32) (local $rest i32) (local $at i32) (local $u (ref null $U))
  ;; Digit by digit if it is an i32.
  (local.set $x (i32.trunc_sat_f64_s (local.get $v)))
  (if (i32.and (f64.eq (f64.convert_i32_s (local.get $x)) (local.get $v)) (i32.ne (local.get $x) (i32.const 0x80000000)))
    (then
      (local.set $neg (i32.shr_u (local.get $x) (i32.const 31)))
      (if (local.get $neg) (then (local.set $x (i32.sub (i32.const 0) (local.get $x)))))
      (local.set $n (local.get $neg))
      (local.set $rest (local.get $x))
      (loop $count
        (local.set $n (i32.add (local.get $n) (i32.const 1)))
        (br_if $count (local.tee $rest (i32.div_u (local.get $rest) (i32.const 10)))))
      (local.set $u (array.new_default $U (local.get $n)))
      (local.set $at (local.get $n))
      (loop $digit
        (local.set $rest (i32.div_u (local.get $x) (i32.const 10)))
        (local.set $at (i32.sub (local.get $at) (i32.const 1)))
        (array.set $U (local.get $u) (local.get $at)
          (i32.add (i32.const 48) (i32.sub (local.get $x) (i32.mul (local.get $rest) (i32.const 10)))))
        (local.set $x (local.get $rest))
        (br_if $digit (local.get $x)))
      (if (local.get $neg) (then (array.set $U (local.get $u) (i32.const 0) (i32.const 45))))
      (return (struct.new $S (local.get $n) (local.get $u) (ref.null none) (ref.null none)))))
  (if (f64.ne (local.get $v) (local.get $v))
    (then (return (struct.new $S (i32.const 3) (array.new_fixed $U 3 (i32.const 78) (i32.const 97) (i32.const 78))
                                 (ref.null none) (ref.null none)))))
  (local.set $neg (f64.lt (local.get $v) (f64.const 0)))
  (local.set $a (f64.abs (local.get $v)))
  (if (f64.eq (local.get $a) (f64.const inf))
    (then (return (struct.new $S (i32.add (i32.const 8) (local.get $neg))
      (if (result (ref null $U)) (local.get $neg)
        (then (array.new_fixed $U 9 (i32.const 45) (i32.const 73) (i32.const 110) (i32.const 102) (i32.const 105)
                                    (i32.const 110) (i32.const 105) (i32.const 116) (i32.const 121)))
        (else (array.new_fixed $U 8 (i32.const 73) (i32.const 110) (i32.const 102) (i32.const 105)
                                    (i32.const 110) (i32.const 105) (i32.const 116) (i32.const 121))))
      (ref.null none) (ref.null none)))))
  (local.set $neg (call $num_put (ref.null none) (i32.const 0) (local.get $v)))
  (struct.new $S (local.get $neg) (global.get $dec_u) (ref.null none) (ref.null none)))

;; The same for a finite $v that is not 0, as `$dec_put` does it.
(func $num_put (param $to (ref null $U)) (param $at i32) (param $v f64) (result i32)
  (local $a f64) (local $neg i32) (local $bits i64) (local $t i64) (local $bq i32) (local $q i32)
  (local $c i64) (local $out i64) (local $cb i64) (local $cbl i64) (local $cp i64) (local $by i64)
  (local $lo1 i64) (local $hi1 i64) (local $lo0 i64) (local $hi0 i64) (local $d1 i64) (local $d0 i64) (local $sum1 i64) (local $sum0 i64)
  (local $k i32) (local $h i32) (local $g1 i64) (local $g0 i64) (local $vb i64) (local $vbl i64) (local $vbr i64)
  (local $s i64) (local $sp10 i64) (local $tp10 i64) (local $s1 i64) (local $up i32) (local $wp i32) (local $cmp i64)
  (local.set $neg (f64.lt (local.get $v) (f64.const 0)))
  (local.set $a (f64.abs (local.get $v)))
  ;; Integers below 2^53 are exact as they are.
  (if (i32.and (f64.lt (local.get $a) (f64.const 0x1p53)) (f64.eq (f64.trunc (local.get $a)) (local.get $a)))
    (then (return (call $dec_put (local.get $to) (local.get $at) (i64.trunc_f64_u (local.get $a)) (i32.const 0) (local.get $neg)))))
  (local.set $bits (i64.reinterpret_f64 (local.get $a)))
  (local.set $t (i64.and (local.get $bits) (i64.const 0xfffffffffffff)))
  (local.set $bq (i32.wrap_i64 (i64.shr_u (local.get $bits) (i64.const 52))))
  (if (local.get $bq)
    (then
      (local.set $q (i32.sub (local.get $bq) (i32.const 1075)))
      (local.set $c (i64.or (i64.const 0x10000000000000) (local.get $t))))
    (else
      (local.set $q (i32.const -1074))
      (local.set $c (local.get $t))))
  (local.set $out (i64.and (local.get $c) (i64.const 1)))
  (local.set $cb (i64.shl (local.get $c) (i64.const 2)))
  (if (i32.or (i64.ne (local.get $c) (i64.const 0x10000000000000)) (i32.eq (local.get $q) (i32.const -1074)))
    (then
      (local.set $cbl (i64.sub (local.get $cb) (i64.const 2)))
      (local.set $k (i32.wrap_i64 (i64.shr_s (i64.mul (i64.extend_i32_s (local.get $q)) (i64.const 661971961083))
                                             (i64.const 41)))))
    (else
      (local.set $cbl (i64.sub (local.get $cb) (i64.const 1)))
      (local.set $k (i32.wrap_i64 (i64.shr_s (i64.add (i64.mul (i64.extend_i32_s (local.get $q)) (i64.const 661971961083))
                                                      (i64.const -274743187321))
                                             (i64.const 41))))))
  (local.set $h (i32.add (i32.add (local.get $q)
    (i32.wrap_i64 (i64.shr_s (i64.mul (i64.extend_i32_s (i32.sub (i32.const 0) (local.get $k))) (i64.const 913124641741))
                             (i64.const 38))))
    (i32.const 2)))
  (if (ref.is_null (global.get $pow10))
    (then (global.set $pow10 (array.new_data $G $pow10 (i32.const 0) (i32.const {POW10_LEN})))))
  (local.set $g1 (array.get $G (global.get $pow10) (i32.shl (i32.sub (local.get $k) (i32.const {K_MIN})) (i32.const 1))))
  (local.set $g0 (array.get $G (global.get $pow10)
    (i32.add (i32.shl (i32.sub (local.get $k) (i32.const {K_MIN})) (i32.const 1)) (i32.const 1))))
  ;; g times the number, and from that g times the ends of what rounds to it:
  ;; these are g times a power of two away.
  (local.set $cp (i64.shl (local.get $cb) (i64.extend_i32_u (local.get $h))))
  (local.set $lo1 (i64.mul (local.get $g1) (local.get $cp)))
  (local.set $hi1 (call $mulhi (local.get $g1) (local.get $cp)))
  (local.set $lo0 (i64.mul (local.get $g0) (local.get $cp)))
  (local.set $hi0 (call $mulhi (local.get $g0) (local.get $cp)))
  (local.set $vb (call $to_odd (local.get $hi1) (local.get $lo1) (local.get $hi0)))
  (local.set $by (i64.extend_i32_u (i32.add (local.get $h) (i32.const 1))))
  (local.set $d1 (i64.shl (local.get $g1) (local.get $by)))
  (local.set $d0 (i64.shl (local.get $g0) (local.get $by)))
  (local.set $sum1 (i64.add (local.get $lo1) (local.get $d1)))
  (local.set $sum0 (i64.add (local.get $lo0) (local.get $d0)))
  (local.set $vbr (call $to_odd
    (i64.add (i64.add (local.get $hi1) (i64.shr_u (local.get $g1) (i64.sub (i64.const 64) (local.get $by))))
             (i64.extend_i32_u (i64.lt_u (local.get $sum1) (local.get $lo1))))
    (local.get $sum1)
    (i64.add (i64.add (local.get $hi0) (i64.shr_u (local.get $g0) (i64.sub (i64.const 64) (local.get $by))))
             (i64.extend_i32_u (i64.lt_u (local.get $sum0) (local.get $lo0))))))
  ;; Below a power of two the numbers are half as far apart.
  (if (i64.ne (i64.sub (local.get $cb) (local.get $cbl)) (i64.const 2))
    (then
      (local.set $by (i64.extend_i32_u (local.get $h)))
      (local.set $d1 (i64.shl (local.get $g1) (local.get $by)))
      (local.set $d0 (i64.shl (local.get $g0) (local.get $by)))))
  (local.set $vbl (call $to_odd
    (i64.sub (i64.sub (local.get $hi1) (i64.shr_u (local.get $g1) (i64.sub (i64.const 64) (local.get $by))))
             (i64.extend_i32_u (i64.lt_u (local.get $lo1) (local.get $d1))))
    (i64.sub (local.get $lo1) (local.get $d1))
    (i64.sub (i64.sub (local.get $hi0) (i64.shr_u (local.get $g0) (i64.sub (i64.const 64) (local.get $by))))
             (i64.extend_i32_u (i64.lt_u (local.get $lo0) (local.get $d0))))))
  (local.set $s (i64.shr_s (local.get $vb) (i64.const 2)))
  (if (i64.ge_s (local.get $s) (i64.const 10))
    (then
      (local.set $sp10 (i64.mul (i64.const 10) (i64.div_u (local.get $s) (i64.const 10))))
      (local.set $tp10 (i64.add (local.get $sp10) (i64.const 10)))
      (local.set $up (i64.le_s (i64.add (local.get $vbl) (local.get $out)) (i64.shl (local.get $sp10) (i64.const 2))))
      (local.set $wp (i64.le_s (i64.add (i64.shl (local.get $tp10) (i64.const 2)) (local.get $out)) (local.get $vbr)))
      (if (i32.ne (local.get $up) (local.get $wp))
        (then (return (call $dec_put (local.get $to) (local.get $at) (select (local.get $sp10) (local.get $tp10) (local.get $up))
                                     (local.get $k) (local.get $neg)))))))
  (local.set $s1 (i64.add (local.get $s) (i64.const 1)))
  (local.set $up (i64.le_s (i64.add (local.get $vbl) (local.get $out)) (i64.shl (local.get $s) (i64.const 2))))
  (local.set $wp (i64.le_s (i64.add (i64.shl (local.get $s1) (i64.const 2)) (local.get $out)) (local.get $vbr)))
  (if (i32.ne (local.get $up) (local.get $wp))
    (then (return (call $dec_put (local.get $to) (local.get $at) (select (local.get $s) (local.get $s1) (local.get $up)) (local.get $k) (local.get $neg)))))
  (local.set $cmp (i64.sub (local.get $vb) (i64.shl (i64.add (local.get $s) (local.get $s1)) (i64.const 1))))
  (call $dec_put (local.get $to) (local.get $at)
    (select (local.get $s) (local.get $s1)
      (i32.or (i64.lt_s (local.get $cmp) (i64.const 0))
              (i32.and (i64.eqz (local.get $cmp)) (i64.eqz (i64.and (local.get $s) (i64.const 1))))))
    (local.get $k) (local.get $neg)))
"#;

/// The way back, by Daniel Lemire: the digits as an integer times a power of
/// ten with 126 bits. What is lost of that power only matters if the result
/// is next to the middle between two numbers.
pub(super) const READ: &str = r#"
;; $w * 10^$q for $w > 0, or NaN if this does not tell which number is next.
(func $num_scale (param $w i64) (param $q i32) (result f64)
  (local $p f64) (local $b f64) (local $n i32) (local $lz i64) (local $k i32) (local $g1 i64) (local $g0 i64)
  (local $lo i64) (local $hi i64) (local $t i64) (local $s i64) (local $sh i64) (local $rest i64) (local $mask i64) (local $bits i64)
  (if (i32.eqz (local.get $q)) (then (return (f64.convert_i64_u (local.get $w)))))
  (local.set $n (select (local.get $q) (i32.sub (i32.const 0) (local.get $q)) (i32.gt_s (local.get $q) (i32.const 0))))
  ;; Both are exact, so one operation rounds right.
  (if (i32.and (i64.le_u (local.get $w) (i64.const 0x20000000000000)) (i32.le_u (local.get $n) (i32.const 22)))
    (then
      (local.set $p (f64.const 1))
      (local.set $b (f64.const 10))
      (loop $power
        (if (i32.and (local.get $n) (i32.const 1)) (then (local.set $p (f64.mul (local.get $p) (local.get $b)))))
        (local.set $b (f64.mul (local.get $b) (local.get $b)))
        (local.set $n (i32.shr_u (local.get $n) (i32.const 1)))
        (br_if $power (local.get $n)))
      (return (if (result f64) (i32.gt_s (local.get $q) (i32.const 0))
        (then (f64.mul (f64.convert_i64_u (local.get $w)) (local.get $p)))
        (else (f64.div (f64.convert_i64_u (local.get $w)) (local.get $p)))))))
  (if (i32.or (i32.lt_s (local.get $q) (i32.const -292)) (i32.gt_s (local.get $q) (i32.const 308))) (then (return (f64.const nan))))
  (if (ref.is_null (global.get $pow10))
    (then (global.set $pow10 (array.new_data $G $pow10 (i32.const 0) (i32.const {POW10_LEN})))))
  (local.set $k (i32.shl (i32.sub (i32.sub (i32.const 0) (local.get $q)) (i32.const {K_MIN})) (i32.const 1)))
  (local.set $g1 (array.get $G (global.get $pow10) (local.get $k)))
  (local.set $g0 (array.get $G (global.get $pow10) (i32.add (local.get $k) (i32.const 1))))
  (local.set $lz (i64.clz (local.get $w)))
  (local.set $w (i64.shl (local.get $w) (local.get $lz)))
  ;; The product without its last 63 bits: at most 2 too large, or 1 too small.
  (local.set $t (i64.or (i64.shl (call $mulhi (local.get $w) (local.get $g0)) (i64.const 1))
                        (i64.shr_u (i64.mul (local.get $w) (local.get $g0)) (i64.const 63))))
  (local.set $lo (i64.add (i64.mul (local.get $w) (local.get $g1)) (local.get $t)))
  (local.set $hi (i64.add (call $mulhi (local.get $w) (local.get $g1)) (i64.extend_i32_u (i64.lt_u (local.get $lo) (local.get $t)))))
  ;; Its first 54 bits, one more than a number has, and the others.
  (local.set $s (i64.shr_u (local.get $hi) (i64.const 62)))
  (local.set $sh (i64.add (local.get $s) (i64.const 8)))
  (local.set $mask (i64.sub (i64.shl (i64.const 1) (local.get $sh)) (i64.const 1)))
  (local.set $rest (i64.and (local.get $hi) (local.get $mask)))
  (local.set $t (i64.shr_u (local.get $hi) (local.get $sh)))
  (if (if (result i32) (i32.wrap_i64 (i64.and (local.get $t) (i64.const 1)))
        (then (i32.and (i64.eqz (local.get $rest)) (i64.le_u (local.get $lo) (i64.const 2))))
        (else (i32.and (i64.eq (local.get $rest) (local.get $mask)) (i64.ge_u (local.get $lo) (i64.const -2)))))
    (then (return (f64.const nan))))
  (local.set $t (i64.shr_u (i64.add (local.get $t) (i64.const 1)) (i64.const 1)))
  ;; The exponent as it is stored.
  (local.set $bits (i64.add (i64.sub (local.get $s) (local.get $lz))
    (i64.extend_i32_s (i32.add (i32.const 1086) (i32.shr_s (i32.mul (local.get $q) (i32.const 217706)) (i32.const 16))))))
  (if (i64.le_s (local.get $bits) (i64.const 0)) (then (return (f64.const nan))))
  (local.set $bits (i64.add (i64.shl (local.get $bits) (i64.const 52)) (i64.sub (local.get $t) (i64.const 0x10000000000000))))
  (if (i64.ge_u (local.get $bits) (i64.const 0x7ff0000000000000)) (then (return (f64.const nan))))
  (f64.reinterpret_i64 (local.get $bits)))

;; The decimal number from $at to $to in $s, which is known to be one, or NaN
;; if finding it takes more.
(func $num_read (param $s (ref null $S)) (param $at i32) (param $to i32) (result f64)
  (local $u (ref $U)) (local $w i64) (local $n i32) (local $e i32) (local $c i32) (local $neg i32)
  (local $seen i32) (local $more i32) (local $x i32) (local $down i32) (local $v f64)
  (local.set $u (call $str_flat (local.get $s)))
  (if (i32.lt_s (local.get $at) (local.get $to))
    (then
      (local.set $neg (i32.eq (array.get_u $U (local.get $u) (local.get $at)) (i32.const 45)))
      (if (i32.or (local.get $neg) (i32.eq (array.get_u $U (local.get $u) (local.get $at)) (i32.const 43)))
        (then (local.set $at (i32.add (local.get $at) (i32.const 1)))))))
  (block $end (loop $digits
    (br_if $end (i32.ge_s (local.get $at) (local.get $to)))
    (local.set $c (i32.sub (array.get_u $U (local.get $u) (local.get $at)) (i32.const 48)))
    (if (i32.le_u (local.get $c) (i32.const 9))
      (then
        (if (i32.lt_s (local.get $n) (i32.const 19))
          (then
            ;; Zeros before the first digit do not count.
            (local.set $w (i64.add (i64.mul (local.get $w) (i64.const 10)) (i64.extend_i32_u (local.get $c))))
            (local.set $n (i32.add (local.get $n) (i64.ne (local.get $w) (i64.const 0))))
            (local.set $e (i32.sub (local.get $e) (local.get $seen))))
          (else
            (local.set $more (i32.or (local.get $more) (local.get $c)))
            (local.set $e (i32.add (local.get $e) (i32.eqz (local.get $seen)))))))
      (else
        (br_if $end (i32.ne (local.get $c) (i32.const -2)))
        (local.set $seen (i32.const 1))))
    (local.set $at (i32.add (local.get $at) (i32.const 1)))
    (br $digits)))
  (if (i32.lt_s (local.get $at) (local.get $to))
    (then
      (if (i32.ne (i32.or (local.get $c) (i32.const 32)) (i32.const 53)) (then (return (f64.const nan))))
      (local.set $at (i32.add (local.get $at) (i32.const 1)))
      (if (i32.lt_s (local.get $at) (local.get $to))
        (then
          (local.set $down (i32.eq (array.get_u $U (local.get $u) (local.get $at)) (i32.const 45)))
          (if (i32.or (local.get $down) (i32.eq (array.get_u $U (local.get $u) (local.get $at)) (i32.const 43)))
            (then (local.set $at (i32.add (local.get $at) (i32.const 1)))))))
      (block $done (loop $power
        (br_if $done (i32.ge_s (local.get $at) (local.get $to)))
        (local.set $x (i32.add (i32.mul (local.get $x) (i32.const 10)) (i32.sub (array.get_u $U (local.get $u) (local.get $at)) (i32.const 48))))
        (if (i32.gt_s (local.get $x) (i32.const 100000)) (then (local.set $x (i32.const 100000))))
        (local.set $at (i32.add (local.get $at) (i32.const 1)))
        (br $power)))
      (local.set $e (i32.add (local.get $e) (select (i32.sub (i32.const 0) (local.get $x)) (local.get $x) (local.get $down))))))
  (if (i64.ne (local.get $w) (i64.const 0))
    (then
      (local.set $v (call $num_scale (local.get $w) (local.get $e)))
      ;; The digits after the first 19 are less than 1 more.
      (if (local.get $more)
        (then (if (f64.ne (local.get $v) (call $num_scale (i64.add (local.get $w) (i64.const 1)) (local.get $e)))
          (then (return (f64.const nan))))))))
  (if (result f64) (local.get $neg) (then (f64.neg (local.get $v))) (else (local.get $v))))
"#;
