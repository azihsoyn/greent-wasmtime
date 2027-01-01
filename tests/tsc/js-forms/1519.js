const f = (x) => x.constructor.prototype; for (const v of [3, "a", [1], true, {}]) console.log(typeof f(v));
