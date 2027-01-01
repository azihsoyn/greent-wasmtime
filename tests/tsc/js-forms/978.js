function def(c) { c.M = function (n, m) { const p = this.prototype; p[n] = m; }; c.M("x", 1); return c; } const S = def(function () { this.a = 1; }); console.log(new S().x);
