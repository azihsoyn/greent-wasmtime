//! The loops of `bigint.ts`, in WebAssembly: numbers without a sign as an
//! `__I32` with 32 bits in each element, the lowest first. Each function takes
//! the number of elements that count, as an array can have more. TypeScript has
//! no 64-bit product, so these cannot be written there.
//!
//! Products and remainders of 256-bit numbers, which cryptography is made of,
//! have code of their own that keeps the 8 elements in locals.

use std::fmt::Write;

use super::Ty;

/// The names in `bigint.ts`, with the parameters for `system_call`, the
/// function, and what it gives.
pub(super) const CALLS: [(&str, &str, &str, Ty); 11] = [
    ("__bigOf", "I", "call $big_of", Ty::Arr(2)),
    ("__bigAddM", "aiai", "call $big_add", Ty::Arr(2)),
    ("__bigSubM", "aiai", "call $big_sub", Ty::Arr(2)),
    ("__bigCmpM", "aiai", "call $big_cmp", Ty::Int),
    ("__bigMulM", "aiai", "call $big_mul", Ty::Arr(2)),
    ("__bigDivM", "aiaii", "call $big_div", Ty::Arr(2)),
    ("__bigShlM", "aii", "call $big_shl", Ty::Arr(2)),
    ("__bigShrM", "aii", "call $big_shr", Ty::Arr(2)),
    ("__bigDivBy", "aii", "call $big_div_by", Ty::Int),
    ("__bigTop", "ai", "call $big_top", Ty::Num),
    ("__bigMulAdd", "aiii", "call $big_mul_add", Ty::Void),
];

const SIMPLE: [(&str, &str); 10] = [
    // Of a number up to 2^53.
    ("$big_of", "(func $big_of (param $n i64) (result (ref null $A2))
  (array.new_fixed $A2 2 (i32.wrap_i64 (local.get $n)) (i32.wrap_i64 (i64.shr_u (local.get $n) (i64.const 32)))))
"),
    ("$big_add", "(func $big_add (param $a (ref null $A2)) (param $la i32) (param $b (ref null $A2)) (param $lb i32) (result (ref null $A2))
  (local $out (ref null $A2)) (local $i i32) (local $c i64)
  (if (i32.lt_s (local.get $la) (local.get $lb)) (then (return (call $big_add (local.get $b) (local.get $lb) (local.get $a) (local.get $la)))))
  (local.set $out (array.new_default $A2 (i32.add (local.get $la) (i32.const 1))))
  (block $end (loop $next
    (br_if $end (i32.ge_s (local.get $i) (local.get $lb)))
    (local.set $c (i64.add (i64.add (local.get $c) (i64.extend_i32_u (array.get $A2 (local.get $a) (local.get $i)))) (i64.extend_i32_u (array.get $A2 (local.get $b) (local.get $i)))))
    (array.set $A2 (local.get $out) (local.get $i) (i32.wrap_i64 (local.get $c)))
    (local.set $c (i64.shr_u (local.get $c) (i64.const 32)))
    (local.set $i (i32.add (local.get $i) (i32.const 1)))
    (br $next)))
  (block $end (loop $next
    (br_if $end (i32.ge_s (local.get $i) (local.get $la)))
    (local.set $c (i64.add (local.get $c) (i64.extend_i32_u (array.get $A2 (local.get $a) (local.get $i)))))
    (array.set $A2 (local.get $out) (local.get $i) (i32.wrap_i64 (local.get $c)))
    (local.set $c (i64.shr_u (local.get $c) (i64.const 32)))
    (local.set $i (i32.add (local.get $i) (i32.const 1)))
    (br $next)))
  (array.set $A2 (local.get $out) (local.get $i) (i32.wrap_i64 (local.get $c)))
  (local.get $out))
"),
    // `a - b`, where `a` is not smaller.
    ("$big_sub", "(func $big_sub (param $a (ref null $A2)) (param $la i32) (param $b (ref null $A2)) (param $lb i32) (result (ref null $A2))
  (local $out (ref null $A2)) (local $i i32) (local $c i64)
  (local.set $out (array.new_default $A2 (local.get $la)))
  (block $end (loop $next
    (br_if $end (i32.ge_s (local.get $i) (local.get $la)))
    (local.set $c (i64.add (local.get $c) (i64.extend_i32_u (array.get $A2 (local.get $a) (local.get $i)))))
    (if (i32.lt_s (local.get $i) (local.get $lb)) (then
      (local.set $c (i64.sub (local.get $c) (i64.extend_i32_u (array.get $A2 (local.get $b) (local.get $i)))))))
    (array.set $A2 (local.get $out) (local.get $i) (i32.wrap_i64 (local.get $c)))
    (local.set $c (i64.shr_s (local.get $c) (i64.const 32)))
    (local.set $i (i32.add (local.get $i) (i32.const 1)))
    (br $next)))
  (local.get $out))
"),
    // -1, 0 or 1. The highest elements are not 0.
    ("$big_cmp", "(func $big_cmp (param $a (ref null $A2)) (param $la i32) (param $b (ref null $A2)) (param $lb i32) (result i32)
  (local $x i32) (local $y i32)
  (if (i32.ne (local.get $la) (local.get $lb)) (then (return (select (i32.const -1) (i32.const 1) (i32.lt_s (local.get $la) (local.get $lb))))))
  (loop $next
    (if (i32.eqz (local.get $la)) (then (return (i32.const 0))))
    (local.set $la (i32.sub (local.get $la) (i32.const 1)))
    (local.set $x (array.get $A2 (local.get $a) (local.get $la)))
    (local.set $y (array.get $A2 (local.get $b) (local.get $la)))
    (br_if $next (i32.eq (local.get $x) (local.get $y))))
  (select (i32.const -1) (i32.const 1) (i32.lt_u (local.get $x) (local.get $y))))
"),
    ("$big_shl", "(func $big_shl (param $a (ref null $A2)) (param $la i32) (param $by i32) (result (ref null $A2))
  (local $out (ref null $A2)) (local $i i32) (local $at i32) (local $c i64)
  (local.set $at (i32.shr_u (local.get $by) (i32.const 5)))
  (local.set $by (i32.and (local.get $by) (i32.const 31)))
  (local.set $out (array.new_default $A2 (i32.add (i32.add (local.get $la) (local.get $at)) (i32.const 1))))
  (block $end (loop $next
    (br_if $end (i32.ge_s (local.get $i) (local.get $la)))
    (local.set $c (i64.or (local.get $c) (i64.shl (i64.extend_i32_u (array.get $A2 (local.get $a) (local.get $i))) (i64.extend_i32_u (local.get $by)))))
    (array.set $A2 (local.get $out) (i32.add (local.get $i) (local.get $at)) (i32.wrap_i64 (local.get $c)))
    (local.set $c (i64.shr_u (local.get $c) (i64.const 32)))
    (local.set $i (i32.add (local.get $i) (i32.const 1)))
    (br $next)))
  (array.set $A2 (local.get $out) (i32.add (local.get $i) (local.get $at)) (i32.wrap_i64 (local.get $c)))
  (local.get $out))
"),
    // `by` is less than the number of bits.
    ("$big_shr", "(func $big_shr (param $a (ref null $A2)) (param $la i32) (param $by i32) (result (ref null $A2))
  (local $out (ref null $A2)) (local $i i32) (local $at i32) (local $c i64)
  (local.set $at (i32.shr_u (local.get $by) (i32.const 5)))
  (local.set $by (i32.and (local.get $by) (i32.const 31)))
  (local.set $i (i32.sub (local.get $la) (local.get $at)))
  (local.set $out (array.new_default $A2 (local.get $i)))
  (block $end (loop $next
    (br_if $end (i32.le_s (local.get $i) (i32.const 0)))
    (local.set $i (i32.sub (local.get $i) (i32.const 1)))
    (local.set $c (i64.or (i64.shl (local.get $c) (i64.const 32)) (i64.extend_i32_u (array.get $A2 (local.get $a) (i32.add (local.get $i) (local.get $at))))))
    (array.set $A2 (local.get $out) (local.get $i) (i32.wrap_i64 (i64.shr_u (local.get $c) (i64.extend_i32_u (local.get $by)))))
    (br $next)))
  (local.get $out))
"),
    // Divides in place by one element, and gives the remainder.
    ("$big_div_by", "(func $big_div_by (param $a (ref null $A2)) (param $la i32) (param $by i32) (result i32)
  (local $c i64) (local $d i64) (local $q i64)
  (local.set $d (i64.extend_i32_u (local.get $by)))
  (block $end (loop $next
    (br_if $end (i32.le_s (local.get $la) (i32.const 0)))
    (local.set $la (i32.sub (local.get $la) (i32.const 1)))
    (local.set $c (i64.or (i64.shl (local.get $c) (i64.const 32)) (i64.extend_i32_u (array.get $A2 (local.get $a) (local.get $la)))))
    (local.set $q (i64.div_u (local.get $c) (local.get $d)))
    (array.set $A2 (local.get $a) (local.get $la) (i32.wrap_i64 (local.get $q)))
    (local.set $c (i64.sub (local.get $c) (i64.mul (local.get $q) (local.get $d))))
    (br $next)))
  (i32.wrap_i64 (local.get $c)))
"),
    // The highest 2 of 2 or more elements, as the nearest number to what they
    // are with those after them.
    ("$big_top", "(func $big_top (param $a (ref null $A2)) (param $n i32) (result f64)
  (local $v i64) (local $s i64) (local $more i64)
  (local.set $v (i64.or (i64.shl (i64.extend_i32_u (array.get $A2 (local.get $a) (i32.sub (local.get $n) (i32.const 1)))) (i64.const 32)) (i64.extend_i32_u (array.get $A2 (local.get $a) (i32.sub (local.get $n) (i32.const 2))))))
  (local.set $s (i64.clz (local.get $v)))
  (local.set $v (i64.shl (local.get $v) (local.get $s)))
  (local.set $n (i32.sub (local.get $n) (i32.const 3)))
  (if (i32.ge_s (local.get $n) (i32.const 0)) (then
    (local.set $more (i64.shl (i64.extend_i32_u (array.get $A2 (local.get $a) (local.get $n))) (local.get $s)))
    (local.set $v (i64.or (local.get $v) (i64.shr_u (local.get $more) (i64.const 32))))
    (local.set $more (i64.and (local.get $more) (i64.const 0xffffffff)))
    (block $end (loop $next
      (br_if $end (i64.ne (local.get $more) (i64.const 0)))
      (local.set $n (i32.sub (local.get $n) (i32.const 1)))
      (br_if $end (i32.lt_s (local.get $n) (i32.const 0)))
      (local.set $more (i64.extend_i32_u (array.get $A2 (local.get $a) (local.get $n))))
      (br $next)))
    (local.set $v (i64.or (local.get $v) (i64.extend_i32_u (i64.ne (local.get $more) (i64.const 0)))))))
  (f64.div (f64.convert_i64_u (local.get $v)) (f64.convert_i64_u (i64.shl (i64.const 1) (local.get $s)))))
"),
    // `a = a * by + c`, in place.
    ("$big_mul_add", "(func $big_mul_add (param $a (ref null $A2)) (param $la i32) (param $by i32) (param $add i32)
  (local $c i64) (local $i i32)
  (local.set $c (i64.extend_i32_u (local.get $add)))
  (block $end (loop $next
    (br_if $end (i32.ge_s (local.get $i) (local.get $la)))
    (local.set $c (i64.add (i64.mul (i64.extend_i32_u (array.get $A2 (local.get $a) (local.get $i))) (i64.extend_i32_u (local.get $by))) (local.get $c)))
    (array.set $A2 (local.get $a) (local.get $i) (i32.wrap_i64 (local.get $c)))
    (local.set $c (i64.shr_u (local.get $c) (i64.const 32)))
    (local.set $i (i32.add (local.get $i) (i32.const 1)))
    (br $next))))
"),
    // Knuth's algorithm D: the remainder if `$rest`, or else the quotient. `a`
    // is not shorter than `b`, whose highest element is not 0.
    ("$big_div", "(func $big_div (param $a (ref null $A2)) (param $la i32) (param $b (ref null $A2)) (param $lb i32) (param $rest i32) (result (ref null $A2))
  (local $out (ref null $A2)) (local $d (ref null $A2)) (local $u (ref null $A2)) (local $s i32) (local $i i32) (local $j i32)
  (local $top i64) (local $second i64) (local $h i64) (local $q i64) (local $r i64) (local $c i64) (local $p i64)
  (if (i32.eq (local.get $lb) (i32.const 1)) (then
    (local.set $out (array.new_default $A2 (local.get $la)))
    (array.copy $A2 $A2 (local.get $out) (i32.const 0) (local.get $a) (i32.const 0) (local.get $la))
    (local.set $i (call $big_div_by (local.get $out) (local.get $la) (array.get $A2 (local.get $b) (i32.const 0))))
    (return (if (result (ref null $A2)) (local.get $rest) (then (array.new_fixed $A2 1 (local.get $i))) (else (local.get $out))))))
  (if (i32.and (i32.eq (local.get $lb) (i32.const 8)) (local.get $rest)) (then (return (call $big_rem8 (local.get $a) (local.get $la) (local.get $b)))))
  (local.set $s (i32.clz (array.get $A2 (local.get $b) (i32.sub (local.get $lb) (i32.const 1)))))
  (local.set $d (call $big_shl (local.get $b) (local.get $lb) (local.get $s)))
  (local.set $u (call $big_shl (local.get $a) (local.get $la) (local.get $s)))
  (local.set $top (i64.extend_i32_u (array.get $A2 (local.get $d) (i32.sub (local.get $lb) (i32.const 1)))))
  (local.set $second (i64.extend_i32_u (array.get $A2 (local.get $d) (i32.sub (local.get $lb) (i32.const 2)))))
  (local.set $j (i32.sub (local.get $la) (local.get $lb)))
  (local.set $out (array.new_default $A2 (select (i32.const 0) (i32.add (local.get $j) (i32.const 1)) (local.get $rest))))
  (loop $step
    (local.set $i (i32.add (local.get $j) (local.get $lb)))
    (local.set $h (i64.extend_i32_u (array.get $A2 (local.get $u) (local.get $i))))
    (local.set $c (i64.or (i64.shl (local.get $h) (i64.const 32)) (i64.extend_i32_u (array.get $A2 (local.get $u) (i32.sub (local.get $i) (i32.const 1))))))
    (local.set $q (if (result i64) (i64.ge_u (local.get $h) (local.get $top)) (then (i64.const 0xffffffff)) (else (i64.div_u (local.get $c) (local.get $top)))))
    (local.set $r (i64.sub (local.get $c) (i64.mul (local.get $q) (local.get $top))))
    (local.set $p (i64.extend_i32_u (array.get $A2 (local.get $u) (i32.sub (local.get $i) (i32.const 2)))))
    (block $right (loop $less
      (br_if $right (i64.gt_u (local.get $r) (i64.const 0xffffffff)))
      (br_if $right (i64.le_u (i64.mul (local.get $q) (local.get $second)) (i64.or (i64.shl (local.get $r) (i64.const 32)) (local.get $p))))
      (local.set $q (i64.sub (local.get $q) (i64.const 1)))
      (local.set $r (i64.add (local.get $r) (local.get $top)))
      (br $less)))
    (local.set $c (i64.const 0))
    (local.set $i (i32.const 0))
    (loop $next
      (local.set $p (i64.add (i64.mul (local.get $q) (i64.extend_i32_u (array.get $A2 (local.get $d) (local.get $i)))) (local.get $c)))
      (local.set $r (i64.sub (i64.extend_i32_u (array.get $A2 (local.get $u) (i32.add (local.get $i) (local.get $j)))) (i64.and (local.get $p) (i64.const 0xffffffff))))
      (array.set $A2 (local.get $u) (i32.add (local.get $i) (local.get $j)) (i32.wrap_i64 (local.get $r)))
      (local.set $c (i64.add (i64.shr_u (local.get $p) (i64.const 32)) (i64.shr_u (local.get $r) (i64.const 63))))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $next (i32.lt_s (local.get $i) (local.get $lb))))
    (local.set $h (i64.sub (local.get $h) (local.get $c)))
    (if (i64.lt_s (local.get $h) (i64.const 0)) (then
      (local.set $q (i64.sub (local.get $q) (i64.const 1)))
      (local.set $c (i64.const 0))
      (local.set $i (i32.const 0))
      (loop $next
        (local.set $c (i64.add (i64.add (local.get $c) (i64.extend_i32_u (array.get $A2 (local.get $u) (i32.add (local.get $i) (local.get $j))))) (i64.extend_i32_u (array.get $A2 (local.get $d) (local.get $i)))))
        (array.set $A2 (local.get $u) (i32.add (local.get $i) (local.get $j)) (i32.wrap_i64 (local.get $c)))
        (local.set $c (i64.shr_u (local.get $c) (i64.const 32)))
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (br_if $next (i32.lt_s (local.get $i) (local.get $lb))))
      (local.set $h (i64.add (local.get $h) (local.get $c)))))
    (array.set $A2 (local.get $u) (i32.add (local.get $j) (local.get $lb)) (i32.wrap_i64 (local.get $h)))
    (if (i32.eqz (local.get $rest)) (then (array.set $A2 (local.get $out) (local.get $j) (i32.wrap_i64 (local.get $q)))))
    (local.set $j (i32.sub (local.get $j) (i32.const 1)))
    (br_if $step (i32.ge_s (local.get $j) (i32.const 0))))
  (if (local.get $rest) (then (return (call $big_shr (local.get $u) (local.get $lb) (local.get $s)))))
  (local.get $out))
"),
];

/// The product. Where the longer number has 8 elements, a row of the sum stays
/// in locals.
fn product() -> String {
    let mut out = String::from("(func $big_mul (param $a (ref null $A2)) (param $la i32) (param $b (ref null $A2)) (param $lb i32) (result (ref null $A2))
  (local $out (ref null $A2)) (local $i i32) (local $j i32) (local $x i64) (local $t i64)");
    (0..8).for_each(|k| _ = write!(out, " (local $b{k} i64) (local $r{k} i64)"));
    out.push_str("
  (if (i32.gt_s (local.get $la) (local.get $lb)) (then (return (call $big_mul (local.get $b) (local.get $lb) (local.get $a) (local.get $la)))))
  (local.set $out (array.new_default $A2 (i32.add (local.get $la) (local.get $lb))))
  (if (i32.eqz (local.get $la)) (then (return (local.get $out))))
  (if (i32.eq (local.get $lb) (i32.const 8)) (then
");
    (0..8).for_each(|k| _ = writeln!(out, "    (local.set $b{k} (i64.extend_i32_u (array.get $A2 (local.get $b) (i32.const {k}))))"));
    out.push_str("    (loop $row
      (local.set $x (i64.extend_i32_u (array.get $A2 (local.get $a) (local.get $i))))
      (local.set $t (i64.add (i64.mul (local.get $x) (local.get $b0)) (local.get $r0)))
      (array.set $A2 (local.get $out) (local.get $i) (i32.wrap_i64 (local.get $t)))\n");
    for k in 1..8 {
        let _ = writeln!(out, "      (local.set $t (i64.add (i64.add (i64.mul (local.get $x) (local.get $b{k})) (local.get $r{k})) (i64.shr_u (local.get $t) (i64.const 32))))");
        let _ = writeln!(out, "      (local.set $r{} (i64.and (local.get $t) (i64.const 0xffffffff)))", k - 1);
    }
    out.push_str("      (local.set $r7 (i64.shr_u (local.get $t) (i64.const 32)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $row (i32.lt_s (local.get $i) (local.get $la))))\n");
    (0..8).for_each(|k| _ = writeln!(out, "    (array.set $A2 (local.get $out) (i32.add (local.get $i) (i32.const {k})) (i32.wrap_i64 (local.get $r{k})))"));
    out.push_str("    (return (local.get $out))))
  (loop $row
    (local.set $x (i64.extend_i32_u (array.get $A2 (local.get $a) (local.get $i))))
    (local.set $t (i64.const 0))
    (local.set $j (i32.const 0))
    (loop $next
      (local.set $t (i64.add (i64.add (i64.mul (local.get $x) (i64.extend_i32_u (array.get $A2 (local.get $b) (local.get $j)))) (i64.extend_i32_u (array.get $A2 (local.get $out) (i32.add (local.get $i) (local.get $j))))) (local.get $t)))
      (array.set $A2 (local.get $out) (i32.add (local.get $i) (local.get $j)) (i32.wrap_i64 (local.get $t)))
      (local.set $t (i64.shr_u (local.get $t) (i64.const 32)))
      (local.set $j (i32.add (local.get $j) (i32.const 1)))
      (br_if $next (i32.lt_s (local.get $j) (local.get $lb))))
    (array.set $A2 (local.get $out) (i32.add (local.get $i) (local.get $lb)) (i32.wrap_i64 (local.get $t)))
    (local.set $i (i32.add (local.get $i) (i32.const 1)))
    (br_if $row (i32.lt_s (local.get $i) (local.get $la))))
  (local.get $out))\n");
    out
}

/// The remainder by 8 elements: `$big_div` with the remainder so far in `$r`,
/// to which each step adds the next element of `a`.
fn remainder() -> String {
    let mut out = String::from("(func $big_rem8 (param $a (ref null $A2)) (param $la i32) (param $b (ref null $A2)) (result (ref null $A2))
  (local $s i64) (local $u i64) (local $q i64) (local $t i64) (local $c i64) (local $v i64) (local $j i32)");
    (0..8).for_each(|k| _ = write!(out, " (local $d{k} i64) (local $r{k} i64)"));
    out.push_str("\n  (local.set $s (i64.extend_i32_u (i32.clz (array.get $A2 (local.get $b) (i32.const 7)))))\n");
    // Element `i` of what is `$s` bits further up.
    let shifted = |of: &str, i: &str, below: &str| {
        format!("(i64.and (i64.shr_u (i64.or (i64.shl (i64.extend_i32_u (array.get $A2 (local.get {of}) {i})) (i64.const 32)) (i64.extend_i32_u (array.get $A2 (local.get {of}) {below}))) (i64.sub (i64.const 32) (local.get $s))) (i64.const 0xffffffff))")
    };
    let lowest = |of: &str| format!("(i64.and (i64.shl (i64.extend_i32_u (array.get $A2 (local.get {of}) (i32.const 0))) (local.get $s)) (i64.const 0xffffffff))");
    let _ = writeln!(out, "  (local.set $d0 {})", lowest("$b"));
    (1..8).for_each(|k| _ = writeln!(out, "  (local.set $d{k} {})", shifted("$b", &format!("(i32.const {k})"), &format!("(i32.const {})", k - 1))));
    out.push_str("  (local.set $r7 (i64.shr_u (i64.extend_i32_u (array.get $A2 (local.get $a) (i32.sub (local.get $la) (i32.const 1)))) (i64.sub (i64.const 32) (local.get $s))))\n");
    for k in 0..7 {
        let i = |n: usize| format!("(i32.sub (local.get $la) (i32.const {n}))");
        // `la` is 8 or more.
        let _ = writeln!(out, "  (local.set $r{k} {})", shifted("$a", &i(7 - k), &i(8 - k)));
    }
    out.push_str("  (local.set $j (i32.sub (local.get $la) (i32.const 8)))\n  (loop $step\n");
    let _ = writeln!(out, "    (local.set $u (if (result i64) (local.get $j) (then {}) (else {})))", shifted("$a", "(local.get $j)", "(i32.sub (local.get $j) (i32.const 1))"), lowest("$a"));
    out.push_str("    (local.set $c (i64.or (i64.shl (local.get $r7) (i64.const 32)) (local.get $r6)))
    (local.set $q (if (result i64) (i64.ge_u (local.get $r7) (local.get $d7)) (then (i64.const 0xffffffff)) (else (i64.div_u (local.get $c) (local.get $d7)))))
    (local.set $v (i64.sub (local.get $c) (i64.mul (local.get $q) (local.get $d7))))
    (block $right (loop $less
      (br_if $right (i64.gt_u (local.get $v) (i64.const 0xffffffff)))
      (br_if $right (i64.le_u (i64.mul (local.get $q) (local.get $d6)) (i64.or (i64.shl (local.get $v) (i64.const 32)) (local.get $r5))))
      (local.set $q (i64.sub (local.get $q) (i64.const 1)))
      (local.set $v (i64.add (local.get $v) (local.get $d7)))
      (br $less)))
    (local.set $c (i64.const 0))\n");
    // From here on `$v` is the element that `$r` is moved up by.
    out.push_str("    (local.set $v (local.get $u))\n");
    for k in 0..8 {
        let _ = writeln!(out, "    (local.set $t (i64.add (i64.mul (local.get $q) (local.get $d{k})) (local.get $c)))");
        let _ = writeln!(out, "    (local.set $u (i64.sub (local.get $v) (i64.and (local.get $t) (i64.const 0xffffffff))))");
        let _ = writeln!(out, "    (local.set $c (i64.add (i64.shr_u (local.get $t) (i64.const 32)) (i64.shr_u (local.get $u) (i64.const 63))))");
        let _ = writeln!(out, "    (local.set $v (local.get $r{k}))\n    (local.set $r{k} (i64.and (local.get $u) (i64.const 0xffffffff)))");
    }
    out.push_str("    (if (i64.lt_u (local.get $v) (local.get $c)) (then\n      (local.set $c (i64.const 0))\n");
    for k in 0..8 {
        let _ = writeln!(out, "      (local.set $c (i64.add (i64.add (local.get $c) (local.get $r{k})) (local.get $d{k})))\n      (local.set $r{k} (i64.and (local.get $c) (i64.const 0xffffffff)))\n      (local.set $c (i64.shr_u (local.get $c) (i64.const 32)))");
    }
    out.push_str("    ))
    (local.set $j (i32.sub (local.get $j) (i32.const 1)))
    (br_if $step (i32.ge_s (local.get $j) (i32.const 0))))
  (array.new_fixed $A2 8\n");
    for k in 0..7 {
        let _ = writeln!(out, "    (i32.wrap_i64 (i64.shr_u (i64.or (i64.shl (local.get $r{}) (i64.const 32)) (local.get $r{k})) (local.get $s)))", k + 1);
    }
    out.push_str("    (i32.wrap_i64 (i64.shr_u (local.get $r7) (local.get $s)))))\n");
    out
}

/// Adds the functions that `out` calls.
pub(super) fn add(out: &mut String) {
    let calls = |out: &str, name: &str| out.contains(&format!("call {name}\n"));
    let div = calls(out, "$big_div");
    let needed = |out: &str, name: &str| calls(out, name) || div && matches!(name, "$big_shl" | "$big_shr" | "$big_div_by");
    let all: Vec<&str> = SIMPLE.iter().filter(|(name, _)| needed(out, name)).map(|s| s.1).collect();
    let mul = calls(out, "$big_mul");
    all.iter().for_each(|code| out.push_str(code));
    if mul {
        out.push_str(&product());
    }
    if div {
        out.push_str(&remainder());
    }
}
