const has = Function.call.bind(Object.prototype.hasOwnProperty); console.log(has({ a: 1 }, "a"), has({}, "a"));
