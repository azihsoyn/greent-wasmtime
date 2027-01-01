const f = (k) => { class M { q() { return 1; } } M.prototype[k] = () => 5; return M; }; const D = f("zz"); const d = new D(); console.log(d.zz(), d.q());
