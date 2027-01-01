const as = Object.assign.bind(); const c = function config() { return 1; }; as.apply(null, [c, { a: 1 }, { b: 2 }]); const f = (x) => x.a; console.log(f(c), c());
