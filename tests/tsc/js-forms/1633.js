const as = (t, ...a) => Object.assign(t, ...a); const c = function config() { return 1; }; as(c, { a: 1 }, { b: 2 }); const f = (x) => x.a; console.log(f(c), c());
