function def(c) { c.M = function (n, m) { c.prototype[n] = m; }; c.M("x", 1); return c; } const S = def(function () { this.a = 1; }); console.log(new S().x);
