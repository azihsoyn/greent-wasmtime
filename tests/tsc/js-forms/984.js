function def(c) { c.M = function (n) { c.prototype[n] = 1; }; return c; } const S = def(function () { this.a = 1; }); S.M("x"); const s = new S(); console.log(s.x, s.a);
