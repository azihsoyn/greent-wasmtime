function def(c) { c.M = 1; return c; } const S = def(function () { this.a = 1; }); const s = new S(); console.log(s.a);
