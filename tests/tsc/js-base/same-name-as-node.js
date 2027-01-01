let s = require("stream"); function Transform(o) { s.Transform.call(this, o); this.q = 1; } require("util").inherits(Transform, s.Transform); console.log(new Transform().q);
