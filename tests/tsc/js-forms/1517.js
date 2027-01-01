const f = (x) => x.constructor.prototype; console.log(typeof f(3), typeof f([1]), typeof f({}));
