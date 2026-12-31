function def(c) { const f = () => { c.prototype.x = 1; }; f(); return c; } const S = def(function () { this.a = 1; }); const s = new S(); console.log(s.x, s.a);
