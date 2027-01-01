const k = "zz"; const f = () => { class M { q() { return 1; } } M.prototype[k] = function () { return 5; }; return M; }; const D = f(); console.log(new D().zz());
