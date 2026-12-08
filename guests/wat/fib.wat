;; Recursive fib(N) shaped like Ayu's: i64, with a signed-overflow check on the
;; sum that throws (Ayu's `ayu.fail`). Profiled by scripts/profile-ci.py fib to
;; compare Cranelift's code with LLVM's per instruction.
(module
  (import "env" "memory" (memory 1 1 shared))
  (tag $fail (param i32))
  (global $N i64 (i64.const 42))
  (global $EXPECTED i64 (i64.const 267914296))
  (func $fail (param $code i32)
    (throw $fail (local.get $code)))
  (func $fib (param $n i64) (result i64)
    (local $a i64) (local $b i64) (local $s i64)
    (if (result i64) (i64.lt_s (local.get $n) (i64.const 2))
      (then (local.get $n))
      (else
        (local.set $a (call $fib (i64.sub (local.get $n) (i64.const 1))))
        (local.set $b (call $fib (i64.sub (local.get $n) (i64.const 2))))
        (local.set $s (i64.add (local.get $a) (local.get $b)))
        (if (i64.lt_s (i64.and (i64.xor (local.get $a) (local.get $s))
                               (i64.xor (local.get $b) (local.get $s)))
                      (i64.const 0))
          (then (call $fail (i32.const 129)) unreachable))
        (local.get $s))))
  (func (export "_start")
    (if (i64.ne (call $fib (global.get $N)) (global.get $EXPECTED)) (then unreachable))))
