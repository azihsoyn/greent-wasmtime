function f() { var s = require("stream"); if ((s || {}).Readable) return typeof s.Readable; } console.log(f());
