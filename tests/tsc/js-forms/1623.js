const f = (k) => { class M { q() { return 1; } } const g = () => { M.prototype[k] = function () { return 5; }; }; g(); return M; }; const D = f("zz"); console.log(new D().zz());
