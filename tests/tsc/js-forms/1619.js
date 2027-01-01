const f = (k) => { function M() {} M.prototype.constructor = M; M.prototype[k] = function () { return 5; }; return M; }; const D = f("zz"); console.log(new D().zz());
