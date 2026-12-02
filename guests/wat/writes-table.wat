;; Writes a table with table.set. Threads sharing one instance would see each
;; other's writes, so GREENT_SHARED_INSTANCE must fall back to an instance per
;; thread (checked by scripts/check.sh).
(module
  (import "env" "memory" (memory 1 1 shared))
  (table 1 funcref)
  (func $f)
  (elem declare func $f)
  (func (export "_start") (table.set (i32.const 0) (ref.func $f))))
