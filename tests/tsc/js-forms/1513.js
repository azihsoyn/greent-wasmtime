const f = (x) => x && x.constructor.prototype.isM === true || false; console.log(f(3), f("a"), f([1]), f(true), f({}), f(() => 1), f(new Map()), f(/a/), f(new Date()), f(1n), f(Symbol("q")));
