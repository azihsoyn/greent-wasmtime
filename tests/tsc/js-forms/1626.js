const f = (k, z) => { class M { q() { return z; } } M.prototype[k] = function () { return z; }; return new M(); }; const D = f("a", 1), E = f("a", 2); console.log(D.a(), E.a());
