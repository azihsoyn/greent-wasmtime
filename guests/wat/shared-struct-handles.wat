;; Shared GC structs reached through handles: slots of a shared table, the way
;; a C program (QuickJS) holds them, since linear memory cannot hold a GC
;; reference. The main thread puts one counter struct in slot 0 and records the
;; handle in memory. THREADS threads each, through that handle, add to the
;; counter ROUNDS times, push a node of their own onto the counter's list with a
;; compare-and-swap, take a handle of their own for the node, and allocate
;; garbage so that the shared heap is collected while handles and list nodes
;; are alive. The main thread then checks the count, the list's length and
;; that every node's handle still finds it.
;; Layout: [0] finished-thread counter, [4] mismatch counter, [8] counter handle.
(module
  (import "env" "memory" (memory 1 1 shared))
  (import "wasi" "thread-spawn" (func $spawn (param i32) (result i32)))
  (rec (type $node (shared (struct (field $n (mut i64)) (field $next (mut (ref null $node)))))))
  (type $junk (shared (struct (field i64) (field i64) (field i64))))
  (table $h shared 0 (ref null (shared eq)))
  (global $THREADS i32 (i32.const 8))
  (global $ROUNDS i32 (i32.const 100000))
  (global $JUNK i32 (i32.const 8000000))

  ;; A handle for a struct: a new slot of the shared table.
  (func $handle (param $r (ref null (shared eq))) (result i32)
    (table.grow $h (local.get $r) (i32.const 1)))

  (func $deref (param $handle i32) (result (ref $node))
    (ref.cast (ref $node) (table.atomic.get seqcst $h (local.get $handle))))

  (func $mismatch
    (drop (i32.atomic.rmw.add (i32.const 4) (i32.const 1))))

  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    (local $c (ref $node))
    (local $mine (ref $node))
    (local $old (ref null $node))
    (local $i i32)
    (local $hmine i32)
    (local.set $c (call $deref (i32.atomic.load (i32.const 8))))
    (loop $add
      (drop (struct.atomic.rmw.add seqcst $node $n (local.get $c) (i64.const 1)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $add (i32.lt_u (local.get $i) (global.get $ROUNDS))))
    ;; Push a node carrying the thread's argument.
    (local.set $mine (struct.new $node (i64.extend_i32_u (local.get $arg)) (ref.null $node)))
    (local.set $hmine (call $handle (local.get $mine)))
    (loop $push
      (local.set $old (struct.atomic.get seqcst $node $next (local.get $c)))
      (struct.atomic.set seqcst $node $next (local.get $mine) (local.get $old))
      (br_if $push
        (i32.eqz (ref.eq
          (struct.atomic.rmw.cmpxchg seqcst $node $next (local.get $c) (local.get $old) (local.get $mine))
          (local.get $old)))))
    ;; Garbage, so that collections move the nodes and the counter.
    (local.set $i (i32.const 0))
    (loop $g
      (drop (struct.new $junk (i64.const 1) (i64.const 2) (i64.const 3)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $g (i32.lt_u (local.get $i) (global.get $JUNK))))
    ;; The node's own handle still finds it.
    (if (i64.ne (struct.atomic.get seqcst $node $n (call $deref (local.get $hmine)))
                (i64.extend_i32_u (local.get $arg)))
      (then (call $mismatch)))
    (drop (i32.atomic.rmw.add (i32.const 0) (i32.const 1)))
    (drop (memory.atomic.notify (i32.const 0) (i32.const 1))))

  (func (export "_start")
    (local $i i32)
    (local $p (ref null $node))
    (local $len i32)
    (local $sum i64)
    (i32.atomic.store (i32.const 8) (call $handle (struct.new $node (i64.const 0) (ref.null $node))))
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
    (local.set $p (call $deref (i32.atomic.load (i32.const 8))))
    (if (i64.ne (struct.atomic.get seqcst $node $n (local.get $p))
                (i64.mul (i64.extend_i32_u (global.get $THREADS)) (i64.extend_i32_u (global.get $ROUNDS))))
      (then (call $mismatch)))
    ;; The list holds one node per thread, carrying 1..THREADS.
    (local.set $p (struct.atomic.get seqcst $node $next (ref.as_non_null (local.get $p))))
    (block $end
      (loop $walk
        (br_if $end (ref.is_null (local.get $p)))
        (local.set $len (i32.add (local.get $len) (i32.const 1)))
        (local.set $sum (i64.add (local.get $sum) (struct.atomic.get seqcst $node $n (ref.as_non_null (local.get $p)))))
        (local.set $p (struct.atomic.get seqcst $node $next (ref.as_non_null (local.get $p))))
        (br $walk)))
    (if (i32.ne (local.get $len) (global.get $THREADS)) (then (call $mismatch)))
    (if (i64.ne (local.get $sum)
                (i64.extend_i32_u (i32.div_u (i32.mul (global.get $THREADS) (i32.add (global.get $THREADS) (i32.const 1))) (i32.const 2))))
      (then (call $mismatch)))
    (if (i32.atomic.load (i32.const 4)) (then (unreachable)))))
