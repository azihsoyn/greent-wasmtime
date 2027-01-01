function M() {} const f = () => { ["a", "b"].forEach((k) => { M.prototype[k] = function () { return k; }; }); return M; }; const D = f(); console.log(new D().a(), new D().b());
