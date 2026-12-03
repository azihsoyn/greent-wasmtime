;; Writes a table with table.set, so its tables are per thread (docs/09);
;; GREENT_SHARED_INSTANCE still shares the instance (checked by
;; scripts/check.sh; thread-tables.wat checks the tables).
(module
  (import "env" "memory" (memory 1 1 shared))
  (table 1 funcref)
  (func $f)
  (elem declare func $f)
  (func (export "_start") (table.set (i32.const 0) (ref.func $f))))
