;; Throws a tag the module does not define: invalid, so greent refuses it with
;; an error (the rewrite used to index the missing tag and panic).
(module
  (memory (export "memory") 1)
  (func (export "_start") (throw 7)))
