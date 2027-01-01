const f = (x) => x.constructor.prototype; console.log(typeof f(1n), typeof f(Symbol("q")));
