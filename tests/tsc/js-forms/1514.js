class M {} M.prototype.isM = true; const f = (x) => x && x.constructor.prototype.isM === true || false; console.log(f(3), f(new M()), f([1]), f(null));
