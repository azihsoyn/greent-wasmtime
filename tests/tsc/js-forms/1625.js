const f = (z) => { class M { q() { return z; } } const g = (k) => { M.prototype[k] = function () { return z; }; }; g("a"); return new M(); }; const D = f(1), E = f(2); console.log(D.a(), E.a());
