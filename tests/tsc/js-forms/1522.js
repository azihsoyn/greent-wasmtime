const f = (x) => x.constructor && x.constructor.name; console.log(f(1n), f(Symbol("q")), f(true), f(() => 1));
