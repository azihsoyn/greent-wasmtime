const f = (x) => { const c = x.constructor; return [typeof c, c === Array, c === Object, c === Map, c && c.name]; }; console.log(f([1]), f({}), f(new Map()), f("a"), f(5), f(() => 1), f(new Date()));
