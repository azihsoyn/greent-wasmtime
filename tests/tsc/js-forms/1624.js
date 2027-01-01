const f = (k) => { class M { q() { return k; } } M.prototype[k] = function () { return 5; }; return M; }; const D = f("zz"); console.log(new D().zz());
