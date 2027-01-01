//! The text that `JSON.stringify` writes: one array of code units that grows.
//! A call inside of another one, from a `toJSON`, writes behind what is there
//! and takes its part away again.
//!
//! Most values need no code of the program to be written: no `toJSON`, getter
//! or replacer. Functions for each class write these, and give up if they
//! find another. `__JsonWriter` in `library.ts` can write all.

use std::fmt::Write as _;

use super::{unions, Compiler, Ty};

/// The names in `library.ts`, the functions, what they take and give.
pub(super) const PRIMITIVES: [(&str, &str, Ty, Ty); 7] = [
    ("__outText", "$out_text", Ty::Str, Ty::Void),
    ("__outQuoted", "$out_quoted", Ty::Str, Ty::Void),
    ("__outNumber", "$out_number", Ty::Num, Ty::Void),
    ("__outUnit", "$out_unit", Ty::Int, Ty::Void),
    ("__outAt", "$out_at", Ty::Void, Ty::Int),
    ("__outCut", "$out_cut", Ty::Int, Ty::Void),
    ("__outTake", "$out_take", Ty::Int, Ty::Str),
];

/// Where the text of a string in JSON ends or needs more than a copy: the
/// first quote, backslash or control character from `$i` on.
pub(super) const SCAN: &str = r#"
(func $j_scan (param $s (ref null $S)) (param $i i32) (result i32)
  (local $u (ref $U)) (local $n i32) (local $c i32)
  (local.set $u (call $str_flat (local.get $s)))
  (local.set $n (struct.get $S 0 (local.get $s)))
  (block $end (loop $next
    (br_if $end (i32.ge_u (local.get $i) (local.get $n)))
    (local.set $c (array.get_u $U (local.get $u) (local.get $i)))
    (br_if $end (i32.eq (local.get $c) (i32.const 34)))
    (br_if $end (i32.lt_u (local.get $c) (i32.const 32)))
    (br_if $end (i32.eq (local.get $c) (i32.const 92)))
    (local.set $i (i32.add (local.get $i) (i32.const 1)))
    (br $next)))
  (local.get $i))

;; The integer of up to 15 digits at $i, with $j_end after it. NaN if there is
;; more to it, or something wrong.
(global $j_end (mut i32) (i32.const 0))
(func $j_int (param $s (ref null $S)) (param $i i32) (result f64)
  (local $u (ref $U)) (local $n i32) (local $c i32) (local $from i32) (local $v i64) (local $minus i32)
  (local.set $u (call $str_flat (local.get $s)))
  (local.set $n (struct.get $S 0 (local.get $s)))
  (block $no
    (br_if $no (i32.ge_u (local.get $i) (local.get $n)))
    (if (i32.eq (array.get_u $U (local.get $u) (local.get $i)) (i32.const 45))
      (then (local.set $minus (i32.const 1)) (local.set $i (i32.add (local.get $i) (i32.const 1)))))
    (local.set $from (local.get $i))
    (block $end (loop $next
      (br_if $end (i32.ge_u (local.get $i) (local.get $n)))
      (local.set $c (i32.sub (array.get_u $U (local.get $u) (local.get $i)) (i32.const 48)))
      (if (i32.ge_u (local.get $c) (i32.const 10)) (then
        ;; `.`, `e` and `E`
        (br_if $no (i32.or (i32.eq (local.get $c) (i32.const -2)) (i32.eq (i32.or (local.get $c) (i32.const 32)) (i32.const 53))))
        (br $end)))
      (local.set $v (i64.add (i64.mul (local.get $v) (i64.const 10)) (i64.extend_i32_u (local.get $c))))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br $next)))
    (local.set $n (i32.sub (local.get $i) (local.get $from)))
    (br_if $no (i32.gt_u (i32.sub (local.get $n) (i32.const 1)) (i32.const 14)))
    (br_if $no (i32.and (i32.gt_u (local.get $n) (i32.const 1)) (i32.eq (array.get_u $U (local.get $u) (local.get $from)) (i32.const 48))))
    (global.set $j_end (local.get $i))
    (return (select (f64.neg (f64.convert_i64_s (local.get $v))) (f64.convert_i64_s (local.get $v)) (local.get $minus))))
  (f64.const nan))

;; Whether $s has the whole of $key at $i.
(func $j_same (param $s (ref null $S)) (param $i i32) (param $key (ref null $S)) (result i32)
  (local $u (ref $U)) (local $k (ref $U)) (local $n i32) (local $j i32)
  (local.set $u (call $str_flat (local.get $s)))
  (local.set $k (call $str_flat (local.get $key)))
  (local.set $n (struct.get $S 0 (local.get $key)))
  (if (i32.gt_u (local.get $n) (i32.sub (struct.get $S 0 (local.get $s)) (local.get $i))) (then (return (i32.const 0))))
  (block $end (loop $next
    (br_if $end (i32.ge_u (local.get $j) (local.get $n)))
    (if (i32.ne (array.get_u $U (local.get $k) (local.get $j)) (array.get_u $U (local.get $u) (i32.add (local.get $i) (local.get $j))))
      (then (return (i32.const 0))))
    (local.set $j (i32.add (local.get $j) (i32.const 1)))
    (br $next)))
  (i32.const 1))

;; Where the value of the property $key starts, if it is at $i with its quotes
;; and the colon; else -1.
(func $j_key (param $s (ref null $S)) (param $i i32) (param $key (ref null $S)) (result i32)
  (local $u (ref $U)) (local $k (ref $U)) (local $n i32) (local $m i32) (local $j i32) (local $c i32)
  (drop (call $str_flat (local.get $s)))
  (local.set $k (call $str_flat (local.get $key)))
  (local.set $u (call $str_flat (local.get $s)))
  (local.set $n (struct.get $S 0 (local.get $key)))
  (local.set $m (struct.get $S 0 (local.get $s)))
  (block $no
    (br_if $no (i32.ge_u (i32.add (local.get $i) (i32.add (local.get $n) (i32.const 2))) (local.get $m)))
    (br_if $no (i32.ne (array.get_u $U (local.get $u) (local.get $i)) (i32.const 34)))
    (local.set $i (i32.add (local.get $i) (i32.const 1)))
    (block $end (loop $next
      (br_if $end (i32.ge_u (local.get $j) (local.get $n)))
      (br_if $no (i32.ne (array.get_u $U (local.get $k) (local.get $j)) (array.get_u $U (local.get $u) (i32.add (local.get $i) (local.get $j)))))
      (local.set $j (i32.add (local.get $j) (i32.const 1)))
      (br $next)))
    (local.set $i (i32.add (local.get $i) (local.get $n)))
    (br_if $no (i32.ne (array.get_u $U (local.get $u) (local.get $i)) (i32.const 34)))
    (loop $space
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $no (i32.ge_u (local.get $i) (local.get $m)))
      (local.set $c (array.get_u $U (local.get $u) (local.get $i)))
      (br_if $space (i32.or
        (i32.or (i32.eq (local.get $c) (i32.const 32)) (i32.eq (local.get $c) (i32.const 10)))
        (i32.or (i32.eq (local.get $c) (i32.const 13)) (i32.eq (local.get $c) (i32.const 9))))))
    (br_if $no (i32.ne (local.get $c) (i32.const 58)))
    (return (i32.add (local.get $i) (i32.const 1))))
  (i32.const -1))
"#;

pub(super) const CODE: &str = r#"
(global $out (mut (ref null $U)) (ref.null none))
(global $out_n (mut i32) (i32.const 0))

;; The array, with room for $n more.
(func $out_room (param $n i32) (result (ref $U))
  (local $size i32) (local $new (ref null $U))
  (local.set $n (i32.add (local.get $n) (global.get $out_n)))
  (if (i32.eqz (ref.is_null (global.get $out)))
    (then
      (local.set $size (array.len (global.get $out)))
      (if (i32.le_u (local.get $n) (local.get $size)) (then (return (ref.as_non_null (global.get $out)))))))
  (local.set $size (i32.shl (local.get $size) (i32.const 1)))
  (if (i32.lt_u (local.get $size) (local.get $n)) (then (local.set $size (local.get $n))))
  (if (i32.lt_u (local.get $size) (i32.const 256)) (then (local.set $size (i32.const 256))))
  (local.set $new (array.new_default $U (local.get $size)))
  (if (global.get $out_n)
    (then (array.copy $U $U (local.get $new) (i32.const 0) (global.get $out) (i32.const 0) (global.get $out_n))))
  (global.set $out (local.get $new))
  (ref.as_non_null (local.get $new)))

(func $out_at (result i32) (global.get $out_n))

(func $out_cut (param $at i32)
  (global.set $out_n (local.get $at))
  ;; A large one is not kept.
  (if (i32.eqz (i32.or (local.get $at) (ref.is_null (global.get $out))))
    (then (if (i32.gt_u (array.len (global.get $out)) (i32.const 0x40000)) (then (global.set $out (ref.null none)))))))

(func $out_unit (param $c i32)
  (array.set $U (call $out_room (i32.const 1)) (global.get $out_n) (local.get $c))
  (global.set $out_n (i32.add (global.get $out_n) (i32.const 1))))

(func $out_text (param $s (ref null $S))
  (local $n i32) (local $i i32) (local $at i32) (local $from (ref $U)) (local $out (ref $U))
  (local.set $n (struct.get $S 0 (local.get $s)))
  (if (i32.eqz (local.get $n)) (then (return)))
  (local.set $from (call $str_flat (local.get $s)))
  (local.set $out (call $out_room (local.get $n)))
  (local.set $at (global.get $out_n))
  (global.set $out_n (i32.add (local.get $at) (local.get $n)))
  (if (i32.gt_u (local.get $n) (i32.const 32))
    (then (array.copy $U $U (local.get $out) (local.get $at) (local.get $from) (i32.const 0) (local.get $n)) (return)))
  (loop $next
    (array.set $U (local.get $out) (i32.add (local.get $at) (local.get $i)) (array.get_u $U (local.get $from) (local.get $i)))
    (br_if $next (i32.lt_u (local.tee $i (i32.add (local.get $i) (i32.const 1))) (local.get $n)))))

;; $v as JavaScript writes it, digit by digit if it is an i32.
(func $out_number (param $v f64)
  (local $x i32) (local $rest i32) (local $n i32) (local $at i32) (local $out (ref $U))
  (local.set $x (i32.trunc_sat_f64_s (local.get $v)))
  (if (i32.or (f64.ne (f64.convert_i32_s (local.get $x)) (local.get $v)) (i32.eq (local.get $x) (i32.const 0x80000000)))
    (then
      ;; NaN, the infinities, and the others.
      (if (f64.ne (f64.sub (local.get $v) (local.get $v)) (f64.const 0)) (then (call $out_text (call $num_str (local.get $v))) (return)))
      (local.set $out (call $out_room (i32.const 26)))
      (global.set $out_n (i32.add (global.get $out_n) (call $num_put (local.get $out) (global.get $out_n) (local.get $v))))
      (return)))
  (local.set $out (call $out_room (i32.const 11)))
  (local.set $at (global.get $out_n))
  (if (i32.lt_s (local.get $x) (i32.const 0))
    (then
      (array.set $U (local.get $out) (local.get $at) (i32.const 45))
      (local.set $at (i32.add (local.get $at) (i32.const 1)))
      (local.set $x (i32.sub (i32.const 0) (local.get $x)))))
  (local.set $rest (local.get $x))
  (loop $count
    (local.set $n (i32.add (local.get $n) (i32.const 1)))
    (br_if $count (local.tee $rest (i32.div_u (local.get $rest) (i32.const 10)))))
  (local.set $at (i32.add (local.get $at) (local.get $n)))
  (global.set $out_n (local.get $at))
  (loop $digit
    (local.set $rest (i32.div_u (local.get $x) (i32.const 10)))
    (local.set $at (i32.sub (local.get $at) (i32.const 1)))
    (array.set $U (local.get $out) (local.get $at)
      (i32.add (i32.const 48) (i32.sub (local.get $x) (i32.mul (local.get $rest) (i32.const 10)))))
    (local.set $x (local.get $rest))
    (br_if $digit (local.get $x))))

(func $out_hex (param $out (ref $U)) (param $at i32) (param $d i32)
  (local.set $d (i32.and (local.get $d) (i32.const 15)))
  (array.set $U (local.get $out) (local.get $at)
    (i32.add (local.get $d) (select (i32.const 48) (i32.const 87) (i32.lt_u (local.get $d) (i32.const 10))))))

;; Where the first unit from $i on is that JSON escapes, or $n.
(func $j_plain (param $u (ref $U)) (param $i i32) (param $n i32) (result i32)
  (local $c i32)
  (block $end (loop $next
    (br_if $end (i32.ge_u (local.get $i) (local.get $n)))
    (local.set $c (array.get_u $U (local.get $u) (local.get $i)))
    (br_if $end (i32.lt_u (local.get $c) (i32.const 32)))
    (br_if $end (i32.eq (local.get $c) (i32.const 34)))
    (br_if $end (i32.eq (local.get $c) (i32.const 92)))
    (br_if $end (i32.eq (i32.and (local.get $c) (i32.const 0xf800)) (i32.const 0xd800)))
    (local.set $i (i32.add (local.get $i) (i32.const 1)))
    (br $next)))
  (local.get $i))

;; $s between quotes, with escapes where JSON needs them.
(func $out_quoted (param $s (ref null $S))
  (local $n i32) (local $i i32) (local $at i32) (local $c i32) (local $e i32) (local $from (ref $U)) (local $out (ref $U))
  (local.set $n (struct.get $S 0 (local.get $s)))
  (local.set $from (call $str_flat (local.get $s)))
  (local.set $out (call $out_room (i32.add (local.get $n) (i32.const 2))))
  (local.set $at (global.get $out_n))
  (array.set $U (local.get $out) (local.get $at) (i32.const 34))
  (local.set $at (i32.add (local.get $at) (i32.const 1)))
  (block $end (loop $next
    (br_if $end (i32.ge_u (local.get $i) (local.get $n)))
    ;; What needs no escape, as a whole if it is long.
    (local.set $e (call $j_plain (local.get $from) (local.get $i) (local.get $n)))
    (if (i32.gt_u (local.tee $c (i32.sub (local.get $e) (local.get $i))) (i32.const 24))
      (then
        (array.copy $U $U (local.get $out) (local.get $at) (local.get $from) (local.get $i) (local.get $c))
        (local.set $at (i32.add (local.get $at) (local.get $c)))
        (local.set $i (local.get $e)))
      (else (if (local.get $c) (then (loop $copy
        (array.set $U (local.get $out) (local.get $at) (array.get_u $U (local.get $from) (local.get $i)))
        (local.set $at (i32.add (local.get $at) (i32.const 1)))
        (br_if $copy (i32.lt_u (local.tee $i (i32.add (local.get $i) (i32.const 1))) (local.get $e))))))))
    (br_if $end (i32.ge_u (local.get $i) (local.get $n)))
    (local.set $c (array.get_u $U (local.get $from) (local.get $i)))
    (local.set $i (i32.add (local.get $i) (i32.const 1)))
    (block $plain
      ;; Room for the longest escape, the rest of the text and the quote.
      (global.set $out_n (local.get $at))
      (local.set $out (call $out_room (i32.add (i32.sub (local.get $n) (local.get $i)) (i32.const 7))))
      (if (i32.eq (i32.and (local.get $c) (i32.const 0xf800)) (i32.const 0xd800))
        (then
          ;; Both halves of a pair stay as they are.
          (if (i32.and (i32.lt_u (local.get $c) (i32.const 0xdc00)) (i32.lt_u (local.get $i) (local.get $n)))
            (then
              (local.set $e (array.get_u $U (local.get $from) (local.get $i)))
              (if (i32.eq (i32.and (local.get $e) (i32.const 0xfc00)) (i32.const 0xdc00))
                (then
                  (array.set $U (local.get $out) (local.get $at) (local.get $c))
                  (local.set $at (i32.add (local.get $at) (i32.const 1)))
                  (local.set $c (local.get $e))
                  (local.set $i (i32.add (local.get $i) (i32.const 1)))
                  (br $plain)))))))
      (array.set $U (local.get $out) (local.get $at) (i32.const 92))
      (local.set $at (i32.add (local.get $at) (i32.const 1)))
      (local.set $e (i32.const 0))
      (if (i32.or (i32.eq (local.get $c) (i32.const 34)) (i32.eq (local.get $c) (i32.const 92))) (then (local.set $e (local.get $c))))
      (if (i32.eq (local.get $c) (i32.const 10)) (then (local.set $e (i32.const 110))))
      (if (i32.eq (local.get $c) (i32.const 13)) (then (local.set $e (i32.const 114))))
      (if (i32.eq (local.get $c) (i32.const 9)) (then (local.set $e (i32.const 116))))
      (if (i32.eq (local.get $c) (i32.const 8)) (then (local.set $e (i32.const 98))))
      (if (i32.eq (local.get $c) (i32.const 12)) (then (local.set $e (i32.const 102))))
      (if (local.get $e) (then (local.set $c (local.get $e)) (br $plain)))
      (array.set $U (local.get $out) (local.get $at) (i32.const 117))
      (call $out_hex (local.get $out) (i32.add (local.get $at) (i32.const 1)) (i32.shr_u (local.get $c) (i32.const 12)))
      (call $out_hex (local.get $out) (i32.add (local.get $at) (i32.const 2)) (i32.shr_u (local.get $c) (i32.const 8)))
      (call $out_hex (local.get $out) (i32.add (local.get $at) (i32.const 3)) (i32.shr_u (local.get $c) (i32.const 4)))
      (call $out_hex (local.get $out) (i32.add (local.get $at) (i32.const 4)) (local.get $c))
      (local.set $at (i32.add (local.get $at) (i32.const 5)))
      (br $next))
    (array.set $U (local.get $out) (local.get $at) (local.get $c))
    (local.set $at (i32.add (local.get $at) (i32.const 1)))
    (br $next)))
  (array.set $U (local.get $out) (local.get $at) (i32.const 34))
  (global.set $out_n (i32.add (local.get $at) (i32.const 1))))

;; The text from $at on, which goes away.
(func $out_take (param $at i32) (result (ref null $S))
  (local $n i32) (local $u (ref null $U))
  (local.set $n (i32.sub (global.get $out_n) (local.get $at)))
  (if (i32.gt_u (local.get $n) (i32.const {MAX_LENGTH})) (then (unreachable)))
  (local.set $u (array.new_default $U (local.get $n)))
  (if (local.get $n) (then (array.copy $U $U (local.get $u) (i32.const 0) (global.get $out) (local.get $at) (local.get $n))))
  (call $out_cut (local.get $at))
  (struct.new $S (local.get $n) (local.get $u) (ref.null none) (ref.null none)))
"#;

/// Both are for any value: 0 if there is no text for it, 1 if it was written,
/// 2 for what only the library can write. `$d` is how deep it is in others;
/// those that hold themselves get too deep.
const ANY: &str = r#"
(func $j_start (param $v eqref) (result i32) (call $j_any (local.get $v) (i32.const 0)))
(func $j_num (param $v f64)
  (if (f64.eq (f64.sub (local.get $v) (local.get $v)) (f64.const 0))
    (then (call $out_number (local.get $v)))
    (else (call $j_null))))
(func $j_null
  (local $out (ref $U)) (local $at i32)
  (local.set $out (call $out_room (i32.const 4)))
  (local.set $at (global.get $out_n))
  (array.set $U (local.get $out) (local.get $at) (i32.const 110))
  (array.set $U (local.get $out) (i32.add (local.get $at) (i32.const 1)) (i32.const 117))
  (array.set $U (local.get $out) (i32.add (local.get $at) (i32.const 2)) (i32.const 108))
  (array.set $U (local.get $out) (i32.add (local.get $at) (i32.const 3)) (i32.const 108))
  (global.set $out_n (i32.add (local.get $at) (i32.const 4))))
;; The end of an object whose parts start at $at, each after a comma.
(func $j_close (param $at i32) (result i32)
  (if (i32.eq (local.get $at) (global.get $out_n)) (then (call $out_unit (i32.const 44))))
  (array.set $U (ref.as_non_null (global.get $out)) (local.get $at) (i32.const 123))
  (call $out_unit (i32.const 125))
  (i32.const 1))
"#;

/// The classes of the library, whose fields are not what JSON shows.
fn in_library(name: &str) -> bool {
    const FILES: [&str; 7] = [include_str!("library.ts"), include_str!("reflect.ts"), include_str!("url.ts"), include_str!("buffer.ts"), include_str!("list.ts"), include_str!("bigint.ts"), include_str!("events.ts")];
    name.starts_with("__") || FILES.iter().any(|f| [' ', '<'].iter().any(|end| f.contains(&format!("class {name}{end}"))))
}

impl Compiler<'_> {
    /// Writes the value of type `ty` that `get` gives, and whether it always
    /// has a text. If not, `$r` gets what `$j_any` says.
    fn json_value(&self, get: &str, ty: Ty) -> (String, bool) {
        match ty {
            Ty::Num => (format!("{get} call $j_num"), true),
            Ty::Int => (format!("{get} f64.convert_i32_s call $out_number"), true),
            Ty::Bool => (format!("{get} call $j_bool"), true),
            Ty::Str if self.spec.null_strings && !self.lost_strings() => (format!("{get} call $out_quoted_or"), true),
            Ty::Str if !self.lost_strings() => (format!("{get} call $out_quoted"), true),
            _ => {
                let to = unions::to_union_code(ty).replace('\n', " ");
                (format!("{get} {to} (i32.add (local.get $d) (i32.const 1)) call $j_any local.set $r\n(if (i32.eq (local.get $r) (i32.const 2)) (then (return (i32.const 2))))"), false)
            }
        }
    }

    /// Whether the fields of class `c` are all that JSON shows of it.
    fn json_fields(&self, c: usize) -> bool {
        let k = &self.classes[c];
        let special = |n: &str| n == "toJSON" || self.method_base(n) == super::objects::CALL || n.starts_with("get.") || n.starts_with("set.") || n.ends_with(super::heirs::STORED);
        if self.is_tuple(c) || k.methods.contains_key("toJSON") || self.decls.contains_key("__lateJson") && k.object.is_none() || k.fields.iter().any(|f| special(&f.0)) {
            return false;
        }
        let mut at = Some(c);
        while let Some(c) = at.filter(|_| k.object.is_none()) {
            let k = &self.classes[c];
            if in_library(k.generic.as_ref().map_or(&k.name, |g| &g.0)) {
                return false;
            }
            at = k.parent;
        }
        true
    }

    pub(super) fn json_funcs(&mut self, out: &mut String, arrays: &[(usize, bool)]) {
        self.use_str_fn("$out_take");
        out.push_str(ANY);
        let lit = |s: &mut Self, t: &str| s.lit_index(t.encode_utf16().collect());
        let (yes, no, to_json) = (lit(self, "true"), lit(self, "false"), lit(self, "toJSON"));
        let _ = writeln!(out, "(func $j_bool (param $v i32) (if (local.get $v) (then (call $out_text (call $lit{yes}))) (else (call $out_text (call $lit{no})))))");
        if self.spec.null_strings {
            let null = lit(self, "null");
            let _ = writeln!(out, "(func $out_quoted_or (param $s (ref null $S)) (if (ref.is_null (local.get $s)) (then (call $out_text (call $lit{null}))) (else (call $out_quoted (local.get $s)))))");
        }
        let of = |a: usize, grows: bool| if grows { format!("$V{a}") } else { format!("$A{a}") };

        for &(a, grows) in arrays {
            let _ = writeln!(out, "(func $j_a{a} (param $v (ref {})) (param $d i32) (result i32)\n(local $i i32) (local $n i32) (local $r i32) (local $items (ref null $A{a}))", of(a, grows));
            let (n, items) = if grows { (format!("(struct.get $V{a} 1 (local.get $v))"), format!("(struct.get $V{a} 0 (local.get $v))")) } else { ("(array.len (local.get $v))".into(), "(local.get $v)".into()) };
            let (value, always) = self.json_value(&format!("(array.get $A{a} (local.get $items) (local.get $i))"), self.elem(a));
            let none = if always { "" } else { "(if (i32.eqz (local.get $r)) (then (call $j_null)))" };
            let _ = writeln!(
                out,
                "(local.set $n {n})
(local.set $items {items})
(call $out_unit (i32.const 91))
(block $end (loop $next
(br_if $end (i32.ge_u (local.get $i) (local.get $n)))
(if (local.get $i) (then (call $out_unit (i32.const 44))))
{value}
{none}
(local.set $i (i32.add (local.get $i) (i32.const 1)))
(br $next)))
(call $out_unit (i32.const 93))
(i32.const 1))"
            );
        }

        let count = self.classes.len();
        let mut known = vec![false; count];
        for c in 0..count {
            let record = self.record_value(Ty::Obj(c)).is_some();
            if record {
                known[c] = self.json_record(out, c, to_json).is_some();
                continue;
            }
            if !self.json_fields(c) {
                continue;
            }
            known[c] = true;
            let fields = self.classes[c].fields.clone();
            let _ = writeln!(out, "(func $j_c{c} (param $v (ref ${})) (param $d i32) (result i32)\n(local $at i32) (local $m i32) (local $r i32)\n(local.set $at (global.get $out_n))", self.cname(c));
            for (name, ty) in &fields {
                let Some((i, _)) = self.field(c, name) else { continue };
                // It is a struct of this class, also if the type is an open one.
                let get = format!("(local.get $v) struct.get ${} {i}", self.cname(c));
                if name == super::grown::MORE {
                    let _ = writeln!(out, "{get}\n(if (i32.eqz (ref.test (ref null $Und))) (then (return (i32.const 2))))");
                }
                if self.private_field(c, name) || self.hidden(c, name) {
                    continue;
                }
                let key = lit(self, &format!(",{}:", quoted(name)));
                let (value, always) = match self.begun(c, name) {
                    true => self.json_value(&format!("{get} {}", Self::begun_code(*ty).replace('\n', " ")), self.unknown()),
                    false => self.json_value(&get, *ty),
                };
                let _ = writeln!(out, "(local.set $m (global.get $out_n))\n(call $out_text (call $lit{key}))\n{value}");
                if !always {
                    out.push_str("(if (i32.eqz (local.get $r)) (then (global.set $out_n (local.get $m))))\n");
                }
            }
            out.push_str("(call $j_close (local.get $at)))\n");
        }

        out.push_str("(func $j_any (param $v eqref) (param $d i32) (result i32)\n");
        out.push_str("(if (ref.is_null (local.get $v)) (then (call $j_null) (return (i32.const 1))))\n");
        out.push_str("(if (ref.test (ref $S) (local.get $v)) (then (call $out_quoted (ref.cast (ref $S) (local.get $v))) (return (i32.const 1))))\n");
        out.push_str("(if (ref.test (ref $Num) (local.get $v)) (then (call $j_num (struct.get $Num 0 (ref.cast (ref $Num) (local.get $v)))) (return (i32.const 1))))\n");
        out.push_str("(if (ref.test (ref i31) (local.get $v)) (then (call $j_bool (i31.get_s (ref.cast (ref i31) (local.get $v)))) (return (i32.const 1))))\n");
        out.push_str("(if (i32.or (ref.test (ref $Und) (local.get $v)) (call $is_fn (local.get $v))) (then (return (i32.const 0))))\n");
        out.push_str("(if (i32.gt_u (local.get $d) (i32.const 200)) (then (return (i32.const 2))))\n");
        for &(a, grows) in arrays {
            let t = of(a, grows);
            let _ = writeln!(out, "(if (ref.test (ref {t}) (local.get $v)) (then (return (call $j_a{a} (ref.cast (ref {t}) (local.get $v)) (local.get $d)))))");
        }
        Self::by_number(out, count, "(call $o_id (local.get $v))", &mut |c| match known[c] {
            true => format!("(return (call $j_c{c} (ref.cast (ref ${}) (local.get $v)) (local.get $d)))", self.cname(c)),
            false => String::new(),
        });
        out.push_str("(i32.const 2))\n");
    }

    /// Writes a table (`__Record` in `library.ts`), unless it has numbers for
    /// names, which come first, or names that JSON does not show.
    fn json_record(&self, out: &mut String, c: usize, to_json: usize) -> Option<()> {
        // What a proxy's handler says is not known here.
        if self.classes[c].generic.as_ref().is_some_and(|g| g.0 == super::records::PROXIED) {
            return None;
        }
        let list = |c: usize, name: &str| match self.field(c, name)? {
            (i, Ty::Arr(a)) if self.grows(a) => Some((self.get_field(c, i), a)),
            _ => None,
        };
        let object = |c: usize, name: &str| {
            let (i, ty) = self.field(c, name)?;
            match self.non_nullish(ty) {
                Ty::Obj(k) => Some((self.get_field(c, i), k)),
                _ => None,
            }
        };
        let (shape, sc) = object(c, "__shape")?;
        let (names, na) = list(sc, "names").map(|(get, na)| (format!("{shape} {get}"), na))?;
        let (items, ia) = list(c, "__items")?;
        let (map, m) = object(c, "__map")?;
        let (table, t) = object(m, "__table")?;
        let (all, _) = list(m, "__items").filter(|x| x.1 == ia)?;
        let (keys, _) = list(t, "keys").filter(|x| x.1 == na)?;
        let (used, used_ty) = self.field(t, "used")?;
        let used = format!("{}{}", self.get_field(t, used), if used_ty == Ty::Num { " i32.trunc_sat_f64_s" } else { "" });
        let (hashes, Ty::Arr(h)) = self.field(t, "hashes")? else { return None };
        if h >= super::typed::STORES.len() || used_ty != Ty::Num && used_ty != Ty::Int {
            return None;
        }
        let hashes = self.get_field(t, hashes);
        let special = match self.field(c, "__special") {
            Some((i, Ty::Bool)) => format!("local.get $v {}\n(if (then (return (i32.const 2))))", self.get_field(c, i)),
            Some(_) => return None,
            None => String::new(),
        };
        // Its prototype can have a `toJSON`.
        let special = match self.field(c, "__under") {
            Some((i, ty)) if self.is_unknown(ty) => format!("{special}\nlocal.get $v {} global.get $undef ref.eq i32.eqz\n(if (then (return (i32.const 2))))", self.get_field(c, i)),
            _ => special,
        };
        let (value, always) = self.json_value(&format!("(array.get $A{ia} (local.get $items) (local.get $i))"), self.elem(ia));
        // A function called `toJSON` says what to write.
        let none = if always {
            String::new()
        } else {
            format!("(if (i32.eqz (local.get $r)) (then (if (call $str_eq (local.get $key) (call $lit{to_json})) (then (return (i32.const 2)))) (global.set $out_n (local.get $m))))")
        };
        let (class, map_class, table_class) = (self.cname(c), self.cname(m), self.cname(t));
        let int32 = super::typed::array_name(h);
        let _ = writeln!(
            out,
            "(func $j_c{c} (param $v (ref ${class})) (param $d i32) (result i32)
(local $at i32) (local $m i32) (local $r i32) (local $i i32) (local $n i32) (local $x i32) (local $key (ref null $S))
(local $names (ref null $A{na})) (local $items (ref null $A{ia})) (local $map eqref) (local $table (ref null ${table_class})) (local $hashes (ref null {int32}))
{special}
(local.set $at (global.get $out_n))
local.get $v {map}
local.tee $map
ref.is_null
if
local.get $v {names} struct.get $V{na} 0 local.set $names
local.get $v {names} struct.get $V{na} 1 local.set $n
local.get $v {items} struct.get $V{ia} 0 local.set $items
else
local.get $map ref.cast (ref ${map_class}) {table} ref.cast (ref ${table_class}) local.set $table
local.get $map ref.cast (ref ${map_class}) {all} struct.get $V{ia} 0 local.set $items
local.get $table {used} local.set $n
local.get $table {keys} struct.get $V{na} 0 local.set $names
local.get $table {hashes} local.set $hashes
end
(block $end (loop $next
(br_if $end (i32.ge_u (local.get $i) (local.get $n)))
(block $gone
(if (i32.eqz (ref.is_null (local.get $hashes)))
(then (br_if $gone (i32.lt_s (array.get {int32} (local.get $hashes) (local.get $i)) (i32.const 0)))))
(local.set $key (array.get $A{na} (local.get $names) (local.get $i)))
(if (struct.get $S 0 (local.get $key)) (then
(local.set $x (array.get_u $U (call $str_flat (local.get $key)) (i32.const 0)))
(if (i32.or (i32.eq (local.get $x) (i32.const 64)) (i32.lt_u (i32.sub (local.get $x) (i32.const 48)) (i32.const 10))) (then (return (i32.const 2))))))
(local.set $m (global.get $out_n))
(call $out_unit (i32.const 44))
(call $out_quoted (local.get $key))
(call $out_unit (i32.const 58))
{value}
{none})
(local.set $i (i32.add (local.get $i) (i32.const 1)))
(br $next)))
(call $j_close (local.get $at)))"
        );
        Some(())
    }
}

/// `name` as JSON writes it.
fn quoted(name: &str) -> String {
    let mut out = String::from("\"");
    for c in name.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c < ' ' => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out + "\""
}
