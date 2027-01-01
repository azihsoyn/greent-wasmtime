class M { k() { return 1; } } M.prototype.isM = true; const f = (x) => x.constructor.prototype.isM; console.log(f(new M()), f({}), f([]), f(1));
