function def(c) { c.prototype.x = 1; return c; } const S = def(function () { this.a = 1; }); S.prototype.y = 2; const s = new S(); console.log(s.x, s.y, s.a);
